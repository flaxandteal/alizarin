//! Core's renderers over the render tree (`SerializationMode::Render`, from
//! `ResourceInstanceWrapperCore::serialize_tree`): markdown in the tree's
//! shape ([`render_markdown`]), `FlatMarkdownRenderer`'s single block
//! ([`render_flat_markdown`]), and custom elements, well-formed XML and HTML
//! both, for web components or XML tools ([`render_elements`]). The
//! markdown for each value is [`markdown::render_fragment`]'s.
//!
//! Links: a leaf's own `url`, else the URL template for its kind, else
//! none. A template fills from the link's request, `{"kind", ...}`:
//! `resource` (`id`, `graph_id`, `title`), `concept` (`id`, `concept_id`,
//! `concept_source`, `text`), `domain_value` (`id`, `text`), `geojson`
//! (`alias`, `resource_id`) and `node` (`alias`, `name`, `nodeid`; flat
//! only). A template's `{field}` is the request's field.
//!
//! The tree is the consumer's to edit before rendering it
//! ([`render_tree`]): set a leaf's `url` (a slug looked up asynchronously,
//! say), change its `text`, or replace it with a `markup` leaf
//! (`{"@kind": "markup", "text", "clean"}`, `clean` defaulting to `text`),
//! whose text is output as given.
//!
//! [`markdown::render_fragment`]: crate::markdown::render_fragment

use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;

use serde::Deserialize;
use serde_json::{json, Map, Value};

use crate::instance_wrapper_core::ModelAccess;
use crate::markdown::{render_fragment, FlatEntry, Fragment, FragmentInput};
use crate::type_serialization::render::KIND;
use crate::StaticNode;

/// The key a node's own value is under beside its children's.
const OUTER: &str = "_";

/// A URL template per link kind.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct UrlTemplates {
    /// By graph id, `"*"` for any other graph.
    pub resource: BTreeMap<String, String>,
    pub concept: Option<String>,
    #[serde(alias = "domainValue")]
    pub domain_value: Option<String>,
    pub node: Option<String>,
    pub geojson: Option<String>,
}

/// How to render.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct RenderOptions {
    pub templates: UrlTemplates,
    /// The resource the tree is of: what a GeoJSON link names.
    #[serde(alias = "resourceId")]
    pub resource_id: Option<String>,
    /// The elements format's tag prefix (default [`DEFAULT_ELEMENT_PREFIX`]):
    /// a lowercase letter, then lowercase letters and digits.
    #[serde(alias = "elementPrefix")]
    pub element_prefix: Option<String>,
}

/// The elements format's tag prefix unless the options give one:
/// `<az-resource>`, `<az-node>`, `<az-concept-value>`, ...
pub const DEFAULT_ELEMENT_PREFIX: &str = "az";

/// What a render of a resource gives.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RenderFormat {
    /// The render tree itself.
    Tree,
    /// [`render_markdown`]: markdown in the tree's shape.
    Markdown,
    /// [`render_flat_markdown`]: one block, as a string.
    FlatMarkdown,
    /// [`render_elements`]: custom elements, well-formed XML and HTML both,
    /// as a string.
    Elements,
    /// The start node's own value as one fragment (`max_depth` 0): `null`
    /// for a node with no value of its own.
    Value,
}

/// A render of a resource, as a binding passes it (JSON, snake_case or
/// camelCase keys): where to start, how deep, the language, and the
/// [`RenderOptions`] beside them.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct RenderRequest {
    /// The start node, by alias or id; the root if none.
    pub node: Option<String>,
    /// The tile of the start node's value, where the node repeats.
    pub tile: Option<String>,
    /// How far below the start node (default 50).
    #[serde(alias = "maxDepth")]
    pub max_depth: Option<usize>,
    /// Default `"en"`.
    pub language: Option<String>,
    #[serde(flatten)]
    pub options: RenderOptions,
}

impl RenderRequest {
    /// From a binding's JSON (`null` for the defaults).
    pub fn from_json(value: Value) -> Result<Self, String> {
        if value.is_null() {
            return Ok(Self::default());
        }
        serde_json::from_value(value).map_err(|e| format!("Invalid render options: {e}"))
    }
}

/// `resource` rendered as `format`, by `request`: its render tree from
/// [`ResourceInstanceWrapperCore::serialize_tree`] (populated first if
/// need be; run the on-render derives before), then the renderer. The one
/// call each binding's `to_render_json`, `render_markdown`,
/// `render_flat_markdown` and `render_value` make. GeoJSON links name the
/// resource's id unless the request gives one.
///
/// [`ResourceInstanceWrapperCore::serialize_tree`]: crate::ResourceInstanceWrapperCore::serialize_tree
pub fn render_resource(
    resource: &crate::ResourceInstanceWrapperCore,
    model: &crate::GraphModelAccess,
    format: RenderFormat,
    request: &RenderRequest,
    serialization_context: crate::type_serialization::SerializationContext,
    node_config_manager: Option<&crate::node_config::NodeConfigManager>,
) -> Result<Value, String> {
    let language = request.language.as_deref().unwrap_or("en");
    let selector = request.node.as_ref().map(|node| crate::TreeSelector {
        node: node.clone(),
        tile: request.tile.clone(),
    });
    let max_depth = match format {
        RenderFormat::Value => Some(0),
        _ => request.max_depth,
    };
    let tree = resource.serialize_tree(
        model,
        crate::SerializationOptions::render(language),
        serialization_context,
        node_config_manager,
        selector.as_ref(),
        max_depth,
    )?;
    if format == RenderFormat::Tree {
        return Ok(tree);
    }
    let resource_id = resource
        .resource_instance
        .as_ref()
        .map(|r| r.resourceinstanceid.clone());
    render_serialised(&tree, model, format, request, resource_id)
}

/// A render tree (as `to_render_json` gives it, edited or not) of a
/// resource of the registered graph `graph_id`, rendered as `format` by
/// `request`: its `node` is the tree's top node (alias or id; the root if
/// none), and its options apply. The bindings' free `render_markdown_tree`
/// and `render_flat_markdown_tree`. `Tree` gives the tree back.
pub fn render_tree(
    tree: &Value,
    graph_id: &str,
    format: RenderFormat,
    request: &RenderRequest,
) -> Result<Value, String> {
    if format == RenderFormat::Tree {
        return Ok(tree.clone());
    }
    let model =
        crate::GraphModelAccess::new_eager(crate::registry::registered_graph(graph_id)?, true);
    render_serialised(tree, &model, format, request, None)
}

/// [`render_tree`] over JSON: the tree's and the request's (`null` for the
/// defaults).
pub fn render_tree_from_json(
    tree_json: &str,
    graph_id: &str,
    format: RenderFormat,
    request: Value,
) -> Result<Value, String> {
    let tree: Value =
        serde_json::from_str(tree_json).map_err(|e| format!("Failed to parse render tree: {e}"))?;
    render_tree(&tree, graph_id, format, &RenderRequest::from_json(request)?)
}

impl RenderFormat {
    /// By name: `tree`, `markdown`, `flat_markdown` (or `flatMarkdown`),
    /// `elements`, `value`.
    pub fn from_name(name: &str) -> Result<Self, String> {
        match name {
            "tree" => Ok(Self::Tree),
            "markdown" => Ok(Self::Markdown),
            "flat_markdown" | "flatMarkdown" => Ok(Self::FlatMarkdown),
            "elements" => Ok(Self::Elements),
            "value" => Ok(Self::Value),
            other => Err(format!(
                "Unknown render format {other:?}: tree, markdown, flat_markdown, elements or value"
            )),
        }
    }
}

/// A resource's JSON (`{"resourceinstance", "tiles"}`) of the registered
/// graph `graph_id` (plain or layered), rendered by `request` (a render
/// request, plus `format`: `tree`, the default, `markdown`,
/// `flat_markdown`, `elements` or `value`), with no model wrapper from the host. Core
/// loads the resource (on-load derives), runs the on-render derives, and
/// takes node configs from the registration. Every node is permitted (the
/// host gave the tiles); render through a model wrapper for permissions.
/// The bindings' free `render_resource`.
pub fn render_resource_json(
    resource_json: &str,
    graph_id: &str,
    request: Value,
    serialization_context: crate::type_serialization::SerializationContext,
) -> Result<Value, String> {
    let resource: crate::StaticResource = serde_json::from_str(resource_json)
        .map_err(|e| format!("Failed to parse resource: {e}"))?;
    let format = match request.get("format").and_then(Value::as_str) {
        Some(name) => RenderFormat::from_name(name)?,
        None => RenderFormat::Tree,
    };
    let request = RenderRequest::from_json(request)?;
    let model =
        crate::GraphModelAccess::new_eager(crate::registry::registered_graph(graph_id)?, true);
    let mut node_configs = crate::node_config::NodeConfigManager::new();
    node_configs.build_from_registered(graph_id)?;
    let mut core = crate::ResourceInstanceWrapperCore::new(graph_id.to_string());
    core.load_resource(resource, &model, true);
    core.derive_on_render(&model);
    render_resource(
        &core,
        &model,
        format,
        &request,
        serialization_context,
        Some(&node_configs),
    )
}

/// A serialised tree of `model`'s graph as `format` (not `Tree`); GeoJSON
/// links name `resource_id` unless the request gives one.
fn render_serialised(
    tree: &Value,
    model: &crate::GraphModelAccess,
    format: RenderFormat,
    request: &RenderRequest,
    resource_id: Option<String>,
) -> Result<Value, String> {
    let graph = GraphNodes {
        nodes_by_alias: model
            .get_nodes_by_alias_internal()
            .ok_or("Nodes by alias not built")?,
        edges: model.get_edges_internal().ok_or("Edges not built")?,
    };
    let start = match &request.node {
        Some(node) => crate::instance_wrapper_core::node_alias(graph.nodes_by_alias, node),
        None => model.get_root_node()?.alias.clone(),
    };
    let mut options = request.options.clone();
    if options.resource_id.is_none() {
        options.resource_id = resource_id;
    }
    let start = start.as_deref();
    match format {
        RenderFormat::FlatMarkdown => Ok(Value::String(render_flat_markdown(
            tree, start, &graph, &options,
        ))),
        RenderFormat::Elements => Ok(Value::String(render_elements(
            tree,
            start,
            &graph,
            &options,
            request.language.as_deref(),
        )?)),
        RenderFormat::Value => {
            let rendered = render_markdown(tree, start, &options);
            // A semantic node's own value is under "_"; with none, nothing.
            Ok(match rendered {
                Value::Object(mut map) if !map.contains_key("text") => {
                    map.remove(OUTER).unwrap_or(Value::Null)
                }
                other => other,
            })
        }
        _ => Ok(render_markdown(tree, start, &options)),
    }
}

/// The graph's nodes, for names, node links and child order.
pub struct GraphNodes<'a> {
    pub nodes_by_alias: &'a HashMap<String, Arc<StaticNode>>,
    pub edges: &'a HashMap<String, Vec<String>>,
}

/// `tree` (whose top is node `start`, if known) as markdown in its shape:
/// each leaf a `{text, clean}` fragment, a node's own value under `"_"`.
pub fn render_markdown(tree: &Value, start: Option<&str>, options: &RenderOptions) -> Value {
    hierarchical(tree, start, &Links { options })
}

/// `tree` (whose top is node `start`) as `FlatMarkdownRenderer`'s block:
/// each semantic node its name and each child's name, alias and value, in
/// graph order.
pub fn render_flat_markdown(
    tree: &Value,
    start: Option<&str>,
    graph: &GraphNodes,
    options: &RenderOptions,
) -> String {
    flat(tree, start, graph, &Links { options })
}

// =============================================================================
// Links
// =============================================================================

/// Every link's URL: a leaf's own, else its template's.
struct Links<'a> {
    options: &'a RenderOptions,
}

impl Links<'_> {
    fn answer(&self, request: &Value) -> Option<String> {
        template_for(&self.options.templates, request).map(|template| fill(template, request))
    }

    /// A leaf's link, if it has one: its own `url`, else its template's.
    fn for_leaf(&self, leaf: &Map<String, Value>, alias: Option<&str>) -> Option<String> {
        if let Some(url) = leaf.get("url").and_then(Value::as_str) {
            return Some(url.to_string());
        }
        leaf_request(leaf, alias, self.options).and_then(|r| self.answer(&r))
    }
}

/// What a leaf's template fills from, if it links.
fn leaf_request(
    leaf: &Map<String, Value>,
    alias: Option<&str>,
    options: &RenderOptions,
) -> Option<Value> {
    let field = |key: &str| leaf.get(key).cloned().unwrap_or(Value::Null);
    match leaf.get(KIND)?.as_str()? {
        "resource_reference" => Some(json!({
            "kind": "resource", "id": field("id"), "graph_id": field("graph_id"),
            "title": field("title"),
        })),
        "concept_value" => Some(json!({
            "kind": "concept", "id": field("id"), "concept_id": field("concept_id"),
            "concept_source": field("concept_source"), "text": field("text"),
        })),
        "domain_value" => Some(json!({
            "kind": "domain_value", "id": field("id"), "text": field("text"),
        })),
        "geojson" => Some(json!({
            "kind": "geojson", "alias": alias, "resource_id": options.resource_id,
        })),
        _ => None,
    }
}

fn node_request(node: &StaticNode) -> Value {
    json!({"kind": "node", "alias": node.alias, "name": node.name, "nodeid": node.nodeid})
}

/// The template for a request's kind, if one is set.
fn template_for<'t>(templates: &'t UrlTemplates, request: &Value) -> Option<&'t str> {
    let template = match request.get("kind")?.as_str()? {
        "resource" => request
            .get("graph_id")
            .and_then(Value::as_str)
            .and_then(|graph| templates.resource.get(graph))
            .or_else(|| templates.resource.get("*")),
        "concept" => templates.concept.as_ref(),
        "domain_value" => templates.domain_value.as_ref(),
        "node" => templates.node.as_ref(),
        "geojson" => templates.geojson.as_ref(),
        _ => None,
    };
    template.map(String::as_str)
}

/// `template` with each `{field}` the request's field (empty if absent).
fn fill(template: &str, request: &Value) -> String {
    let mut out = String::with_capacity(template.len());
    let mut rest = template;
    while let Some(open) = rest.find('{') {
        let Some(close) = rest[open..].find('}') else {
            break;
        };
        out.push_str(&rest[..open]);
        out.push_str(&text(request.get(&rest[open + 1..open + close])));
        rest = &rest[open + close + 1..];
    }
    out.push_str(rest);
    out
}

/// A string, number or boolean as text; anything else empty.
fn text(value: Option<&Value>) -> String {
    match value {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Number(n)) => n.to_string(),
        Some(Value::Bool(b)) => b.to_string(),
        _ => String::new(),
    }
}

// =============================================================================
// Rendering
// =============================================================================

/// A leaf's fragment.
fn leaf_fragment(leaf: &Map<String, Value>, alias: Option<&str>, links: &Links) -> Fragment {
    let field = |key: &str| text(leaf.get(key));
    let optional = |key: &str| leaf.get(key).and_then(Value::as_str).map(str::to_string);
    let input = match leaf.get(KIND).and_then(Value::as_str).unwrap_or("text") {
        "resource_reference" => FragmentInput::ResourceReference {
            id: field("id"),
            graph_id: field("graph_id"),
            title: field("title"),
            url: links.for_leaf(leaf, alias),
            clean: field("title"),
        },
        "concept_value" => FragmentInput::ConceptValue {
            id: field("id"),
            text: field("text"),
            url: links.for_leaf(leaf, alias),
            concept_id: optional("concept_id"),
            concept_source: optional("concept_source"),
            clean: field("text"),
        },
        "domain_value" => FragmentInput::DomainValue {
            id: field("id"),
            text: field("text"),
            url: links.for_leaf(leaf, alias),
            clean: field("text"),
        },
        "date" => FragmentInput::Date {
            text: field("text"),
        },
        "url" => FragmentInput::Url {
            text: field("text"),
            href: field("href"),
        },
        "file" => FragmentInput::File {
            text: field("text"),
            url: optional("url"),
            alt_text: optional("alt_text"),
            image: leaf.get("image").and_then(Value::as_bool).unwrap_or(false),
        },
        "geojson" => {
            let value = leaf.get("value").unwrap_or(&Value::Null);
            let label = geojson_label(value);
            match links.for_leaf(leaf, alias) {
                Some(url) => FragmentInput::Geojson { label, url },
                // Without a link, the GeoJSON itself.
                None => {
                    return Fragment {
                        text: value.to_string(),
                        clean: label,
                    }
                }
            }
        }
        "rendered_text" => {
            let mut fragment = Fragment {
                text: String::new(),
                clean: String::new(),
            };
            for part in leaf
                .get("parts")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
            {
                let (text, clean) = match part {
                    Value::Object(part) => {
                        let shown = leaf_fragment(part, alias, links);
                        (shown.text, shown.clean)
                    }
                    other => (text(Some(other)), text(Some(other))),
                };
                fragment.text.push_str(&text);
                fragment.clean.push_str(&clean);
            }
            return fragment;
        }
        // A consumer's own markup, as given.
        "markup" => {
            let text = field("text");
            return Fragment {
                clean: leaf
                    .get("clean")
                    .and_then(Value::as_str)
                    .map_or_else(|| text.clone(), str::to_string),
                text,
            };
        }
        // Text as display gives it (as the ORM renderers: unescaped).
        _ => {
            return Fragment {
                text: field("text"),
                clean: field("text"),
            }
        }
    };
    render_fragment(&input)
}

/// GeoJSON as text: its type and geometry types, e.g. "FeatureCollection
/// (Point)", as the view models' `toString` / `__str__`.
fn geojson_label(value: &Value) -> String {
    let kind = value
        .get("type")
        .and_then(Value::as_str)
        .filter(|k| !k.is_empty())
        .unwrap_or("GeoJSON");
    let geometry_type = |feature: &Value| {
        feature
            .get("geometry")
            .and_then(|g| g.get("type"))
            .and_then(Value::as_str)
            .filter(|t| !t.is_empty())
            .map(str::to_string)
    };
    match (kind, value.get("features").and_then(Value::as_array)) {
        ("FeatureCollection", Some(features)) => {
            let mut types: Vec<String> = Vec::new();
            for t in features.iter().filter_map(geometry_type) {
                if !types.contains(&t) {
                    types.push(t);
                }
            }
            if types.is_empty() {
                kind.to_string()
            } else {
                format!("{kind} ({})", types.join(", "))
            }
        }
        ("Feature", _) => match geometry_type(value) {
            Some(t) => format!("{kind} ({t})"),
            None => kind.to_string(),
        },
        _ => kind.to_string(),
    }
}

/// The hierarchical form: the tree with each leaf its fragment.
fn hierarchical(value: &Value, alias: Option<&str>, links: &Links) -> Value {
    match value {
        Value::Object(obj) if obj.contains_key(KIND) => {
            let fragment = leaf_fragment(obj, alias, links);
            json!({"text": fragment.text, "clean": fragment.clean})
        }
        Value::Object(obj) => Value::Object(
            obj.iter()
                .map(|(key, child)| {
                    let child_alias = if key == OUTER {
                        alias
                    } else {
                        Some(key.as_str())
                    };
                    (key.clone(), hierarchical(child, child_alias, links))
                })
                .collect(),
        ),
        Value::Array(items) => Value::Array(
            items
                .iter()
                .map(|item| hierarchical(item, alias, links))
                .collect(),
        ),
        other => other.clone(),
    }
}

/// The flat form of `value` (node `alias`).
fn flat(value: &Value, alias: Option<&str>, graph: &GraphNodes, links: &Links) -> String {
    let node = alias.and_then(|a| graph.nodes_by_alias.get(a));
    match value {
        Value::Object(obj) if obj.contains_key(KIND) => {
            let shown = leaf_fragment(obj, alias, links).text;
            // A multi-line string indented under its entry.
            if obj.get(KIND).and_then(Value::as_str) == Some("text") && shown.contains('\n') {
                format!(
                    "\n    {}",
                    shown.split('\n').collect::<Vec<_>>().join("\n    ")
                )
            } else {
                shown
            }
        }
        Value::Object(obj) => {
            let entries: Vec<FlatEntry> = in_graph_order(obj, node.map(|n| n.as_ref()), graph)
                .into_iter()
                .map(|(key, child)| {
                    let child_node = graph.nodes_by_alias.get(key);
                    FlatEntry {
                        name: child_node.map_or_else(|| key.clone(), |n| n.name.clone()),
                        url: child_node.and_then(|n| links.answer(&node_request(n))),
                        alias: key.clone(),
                        value: flat(child, Some(key), graph, links),
                    }
                })
                .collect();
            let own = obj.get(OUTER).map(|own| flat(own, alias, graph, links));
            if entries.is_empty() {
                if let Some(own) = own {
                    return own;
                }
            }
            let node_name = node
                .map(|n| n.name.clone())
                .or_else(|| alias.map(str::to_string))
                .unwrap_or_default();
            let block = render_fragment(&FragmentInput::FlatSemantic { node_name, entries }).text;
            match own {
                Some(own) => format!("{own}\n{block}"),
                None => block,
            }
        }
        Value::Array(items) => {
            let rows: Vec<String> = items
                .iter()
                .map(|item| flat(item, alias, graph, links))
                .collect();
            // A list value's items on one line; a node's values (it repeats)
            // one per line.
            let list_value = node.is_some_and(|n| n.datatype.ends_with("-list"))
                && items
                    .iter()
                    .all(|item| item.as_object().is_some_and(|o| o.contains_key(KIND)));
            rows.join(if list_value { ", " } else { "\n" })
        }
        Value::Null => String::new(),
        other => other.to_string(),
    }
}

/// `obj`'s children (not its own value), in the order the graph gives
/// `node`'s children; any the graph doesn't place last, by alias.
fn in_graph_order<'v>(
    obj: &'v Map<String, Value>,
    node: Option<&StaticNode>,
    graph: &GraphNodes,
) -> Vec<(&'v String, &'v Value)> {
    let mut entries: Vec<(&String, &Value)> = obj.iter().filter(|(k, _)| *k != OUTER).collect();
    if let Some(order) = node.and_then(|n| graph.edges.get(&n.nodeid)) {
        let position = |alias: &str| {
            graph
                .nodes_by_alias
                .get(alias)
                .and_then(|child| order.iter().position(|id| *id == child.nodeid))
                .unwrap_or(usize::MAX)
        };
        entries.sort_by_key(|(key, _)| position(key));
    }
    entries
}

// =============================================================================
// Elements
// =============================================================================

/// `tree` (whose top is node `start`) as custom elements, `<{prefix}-...>`,
/// written so the output is both well-formed XML and HTML: a consumer can
/// define the elements as web components, transform them as XML, or show
/// them undefined, when they read as text and links.
///
/// - `<{p}-resource>` holds it all, with `lang` (the request's language) and
///   `resource-id` where known.
/// - Each node is `<{p}-node alias name>`: its own value first, then its
///   children in graph order. A node that repeats is one element per value;
///   a list value is one element holding each item.
/// - Each leaf is `<{p}-{kind}>` (`concept_value` → `concept-value`), its
///   other scalar fields as kebab-case attributes, its link (its own `url`,
///   else the template's) as `href`, and its text, linked, as content. A
///   file that is an image is an `<img>`. A GeoJSON value is its label and a
///   `<script type="application/geo+json">` holding it.
/// - A markup leaf's text is output as given if it is well-formed XML
///   (character entities other than XML's five aren't), else escaped.
///
/// Everything else is escaped. Errs on a prefix that isn't a lowercase
/// letter, then lowercase letters and digits.
pub fn render_elements(
    tree: &Value,
    start: Option<&str>,
    graph: &GraphNodes,
    options: &RenderOptions,
    language: Option<&str>,
) -> Result<String, String> {
    let prefix = options
        .element_prefix
        .as_deref()
        .unwrap_or(DEFAULT_ELEMENT_PREFIX);
    let mut chars = prefix.chars();
    let valid = chars.next().is_some_and(|c| c.is_ascii_lowercase())
        && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit());
    if !valid {
        return Err(format!(
            "Invalid element prefix {prefix:?}: a lowercase letter, then lowercase letters and digits"
        ));
    }
    let elements = Elements {
        prefix,
        graph,
        links: Links { options },
    };
    let mut attributes = Vec::new();
    if let Some(language) = language {
        attributes.push(("lang".to_string(), language.to_string()));
    }
    if let Some(id) = &options.resource_id {
        attributes.push(("resource-id".to_string(), id.clone()));
    }
    let mut out = String::new();
    elements.open(&mut out, "resource", &attributes);
    elements.child(&mut out, start, tree);
    elements.close(&mut out, "resource");
    Ok(out)
}

/// A leaf's fields that are its content, not attributes.
const CONTENT_FIELDS: &[&str] = &[KIND, "text", "title", "url", "clean", "value", "parts"];

struct Elements<'a> {
    prefix: &'a str,
    graph: &'a GraphNodes<'a>,
    links: Links<'a>,
}

impl Elements<'_> {
    fn open(&self, out: &mut String, name: &str, attributes: &[(String, String)]) {
        out.push('<');
        out.push_str(self.prefix);
        out.push('-');
        out.push_str(name);
        for (key, value) in attributes {
            out.push(' ');
            out.push_str(key);
            out.push_str("=\"");
            escape_into(out, value, true);
            out.push('"');
        }
        out.push('>');
    }

    fn close(&self, out: &mut String, name: &str) {
        out.push_str("</");
        out.push_str(self.prefix);
        out.push('-');
        out.push_str(name);
        out.push('>');
    }

    /// Node `alias`'s elements: one, or one per value where it repeats.
    fn child(&self, out: &mut String, alias: Option<&str>, value: &Value) {
        let list_value = alias
            .and_then(|a| self.graph.nodes_by_alias.get(a))
            .is_some_and(|n| n.datatype.ends_with("-list"));
        match value {
            Value::Array(items) if !list_value => {
                for item in items {
                    self.node(out, alias, item);
                }
            }
            _ => self.node(out, alias, value),
        }
    }

    fn node(&self, out: &mut String, alias: Option<&str>, value: &Value) {
        let mut attributes = Vec::new();
        if let Some(alias) = alias {
            attributes.push(("alias".to_string(), alias.to_string()));
            if let Some(node) = self.graph.nodes_by_alias.get(alias) {
                attributes.push(("name".to_string(), node.name.clone()));
            }
        }
        self.open(out, "node", &attributes);
        self.content(out, alias, value);
        self.close(out, "node");
    }

    /// A node's value: a leaf, a list value's items, or its own value and
    /// then its children.
    fn content(&self, out: &mut String, alias: Option<&str>, value: &Value) {
        match value {
            Value::Object(obj) if obj.contains_key(KIND) => self.leaf(out, alias, obj),
            Value::Object(obj) => {
                if let Some(own) = obj.get(OUTER) {
                    self.content(out, alias, own);
                }
                let node = alias.and_then(|a| self.graph.nodes_by_alias.get(a));
                for (key, child) in in_graph_order(obj, node.map(|n| n.as_ref()), self.graph) {
                    self.child(out, Some(key), child);
                }
            }
            Value::Array(items) => {
                for item in items {
                    self.content(out, alias, item);
                }
            }
            Value::Null => {}
            other => escape_into(out, &text(Some(other)), false),
        }
    }

    fn leaf(&self, out: &mut String, alias: Option<&str>, leaf: &Map<String, Value>) {
        let kind = leaf.get(KIND).and_then(Value::as_str).unwrap_or("text");
        let name = kebab(kind).unwrap_or_else(|| "value".to_string());
        let link = self.links.for_leaf(leaf, alias);
        let mut attributes: Vec<(String, String)> = leaf
            .iter()
            .filter(|(key, _)| !CONTENT_FIELDS.contains(&key.as_str()))
            .filter_map(|(key, value)| match value {
                Value::String(_) | Value::Number(_) | Value::Bool(_) => {
                    Some((kebab(key)?, text(Some(value))))
                }
                _ => None,
            })
            .collect();
        if let Some(href) = &link {
            if !leaf.contains_key("href") {
                attributes.push(("href".to_string(), href.clone()));
            }
        }
        let field = |key: &str| text(leaf.get(key));
        self.open(out, &name, &attributes);
        match kind {
            "markup" => {
                let markup = field("text");
                if well_formed(&markup) {
                    out.push_str(&markup);
                } else {
                    escape_into(out, &markup, false);
                }
            }
            "rendered_text" => {
                for part in leaf
                    .get("parts")
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
                {
                    match part {
                        Value::Object(part) if part.contains_key(KIND) => {
                            self.leaf(out, alias, part)
                        }
                        other => escape_into(out, &text(Some(other)), false),
                    }
                }
            }
            "geojson" => {
                let value = leaf.get("value").unwrap_or(&Value::Null);
                linked(out, link.as_deref(), &geojson_label(value));
                out.push_str("<script type=\"application/geo+json\">");
                // `<`, `>` and `&` as JSON escapes: the same JSON, and
                // nothing XML or an HTML script element would read.
                for c in value.to_string().chars() {
                    match c {
                        '<' => out.push_str("\\u003c"),
                        '>' => out.push_str("\\u003e"),
                        '&' => out.push_str("\\u0026"),
                        c => out.push(c),
                    }
                }
                out.push_str("</script>");
            }
            "file"
                if leaf.get("image").and_then(Value::as_bool) == Some(true) && link.is_some() =>
            {
                let alt = leaf
                    .get("alt_text")
                    .and_then(Value::as_str)
                    .map_or_else(|| field("text"), str::to_string);
                out.push_str("<img src=\"");
                escape_into(out, link.as_deref().unwrap_or_default(), true);
                out.push_str("\" alt=\"");
                escape_into(out, &alt, true);
                out.push_str("\"/>");
            }
            "url" => {
                let href = field("href");
                linked(
                    out,
                    (!href.is_empty()).then_some(href.as_str()),
                    &field("text"),
                );
            }
            "resource_reference" => linked(out, link.as_deref(), &field("title")),
            _ => linked(out, link.as_deref(), &field("text")),
        }
        self.close(out, &name);
    }
}

/// `label`, escaped, inside `<a href>` if there is a link.
fn linked(out: &mut String, href: Option<&str>, label: &str) {
    match href {
        Some(href) => {
            out.push_str("<a href=\"");
            escape_into(out, href, true);
            out.push_str("\">");
            escape_into(out, label, false);
            out.push_str("</a>");
        }
        None => escape_into(out, label, false),
    }
}

/// `s` escaped for XML and HTML text (and attribute values, with `"`),
/// dropping the characters XML 1.0 can't hold.
fn escape_into(out: &mut String, s: &str, attribute: bool) {
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' if attribute => out.push_str("&quot;"),
            '\t' | '\n' | '\r' => out.push(c),
            c if c < ' ' || c == '\u{fffe}' || c == '\u{ffff}' => {}
            c => out.push(c),
        }
    }
}

/// A field or kind name as a lowercase, hyphenated name (`concept_value` →
/// `concept-value`), or `None` if it has no letter to start with.
fn kebab(name: &str) -> Option<String> {
    let mut out = String::with_capacity(name.len());
    for c in name.chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c.to_ascii_lowercase());
        } else if !out.is_empty() && !out.ends_with('-') {
            out.push('-');
        }
    }
    while out.ends_with('-') {
        out.pop();
    }
    out.starts_with(|c: char| c.is_ascii_lowercase())
        .then_some(out)
}

/// Whether `markup` is well-formed XML content: balanced, its entities
/// XML's own.
fn well_formed(markup: &str) -> bool {
    use quick_xml::events::Event;
    let wrapped = format!("<x>{markup}</x>");
    let mut reader = quick_xml::Reader::from_str(&wrapped);
    reader.config_mut().check_end_names = true;
    loop {
        match reader.read_event() {
            Ok(Event::Eof) => return true,
            Ok(Event::Text(text)) => {
                if text.unescape().is_err() {
                    return false;
                }
            }
            Ok(Event::Start(element)) | Ok(Event::Empty(element)) => {
                for attribute in element.attributes().with_checks(true) {
                    match attribute {
                        Ok(attribute) if attribute.unescape_value().is_ok() => {}
                        _ => return false,
                    }
                }
            }
            Ok(Event::DocType(_)) | Err(_) => return false,
            Ok(_) => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn markdown(tree: &Value, options: &RenderOptions) -> Value {
        render_markdown(tree, None, options)
    }

    fn fort() -> Value {
        json!({"@kind": "resource_reference", "id": "r1", "graph_id": "g1", "title": "Fort"})
    }

    #[test]
    fn a_template_links_by_the_leafs_fields() {
        let options = RenderOptions {
            templates: UrlTemplates {
                resource: [("*".to_string(), "/resource/{id}?g={graph_id}".to_string())].into(),
                ..UrlTemplates::default()
            },
            ..RenderOptions::default()
        };
        let shown = markdown(&json!({"place": fort()}), &options);
        assert_eq!(
            shown["place"]["text"],
            "<span       class='alizarin-resource-instance alizarin-related-resource' \
             data-id='r1'       data-graph-id='g1'     >       \
             [Fort](/resource/r1?g=g1)     </span>"
        );
        assert_eq!(shown["place"]["clean"], "Fort");
    }

    #[test]
    fn a_leafs_own_url_wins_over_its_template() {
        let options = RenderOptions {
            templates: UrlTemplates {
                resource: [("*".to_string(), "/r/{id}".to_string())].into(),
                concept: Some("/c/{id}".into()),
                ..UrlTemplates::default()
            },
            ..RenderOptions::default()
        };
        let mut slugged = fort();
        slugged["url"] = json!("/places/fort");
        let stone = json!({"@kind": "concept_value", "id": "v1", "concept_id": "c1",
                           "concept_source": null, "text": "Stone", "url": "/stone"});
        let tree = json!({"place": [slugged, fort()], "material": stone});
        let shown = markdown(&tree, &options);
        let text = |v: &Value| v["text"].as_str().unwrap().to_string();
        assert!(text(&shown["place"][0]).contains("[Fort](/places/fort)"));
        assert!(text(&shown["place"][1]).contains("[Fort](/r/r1)"));
        assert!(text(&shown["material"]).contains("[Stone](/stone)"));
    }

    #[test]
    fn a_markup_leaf_is_output_as_given() {
        let tree = json!({
            "a": {"@kind": "markup", "text": "<b>Fort</b>", "clean": "Fort"},
            "b": {"@kind": "markup", "text": "*plain*"},
        });
        let shown = markdown(&tree, &RenderOptions::default());
        assert_eq!(shown["a"], json!({"text": "<b>Fort</b>", "clean": "Fort"}));
        assert_eq!(shown["b"], json!({"text": "*plain*", "clean": "*plain*"}));
    }

    #[test]
    fn rendered_text_joins_its_parts_markup() {
        let tree = json!({"@kind": "rendered_text", "parts": ["near ", fort(), "."]});
        let shown = markdown(&tree, &RenderOptions::default());
        assert_eq!(shown["clean"], "near Fort.");
        assert!(shown["text"]
            .as_str()
            .unwrap()
            .starts_with("near <span       class='alizarin-resource-instance"));
    }

    #[test]
    fn a_date_is_its_text_as_stored_or_as_edited() {
        let tree = json!({"@kind": "date", "text": "1613-01-01"});
        let shown = markdown(&tree, &RenderOptions::default());
        assert_eq!(shown["clean"], "1613-01-01");
        let tree = json!({"@kind": "date", "text": "1 January 1613"});
        let shown = markdown(&tree, &RenderOptions::default());
        assert_eq!(shown["clean"], "1 January 1613");
    }

    #[test]
    fn geojson_is_linked_by_template_or_is_itself() {
        let shape = json!({"type": "FeatureCollection", "features": [
            {"type": "Feature", "geometry": {"type": "Point", "coordinates": [0, 0]}}]});
        let tree = json!({"shape": {"@kind": "geojson", "value": shape}});
        let shown = markdown(&tree, &RenderOptions::default());
        assert_eq!(shown["shape"]["clean"], "FeatureCollection (Point)");
        assert_eq!(shown["shape"]["text"], shape.to_string());
        let options = RenderOptions {
            templates: UrlTemplates {
                geojson: Some("/map/{resource_id}/{alias}".into()),
                ..UrlTemplates::default()
            },
            resource_id: Some("r9".into()),
            ..RenderOptions::default()
        };
        let shown = markdown(&tree, &options);
        assert_eq!(
            shown["shape"]["text"],
            "[FeatureCollection (Point)](/map/r9/shape)"
        );
    }

    fn elements(tree: &Value, options: &RenderOptions) -> Result<String, String> {
        let (nodes, edges) = (HashMap::new(), HashMap::new());
        let graph = GraphNodes {
            nodes_by_alias: &nodes,
            edges: &edges,
        };
        render_elements(tree, Some("record"), &graph, options, Some("ga"))
    }

    #[test]
    fn elements_are_the_tree_as_custom_elements() {
        let options = RenderOptions {
            templates: UrlTemplates {
                resource: [("*".to_string(), "/r/{id}".to_string())].into(),
                ..UrlTemplates::default()
            },
            ..RenderOptions::default()
        };
        let mut slugged = fort();
        slugged["url"] = json!("/places/fort");
        let tree = json!({
            "_": {"@kind": "text", "text": "Ráth & <Dún>"},
            "near": [slugged, fort()],
        });
        let shown = elements(&tree, &options).unwrap();
        assert_eq!(
            shown,
            concat!(
                r#"<az-resource lang="ga"><az-node alias="record">"#,
                r#"<az-text>Ráth &amp; &lt;Dún&gt;</az-text>"#,
                r#"<az-node alias="near"><az-resource-reference graph-id="g1" id="r1" href="/places/fort">"#,
                r#"<a href="/places/fort">Fort</a></az-resource-reference></az-node>"#,
                r#"<az-node alias="near"><az-resource-reference graph-id="g1" id="r1" href="/r/r1">"#,
                r#"<a href="/r/r1">Fort</a></az-resource-reference></az-node>"#,
                r#"</az-node></az-resource>"#,
            )
        );
        assert!(well_formed(&shown));
    }

    #[test]
    fn elements_keep_well_formed_markup_and_escape_the_rest() {
        let tree = json!({
            "a": {"@kind": "markup", "text": "<b>Mór</b>", "clean": "Mór"},
            "b": {"@kind": "markup", "text": "<b>Mór"},
            "c": {"@kind": "markup", "text": "a&nbsp;b"},
        });
        let shown = elements(&tree, &RenderOptions::default()).unwrap();
        assert!(shown.contains("<az-markup><b>Mór</b></az-markup>"));
        assert!(shown.contains("<az-markup>&lt;b&gt;Mór</az-markup>"));
        assert!(shown.contains("<az-markup>a&amp;nbsp;b</az-markup>"));
        assert!(well_formed(&shown));
    }

    #[test]
    fn elements_carry_geojson_and_images() {
        let tree = json!({
            "shape": {"@kind": "geojson", "value": {
                "type": "Feature", "geometry": null, "properties": {"n": "<a&b>"}}},
            "plan": {"@kind": "file", "text": "plan.png", "url": "/f/1",
                     "alt_text": "Plan", "image": true},
        });
        let shown = elements(&tree, &RenderOptions::default()).unwrap();
        assert!(shown.contains(concat!(
            r#"<az-geojson>Feature<script type="application/geo+json">"#,
            "{\"geometry\":null,\"properties\":{\"n\":\"\\u003ca\\u0026b\\u003e\"},\"type\":\"Feature\"}",
            r#"</script></az-geojson>"#
        )), "{shown}");
        assert!(shown.contains(
            r#"<az-file alt-text="Plan" image="true" href="/f/1"><img src="/f/1" alt="Plan"/></az-file>"#
        ), "{shown}");
        assert!(well_formed(&shown));
    }

    #[test]
    fn elements_take_a_prefix_and_refuse_an_invalid_one() {
        let tree = json!({"@kind": "text", "text": "Fort"});
        let options = RenderOptions {
            element_prefix: Some("her2".into()),
            ..RenderOptions::default()
        };
        assert_eq!(
            elements(&tree, &options).unwrap(),
            r#"<her2-resource lang="ga"><her2-node alias="record"><her2-text>Fort</her2-text></her2-node></her2-resource>"#
        );
        for bad in ["Her", "2her", "h-r", ""] {
            let options = RenderOptions {
                element_prefix: Some(bad.into()),
                ..RenderOptions::default()
            };
            assert!(elements(&tree, &options).is_err(), "{bad:?} refused");
        }
    }
}
