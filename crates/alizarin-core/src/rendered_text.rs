//! Showing **rendered text**: a `string` value whose language entries carry
//! value parts ([`alizarin_extension_api::rendered`]), written by a Derive
//! function that knows which values a text mentions but not how to show
//! them. A display shows each part as it shows its datatype: by its node's
//! config, with the display's reference data, resource names and extension
//! handlers. A part shown as nothing, or still as a bare id, falls back to
//! its text as written.

use serde_json::Value;

pub use alizarin_extension_api::rendered::{RenderedText, TextPart, ValuePart, PARTS};

use crate::node_config::NodeConfigManager;
use crate::type_serialization::render::KIND;
use crate::type_serialization::{
    display_entry, serialize_value, SerializationContext, SerializationOptions,
};

/// `tile_data` (a `string` value) shown with its parts, in the language
/// `options` asks for: `None` if that entry has no parts (show it as any
/// string). `configs` gives each part's node config.
pub fn show(
    tile_data: &Value,
    options: &SerializationOptions,
    ctx: &SerializationContext,
    configs: Option<&NodeConfigManager>,
) -> Option<String> {
    let Value::Object(lang_map) = tile_data else {
        return None;
    };
    let parts = display_entry(lang_map, options)?.get(PARTS)?;
    let parts: Vec<TextPart> = serde_json::from_value(parts.clone()).ok()?;
    Some(
        parts
            .iter()
            .map(|part| match part {
                TextPart::Text(text) => text.clone(),
                TextPart::Value(value) => show_value(value, options, ctx, configs),
            })
            .collect(),
    )
}

/// `tile_data` (a `string` value) as a render leaf, in the language
/// `options` asks for: `{"@kind": "rendered_text", "parts": [...]}`, each
/// text part a string and each value part its datatype's leaf. `None` if
/// that entry has no parts (render it as any string).
pub fn render(
    tile_data: &Value,
    options: &SerializationOptions,
    ctx: &SerializationContext,
    configs: Option<&NodeConfigManager>,
) -> Option<Value> {
    let Value::Object(lang_map) = tile_data else {
        return None;
    };
    let parts = display_entry(lang_map, options)?.get(PARTS)?;
    let parts: Vec<TextPart> = serde_json::from_value(parts.clone()).ok()?;
    let parts: Vec<Value> = parts
        .iter()
        .map(|part| match part {
            TextPart::Text(text) => Value::String(text.clone()),
            TextPart::Value(value) => render_value(value, options, ctx, configs),
        })
        .collect();
    Some(serde_json::json!({KIND: "rendered_text", "parts": parts}))
}

/// One part as its datatype's leaf, by its node's config, its label (if
/// any) as the leaf's text. A part with no leaf, or one display can't
/// resolve (a list, or a bare id), is its text: the label, else as written.
fn render_value(
    part: &ValuePart,
    options: &SerializationOptions,
    ctx: &SerializationContext,
    configs: Option<&NodeConfigManager>,
) -> Value {
    let config = part
        .node
        .as_deref()
        .and_then(|node| configs.and_then(|c| c.get(node)));
    let ctx = ctx.with_node_config(config);
    let leaf = serialize_value(&part.datatype, &part.value, options, Some(&ctx));
    let shown = show_value(part, &options.as_display(), &ctx, configs);
    match leaf.value {
        Value::Object(mut leaf) if leaf.contains_key(KIND) => {
            let key = if leaf.contains_key("title") {
                "title"
            } else {
                "text"
            };
            leaf.insert(key.to_string(), Value::String(shown));
            Value::Object(leaf)
        }
        _ => Value::String(shown),
    }
}

/// One part as the display shows its datatype, else as written.
fn show_value(
    part: &ValuePart,
    options: &SerializationOptions,
    ctx: &SerializationContext,
    configs: Option<&NodeConfigManager>,
) -> String {
    if let Some(label) = &part.label {
        return label.clone();
    }
    let config = part
        .node
        .as_deref()
        .and_then(|node| configs.and_then(|c| c.get(node)));
    let shown = serialize_value(
        &part.datatype,
        &part.value,
        options,
        Some(&ctx.with_node_config(config)),
    );
    if shown.error.is_some() {
        return part.fallback.clone();
    }
    text(&shown.value).unwrap_or_else(|| part.fallback.clone())
}

/// A shown value as text: a list's items joined with ", ". `None` if it, or
/// any item, is empty, still a bare id (unresolved), or has no text form (an
/// object such as GeoJSON).
fn text(value: &Value) -> Option<String> {
    match value {
        Value::String(text) if !text.is_empty() && uuid::Uuid::parse_str(text).is_err() => {
            Some(text.clone())
        }
        Value::Number(n) => Some(n.to_string()),
        Value::Bool(b) => Some(b.to_string()),
        Value::Array(items) if !items.is_empty() => Some(
            items
                .iter()
                .map(text)
                .collect::<Option<Vec<_>>>()?
                .join(", "),
        ),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::type_serialization::{ExternalResolver, ResourceDisplayResolver};
    use serde_json::json;

    const CULMORE: &str = "7c135419-df13-58b0-9ffe-a862d8c189c0";
    const STONE: &str = "1b6c3dc2-0c0e-4a4c-9d1e-6b9d0f1b2c3d";

    struct Names;
    impl ResourceDisplayResolver for Names {
        fn resolve_resource_display(&self, id: &str, language: &str) -> Option<String> {
            (id == CULMORE).then(|| {
                if language == "ga" {
                    "An Chúil Mhór"
                } else {
                    "Culmore"
                }
                .into()
            })
        }
    }

    struct Concepts;
    impl ExternalResolver for Concepts {
        fn resolve_concept(&self, _: &str, id: &str, _: &str) -> Option<String> {
            (id == STONE).then(|| "Stone".into())
        }
    }

    fn part(datatype: &str, value: Value, fallback: &str) -> Value {
        json!({"datatype": datatype, "value": value, "fallback": fallback})
    }

    /// A concept part from node `material`, whose config names its collection.
    fn material(id: &str) -> Value {
        let mut part = part("concept", json!(id), "{{#.material}}");
        part["node"] = json!("material");
        part
    }

    fn entry(parts: Vec<Value>) -> Value {
        json!({"en": {"value": "as written", "direction": "ltr", "parts": parts},
               "ga": {"value": "mar a scríobhadh", "direction": "ltr",
                      "parts": [part("resource-instance", json!([{"resourceId": CULMORE}]), "place/culmore")]}})
    }

    fn shown(tile_data: &Value, language: &str) -> Option<String> {
        let ctx = SerializationContext {
            resource_resolver: Some(&Names),
            external_resolver: Some(&Concepts),
            ..SerializationContext::empty()
        };
        let mut configs = NodeConfigManager::new();
        configs.add_node(
            "material",
            "concept",
            &[("rdmCollection".to_string(), json!("materials"))].into(),
        );
        show(
            tile_data,
            &SerializationOptions::display(language),
            &ctx,
            Some(&configs),
        )
    }

    #[test]
    fn each_part_shows_as_its_datatype_in_the_display_language() {
        let value = entry(vec![
            json!("near "),
            part(
                "resource-instance",
                json!([{"resourceId": CULMORE}]),
                "place/culmore",
            ),
            json!(", of "),
            material(STONE),
            json!(", in "),
            part("number", json!(1613), "{{#.year}}"),
        ]);
        assert_eq!(
            shown(&value, "en").unwrap(),
            "near Culmore, of Stone, in 1613"
        );
        assert_eq!(shown(&value, "ga").unwrap(), "An Chúil Mhór");
    }

    #[test]
    fn a_part_the_display_cannot_resolve_is_shown_as_written() {
        let other = "9f0e0000-0000-4000-8000-000000000000";
        let value = entry(vec![
            part(
                "resource-instance",
                json!([{"resourceId": other}]),
                "place/elsewhere",
            ),
            json!(" / "),
            material(other),
            json!(" / "),
            part(
                "geojson-feature-collection",
                json!({"type": "FeatureCollection", "features": []}),
                "{{#.shape}}",
            ),
        ]);
        assert_eq!(
            shown(&value, "en").unwrap(),
            "place/elsewhere / {{#.material}} / {{#.shape}}"
        );
    }

    #[test]
    fn a_label_is_shown_as_it_was_written() {
        let mut link = part(
            "resource-instance",
            json!([{"resourceId": CULMORE}]),
            "place/culmore",
        );
        link["label"] = json!("the fort");
        assert_eq!(shown(&entry(vec![link]), "en").unwrap(), "the fort");
    }

    #[test]
    fn a_list_is_shown_only_if_every_item_is() {
        let other = "9f0e0000-0000-4000-8000-000000000000";
        let both = json!([{"resourceId": CULMORE}, {"resourceId": CULMORE}]);
        let one = json!([{"resourceId": CULMORE}, {"resourceId": other}]);
        let value = entry(vec![
            part("resource-instance-list", both, "a"),
            json!("; "),
            part("resource-instance-list", one, "b"),
        ]);
        assert_eq!(shown(&value, "en").unwrap(), "Culmore, Culmore; b");
    }

    #[test]
    fn the_render_leaf_gives_each_part_its_datatypes_leaf() {
        let mut fort = part(
            "resource-instance",
            json!([{"resourceId": CULMORE}]),
            "place/culmore",
        );
        fort["label"] = json!("the fort");
        let other = "9f0e0000-0000-4000-8000-000000000000";
        let value = entry(vec![
            json!("near "),
            fort,
            json!(", of "),
            material(STONE),
            json!(", by "),
            part(
                "resource-instance",
                json!([{"resourceId": other}]),
                "person/unknown",
            ),
        ]);
        let ctx = SerializationContext {
            resource_resolver: Some(&Names),
            external_resolver: Some(&Concepts),
            ..SerializationContext::empty()
        };
        let mut configs = NodeConfigManager::new();
        configs.add_node(
            "material",
            "concept",
            &[("rdmCollection".to_string(), json!("materials"))].into(),
        );
        let leaf = render(
            &value,
            &SerializationOptions::render("en"),
            &ctx,
            Some(&configs),
        )
        .unwrap();
        assert_eq!(
            leaf,
            json!({"@kind": "rendered_text", "parts": [
                "near ",
                {"@kind": "resource_reference", "id": CULMORE, "graph_id": null,
                 "title": "the fort"},
                ", of ",
                {"@kind": "concept_value", "id": STONE, "concept_id": null,
                 "concept_source": null, "text": "Stone"},
                ", by ",
                {"@kind": "resource_reference", "id": other, "graph_id": null,
                 "title": "person/unknown"},
            ]})
        );
    }

    #[test]
    fn a_string_without_parts_is_left_to_string_display() {
        assert_eq!(
            shown(&json!({"en": {"value": "x", "direction": "ltr"}}), "en"),
            None
        );
        assert_eq!(shown(&json!(null), "en"), None);
    }
}
