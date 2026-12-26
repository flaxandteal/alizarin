//! The render tree's leaves ([`SerializationMode::Render`]): each value as
//! an object with `"@kind"`, its text as display shows it and what a link to
//! it needs, for core's renderers. The text comes from the Display
//! serialisers, so a leaf never says other than display does.
//!
//! [`SerializationMode::Render`]: super::SerializationMode::Render

use std::collections::{HashMap, HashSet};

use serde_json::{json, Value};

use super::options::{SerializationOptions, SerializationResult};
use super::{
    serialize_concept, serialize_domain_value, serialize_resource_instance, serialize_value,
    SerializationContext,
};
use crate::ExtensionTypeRegistry;

/// The key a leaf's kind is under (the extension API's, so an extension's
/// `render_leaves` gives the same leaves).
pub use alizarin_extension_api::rendered::KIND;

/// Extension values' render leaves for one render, asked before the walk:
/// each node's handler once, with each distinct value once
/// ([`render_leaves`](crate::ExtensionTypeHandler::render_leaves)), so a
/// handler across a boundary (WASM's JS) is crossed once per node, not per
/// value. A value asked with no leaf is held as `None`: display's text,
/// without asking again.
#[derive(Debug, Default)]
pub struct RenderLeaves(HashMap<String, HashMap<String, Option<Value>>>);

impl RenderLeaves {
    /// Ask for the leaves of `values`, each a (node id, datatype, tile
    /// data), in `language`; `config` gives a node's raw config by id. Only
    /// datatypes whose handler has `render_leaves` are asked; a failing
    /// handler leaves its node's values to display.
    pub fn collect<'v, 'c>(
        values: impl IntoIterator<Item = (&'v str, &'v str, &'v Value)>,
        language: &str,
        registry: &ExtensionTypeRegistry,
        config: impl Fn(&str) -> Option<&'c Value>,
    ) -> Self {
        // Node id -> its datatype and distinct values, in the order met.
        type Batch<'v> = (&'v str, Vec<(String, &'v Value)>, HashSet<String>);
        let mut batches: HashMap<&'v str, Batch<'v>> = HashMap::new();
        for (node, datatype, value) in values {
            if value.is_null()
                || !registry
                    .get(datatype)
                    .is_some_and(|handler| handler.can_render_leaves())
            {
                continue;
            }
            let (_, batch, seen) = batches
                .entry(node)
                .or_insert_with(|| (datatype, Vec::new(), HashSet::new()));
            let key = value.to_string();
            if seen.insert(key.clone()) {
                batch.push((key, value));
            }
        }
        let mut leaves = HashMap::new();
        for (node, (datatype, batch, _)) in batches {
            let Some(handler) = registry.get(datatype) else {
                continue;
            };
            let values: Vec<&Value> = batch.iter().map(|(_, value)| *value).collect();
            let answers = handler
                .render_leaves(&values, language, config(node))
                .unwrap_or_default();
            let mut answers = answers.into_iter();
            let node_leaves = batch
                .into_iter()
                .map(|(key, _)| (key, answers.next().flatten().filter(is_render_leaf)))
                .collect();
            leaves.insert(node.to_string(), node_leaves);
        }
        RenderLeaves(leaves)
    }

    /// The leaf asked for `value` of node `node`: `None` if it wasn't asked,
    /// `Some(None)` if asked with no leaf.
    pub fn get(&self, node: &str, value: &Value) -> Option<Option<&Value>> {
        let node_leaves = self.0.get(node)?;
        node_leaves
            .get(&value.to_string())
            .map(|leaf| leaf.as_ref())
    }
}

/// A leaf, or a list of leaves.
fn is_render_leaf(value: &Value) -> bool {
    let is_leaf = |v: &Value| v.as_object().is_some_and(|o| o.contains_key(KIND));
    match value {
        Value::Array(items) => items.iter().all(is_leaf),
        other => is_leaf(other),
    }
}

/// `tile_data` (of `datatype`) as its render leaf, or a list's leaves.
/// Called by `serialize_value` in Render mode.
pub(super) fn render_value(
    datatype: &str,
    tile_data: &Value,
    options: &SerializationOptions,
    ctx: &SerializationContext,
) -> SerializationResult {
    if tile_data.is_null() {
        return SerializationResult::success(Value::Null);
    }
    if let Some(leaf) = extension_leaf(datatype, tile_data, options, ctx) {
        return SerializationResult::success(leaf);
    }
    render_value_unasked(datatype, tile_data, options, ctx)
}

/// [`render_value`] without asking an extension for its leaf: for a value
/// whose leaf [`RenderLeaves`] already asked for.
pub fn render_value_unasked(
    datatype: &str,
    tile_data: &Value,
    options: &SerializationOptions,
    ctx: &SerializationContext,
) -> SerializationResult {
    if tile_data.is_null() {
        return SerializationResult::success(Value::Null);
    }
    let display = options.as_display();
    let leaf = match datatype {
        "semantic" => Value::Null,
        "concept" | "concept-value" => concept(tile_data, &display, ctx),
        "concept-list" => each(tile_data, |item| concept(item, &display, ctx)),
        "domain-value" => domain_value(tile_data, &display, ctx),
        "domain-value-list" => each(tile_data, |item| domain_value(item, &display, ctx)),
        // One reference is a leaf, as display unwraps it; a list stays a list.
        "resource-instance" => match tile_data {
            Value::Array(items) if items.len() == 1 => resource(&items[0], &display, ctx),
            _ => each(tile_data, |item| resource(item, &display, ctx)),
        },
        "resource-instance-list" => each(tile_data, |item| resource(item, &display, ctx)),
        "url" => url(tile_data),
        "geojson-feature-collection" => json!({KIND: "geojson", "value": tile_data}),
        "date" => match text(tile_data) {
            Some(text) => json!({KIND: "date", "text": text}),
            None => Value::Null,
        },
        // Strings, numbers, booleans, EDTF and extension values: display's
        // text.
        _ => {
            let shown = serialize_value(datatype, tile_data, &display, Some(ctx));
            if shown.is_error() {
                return shown;
            }
            text_leaves(&shown.value)
        }
    };
    SerializationResult::success(leaf)
}

/// An extension datatype's leaf from its handler's `render_leaves`, asked
/// for this one value (a render tree asks for a node's values together
/// first, by [`RenderLeaves`]), if it gives a leaf or a list of leaves.
/// Otherwise (no hook, an error, or not a leaf) `None`: the value is then a
/// `text` leaf from `render_display`, so one value never fails a render.
fn extension_leaf(
    datatype: &str,
    tile_data: &Value,
    options: &SerializationOptions,
    ctx: &SerializationContext,
) -> Option<Value> {
    let handler = ctx.extension_registry?.get(datatype)?;
    if !handler.can_render_leaves() {
        return None;
    }
    let config = ctx.node_config.and_then(|nc| nc.as_extension());
    let leaf = handler
        .render_leaves(&[tile_data], &options.language, config)
        .ok()?
        .into_iter()
        .next()??;
    is_render_leaf(&leaf).then_some(leaf)
}

/// A shown value as text leaves: a list as a list of them, and anything
/// with no text form (an extension's object) as its JSON.
fn text_leaves(shown: &Value) -> Value {
    match shown {
        Value::Null => Value::Null,
        Value::Array(items) => Value::Array(
            items
                .iter()
                .map(text_leaves)
                .filter(|v| !v.is_null())
                .collect(),
        ),
        Value::Object(_) => json!({KIND: "text", "text": shown.to_string()}),
        other => match text(other) {
            Some(text) => json!({KIND: "text", "text": text}),
            None => Value::Null,
        },
    }
}

/// Each item's leaf (a single value as a list of one), leaving out any with
/// none.
fn each(tile_data: &Value, leaf: impl Fn(&Value) -> Value) -> Value {
    let items = match tile_data {
        Value::Array(items) => items.iter().map(leaf).collect::<Vec<_>>(),
        other => vec![leaf(other)],
    };
    Value::Array(items.into_iter().filter(|v| !v.is_null()).collect())
}

/// A string, number or boolean as text.
fn text(value: &Value) -> Option<String> {
    match value {
        Value::String(s) => Some(s.clone()),
        Value::Number(n) => Some(n.to_string()),
        Value::Bool(b) => Some(b.to_string()),
        _ => None,
    }
}

/// The id a concept, domain value or reference item holds: the string
/// itself, or an object's `key`.
fn id_of(item: &Value, key: &str) -> Option<String> {
    match item {
        Value::String(s) if !s.is_empty() => Some(s.clone()),
        Value::Object(obj) => obj
            .get(key)
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
            .map(str::to_string),
        _ => None,
    }
}

/// `{"@kind": "concept_value", "id", "concept_id", "concept_source", "text"}`:
/// `id` the value id, the concept's from the reference data when it has the
/// value.
fn concept(item: &Value, display: &SerializationOptions, ctx: &SerializationContext) -> Value {
    let Some(id) = id_of(item, "id") else {
        return Value::Null;
    };
    let shown = text(&serialize_concept(item, display, ctx).value);
    let info = ctx
        .node_config
        .and_then(|nc| nc.as_concept())
        .zip(ctx.external_resolver)
        .and_then(|(config, resolver)| {
            resolver.resolve_concept_value(&config.rdm_collection, &id, &display.language)
        });
    // Display's text, unless it only gave the id back (it looks a label up
    // by concept id, so a value id goes unresolved): then the label the
    // resolver found for it.
    let shown = shown.filter(|shown| *shown != id);
    let (value_id, concept_id, concept_source, shown) = match info {
        Some(info) => (
            info.value_id,
            Some(info.concept_id),
            info.concept_source,
            shown.unwrap_or(info.text),
        ),
        None => (id.clone(), None, None, shown.unwrap_or(id)),
    };
    json!({
        KIND: "concept_value",
        "id": value_id,
        "concept_id": concept_id,
        "concept_source": concept_source,
        "text": shown,
    })
}

/// `{"@kind": "domain_value", "id", "text"}`.
fn domain_value(item: &Value, display: &SerializationOptions, ctx: &SerializationContext) -> Value {
    let Some(id) = id_of(item, "id") else {
        return Value::Null;
    };
    let shown =
        text(&serialize_domain_value(item, display, ctx).value).unwrap_or_else(|| id.clone());
    json!({KIND: "domain_value", "id": id, "text": shown})
}

/// `{"@kind": "resource_reference", "id", "graph_id", "title"}`: the graph
/// from the resource resolver, `null` if it doesn't know the resource.
fn resource(item: &Value, display: &SerializationOptions, ctx: &SerializationContext) -> Value {
    let Some(id) = id_of(item, "resourceId") else {
        return Value::Null;
    };
    let title =
        text(&serialize_resource_instance(item, display, ctx).value).unwrap_or_else(|| id.clone());
    let graph_id = ctx
        .resource_resolver
        .and_then(|resolver| resolver.resolve_resource_graph(&id));
    json!({KIND: "resource_reference", "id": id, "graph_id": graph_id, "title": title})
}

/// `{"@kind": "url", "text", "href"}`: the label (the address without one)
/// linked to the address.
fn url(tile_data: &Value) -> Value {
    let (href, label) = match tile_data {
        Value::String(href) => (Some(href.as_str()), None),
        Value::Object(obj) => (
            obj.get("url").and_then(Value::as_str),
            obj.get("url_label").and_then(Value::as_str),
        ),
        _ => (None, None),
    };
    let Some(href) = href.filter(|h| !h.is_empty()) else {
        return Value::Null;
    };
    let label = label.filter(|l| !l.is_empty()).unwrap_or(href);
    json!({KIND: "url", "text": label, "href": href})
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::node_config::NodeConfigManager;
    use crate::type_serialization::{ConceptValueInfo, ExternalResolver, ResourceDisplayResolver};

    const FORT: &str = "7c135419-df13-58b0-9ffe-a862d8c189c0";
    const STONE: &str = "1b6c3dc2-0c0e-4a4c-9d1e-6b9d0f1b2c3d";

    struct Resources;
    impl ResourceDisplayResolver for Resources {
        fn resolve_resource_display(&self, id: &str, _: &str) -> Option<String> {
            (id == FORT).then(|| "Culmore Fort".into())
        }
        fn resolve_resource_graph(&self, id: &str) -> Option<String> {
            (id == FORT).then(|| "monument-graph".into())
        }
    }

    struct Concepts;
    impl ExternalResolver for Concepts {
        fn resolve_concept(&self, _: &str, id: &str, _: &str) -> Option<String> {
            (id == STONE).then(|| "Stone".into())
        }
        fn resolve_concept_value(&self, _: &str, id: &str, _: &str) -> Option<ConceptValueInfo> {
            (id == STONE).then(|| ConceptValueInfo {
                value_id: STONE.into(),
                concept_id: "concept-stone".into(),
                concept_source: Some("http://example.org/stone".into()),
                text: "Stone".into(),
            })
        }
    }

    fn render(datatype: &str, tile_data: Value, node: Option<&str>) -> Value {
        let mut configs = NodeConfigManager::new();
        configs.add_node(
            "material",
            "concept",
            &[("rdmCollection".to_string(), json!("materials"))].into(),
        );
        let ctx = SerializationContext {
            resource_resolver: Some(&Resources),
            external_resolver: Some(&Concepts),
            ..SerializationContext::empty()
        };
        let config = node.and_then(|n| configs.get(n));
        serialize_value(
            datatype,
            &tile_data,
            &SerializationOptions::render("en"),
            Some(&ctx.with_node_config(config)),
        )
        .unwrap()
    }

    #[test]
    fn a_reference_carries_its_id_graph_and_title() {
        assert_eq!(
            render("resource-instance", json!([{"resourceId": FORT}]), None),
            json!({"@kind": "resource_reference", "id": FORT,
                   "graph_id": "monument-graph", "title": "Culmore Fort"})
        );
        let other = "9f0e0000-0000-4000-8000-000000000000";
        assert_eq!(
            render(
                "resource-instance-list",
                json!([{"resourceId": other}]),
                None
            ),
            json!([{"@kind": "resource_reference", "id": other,
                    "graph_id": null, "title": other}])
        );
    }

    #[test]
    fn a_concept_carries_its_concept_from_the_reference_data() {
        assert_eq!(
            render("concept", json!(STONE), Some("material")),
            json!({"@kind": "concept_value", "id": STONE, "concept_id": "concept-stone",
                   "concept_source": "http://example.org/stone", "text": "Stone"})
        );
        assert_eq!(
            render("concept-list", json!(["unknown"]), Some("material")),
            json!([{"@kind": "concept_value", "id": "unknown", "concept_id": null,
                    "concept_source": null, "text": "unknown"}])
        );
    }

    #[test]
    fn scalars_are_text_as_display_shows_them() {
        assert_eq!(
            render(
                "string",
                json!({"en": {"value": "Fort", "direction": "ltr"}}),
                None
            ),
            json!({"@kind": "text", "text": "Fort"})
        );
        assert_eq!(
            render("number", json!(1613), None),
            json!({"@kind": "text", "text": "1613"})
        );
        assert_eq!(
            render("date", json!("1613-01-01"), None),
            json!({"@kind": "date", "text": "1613-01-01"})
        );
        assert_eq!(render("string", Value::Null, None), Value::Null);
    }

    /// An extension whose `render_leaves` gives `leaf` for each value,
    /// displaying as "shown", counting its calls.
    struct Leafy(Value, std::sync::atomic::AtomicUsize);
    impl crate::ExtensionTypeHandler for Leafy {
        fn capabilities(&self) -> crate::HandlerCapabilities {
            crate::HandlerCapabilities {
                can_render_display: true,
                ..Default::default()
            }
        }
        fn render_display(
            &self,
            _: &Value,
            _: &str,
            _: Option<&SerializationContext>,
        ) -> Result<Option<String>, crate::ExtensionError> {
            Ok(Some("shown".into()))
        }
        fn can_render_leaves(&self) -> bool {
            true
        }
        fn render_leaves(
            &self,
            values: &[&Value],
            _: &str,
            _: Option<&Value>,
        ) -> Result<Vec<Option<Value>>, crate::ExtensionError> {
            self.1.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            Ok(values
                .iter()
                .map(|v| (!v.is_string()).then(|| self.0.clone()))
                .collect())
        }
    }

    fn render_extension(leaf: Value) -> Value {
        let mut registry = crate::ExtensionTypeRegistry::new();
        registry.register(
            "leafy",
            std::sync::Arc::new(Leafy(leaf, Default::default())),
        );
        let ctx = SerializationContext {
            extension_registry: Some(&registry),
            ..SerializationContext::empty()
        };
        serialize_value(
            "leafy",
            &json!({"v": 1}),
            &SerializationOptions::render("en"),
            Some(&ctx),
        )
        .unwrap()
    }

    #[test]
    fn an_extension_gives_its_own_leaf_else_its_display_text() {
        let leaf = json!({"@kind": "concept_value", "id": "i", "concept_id": "i",
                          "concept_source": null, "text": "Item"});
        assert_eq!(render_extension(leaf.clone()), leaf);
        assert_eq!(render_extension(json!([leaf.clone()])), json!([leaf]));
        // Not a leaf: display's text.
        assert_eq!(
            render_extension(json!({"text": "no kind"})),
            json!({"@kind": "text", "text": "shown"})
        );
    }

    #[test]
    fn a_nodes_leaves_are_asked_for_once_with_each_distinct_value() {
        let leaf = json!({"@kind": "text", "text": "L"});
        let handler = std::sync::Arc::new(Leafy(leaf.clone(), Default::default()));
        let mut registry = crate::ExtensionTypeRegistry::new();
        registry.register("leafy", handler.clone());
        let (a, b, s) = (json!({"v": 1}), json!({"v": 2}), json!("no leaf"));
        let values = [
            ("n1", "leafy", &a),
            ("n1", "leafy", &b),
            ("n1", "leafy", &a),
            ("n1", "leafy", &s),
            ("n2", "leafy", &a),
            ("n3", "string", &a),
        ];
        let leaves = RenderLeaves::collect(values, "en", &registry, |_| None);
        // One call per node with leaves to ask for.
        assert_eq!(handler.1.load(std::sync::atomic::Ordering::Relaxed), 2);
        assert_eq!(leaves.get("n1", &b), Some(Some(&leaf)));
        assert_eq!(leaves.get("n2", &a), Some(Some(&leaf)));
        // Asked, with no leaf: display's, not asked again.
        assert_eq!(leaves.get("n1", &s), Some(None));
        // Not an extension with leaves: not asked.
        assert_eq!(leaves.get("n3", &a), None);
    }

    #[test]
    fn a_url_links_its_label_to_its_address() {
        assert_eq!(
            render(
                "url",
                json!({"url": "https://example.org", "url_label": "Example"}),
                None
            ),
            json!({"@kind": "url", "text": "Example", "href": "https://example.org"})
        );
        assert_eq!(
            render("url", json!({"url": "https://example.org"}), None),
            json!({"@kind": "url", "text": "https://example.org", "href": "https://example.org"})
        );
    }
}
