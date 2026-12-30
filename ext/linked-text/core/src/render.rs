//! The `linked-text` **Derive function**: a linked-text node's text rendered
//! for a reader, links as their labels and embeds resolved, written to a
//! `string` node in a child nodegroup of the source's, one tile under each
//! source tile.
//!
//! Declared in the graph's `functions_x_graphs`, best in `on_render` mode
//! (computed only for human-readable output, never stored):
//!
//! ```json
//! {"provider": "linked-text", "mode": "on_render", "nodegroup": "<target nodegroup>",
//!  "sources": ["<source nodegroup>"],
//!  "nodes": {"source": "<linked-text alias>", "rendered": "<string alias>"}}
//! ```
//!
//! The rendered text leaves links and embedded values for the host to show
//! when it displays the node (rendered text's value parts,
//! [`alizarin_extension_api::rendered`]), as only it can: a link as its
//! label, else its target's name (`[[place/derry]]` as "Derry"), else its
//! key (`derry`); a value as its datatype shows it, by its node's config (a
//! boolean's label, a concept's, a linked resource's name, another
//! extension's display), else the embed as written. `string` and
//! `linked-text` values it reads itself, a linked-text's links again left
//! to the host. An embed whose path names no node, or takes a step that
//! isn't down the graph, is left as written, so a reader sees what to fix. A
//! valid path with no value renders as nothing. Several values are joined
//! with ", ".

use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap, HashSet};

use serde_json::{json, Map, Value};

use alizarin_extension_api::rendered::{RenderedText, ValuePart};
use alizarin_extension_api::{DeriveConfig, DeriveLookup, ExtDeriveProvider, StaticTile};

use crate::{entries, link_fallback, pick, pieces, resource_id, Piece, DATATYPE_NAME};

/// The provider key a declaration names to select this Derive function.
pub const PROVIDER_KEY: &str = "linked-text";

/// The `linked-text` Derive function.
pub struct RenderProvider;

impl ExtDeriveProvider for RenderProvider {
    fn derive(
        &self,
        resource_id: &str,
        graph: &dyn DeriveLookup,
        tiles: &[StaticTile],
        config: &DeriveConfig,
    ) -> Result<Vec<StaticTile>, String> {
        let source = config.node("source")?;
        let rendered = config.node("rendered")?;
        if source.datatype != DATATYPE_NAME {
            return Err(format!(
                "linked-text: source is a {} node, not {DATATYPE_NAME}",
                source.datatype
            ));
        }
        if rendered.datatype != "string" {
            return Err(format!(
                "linked-text: rendered is a {} node; it renders to a string node",
                rendered.datatype
            ));
        }
        if rendered.nodegroup_id.as_deref() != Some(config.nodegroup.as_str()) {
            return Err(format!(
                "linked-text: rendered is not in the target nodegroup {}",
                config.nodegroup
            ));
        }
        let source_nodegroup = source
            .nodegroup_id
            .clone()
            .ok_or("linked-text: the source node has no nodegroup")?;
        let target_parent = graph
            .nodegroup(&config.nodegroup)
            .and_then(|ng| ng.parentnodegroup_id);
        if target_parent.as_deref() != Some(source_nodegroup.as_str()) {
            return Err(format!(
                "linked-text: the target nodegroup {} must be a child of the source's, {}",
                config.nodegroup, source_nodegroup
            ));
        }

        let paths = Paths {
            graph,
            source_nodegroup: &source_nodegroup,
            nodes: RefCell::new(HashMap::new()),
            parents: RefCell::new(HashMap::new()),
            models: RefCell::new(HashMap::new()),
        };
        let mut derived = Vec::new();
        for tile in tiles {
            let (Some(tile_id), Some(value)) = (
                tile.tileid.as_deref(),
                tile.data.get(&source.nodeid).filter(|v| !v.is_null()),
            ) else {
                continue;
            };
            let Ok(texts) = entries(value) else {
                continue;
            };
            let subtree = subtree(tiles, tile_id);
            let mut out = Map::new();
            for (lang, entry) in &texts {
                let mut text = RenderedText::default();
                for piece in pieces(&entry.value) {
                    match piece {
                        Piece::Text(plain) => text.push_text(plain),
                        Piece::Link { target, label } => {
                            paths.link(&mut text, &source.nodeid, target, label)
                        }
                        Piece::Embed { path, written } => {
                            match paths.resolve(path, written, lang, tiles, &subtree) {
                                Some(found) => text.extend(found),
                                None => text.push_text(written),
                            }
                        }
                    }
                }
                out.insert(lang.clone(), text.entry(&json!(entry.direction)));
            }
            derived.push(StaticTile {
                data: BTreeMap::from([(rendered.nodeid.clone(), Value::Object(out))]),
                nodegroup_id: config.nodegroup.clone(),
                resourceinstance_id: resource_id.to_string(),
                tileid: None,
                parenttile_id: Some(tile_id.to_string()),
                provisionaledits: None,
                sortorder: None,
            });
        }
        Ok(derived)
    }

    fn merge_declarations(&self, configs: &[Value]) -> Option<Result<Value, String>> {
        Some(merge_declarations(configs))
    }
}

/// The declaration that runs when a graph's layers each declare this
/// function (`configs`, topmost first): one with every layer's `sources`
/// (the topmost's first, then each lower layer's new ones), so text that
/// embeds a field from another layer has it loaded. Every other key must
/// be the same in each, else an error naming it: picking one would hide a
/// modelling mistake.
pub fn merge_declarations(configs: &[Value]) -> Result<Value, String> {
    let objects = configs
        .iter()
        .map(|config| {
            config
                .as_object()
                .ok_or("linked-text: a declaration is not an object")
        })
        .collect::<Result<Vec<_>, _>>()?;
    let Some(topmost) = objects.first() else {
        return Err("linked-text: no declarations to merge".to_string());
    };
    let mut merged = (*topmost).clone();
    let mut sources: Vec<Value> = Vec::new();
    for config in &objects {
        if let Some(listed) = config.get("sources") {
            let listed = listed
                .as_array()
                .ok_or("linked-text: a declaration's `sources` is not a list")?;
            for source in listed {
                if !sources.contains(source) {
                    sources.push(source.clone());
                }
            }
        }
        for key in config.keys().chain(topmost.keys()) {
            if key != "sources" && config.get(key) != topmost.get(key) {
                return Err(format!(
                    "linked-text: the layers' declarations differ in `{key}`"
                ));
            }
        }
    }
    if objects.iter().any(|config| config.contains_key("sources")) {
        merged.insert("sources".to_string(), Value::Array(sources));
    }
    Ok(Value::Object(merged))
}

/// The ids of `root` and of every tile under it.
fn subtree(tiles: &[StaticTile], root: &str) -> HashSet<String> {
    let mut ids = HashSet::from([root.to_string()]);
    loop {
        let before = ids.len();
        for tile in tiles {
            if let (Some(id), Some(parent)) = (&tile.tileid, &tile.parenttile_id) {
                if ids.contains(parent) && !ids.contains(id) {
                    ids.insert(id.clone());
                }
            }
        }
        if ids.len() == before {
            return ids;
        }
    }
}

/// A node an embed path names.
#[derive(Clone)]
struct Named {
    nodeid: String,
    nodegroup: Option<String>,
    datatype: String,
}

/// Embed paths against the graph, with its lookups remembered for the call.
struct Paths<'a> {
    graph: &'a dyn DeriveLookup,
    source_nodegroup: &'a str,
    nodes: RefCell<HashMap<String, Option<Named>>>,
    parents: RefCell<HashMap<String, Option<String>>>,
    /// Each linked-text node's `models` (model name to graph id), by node id.
    models: RefCell<HashMap<String, Map<String, Value>>>,
}

impl Paths<'_> {
    /// A link in a linked-text node's text: a resource-instance part for the
    /// host to show (its label, else the target's name), if the node's
    /// config maps its model to a graph; else its label, or its key. Where the
    /// host can't show the target, it shows the same ([`link_fallback`]).
    fn link(&self, text: &mut RenderedText, node_id: &str, target: &str, label: Option<&str>) {
        let id = target.split_once('/').and_then(|(model, key)| {
            let mut models = self.models.borrow_mut();
            let models = models.entry(node_id.to_string()).or_insert_with(|| {
                self.graph
                    .node(node_id)
                    .and_then(|n| n.config.get("models").and_then(Value::as_object).cloned())
                    .unwrap_or_default()
            });
            let graph_id = models.get(model.trim())?.as_str()?;
            Some(resource_id(graph_id, key.trim()))
        });
        match id {
            Some(id) => text.push_value(ValuePart {
                datatype: "resource-instance".into(),
                value: json!([{"resourceId": id}]),
                node: None,
                label: label.map(str::to_string),
                fallback: link_fallback(target, label).to_string(),
            }),
            None => text.push_text(link_fallback(target, label)),
        }
    }

    fn node(&self, alias: &str) -> Option<Named> {
        if let Some(found) = self.nodes.borrow().get(alias) {
            return found.clone();
        }
        let found = self.graph.node_by_alias(alias).map(|n| Named {
            nodeid: n.nodeid,
            nodegroup: n.nodegroup_id,
            datatype: n.datatype,
        });
        self.nodes
            .borrow_mut()
            .insert(alias.to_string(), found.clone());
        found
    }

    fn parent(&self, nodegroup: &str) -> Option<String> {
        if let Some(found) = self.parents.borrow().get(nodegroup) {
            return found.clone();
        }
        let found = self
            .graph
            .nodegroup(nodegroup)
            .and_then(|ng| ng.parentnodegroup_id);
        self.parents
            .borrow_mut()
            .insert(nodegroup.to_string(), found.clone());
        found
    }

    /// Whether `nodegroup` is `ancestor` or under it.
    fn within(&self, nodegroup: &str, ancestor: &str) -> bool {
        let mut current = Some(nodegroup.to_string());
        for _ in 0..64 {
            match current {
                Some(ng) if ng == ancestor => return true,
                Some(ng) => current = self.parent(&ng),
                None => return false,
            }
        }
        false
    }

    /// The node `path` names, if it is a path down the graph: from the root,
    /// or with a leading `.` from the source node.
    fn target(&self, path: &str) -> Option<Named> {
        let (relative, rest) = match path.strip_prefix('.') {
            Some(rest) => (true, rest),
            None => (false, path),
        };
        let mut above: Option<String> = relative.then(|| self.source_nodegroup.to_string());
        let mut node = None;
        for alias in rest.split('.') {
            if alias.is_empty()
                || !alias
                    .chars()
                    .all(|c| c.is_alphanumeric() || c == '_' || c == '-')
            {
                return None;
            }
            let next = self.node(alias)?;
            if let Some(above) = &above {
                if !next
                    .nodegroup
                    .as_deref()
                    .is_some_and(|ng| self.within(ng, above))
                {
                    return None;
                }
            }
            above = next.nodegroup.clone().or(above);
            node = Some(next);
        }
        node
    }

    /// `path`'s values in `lang`, from every tile for an absolute path, or
    /// from `subtree` for a relative one, joined with ", "; `None` to leave
    /// the embed (`written`) as written.
    fn resolve(
        &self,
        path: &str,
        written: &str,
        lang: &str,
        tiles: &[StaticTile],
        subtree: &HashSet<String>,
    ) -> Option<RenderedText> {
        let node = self.target(path)?;
        let relative = path.starts_with('.');
        let mut found: Vec<&StaticTile> = tiles
            .iter()
            .filter(|t| !relative || t.tileid.as_deref().is_some_and(|id| subtree.contains(id)))
            .filter(|t| t.data.get(&node.nodeid).is_some_and(|v| !v.is_null()))
            .collect();
        found.sort_by_key(|t| t.sortorder.unwrap_or(0));
        let mut out = RenderedText::default();
        for tile in found {
            let value = &tile.data[&node.nodeid];
            // Text it reads itself (nothing in `lang` shows nothing); any
            // other value the host shows.
            let shown = match node.datatype.as_str() {
                "string" | DATATYPE_NAME => self.text(value, &node, lang),
                _ => {
                    let mut part = RenderedText::default();
                    part.push_value(ValuePart {
                        datatype: node.datatype.clone(),
                        value: value.clone(),
                        node: Some(node.nodeid.clone()),
                        label: None,
                        fallback: written.to_string(),
                    });
                    part
                }
            };
            if shown.0.is_empty() {
                continue;
            }
            if !out.0.is_empty() {
                out.push_text(", ");
            }
            out.extend(shown);
        }
        Some(out)
    }

    /// A text datatype's stored value in `lang`: a `string` as it is, a
    /// `linked-text` with its links left to the host and its embeds dropped.
    fn text(&self, value: &Value, node: &Named, lang: &str) -> RenderedText {
        let mut out = RenderedText::default();
        let Some(entry) = entries(value)
            .ok()
            .and_then(|e| pick(&e, Some(lang)).cloned())
        else {
            return out;
        };
        if node.datatype != DATATYPE_NAME {
            out.push_text(&entry.value);
            return out;
        }
        for piece in pieces(&entry.value) {
            match piece {
                Piece::Text(plain) => out.push_text(plain),
                Piece::Link { target, label } => self.link(&mut out, &node.nodeid, target, label),
                Piece::Embed { .. } => {}
            }
        }
        out
    }
}

/// Run the provider over JSON arguments, with `lookup` answering graph
/// lookups: what the WASM binding calls from JS.
pub fn derive_json(
    resource_id: &str,
    tiles: Value,
    config: Value,
    lookup: impl Fn(u32, &str) -> Option<Value>,
) -> Result<Value, String> {
    let tiles: Vec<StaticTile> =
        serde_json::from_value(tiles).map_err(|e| format!("linked-text: tiles: {e}"))?;
    let config: DeriveConfig =
        serde_json::from_value(config).map_err(|e| format!("linked-text: config: {e}"))?;
    let derived = RenderProvider.derive(resource_id, &lookup, &tiles, &config)?;
    serde_json::to_value(derived).map_err(|e| format!("linked-text: {e}"))
}
