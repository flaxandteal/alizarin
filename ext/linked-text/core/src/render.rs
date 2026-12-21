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
//! An embed whose path names no node, takes a step that isn't down the graph,
//! or ends at a node whose values have no text form, is left as written, so a
//! reader sees what to fix. A valid path with no value renders as nothing.
//! Several values are joined with ", ".

use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap, HashSet};

use serde_json::{json, Value};

use alizarin_extension_api::{DeriveConfig, DeriveLookup, ExtDeriveProvider, StaticTile};

use crate::{entries, pick, plain_text, render_links, substitute_embeds, DATATYPE_NAME};

/// The provider key a declaration names to select this Derive function.
pub const PROVIDER_KEY: &str = "linked-text";

/// Datatypes whose values an embed can show, besides `string` and
/// `linked-text`: their stored value is its own text.
const SCALAR_DATATYPES: [&str; 6] = [
    "number",
    "boolean",
    "non-localized-string",
    "date",
    "edtf",
    "url",
];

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
            let mut out = serde_json::Map::new();
            for (lang, entry) in &texts {
                let text = substitute_embeds(&render_links(&entry.value), |path| {
                    paths.resolve(path, lang, tiles, &subtree)
                });
                out.insert(
                    lang.clone(),
                    json!({"value": text, "direction": entry.direction}),
                );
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
}

impl Paths<'_> {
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

    /// `path`'s text in `lang`, from every tile for an absolute path, or from
    /// `subtree` for a relative one; `None` to leave the embed as written.
    fn resolve(
        &self,
        path: &str,
        lang: &str,
        tiles: &[StaticTile],
        subtree: &HashSet<String>,
    ) -> Option<String> {
        let node = self.target(path)?;
        if node.datatype != "string"
            && node.datatype != DATATYPE_NAME
            && !SCALAR_DATATYPES.contains(&node.datatype.as_str())
        {
            return None;
        }
        let relative = path.starts_with('.');
        let mut found: Vec<&StaticTile> = tiles
            .iter()
            .filter(|t| !relative || t.tileid.as_deref().is_some_and(|id| subtree.contains(id)))
            .filter(|t| t.data.get(&node.nodeid).is_some_and(|v| !v.is_null()))
            .collect();
        found.sort_by_key(|t| t.sortorder.unwrap_or(0));
        let texts: Vec<String> = found
            .iter()
            .filter_map(|t| text(&t.data[&node.nodeid], &node.datatype, lang))
            .filter(|t| !t.is_empty())
            .collect();
        Some(texts.join(", "))
    }
}

/// A stored value's text in `lang`, by its node's datatype.
fn text(value: &Value, datatype: &str, lang: &str) -> Option<String> {
    match datatype {
        "string" => entries(value)
            .ok()
            .and_then(|e| pick(&e, Some(lang)).map(|e| e.value.clone())),
        DATATYPE_NAME => entries(value)
            .ok()
            .and_then(|e| pick(&e, Some(lang)).map(|e| plain_text(&e.value))),
        _ => match value {
            Value::String(s) => Some(s.clone()),
            Value::Number(n) => Some(n.to_string()),
            Value::Bool(b) => Some(b.to_string()),
            _ => None,
        },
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
