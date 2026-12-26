//! Label Resolution Module
//!
//! Provides core label-to-UUID resolution logic shared between WASM (JS) and PyO3 (Python).
//!
//! This module handles:
//! - Scanning JSON trees to identify which collections are needed
//! - Building alias -> collection ID mappings from graph definitions
//! - Resolving a concept value (label or UUID) in its node's own collection,
//!   as `concept` coercion, a CSV build and a JSON load's validation do

use serde_json::Value;
use std::collections::{BTreeSet, HashMap, HashSet};
use uuid::Uuid;

/// Datatypes that support label resolution by default.
/// Extension types (e.g. "reference") should register themselves
/// via the extension handler mechanism rather than being listed here.
pub const DEFAULT_RESOLVABLE_DATATYPES: &[&str] = &[
    "concept",
    "concept-list",
    "domain-value",
    "domain-value-list",
];

/// Config keys that hold collection IDs for core datatypes (in order of
/// preference). An extension datatype's collection comes from its handler
/// ([`collection_id`](crate::extension_type_registry::ExtensionTypeHandler::collection_id)).
pub const DEFAULT_CONFIG_KEYS: &[&str] = &["rdmCollection"];

/// Trait for looking up concepts by label in a collection.
///
/// This trait abstracts over the actual collection storage (RdmCache in Python,
/// StaticCollection in JS) so the resolution logic can be shared.
pub trait ConceptLookup: Send + Sync {
    /// Look up a concept ID by its label in a specific collection.
    /// Returns None if not found or ambiguous.
    fn lookup_by_label(&self, collection_id: &str, label: &str) -> Option<String>;
}

/// Check if a string is a valid UUID
#[inline]
pub fn is_valid_uuid(s: &str) -> bool {
    Uuid::parse_str(s).is_ok()
}

/// Configuration for label resolution
#[derive(Clone, Debug)]
pub struct LabelResolutionConfig {
    /// Datatypes that should have their labels resolved
    pub resolvable_datatypes: Vec<String>,
    /// Config keys to check for collection IDs
    pub config_keys: Vec<String>,
    /// If true, return errors for unresolved labels. If false, pass through.
    pub strict: bool,
}

impl Default for LabelResolutionConfig {
    fn default() -> Self {
        Self {
            resolvable_datatypes: DEFAULT_RESOLVABLE_DATATYPES
                .iter()
                .map(|s| s.to_string())
                .collect(),
            config_keys: DEFAULT_CONFIG_KEYS.iter().map(|s| s.to_string()).collect(),
            strict: false,
        }
    }
}

impl LabelResolutionConfig {
    /// Create a new config with custom datatypes and keys
    pub fn new(resolvable_datatypes: Vec<String>, config_keys: Vec<String>, strict: bool) -> Self {
        Self {
            resolvable_datatypes,
            config_keys,
            strict,
        }
    }

    /// Add additional resolvable datatypes
    pub fn with_additional_datatypes(mut self, datatypes: &[&str]) -> Self {
        for dt in datatypes {
            if !self.resolvable_datatypes.contains(&dt.to_string()) {
                self.resolvable_datatypes.push(dt.to_string());
            }
        }
        self
    }

    /// Add additional config keys
    pub fn with_additional_config_keys(mut self, keys: &[&str]) -> Self {
        for key in keys {
            if !self.config_keys.contains(&key.to_string()) {
                self.config_keys.push(key.to_string());
            }
        }
        self
    }

    /// Set strict mode
    pub fn with_strict(mut self, strict: bool) -> Self {
        self.strict = strict;
        self
    }
}

/// Build a mapping from node alias to collection ID based on graph definition.
///
/// Returns a HashMap where keys are node aliases and values are collection IDs
/// for nodes with resolvable datatypes. A node whose datatype has a handler in
/// `registry` takes its collection from the handler; otherwise from the first
/// of `config.config_keys` present in its config.
pub fn build_alias_to_collection_map(
    graph: &Value,
    config: &LabelResolutionConfig,
    registry: Option<&crate::extension_type_registry::ExtensionTypeRegistry>,
) -> HashMap<String, String> {
    let mut alias_to_collection: HashMap<String, String> = HashMap::new();

    // Handle wrapped graph format: {graph: [graphDef]} or direct graphDef
    let graph_def = if let Some(graphs) = graph.get("graph").and_then(|g| g.as_array()) {
        graphs.first().cloned().unwrap_or(graph.clone())
    } else {
        graph.clone()
    };

    // Get nodes array
    let nodes = match graph_def.get("nodes").and_then(|n| n.as_array()) {
        Some(n) => n,
        None => return alias_to_collection,
    };

    let resolvable_set: HashSet<&str> = config
        .resolvable_datatypes
        .iter()
        .map(|s| s.as_str())
        .collect();

    for node in nodes {
        let alias = match node.get("alias").and_then(|a| a.as_str()) {
            Some(a) => a,
            None => continue,
        };

        let datatype = match node.get("datatype").and_then(|d| d.as_str()) {
            Some(d) => d,
            None => continue,
        };

        if !resolvable_set.contains(datatype) {
            continue;
        }

        let node_config = match node.get("config") {
            Some(c) => c,
            None => continue,
        };

        if let Some(handler) = registry.and_then(|r| r.get(datatype)) {
            if let Some(collection_id) = handler.collection_id(node_config) {
                alias_to_collection.insert(alias.to_string(), collection_id);
                continue;
            }
        }

        // Check config keys in order of preference
        for key in &config.config_keys {
            if let Some(collection_id) = node_config.get(key).and_then(|v| v.as_str()) {
                alias_to_collection.insert(alias.to_string(), collection_id.to_string());
                break;
            }
        }
    }

    alias_to_collection
}

/// [`build_alias_to_collection_map`] from a graph's JSON, each list left out
/// taking its default: every binding's `build_alias_to_collection_map`. Sorted
/// by alias, so each binding gives it in one order.
pub fn alias_to_collection_map_from_json(
    graph_json: &str,
    resolvable_datatypes: Option<Vec<String>>,
    config_keys: Option<Vec<String>>,
    registry: Option<&crate::extension_type_registry::ExtensionTypeRegistry>,
) -> Result<std::collections::BTreeMap<String, String>, String> {
    let graph: Value =
        serde_json::from_str(graph_json).map_err(|e| format!("Invalid graph JSON: {e}"))?;
    let defaults = LabelResolutionConfig::default();
    let config = LabelResolutionConfig {
        resolvable_datatypes: resolvable_datatypes.unwrap_or(defaults.resolvable_datatypes),
        config_keys: config_keys.unwrap_or(defaults.config_keys),
        strict: false,
    };
    Ok(build_alias_to_collection_map(&graph, &config, registry)
        .into_iter()
        .collect())
}

/// [`build_alias_to_collection_map`] over a parsed graph, with the default
/// config keys. Every datatype with a handler in `registry` is resolvable,
/// alongside [`DEFAULT_RESOLVABLE_DATATYPES`].
pub fn alias_to_collection_for_graph(
    graph: &impl crate::graph::GraphLookup,
    registry: Option<&crate::extension_type_registry::ExtensionTypeRegistry>,
) -> HashMap<String, String> {
    let mut alias_to_collection = HashMap::new();
    for node in graph.nodes_slice() {
        let Some(alias) = &node.alias else { continue };
        let handler = registry.and_then(|r| r.get(&node.datatype));
        if handler.is_none() && !DEFAULT_RESOLVABLE_DATATYPES.contains(&node.datatype.as_str()) {
            continue;
        }
        let collection_id = match handler {
            Some(handler) => serde_json::to_value(&node.config)
                .ok()
                .and_then(|config| handler.collection_id(&config)),
            None => None,
        }
        .or_else(|| {
            DEFAULT_CONFIG_KEYS
                .iter()
                .find_map(|key| node.config.get(*key).and_then(|v| v.as_str()))
                .map(str::to_string)
        });
        if let Some(collection_id) = collection_id {
            alias_to_collection.insert(alias.clone(), collection_id);
        }
    }
    alias_to_collection
}

/// Scan a JSON tree to find which collections are needed for resolution.
///
/// Returns the collection IDs that appear in the tree for resolvable fields,
/// sorted, so each binding lists them in one order.
pub fn find_needed_collections(
    tree: &Value,
    alias_to_collection: &HashMap<String, String>,
) -> BTreeSet<String> {
    let mut needed: BTreeSet<String> = BTreeSet::new();

    fn scan(
        value: &Value,
        alias: Option<&str>,
        alias_map: &HashMap<String, String>,
        needed: &mut BTreeSet<String>,
    ) {
        match value {
            Value::Object(obj) => {
                // Check for _value wrapper
                if let Some(inner) = obj.get("_value") {
                    scan(inner, alias, alias_map, needed);
                    return;
                }
                // Process each field
                for (key, v) in obj {
                    scan(v, Some(key.as_str()), alias_map, needed);
                }
            }
            Value::Array(arr) => {
                for item in arr {
                    scan(item, alias, alias_map, needed);
                }
            }
            Value::String(_) => {
                if let Some(a) = alias {
                    if let Some(collection_id) = alias_map.get(a) {
                        needed.insert(collection_id.clone());
                    }
                }
            }
            _ => {}
        }
    }

    scan(tree, None, alias_to_collection, &mut needed);
    needed
}

/// The collections a tree's values are looked up in, against the registered
/// graph `graph_id`: each resolvable node's collection
/// ([`alias_to_collection_for_graph`], extension datatypes through the global
/// extension registry) where the tree has a value for it. Sorted. Every
/// binding's `collections_for_tree`, for the ORMs' `RDM` to load them before
/// tree to tiles looks the values up.
pub fn collections_for_tree_json(tree_json: &str, graph_id: &str) -> Result<Vec<String>, String> {
    let tree: Value =
        serde_json::from_str(tree_json).map_err(|e| format!("Invalid tree JSON: {e}"))?;
    let graph = crate::registry::registered_graph(graph_id)?;
    let extensions = crate::get_global_extension_registry();
    let alias_to_collection = alias_to_collection_for_graph(&graph, extensions.as_ref());
    Ok(find_needed_collections(&tree, &alias_to_collection)
        .into_iter()
        .collect())
}

// Concept values, as each datatype resolves its own (as Arches'
// `transform_value_for_tile` does): a value is looked up in its node's own
// collection only, never another, in the first of these that holds that
// collection: a cache the caller supplies, then (for a CSV build) the
// collections passed to it, then core's global RDM cache. A build's own
// collections come before the global cache, so a different version of one
// there can't override them.

/// Where a collection's concepts are looked up: see the section above. The
/// supplied cache is borrowed, not copied, for the call.
pub struct ConceptSources<'a> {
    supplied: Option<&'a crate::rdm_cache::RdmCache>,
    passed: Option<crate::rdm_cache::RdmCache>,
    global: Option<std::sync::Arc<crate::rdm_cache::RdmCache>>,
}

impl<'a> ConceptSources<'a> {
    /// The sources for a build or a load: `supplied`, then `passed` (a CSV
    /// build's collections), then the global RDM cache.
    pub fn new(
        supplied: Option<&'a crate::rdm_cache::RdmCache>,
        passed: Option<&[crate::skos::SkosCollection]>,
    ) -> Self {
        let passed = passed.filter(|c| !c.is_empty()).map(|collections| {
            let mut cache = crate::rdm_cache::RdmCache::new();
            cache.add_from_skos_collections(collections);
            cache
        });
        ConceptSources {
            supplied,
            passed,
            global: crate::registry::get_global_rdm_cache_arc(),
        }
    }

    /// The first source holding `collection_id`, if any does.
    pub fn cache_for(&self, collection_id: &str) -> Option<&crate::rdm_cache::RdmCache> {
        [self.supplied, self.passed.as_ref(), self.global.as_deref()]
            .into_iter()
            .flatten()
            .find(|cache| cache.has_collection(collection_id))
    }
}

/// Which id a datatype's tile stores for a concept: Arches' `concept` and
/// `concept-list` store a prefLabel's value id; a list datatype's reference
/// (clm's, through its handler) the concept's own id.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConceptIdKind {
    Value,
    Concept,
}

/// The id `concept` stores as `kind`; for a value id, the prefLabel matching
/// `label`, else the English one, else any.
fn concept_id_as(
    concept: &crate::rdm_cache::RdmConcept,
    kind: ConceptIdKind,
    label: Option<&str>,
) -> Option<String> {
    if kind == ConceptIdKind::Concept {
        return Some(concept.id.clone());
    }
    let wanted = label.map(|l| l.trim().to_lowercase());
    concept
        .pref_label
        .values()
        .find(|v| wanted.as_deref() == Some(v.value.to_lowercase().as_str()))
        .or_else(|| concept.get_value("en"))
        .map(|v| v.id.clone())
}

/// One concept value of `collection_id` (a label, a value id or a concept id)
/// as the id `kind` stores. `Ok(None)` when no source holds the collection
/// and the value is already a UUID, so it cannot be checked (Arches takes
/// one unchecked too); an error when it is not one of the collection's, or is
/// a label with no source to resolve it in.
pub fn resolve_concept_value(
    sources: &ConceptSources,
    collection_id: &str,
    raw: &str,
    kind: ConceptIdKind,
) -> Result<Option<String>, String> {
    let is_uuid = is_valid_uuid(raw);
    let Some(cache) = sources.cache_for(collection_id) else {
        if is_uuid {
            return Ok(None);
        }
        return Err(format!(
            "cannot resolve concept label '{raw}': collection '{collection_id}' is not loaded"
        ));
    };
    if is_uuid {
        let concept = match cache.get_concept_id_for_value(collection_id, raw) {
            Some(_) if kind == ConceptIdKind::Value => return Ok(Some(raw.to_string())),
            Some(concept_id) => cache.lookup_concept(collection_id, concept_id),
            None => cache.lookup_concept(collection_id, raw),
        };
        return concept
            .and_then(|concept| concept_id_as(concept, kind, None))
            .map(Some)
            .ok_or_else(|| {
                format!("'{raw}' is not a concept or value of collection '{collection_id}'")
            });
    }
    cache
        .lookup_by_label(collection_id, raw)
        .and_then(|concept| concept_id_as(concept, kind, Some(raw)))
        .map(Some)
        .ok_or_else(|| {
            format!("cannot resolve concept label '{raw}' in collection '{collection_id}'")
        })
}

/// A concept node's collection: its `config.rdmCollection`, if set.
pub fn node_collection_id(node: &crate::graph::StaticNode) -> Option<&str> {
    node.config
        .get("rdmCollection")
        .and_then(|v| v.as_str())
        .filter(|id| !id.is_empty())
}

/// A concept value in loaded business data that isn't its node's
/// collection's value id.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct ConceptDiagnostic {
    pub resourceinstanceid: String,
    pub tileid: Option<String>,
    /// The node's alias (its id, if it has none).
    pub node: String,
    pub value: String,
    pub message: String,
}

/// What [`validate_concept_values`] found: a diagnostic per value that is
/// unknown, or is a label or concept id rather than the value id a tile
/// stores; and the collections no source held, whose values went unchecked.
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize)]
pub struct ConceptValidation {
    pub diagnostics: Vec<ConceptDiagnostic>,
    pub unchecked_collections: Vec<String>,
}

/// Every `concept`/`concept-list` value in `resources` checked as a CSV build
/// checks it ([`resolve_concept_value`]), against the supplied cache, else the
/// global RDM cache. Nodes without an `rdmCollection` are not checked.
pub fn validate_concept_values(
    resources: &[crate::graph::StaticResource],
    graph: &impl crate::graph::GraphLookup,
    supplied: Option<&crate::rdm_cache::RdmCache>,
) -> ConceptValidation {
    let sources = ConceptSources::new(supplied, None);
    let mut diagnostics = Vec::new();
    let mut unchecked = BTreeSet::new();
    for resource in resources {
        for tile in resource.tiles.iter().flatten() {
            for (node_id, value) in &tile.data {
                let Some(node) = graph.get_node_by_id(node_id) else {
                    continue;
                };
                if !matches!(node.datatype.as_str(), "concept" | "concept-list") {
                    continue;
                }
                let Some(collection_id) = node_collection_id(node) else {
                    continue;
                };
                let values: Vec<&Value> = match value {
                    Value::Array(items) => items.iter().collect(),
                    Value::Null => Vec::new(),
                    single => vec![single],
                };
                for item in values {
                    let raw = match item {
                        Value::String(s) => s.clone(),
                        other => other.to_string(),
                    };
                    let message = match resolve_concept_value(
                        &sources,
                        collection_id,
                        &raw,
                        ConceptIdKind::Value,
                    ) {
                        Ok(Some(id)) if id == raw => continue,
                        Ok(Some(id)) => {
                            format!("'{raw}' is not a value id; its value id is '{id}'")
                        }
                        Ok(None) => {
                            unchecked.insert(collection_id.to_string());
                            continue;
                        }
                        Err(message) => message,
                    };
                    diagnostics.push(ConceptDiagnostic {
                        resourceinstanceid: resource.resourceinstance.resourceinstanceid.clone(),
                        tileid: tile.tileid.clone(),
                        node: node.alias.clone().unwrap_or_else(|| node.nodeid.clone()),
                        value: raw,
                        message,
                    });
                }
            }
        }
    }
    ConceptValidation {
        diagnostics,
        unchecked_collections: unchecked.into_iter().collect(),
    }
}

/// [`validate_concept_values`] for business data JSON (an array of resources,
/// or `{business_data: {resources}}`) against registered graph `graph_id`:
/// every binding's `validate_concept_values`.
pub fn validate_concept_values_from_json(
    resources_json: &str,
    graph_id: &str,
    supplied: Option<&crate::rdm_cache::RdmCache>,
) -> Result<ConceptValidation, String> {
    let graph = crate::registry::get_graph(graph_id).ok_or_else(|| {
        format!("Graph '{graph_id}' not registered. Call register_graph() first.")
    })?;
    let resources = crate::graph::parse_resources_from_json_str(resources_json)?;
    Ok(validate_concept_values(&resources, &graph, supplied))
}

#[cfg(test)]
mod tests {
    use super::*;

    const COLOURS: &str = "c0c0c0c0-0000-4000-8000-0000000000aa";
    const RED: &str = "c0c0c0c0-0000-4000-8000-0000000000a1";
    const RED_EN: &str = "c0c0c0c0-0000-4000-8000-0000000000e1";
    const RED_GA: &str = "c0c0c0c0-0000-4000-8000-0000000000e2";
    const SHAPES: &str = "c0c0c0c0-0000-4000-8000-0000000000bb";

    /// A cache holding COLOURS (Red / Dearg) and SHAPES (Square).
    fn cache() -> crate::rdm_cache::RdmCache {
        let mut cache = crate::rdm_cache::RdmCache::new();
        let red = serde_json::json!([{"id": RED, "prefLabels": {
            "en": {"id": RED_EN, "value": "Red"}, "ga": {"id": RED_GA, "value": "Dearg"}}}]);
        cache
            .add_collection_from_json(COLOURS, &red.to_string())
            .unwrap();
        let square = serde_json::json!([{"id": "c0c0c0c0-0000-4000-8000-0000000000b1",
            "prefLabels": {"en": {"id": "c0c0c0c0-0000-4000-8000-0000000000f1", "value": "Square"}}}]);
        cache
            .add_collection_from_json(SHAPES, &square.to_string())
            .unwrap();
        cache
    }

    #[test]
    fn a_label_resolves_to_the_value_id_of_the_label_it_matched() {
        let c = cache();
        let s = ConceptSources::new(Some(&c), None);
        let value = |raw| resolve_concept_value(&s, COLOURS, raw, ConceptIdKind::Value);
        assert_eq!(value("Red"), Ok(Some(RED_EN.to_string())));
        assert_eq!(value("dearg"), Ok(Some(RED_GA.to_string())));
        let concept = resolve_concept_value(&s, COLOURS, "Red", ConceptIdKind::Concept);
        assert_eq!(concept, Ok(Some(RED.to_string())));
    }

    #[test]
    fn a_value_is_looked_up_in_its_own_collection_only() {
        let c = cache();
        let s = ConceptSources::new(Some(&c), None);
        // Square is SHAPES', so not a colour, by label or by id.
        let square = resolve_concept_value(&s, COLOURS, "Square", ConceptIdKind::Value);
        assert!(square.unwrap_err().contains("in collection"));
        let shape_value = "c0c0c0c0-0000-4000-8000-0000000000f1";
        let by_id = resolve_concept_value(&s, COLOURS, shape_value, ConceptIdKind::Value);
        assert!(by_id.unwrap_err().contains("is not a concept or value"));
    }

    #[test]
    fn a_uuid_is_the_id_its_datatype_stores() {
        let c = cache();
        let s = ConceptSources::new(Some(&c), None);
        let value = |raw| resolve_concept_value(&s, COLOURS, raw, ConceptIdKind::Value);
        assert_eq!(value(RED_GA), Ok(Some(RED_GA.to_string())));
        // A concept id becomes its (English) value id.
        assert_eq!(value(RED), Ok(Some(RED_EN.to_string())));
        let concept = |raw| resolve_concept_value(&s, COLOURS, raw, ConceptIdKind::Concept);
        assert_eq!(concept(RED_GA), Ok(Some(RED.to_string())));
        assert_eq!(concept(RED), Ok(Some(RED.to_string())));
    }

    #[test]
    fn without_its_collection_a_uuid_goes_unchecked_and_a_label_fails() {
        let c = cache();
        let s = ConceptSources::new(Some(&c), None);
        let elsewhere = "c0c0c0c0-0000-4000-8000-0000000000cc";
        let uuid = resolve_concept_value(&s, elsewhere, RED_EN, ConceptIdKind::Value);
        assert_eq!(uuid, Ok(None));
        let label = resolve_concept_value(&s, elsewhere, "Red", ConceptIdKind::Value);
        assert!(label.unwrap_err().contains("is not loaded"));
    }

    #[test]
    fn test_is_valid_uuid() {
        assert!(is_valid_uuid("f8dbf847-aa2b-5a56-bf9e-b4648e8bda8b"));
        assert!(is_valid_uuid("F8DBF847-AA2B-5A56-BF9E-B4648E8BDA8B"));
        assert!(!is_valid_uuid("not-a-uuid"));
        assert!(!is_valid_uuid("Category A"));
    }

    #[test]
    fn test_build_alias_to_collection_map() {
        let graph = serde_json::json!({
            "nodes": [
                {
                    "alias": "category",
                    "datatype": "concept",
                    "config": {"rdmCollection": "collection-1"}
                },
                {
                    "alias": "tags",
                    "datatype": "concept-list",
                    "config": {"rdmCollection": "collection-2"}
                },
                {
                    "alias": "status",
                    "datatype": "reference",
                    "config": {"controlledList": "collection-3"}
                },
                {
                    "alias": "name",
                    "datatype": "string",
                    "config": {}
                }
            ]
        });

        // Default config only includes core types (concept, concept-list)
        let config = LabelResolutionConfig::default();
        let map = build_alias_to_collection_map(&graph, &config, None);

        assert_eq!(map.get("category"), Some(&"collection-1".to_string()));
        assert_eq!(map.get("tags"), Some(&"collection-2".to_string()));
        // "reference" is an extension type — not in default resolvable set
        assert_eq!(map.get("status"), None);
        assert_eq!(map.get("name"), None);
    }

    #[test]
    fn test_build_alias_to_collection_map_with_additional_datatypes() {
        let graph = serde_json::json!({
            "nodes": [
                {
                    "alias": "category",
                    "datatype": "concept",
                    "config": {"rdmCollection": "collection-1"}
                },
                {
                    "alias": "status",
                    "datatype": "reference",
                    "config": {"controlledList": "collection-2"}
                }
            ]
        });

        // Extensions add their datatypes via with_additional_datatypes; core
        // knows nothing of the extension's config key, so without a handler
        // there is no collection.
        let config = LabelResolutionConfig::default().with_additional_datatypes(&["reference"]);
        let map = build_alias_to_collection_map(&graph, &config, None);
        assert_eq!(map.get("category"), Some(&"collection-1".to_string()));
        assert_eq!(map.get("status"), None);

        // The handler names the collection.
        let registry = list_handler_registry();
        let map = build_alias_to_collection_map(&graph, &config, Some(&registry));
        assert_eq!(map.get("category"), Some(&"collection-1".to_string()));
        assert_eq!(map.get("status"), Some(&"collection-2".to_string()));
    }

    fn list_handler_registry() -> crate::extension_type_registry::ExtensionTypeRegistry {
        use crate::extension_type_registry::{
            ExtensionTypeHandler, ExtensionTypeRegistry, HandlerCapabilities,
        };
        struct ListHandler;
        impl ExtensionTypeHandler for ListHandler {
            fn capabilities(&self) -> HandlerCapabilities {
                HandlerCapabilities::default()
            }
            fn node_config(&self, config: &Value) -> Option<Value> {
                Some(serde_json::json!({ "collectionId": config.get("controlledList")? }))
            }
        }
        let mut registry = ExtensionTypeRegistry::new();
        registry.register("reference", std::sync::Arc::new(ListHandler));
        registry
    }

    #[test]
    fn alias_to_collection_for_graph_asks_handlers() {
        let root = serde_json::json!(
            {"nodeid": "root", "name": "Root", "datatype": "semantic", "graph_id": "g"}
        );
        let graph = crate::graph::StaticGraph::from_json_string(
            &serde_json::json!({
                "graphid": "g",
                "name": {"en": "G"},
                "nodes": [
                    root,
                    {"alias": "category", "datatype": "concept", "nodeid": "n1",
                     "name": "category", "graph_id": "g",
                     "config": {"rdmCollection": "collection-1"}},
                    {"alias": "status", "datatype": "reference", "nodeid": "n2",
                     "name": "status", "graph_id": "g",
                     "config": {"controlledList": "collection-2"}}
                ],
                "root": root
            })
            .to_string(),
        )
        .unwrap();

        let map = alias_to_collection_for_graph(&graph, None);
        assert_eq!(map.get("category"), Some(&"collection-1".to_string()));
        assert_eq!(map.get("status"), None);

        let registry = list_handler_registry();
        let map = alias_to_collection_for_graph(&graph, Some(&registry));
        assert_eq!(map.get("status"), Some(&"collection-2".to_string()));
    }

    #[test]
    fn test_find_needed_collections() {
        let tree = serde_json::json!({
            "category": ["Cat A", "Cat B"],
            "name": ["John"],
            "status": ["Active"]
        });

        let mut alias_map = HashMap::new();
        alias_map.insert("category".to_string(), "coll-1".to_string());
        alias_map.insert("status".to_string(), "coll-2".to_string());

        let needed = find_needed_collections(&tree, &alias_map);

        assert!(needed.contains("coll-1"));
        assert!(needed.contains("coll-2"));
        assert_eq!(needed.len(), 2);
    }
}
