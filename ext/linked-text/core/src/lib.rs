//! The `linked-text` datatype: translatable text holding links to other
//! resources, `[[model/key|label]]`, and embedded values of this resource's
//! own nodes, `{{#path}}`.
//!
//! - **Tile value**: the same shape as a `string` node's,
//!   `{"<lang>": {"value": "<source text>", "direction": "ltr"}}`, so the
//!   source text is all that is stored.
//! - **Links**: `[[model/key]]` or `[[model/key|label]]`. `model` is a slug
//!   the node's config maps to a graph id (`{"models": {"place": "<graph
//!   id>"}}`); the target resource's id is the UUIDv5 alizarin's mutations
//!   give it ([`resource_id`]). A link with a model the config doesn't map is
//!   an error at coercion. The node's `index_spec` names the targets as `Link`
//!   keys, so the value cache holds them as related resources, as it does a
//!   resource-instance node's.
//! - **Bare names**: `[[Name]]` or `[[Name|label]]`, with no `model/`, are kept
//!   as written and shown as their words (the label, else the name). They
//!   aren't links: no target, no related resource. Turning one into a link,
//!   by whatever rules the consumer has, is for its editor or build.
//! - **Embeds**: `{{#a.b}}` is the value of node `b`, reached from the root
//!   through `a`; `{{#.a.b}}` is relative, reached from this node down: the
//!   value in this entry's tile, or in the tiles under it (child nodegroups,
//!   at any depth). Embeds are resolved by the `linked-text` Derive function
//!   ([`render`]), in `on_render` mode: only human-readable output pays for it.
//! - **Rendering** ([`render`]) leaves each link and each embedded value for
//!   the host to show (rendered text's value parts): a link without a label
//!   as its target's name, a value as its datatype's display.
//! - **Display** renders links as their labels and leaves embeds as written:
//!   the rendered node holds the resolved text. **Search** is plain text,
//!   links as labels and embeds dropped, so embedded values stay out of this
//!   node's full-text entry.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::OnceLock;

use regex_lite::Regex;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use alizarin_extension_api::{IndexClass, IndexSpec};

pub mod c_abi;
pub mod render;

/// The datatype this extension handles.
pub const DATATYPE_NAME: &str = "linked-text";

/// What the datatype brings with it, for core to apply at registration: its
/// widget, core's text widget, as a node added without one gets (its value is
/// text in each language, as a `string`'s, and not a list); and, for a model
/// CSV row of it, its rendered `string` node, `@<alias>`, transient (a display
/// artifact: never written, edited or serialized as data), in a child
/// nodegroup, neither searchable nor exported; and the on-render declaration
/// rendering the row's text into that node. Its sources are every nodegroup
/// under the row, in the graph as registered, so a layer's field under the
/// text is one.
pub const DECLARATIONS: &str = r#"{
    "widget_for_datatype": {"linked-text": "text-widget"},
    "model_row": {
        "nodes": [{
            "alias": "@{alias}",
            "name": "{name} (rendered)",
            "datatype": "string",
            "options": {"is_collector": true, "issearchable": false, "exportable": false,
                        "transient": true}
        }],
        "functions": [{
            "function_id": "60000000-0000-0000-0000-000000000002",
            "config": {
                "provider": "linked-text",
                "mode": "on_render",
                "nodegroup": "@{alias}",
                "sources": [{"under": "{alias}"}],
                "nodes": {"source": "{alias}", "rendered": "@{alias}"}
            }
        }]
    }
}"#;

/// alizarin's base namespace for the ids its graph mutations generate
/// (alizarin-core's `generate_uuid_v5`).
const ALIZARIN_NAMESPACE: uuid::Uuid = uuid::uuid!("1a79f1c8-9505-4bea-a18e-28a053f725ca");

fn link_pattern() -> &'static Regex {
    static PATTERN: OnceLock<Regex> = OnceLock::new();
    PATTERN.get_or_init(|| Regex::new(r"\[\[([^\]|]+?)(?:\|([^\]]+?))?\]\]").expect("link regex"))
}

fn embed_pattern() -> &'static Regex {
    static PATTERN: OnceLock<Regex> = OnceLock::new();
    PATTERN.get_or_init(|| Regex::new(r"\{\{#([^{}]*)\}\}").expect("embed regex"))
}

/// One link in a text, as written.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Link {
    pub model: String,
    pub key: String,
    pub label: String,
}

/// A link with its target resource's id.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResolvedLink {
    pub model: String,
    pub key: String,
    pub label: String,
    pub id: String,
}

/// The links in `text`, in order: each `[[model/key]]`. A bare name, without
/// a `model/` prefix, is no link and isn't among them.
pub fn parse_links(text: &str) -> Result<Vec<Link>, String> {
    Ok(link_pattern()
        .captures_iter(text)
        .filter_map(|caps| {
            let target = caps[1].trim();
            let (model, key) = target
                .split_once('/')
                .map(|(m, k)| (m.trim(), k.trim()))
                .filter(|(m, k)| !m.is_empty() && !k.is_empty())?;
            let label = caps
                .get(2)
                .map(|l| l.as_str().trim().to_string())
                .unwrap_or_else(|| target.to_string());
            Some(Link {
                model: model.to_string(),
                key: key.to_string(),
                label,
            })
        })
        .collect())
}

/// The id of the resource `key` in graph `graph_id`, as alizarin's mutations
/// generate it: UUIDv5 of `key` under the namespace for `resource/<graph_id>`.
pub fn resource_id(graph_id: &str, key: &str) -> String {
    let namespace = uuid::Uuid::new_v5(
        &ALIZARIN_NAMESPACE,
        format!("resource/{graph_id}").as_bytes(),
    );
    uuid::Uuid::new_v5(&namespace, key.as_bytes()).to_string()
}

/// The links in `text` with their targets' ids, from the node config's
/// `models` map. An error for a model the config doesn't map.
pub fn resolve_links(text: &str, config: Option<&Value>) -> Result<Vec<ResolvedLink>, String> {
    let models = config
        .and_then(|c| c.get("models"))
        .and_then(Value::as_object);
    parse_links(text)?
        .into_iter()
        .map(|link| {
            let graph_id = models
                .and_then(|m| m.get(&link.model))
                .and_then(Value::as_str)
                .ok_or_else(|| {
                    format!(
                        "linked-text: link [[{}/{}]]: the node's config maps no model '{}' \
                         (config \"models\")",
                        link.model, link.key, link.model
                    )
                })?;
            Ok(ResolvedLink {
                id: resource_id(graph_id, &link.key),
                model: link.model,
                key: link.key,
                label: link.label,
            })
        })
        .collect()
}

/// The config of a linked-text node a graph's layers each configure
/// (`configs`, topmost first): one whose `models` maps every layer's models,
/// so a text links to a model any layer has. Every other key must be the
/// same in each, as must the graph a slug maps to, else an error naming it:
/// picking one would hide a modelling mistake.
pub fn merge_node_configs(configs: &[Value]) -> Result<Value, String> {
    let objects = configs
        .iter()
        .map(|config| {
            config
                .as_object()
                .ok_or("linked-text: a node config is not an object")
        })
        .collect::<Result<Vec<_>, _>>()?;
    let Some(topmost) = objects.first() else {
        return Err("linked-text: no node configs to merge".to_string());
    };
    let mut merged = (*topmost).clone();
    let mut models = serde_json::Map::new();
    for config in &objects {
        if let Some(mapped) = config.get("models") {
            let mapped = mapped
                .as_object()
                .ok_or("linked-text: a node config's `models` is not an object")?;
            for (slug, graph) in mapped {
                match models.get(slug) {
                    Some(known) if known != graph => {
                        return Err(format!(
                            "linked-text: the layers map model '{slug}' to different graphs"
                        ))
                    }
                    Some(_) => {}
                    None => {
                        models.insert(slug.clone(), graph.clone());
                    }
                }
            }
        }
        for key in config.keys().chain(topmost.keys()) {
            if key != "models" && config.get(key) != topmost.get(key) {
                return Err(format!(
                    "linked-text: the layers' node configs differ in `{key}`"
                ));
            }
        }
    }
    if !models.is_empty() {
        merged.insert("models".to_string(), Value::Object(models));
    }
    Ok(Value::Object(merged))
}

/// What a link shows when its target can't be: its label, else its key
/// without `model/` (a bare name as written).
pub fn link_fallback<'t>(target: &'t str, label: Option<&'t str>) -> &'t str {
    label.unwrap_or_else(|| {
        target
            .split_once('/')
            .map(|(_, key)| key.trim())
            .filter(|key| !key.is_empty())
            .unwrap_or(target)
    })
}

/// `text` with each link replaced by its label, else its key.
pub fn render_links(text: &str) -> String {
    link_pattern()
        .replace_all(text, |caps: &regex_lite::Captures| {
            link_fallback(caps[1].trim(), caps.get(2).map(|l| l.as_str().trim())).to_string()
        })
        .into_owned()
}

/// A piece of linked text, in order: text as it is, a link, or an embed.
#[derive(Debug, PartialEq)]
pub enum Piece<'t> {
    Text(&'t str),
    /// `[[target|label]]`: `target` (`model/key`) and `label` trimmed.
    Link {
        target: &'t str,
        label: Option<&'t str>,
    },
    /// `{{#path}}`: `path` trimmed, and the embed as written.
    Embed {
        path: &'t str,
        written: &'t str,
    },
}

/// `text` as its pieces, in order.
pub fn pieces(text: &str) -> Vec<Piece<'_>> {
    let mut found: Vec<(usize, usize, Piece)> = link_pattern()
        .captures_iter(text)
        .map(|caps| {
            let whole = caps.get(0).expect("a match");
            let link = Piece::Link {
                target: caps.get(1).map_or("", |m| m.as_str()).trim(),
                label: caps.get(2).map(|m| m.as_str().trim()),
            };
            (whole.start(), whole.end(), link)
        })
        .chain(embed_pattern().captures_iter(text).map(|caps| {
            let whole = caps.get(0).expect("a match");
            let embed = Piece::Embed {
                path: caps.get(1).map_or("", |m| m.as_str()).trim(),
                written: whole.as_str(),
            };
            (whole.start(), whole.end(), embed)
        }))
        .collect();
    found.sort_by_key(|(start, _, _)| *start);
    let mut pieces = Vec::new();
    let mut at = 0;
    for (start, end, piece) in found {
        // Links and embeds can't nest; a match inside another is text.
        if start < at {
            continue;
        }
        if start > at {
            pieces.push(Piece::Text(&text[at..start]));
        }
        pieces.push(piece);
        at = end;
    }
    if at < text.len() {
        pieces.push(Piece::Text(&text[at..]));
    }
    pieces
}

/// `text` with every embed removed.
pub fn strip_embeds(text: &str) -> String {
    embed_pattern().replace_all(text, "").into_owned()
}

/// `text` with each embed replaced by what `resolve` gives for its path, or
/// left as written where it gives `None`.
pub fn substitute_embeds(text: &str, mut resolve: impl FnMut(&str) -> Option<String>) -> String {
    embed_pattern()
        .replace_all(text, |caps: &regex_lite::Captures| {
            resolve(caps[1].trim()).unwrap_or_else(|| caps[0].to_string())
        })
        .into_owned()
}

/// `text` as plain text: links as their labels, embeds dropped.
pub fn plain_text(text: &str) -> String {
    strip_embeds(&render_links(text))
}

/// One language's text.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Entry {
    pub value: String,
    #[serde(default = "ltr")]
    pub direction: String,
}

fn ltr() -> String {
    "ltr".to_string()
}

/// A value's texts, by language. Takes a string (English), `{lang: string}`
/// or `{lang: {value, direction}}`; null is no texts.
pub fn entries(value: &Value) -> Result<BTreeMap<String, Entry>, String> {
    match value {
        Value::Null => Ok(BTreeMap::new()),
        Value::String(text) => Ok(BTreeMap::from([(
            "en".to_string(),
            Entry {
                value: text.clone(),
                direction: ltr(),
            },
        )])),
        Value::Object(languages) => languages
            .iter()
            .filter(|(_, v)| !v.is_null())
            .map(|(lang, v)| {
                let entry = match v {
                    Value::String(text) => Entry {
                        value: text.clone(),
                        direction: ltr(),
                    },
                    _ => serde_json::from_value(v.clone()).map_err(|e| {
                        format!("linked-text: language '{lang}': expected a string or {{value, direction}}: {e}")
                    })?,
                };
                Ok((lang.clone(), entry))
            })
            .collect(),
        other => Err(format!(
            "linked-text: expected a string or a map of languages, got {other}"
        )),
    }
}

/// The entry for `lang`, else English, else the lowest language code.
pub fn pick<'a>(entries: &'a BTreeMap<String, Entry>, lang: Option<&str>) -> Option<&'a Entry> {
    lang.and_then(|l| entries.get(l))
        .or_else(|| entries.get("en"))
        .or_else(|| entries.values().next())
}

/// Coerce a value against the node's config: `(tile value, resolved)`. The
/// tile value is the texts (a `string` node's shape); the resolved value adds
/// each language's links with their targets' ids. An error for a malformed
/// value or a link that can't be resolved.
pub fn coerce(value: &Value, config: Option<&Value>) -> Result<(Value, Value), String> {
    if value.is_null() {
        return Ok((Value::Null, Value::Null));
    }
    let entries = entries(value)?;
    let mut tile = serde_json::Map::new();
    let mut resolved = serde_json::Map::new();
    for (lang, entry) in &entries {
        let links = resolve_links(&entry.value, config)?;
        tile.insert(lang.clone(), json!(entry));
        resolved.insert(
            lang.clone(),
            json!({"value": entry.value, "direction": entry.direction, "links": links}),
        );
    }
    Ok((Value::Object(tile), Value::Object(resolved)))
}

/// A value's display text in `lang`: links as their labels, embeds as written.
pub fn render_display(value: &Value, lang: Option<&str>) -> Result<String, String> {
    let entries = entries(value)?;
    Ok(pick(&entries, lang)
        .map(|e| render_links(&e.value))
        .unwrap_or_default())
}

/// A value's search text in `lang`: plain text, or null for none.
pub fn render_search(value: &Value, lang: Option<&str>) -> Result<Value, String> {
    let entries = entries(value)?;
    Ok(pick(&entries, lang)
        .map(|e| Value::String(plain_text(&e.value)))
        .unwrap_or(Value::Null))
}

/// The resources a value links to, in every language, as a `Link` index spec
/// (none if it links to none).
pub fn index_spec(value: &Value, config: Option<&Value>) -> Result<Option<IndexSpec>, String> {
    let mut ids = BTreeSet::new();
    for entry in entries(value)?.values() {
        ids.extend(
            resolve_links(&entry.value, config)?
                .into_iter()
                .map(|l| l.id),
        );
    }
    Ok((!ids.is_empty()).then(|| IndexSpec {
        class: IndexClass::Link,
        keys: ids.into_iter().collect(),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn config() -> Value {
        json!({"models": {"place": "aaaaaaaa-0000-0000-0000-000000000001"}})
    }

    #[test]
    fn text_splits_into_links_embeds_and_text_in_order() {
        assert_eq!(
            pieces("Near [[ place/derry | Derry ]], {{# .year }}; [[place/culmore]]"),
            [
                Piece::Text("Near "),
                Piece::Link {
                    target: "place/derry",
                    label: Some("Derry")
                },
                Piece::Text(", "),
                Piece::Embed {
                    path: ".year",
                    written: "{{# .year }}"
                },
                Piece::Text("; "),
                Piece::Link {
                    target: "place/culmore",
                    label: None
                },
            ]
        );
        assert_eq!(pieces(""), []);
        assert_eq!(pieces("plain"), [Piece::Text("plain")]);
    }

    #[test]
    fn links_parse_with_and_without_labels() {
        let links = parse_links("Near [[place/derry|Derry]] and [[place/strabane]].").unwrap();
        assert_eq!(
            links,
            [
                Link {
                    model: "place".into(),
                    key: "derry".into(),
                    label: "Derry".into()
                },
                Link {
                    model: "place".into(),
                    key: "strabane".into(),
                    label: "place/strabane".into()
                },
            ]
        );
        assert_eq!(
            render_links("Near [[place/derry|Derry]] and [[place/strabane]]."),
            "Near Derry and strabane."
        );
    }

    #[test]
    fn a_link_needs_a_model_the_config_maps() {
        // A bare name is words, not a link: kept, and no error.
        let bare = resolve_links("[[Derry]] and [[Derry|the city]]", Some(&config())).unwrap();
        assert!(bare.is_empty(), "{bare:?}");
        assert_eq!(
            render_links("[[Derry]] and [[Derry|the city]]"),
            "Derry and the city"
        );
        let unknown = resolve_links("[[person/ann]]", Some(&config())).unwrap_err();
        assert!(unknown.contains("no model 'person'"), "{unknown}");
    }

    #[test]
    fn link_ids_are_alizarins_resource_ids() {
        let links = resolve_links("[[place/derry]]", Some(&config())).unwrap();
        assert_eq!(
            links[0].id,
            alizarin_core::graph_mutator::generate_uuid_v5(
                ("resource", Some("aaaaaaaa-0000-0000-0000-000000000001")),
                "derry"
            )
        );
    }

    #[test]
    fn coerce_stores_the_text_and_resolves_the_links() {
        let (tile, resolved) =
            coerce(&json!("See [[place/derry|Derry]]"), Some(&config())).unwrap();
        assert_eq!(
            tile,
            json!({"en": {"value": "See [[place/derry|Derry]]", "direction": "ltr"}})
        );
        assert_eq!(resolved["en"]["links"][0]["label"], "Derry");
        assert_eq!(
            resolved["en"]["links"][0]["id"],
            resource_id("aaaaaaaa-0000-0000-0000-000000000001", "derry")
        );
        assert_eq!(
            coerce(&Value::Null, None).unwrap(),
            (Value::Null, Value::Null)
        );
        assert!(coerce(&json!(3), None).is_err());
    }

    #[test]
    fn display_keeps_embeds_and_search_drops_them() {
        let value = json!({
            "en": {"value": "[[place/derry|Derry]] in {{#.year}}", "direction": "ltr"},
            "ga": "[[place/derry|Doire]] i {{#.year}}",
        });
        assert_eq!(
            render_display(&value, Some("ga")).unwrap(),
            "Doire i {{#.year}}"
        );
        assert_eq!(
            render_display(&value, Some("fr")).unwrap(),
            "Derry in {{#.year}}"
        );
        assert_eq!(
            render_search(&value, Some("en")).unwrap(),
            json!("Derry in ")
        );
    }

    #[test]
    fn the_index_spec_names_every_languages_targets() {
        let value = json!({"en": "[[place/derry]]", "ga": "[[place/doire]] [[place/derry]]"});
        let spec = index_spec(&value, Some(&config())).unwrap().unwrap();
        assert_eq!(spec.class, IndexClass::Link);
        assert_eq!(spec.keys.len(), 2);
        assert_eq!(
            index_spec(&json!("no links"), Some(&config())).unwrap(),
            None
        );
    }
}
