//! Core's renderers over the render tree (`SerializationMode::Render`, from
//! `ResourceInstanceWrapperCore::serialize_tree`): markdown in the tree's
//! shape ([`render_markdown`]), and `FlatMarkdownRenderer`'s single block
//! ([`render_flat_markdown`]). The markup for each value is
//! [`markdown::render_fragment`]'s.
//!
//! Links: a URL template for the link's kind, else the host's callback,
//! asked once per render with every link no template gave (each asked
//! once), else none. A request is `{"kind", ...}`: `resource` (`id`,
//! `graph_id`, `title`), `concept` (`id`, `concept_id`, `concept_source`,
//! `text`), `domain_value` (`id`, `text`), `geojson` (`alias`,
//! `resource_id`), `node` (`alias`, `name`, `nodeid`; flat only) and, with
//! `format_dates`, `date` (`text`), whose answer is the date's text. A
//! template's `{field}` is the request's field.
//!
//! [`markdown::render_fragment`]: crate::markdown::render_fragment

use std::collections::{BTreeMap, HashMap, HashSet};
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
    /// Ask the callback for each date's text (else its value as stored).
    #[serde(alias = "formatDates")]
    pub format_dates: bool,
}

/// What a render of a resource gives.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RenderFormat {
    /// The render tree itself.
    Tree,
    /// [`render_markdown`]: markdown in the tree's shape.
    Markdown,
    /// [`render_flat_markdown`]: one block, as a string.
    FlatMarkdown,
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
    callback: Option<&LinkCallback>,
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
    render_serialised(&tree, model, format, request, resource_id, callback)
}

/// A render tree (as `to_render_json` gives it) of a resource of the
/// registered graph `graph_id`, rendered as `format` by `request`: its
/// `node` is the tree's top node (alias or id; the root if none), and its
/// options apply. The bindings' free `render_markdown_tree` and
/// `render_flat_markdown_tree`. `Tree` gives the tree back.
pub fn render_tree(
    tree: &Value,
    graph_id: &str,
    format: RenderFormat,
    request: &RenderRequest,
    callback: Option<&LinkCallback>,
) -> Result<Value, String> {
    if format == RenderFormat::Tree {
        return Ok(tree.clone());
    }
    let model =
        crate::GraphModelAccess::new_eager(crate::registry::registered_graph(graph_id)?, true);
    render_serialised(tree, &model, format, request, None, callback)
}

/// [`render_tree`] over JSON: the tree's and the request's (`null` for the
/// defaults).
pub fn render_tree_from_json(
    tree_json: &str,
    graph_id: &str,
    format: RenderFormat,
    request: Value,
    callback: Option<&LinkCallback>,
) -> Result<Value, String> {
    let tree: Value =
        serde_json::from_str(tree_json).map_err(|e| format!("Failed to parse render tree: {e}"))?;
    render_tree(
        &tree,
        graph_id,
        format,
        &RenderRequest::from_json(request)?,
        callback,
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
    callback: Option<&LinkCallback>,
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
        RenderFormat::FlatMarkdown => {
            render_flat_markdown(tree, start, &graph, &options, callback).map(Value::String)
        }
        RenderFormat::Value => {
            let rendered = render_markdown(tree, start, &graph, &options, callback)?;
            // A semantic node's own value is under "_"; with none, nothing.
            Ok(match rendered {
                Value::Object(mut map) if !map.contains_key("text") => {
                    map.remove(OUTER).unwrap_or(Value::Null)
                }
                other => other,
            })
        }
        _ => render_markdown(tree, start, &graph, &options, callback),
    }
}

/// The host's links: each request's answer, in order (`None`: no link).
pub type LinkCallback<'a> = dyn Fn(&[Value]) -> Result<Vec<Option<String>>, String> + 'a;

/// The graph's nodes, for names, node links and child order.
pub struct GraphNodes<'a> {
    pub nodes_by_alias: &'a HashMap<String, Arc<StaticNode>>,
    pub edges: &'a HashMap<String, Vec<String>>,
}

/// `tree` (whose top is node `start`, if known) as markdown in its shape:
/// each leaf a `{text, clean}` fragment, a node's own value under `"_"`.
pub fn render_markdown(
    tree: &Value,
    start: Option<&str>,
    graph: &GraphNodes,
    options: &RenderOptions,
    callback: Option<&LinkCallback>,
) -> Result<Value, String> {
    let links = Links::new(tree, start, graph, options, false, callback)?;
    Ok(hierarchical(tree, start, &links))
}

/// `tree` (whose top is node `start`) as `FlatMarkdownRenderer`'s block:
/// each semantic node its name and each child's name, alias and value, in
/// graph order.
pub fn render_flat_markdown(
    tree: &Value,
    start: Option<&str>,
    graph: &GraphNodes,
    options: &RenderOptions,
    callback: Option<&LinkCallback>,
) -> Result<String, String> {
    let links = Links::new(tree, start, graph, options, true, callback)?;
    Ok(flat(tree, start, graph, &links))
}

// =============================================================================
// Links
// =============================================================================

/// Every link's URL: its template's, else the callback's answer.
struct Links<'a> {
    options: &'a RenderOptions,
    answers: HashMap<String, String>,
}

impl<'a> Links<'a> {
    /// Ask `callback` once for every link in `tree` no template gives.
    fn new(
        tree: &Value,
        start: Option<&str>,
        graph: &GraphNodes,
        options: &'a RenderOptions,
        flat: bool,
        callback: Option<&LinkCallback>,
    ) -> Result<Self, String> {
        let mut answers = HashMap::new();
        if let Some(callback) = callback {
            let mut requests = Vec::new();
            collect(tree, start, graph, options, flat, &mut requests);
            let mut seen = HashSet::new();
            let asks: Vec<Value> = requests
                .into_iter()
                .filter(|r| template_for(&options.templates, r).is_none())
                .filter(|r| seen.insert(r.to_string()))
                .collect();
            if !asks.is_empty() {
                let got = callback(&asks)?;
                if got.len() != asks.len() {
                    return Err(format!(
                        "The link callback gave {} answers for {} links",
                        got.len(),
                        asks.len()
                    ));
                }
                for (ask, answer) in asks.iter().zip(got) {
                    if let Some(answer) = answer {
                        answers.insert(ask.to_string(), answer);
                    }
                }
            }
        }
        Ok(Links { options, answers })
    }

    fn answer(&self, request: &Value) -> Option<String> {
        match template_for(&self.options.templates, request) {
            Some(template) => Some(fill(template, request)),
            None => self.answers.get(&request.to_string()).cloned(),
        }
    }

    /// A leaf's link (or a date's text), if it has one.
    fn for_leaf(&self, leaf: &Map<String, Value>, alias: Option<&str>) -> Option<String> {
        leaf_request(leaf, alias, self.options).and_then(|r| self.answer(&r))
    }
}

/// Every request in `value` (node `alias`), in the order rendering meets
/// them.
fn collect(
    value: &Value,
    alias: Option<&str>,
    graph: &GraphNodes,
    options: &RenderOptions,
    flat: bool,
    out: &mut Vec<Value>,
) {
    match value {
        Value::Object(obj) if obj.contains_key(KIND) => {
            out.extend(leaf_request(obj, alias, options));
            if let Some(Value::Array(parts)) = obj.get("parts") {
                for part in parts {
                    if let Value::Object(part) = part {
                        out.extend(leaf_request(part, alias, options));
                    }
                }
            }
        }
        Value::Object(obj) => {
            for (key, child) in obj {
                if key == OUTER {
                    collect(child, alias, graph, options, flat, out);
                    continue;
                }
                if flat {
                    out.extend(graph.nodes_by_alias.get(key).map(|n| node_request(n)));
                }
                collect(child, Some(key), graph, options, flat, out);
            }
        }
        Value::Array(items) => {
            for item in items {
                collect(item, alias, graph, options, flat, out);
            }
        }
        _ => {}
    }
}

/// What a leaf asks for, if anything.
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
        "date" if options.format_dates => Some(json!({"kind": "date", "text": field("text")})),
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
            text: links.for_leaf(leaf, alias).unwrap_or_else(|| field("text")),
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    fn no_graph() -> (
        HashMap<String, Arc<StaticNode>>,
        HashMap<String, Vec<String>>,
    ) {
        (HashMap::new(), HashMap::new())
    }

    fn markdown(tree: &Value, options: &RenderOptions, callback: Option<&LinkCallback>) -> Value {
        let (nodes, edges) = no_graph();
        let graph = GraphNodes {
            nodes_by_alias: &nodes,
            edges: &edges,
        };
        render_markdown(tree, None, &graph, options, callback).unwrap()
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
        let shown = markdown(&json!({"place": fort()}), &options, None);
        assert_eq!(
            shown["place"]["text"],
            "<span       class='alizarin-resource-instance alizarin-related-resource' \
             data-id='r1'       data-graph-id='g1'     >       \
             [Fort](/resource/r1?g=g1)     </span>"
        );
        assert_eq!(shown["place"]["clean"], "Fort");
    }

    #[test]
    fn the_callback_is_asked_once_for_every_link_no_template_gives() {
        let asked = RefCell::new(Vec::new());
        let callback = |requests: &[Value]| {
            asked.borrow_mut().push(requests.to_vec());
            Ok(requests
                .iter()
                .map(|r| r["id"].as_str().map(|id| format!("/c/{id}")))
                .collect())
        };
        let options = RenderOptions {
            templates: UrlTemplates {
                resource: [("g1".to_string(), "/r/{id}".to_string())].into(),
                ..UrlTemplates::default()
            },
            ..RenderOptions::default()
        };
        let stone = json!({"@kind": "concept_value", "id": "v1", "concept_id": "c1",
                           "concept_source": null, "text": "Stone"});
        let tree = json!({"place": [fort(), fort()], "material": [stone.clone(), stone]});
        let shown = markdown(&tree, &options, Some(&callback));
        // One call, the concept once; the reference had its template.
        assert_eq!(
            *asked.borrow(),
            vec![vec![
                json!({"kind": "concept", "id": "v1", "concept_id": "c1",
                             "concept_source": null, "text": "Stone"})
            ]]
        );
        assert!(shown["material"][1]["text"]
            .as_str()
            .unwrap()
            .contains("[Stone](/c/v1)"));
        assert!(shown["place"][0]["text"]
            .as_str()
            .unwrap()
            .contains("[Fort](/r/r1)"));
    }

    #[test]
    fn rendered_text_joins_its_parts_markup() {
        let tree = json!({"@kind": "rendered_text", "parts": ["near ", fort(), "."]});
        let shown = markdown(&tree, &RenderOptions::default(), None);
        assert_eq!(shown["clean"], "near Fort.");
        assert!(shown["text"]
            .as_str()
            .unwrap()
            .starts_with("near <span       class='alizarin-resource-instance"));
    }

    #[test]
    fn a_date_is_as_stored_unless_the_callback_formats_it() {
        let tree = json!({"@kind": "date", "text": "1613-01-01"});
        let shown = markdown(&tree, &RenderOptions::default(), None);
        assert_eq!(shown["clean"], "1613-01-01");
        let callback = |requests: &[Value]| {
            Ok(requests
                .iter()
                .map(|_| Some("1 January 1613".to_string()))
                .collect())
        };
        let options = RenderOptions {
            format_dates: true,
            ..RenderOptions::default()
        };
        let shown = markdown(&tree, &options, Some(&callback));
        assert_eq!(shown["clean"], "1 January 1613");
    }

    #[test]
    fn geojson_is_linked_by_template_or_is_itself() {
        let shape = json!({"type": "FeatureCollection", "features": [
            {"type": "Feature", "geometry": {"type": "Point", "coordinates": [0, 0]}}]});
        let tree = json!({"shape": {"@kind": "geojson", "value": shape}});
        let shown = markdown(&tree, &RenderOptions::default(), None);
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
        let shown = markdown(&tree, &options, None);
        assert_eq!(
            shown["shape"]["text"],
            "[FeatureCollection (Point)](/map/r9/shape)"
        );
    }

    #[test]
    fn a_callback_answering_short_is_an_error() {
        let (nodes, edges) = no_graph();
        let graph = GraphNodes {
            nodes_by_alias: &nodes,
            edges: &edges,
        };
        let callback = |_: &[Value]| Ok(vec![]);
        let err = render_markdown(
            &json!({"place": fort()}),
            None,
            &graph,
            &RenderOptions::default(),
            Some(&callback),
        )
        .unwrap_err();
        assert!(err.contains("0 answers for 1"), "{err}");
    }
}
