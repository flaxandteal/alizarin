//! A resource's value cache, its `__cache`: what its tile values point to
//! outside it, kept once each, keyed as tile data keys them, so a reader can
//! render it without fetching:
//!
//! ```text
//! { "resources":  { "<resourceId>": {datatype, id, type, graphId, title, descriptors, meta?} },
//!   "concepts":   { "<collectionId>": {id, name, concepts: [the concepts used]} },
//!   "extensions": { "<store>": { "<key>": <value> } } }
//! ```
//!
//! Nothing is keyed by tile or node: a tile value holds the key (a resource
//! id, a concept's value or own id, an extension's style id), so an entry is
//! kept once however many nodes use it. A loader takes the tables into its
//! singletons ([`load_value_cache`]): related resources into a resource
//! store as summaries, concepts and extension entries into this module's
//! stores, where renderers look them up when tile data asks for them.
//!
//! One builder for every route: the ETL's
//! [`populate_caches`](crate::StaticResourceRegistry::populate_caches) and the
//! ORM's `getValueCache` on every binding. Core fills the tables for its own
//! datatypes (`resource-instance`, `resource-instance-list`, `concept`,
//! `concept-list`); an extension datatype's handler adds its entries with
//! [`cache_entries`](crate::extension_type_registry::ExtensionTypeHandler::cache_entries),
//! or, writing none, has what its `index_spec` names (`Link` keys, concept
//! keys) tabled as core's are.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::sync::RwLock;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::extension_type_registry::ExtensionTypeRegistry;
use crate::graph::{RelatedResourceEntry, StaticNode, StaticTile, UnknownReference};
use crate::label_resolution::{node_collection_id, ConceptSources};
use crate::rdm_cache::{RdmCache, RdmCollection, RdmConcept, RdmValueInfo};

/// Extension entries: store name -> key -> value. A store is named by the
/// extension (namespaced by convention, `geo.styles`), so datatypes can share
/// one.
pub type ExtensionEntries = BTreeMap<String, BTreeMap<String, Value>>;

/// A `__cache` as it is kept. Any table may be empty; one this version
/// doesn't know is dropped on read.
#[derive(Debug, Default, Clone, Serialize, Deserialize)]
pub struct ValueCache {
    /// Related resources, by id.
    #[serde(default)]
    pub resources: BTreeMap<String, RelatedResourceEntry>,
    /// The concepts used, by collection: only those, not the collection.
    #[serde(default)]
    pub concepts: BTreeMap<String, RdmCollection>,
    /// Extension entries, by store and key.
    #[serde(default)]
    pub extensions: ExtensionEntries,
}

impl ValueCache {
    /// A `__cache` as it was kept: empty if absent or of another shape (a
    /// cache from before keyed tables, by tile and node, is dropped).
    pub fn of(cache: Option<&Value>) -> Self {
        cache
            .and_then(|c| serde_json::from_value(c.clone()).ok())
            .unwrap_or_default()
    }

    pub fn is_empty(&self) -> bool {
        self.resources.is_empty() && self.concepts.is_empty() && self.extensions.is_empty()
    }

    /// `other`'s entries added to these: where both have a key, `other`'s
    /// replaces this one's if `replace`, else this one's stays.
    pub fn absorb(&mut self, other: ValueCache, replace: bool) {
        for (id, entry) in other.resources {
            if replace || !self.resources.contains_key(&id) {
                self.resources.insert(id, entry);
            }
        }
        for (collection_id, collection) in other.concepts {
            match self.concepts.get_mut(&collection_id) {
                Some(held) => {
                    for concept_id in collection.get_concept_ids() {
                        if replace || !held.has_concept(concept_id) {
                            if let Some(concept) = collection.get_concept(concept_id) {
                                held.add_concept(concept.clone());
                            }
                        }
                    }
                }
                None => {
                    self.concepts.insert(collection_id, collection);
                }
            }
        }
        for (store, entries) in other.extensions {
            let held = self.extensions.entry(store).or_default();
            for (key, value) in entries {
                if replace || !held.contains_key(&key) {
                    held.insert(key, value);
                }
            }
        }
    }

    /// `self` as kept: `None` if empty.
    pub fn to_value(&self) -> Option<Value> {
        (!self.is_empty()).then(|| serde_json::to_value(self).unwrap_or(Value::Null))
    }
}

/// Where a cache finds related resources: a registry, or whatever a binding
/// holds them in.
pub trait ResourceLookup {
    /// The cache entry for related resource `id`, or `None` if it isn't held.
    fn related_entry(&self, id: &str) -> Option<RelatedResourceEntry>;
}

/// A resource's cache as a store of its related resources, for a caller
/// that has the resource but no store.
impl ResourceLookup for ValueCache {
    fn related_entry(&self, id: &str) -> Option<RelatedResourceEntry> {
        self.resources.get(id).cloned()
    }
}

impl ResourceLookup for crate::StaticResourceRegistry {
    fn related_entry(&self, id: &str) -> Option<RelatedResourceEntry> {
        crate::StaticResourceRegistry::related_entry(self, id)
    }
}

/// What a cache's builder looks things up through: related resources and
/// concepts. What it finds goes into the cache being built; a related
/// resource not held is noted, and reported as an unknown reference of the
/// node being cached.
pub struct CacheLookups<'a> {
    resources: &'a dyn ResourceLookup,
    concepts: &'a ConceptSources<'a>,
    found: RefCell<ValueCache>,
    missing: RefCell<Vec<String>>,
}

impl<'a> CacheLookups<'a> {
    pub fn new(resources: &'a dyn ResourceLookup, concepts: &'a ConceptSources<'a>) -> Self {
        CacheLookups {
            resources,
            concepts,
            found: RefCell::new(ValueCache::default()),
            missing: RefCell::new(Vec::new()),
        }
    }

    /// Related resource `id`'s cache entry, cached; `None` if not held (noted
    /// as unknown).
    pub fn resource(&self, id: &str) -> Option<RelatedResourceEntry> {
        if let Some(entry) = self.found.borrow().resources.get(id) {
            return Some(entry.clone());
        }
        let entry = self.resources.related_entry(id);
        match &entry {
            Some(entry) => {
                self.found
                    .borrow_mut()
                    .resources
                    .insert(id.to_string(), entry.clone());
            }
            None => self.missing.borrow_mut().push(id.to_string()),
        }
        entry
    }

    /// The concept with label `value_id` in `collection_id`, cached.
    pub fn concept_by_value(&self, collection_id: &str, value_id: &str) -> Option<RdmConcept> {
        let cache = self.concepts.cache_for(collection_id)?;
        let concept_id = cache.get_concept_id_for_value(collection_id, value_id)?;
        let concept = cache.lookup_concept(collection_id, concept_id)?.clone();
        self.found_concept(cache, collection_id, &concept);
        Some(concept)
    }

    /// Concept `concept_id` of `collection_id`, cached.
    pub fn concept_by_id(&self, collection_id: &str, concept_id: &str) -> Option<RdmConcept> {
        let cache = self.concepts.cache_for(collection_id)?;
        let concept = cache.lookup_concept(collection_id, concept_id)?.clone();
        self.found_concept(cache, collection_id, &concept);
        Some(concept)
    }

    /// Where concepts are looked up: a collection's first source holding it.
    /// A concept found through it directly is not cached.
    pub fn concepts(&self) -> &ConceptSources<'a> {
        self.concepts
    }

    fn found_concept(&self, cache: &RdmCache, collection_id: &str, concept: &RdmConcept) {
        let mut found = self.found.borrow_mut();
        let collection = found
            .concepts
            .entry(collection_id.to_string())
            .or_insert_with(|| {
                let mut collection = RdmCollection::new(collection_id.to_string());
                if let Some(source) = cache.get_collection(collection_id) {
                    collection.name = source.name.clone();
                    collection.pref_labels = source.pref_labels.clone();
                }
                collection
            });
        if !collection.has_concept(&concept.id) {
            collection.add_concept(concept.clone());
        }
    }

    fn take_missing(&self) -> Vec<String> {
        std::mem::take(&mut self.missing.borrow_mut())
    }

    fn into_found(self) -> ValueCache {
        self.found.into_inner()
    }
}

/// A built cache, with the related resources it couldn't find and what went
/// wrong building an extension's entries. Every binding returns it as this
/// serialises: `{cache, unknownReferences, warnings}`.
#[derive(Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ValueCacheBuild {
    pub cache: ValueCache,
    pub unknown_references: Vec<UnknownReference>,
    pub warnings: Vec<String>,
}

/// The value cache of `resource_id`'s `tiles` under `graph`. Related
/// resources come from `resources`, concepts from `concepts`, an extension
/// datatype's entries from its handler in `extensions`.
pub fn build_value_cache<'t>(
    resource_id: &str,
    tiles: impl IntoIterator<Item = &'t StaticTile>,
    graph: &dyn crate::graph::GraphLookup,
    resources: &dyn ResourceLookup,
    concepts: &ConceptSources,
    extensions: Option<&ExtensionTypeRegistry>,
) -> ValueCacheBuild {
    let lookups = CacheLookups::new(resources, concepts);
    let mut extension_entries = ExtensionEntries::new();
    let mut unknown_references = Vec::new();
    let mut warnings = Vec::new();
    for tile in tiles {
        for node in graph.get_nodes_in_nodegroup(&tile.nodegroup_id) {
            let Some(value) = tile.data.get(&node.nodeid).filter(|v| !v.is_null()) else {
                continue;
            };
            match node.datatype.as_str() {
                "resource-instance" | "resource-instance-list" => {
                    for id in resource_ids(value) {
                        lookups.resource(id);
                    }
                }
                "concept" | "concept-list" => {
                    if let Some(collection_id) = node_collection_id(node) {
                        for value_id in concept_value_ids(value) {
                            lookups.concept_by_value(collection_id, value_id);
                        }
                    }
                }
                datatype => {
                    if let Some(registry) = extensions {
                        let config = graph.node_config_value(&node.nodeid);
                        match registry.cache_entries(datatype, value, config, &lookups) {
                            Ok(Some(entries)) => {
                                for (store, keyed) in entries {
                                    extension_entries.entry(store).or_default().extend(keyed);
                                }
                            }
                            Ok(None) => {
                                cache_indexed(registry, datatype, value, node, config, &lookups)
                            }
                            Err(e) => warnings.push(format!(
                                "Resource '{resource_id}': no cache entries for node '{}': {e}",
                                node.alias.as_deref().unwrap_or(&node.nodeid)
                            )),
                        }
                    }
                }
            }
            for referenced_id in lookups.take_missing() {
                unknown_references.push(UnknownReference {
                    source_resource_id: resource_id.to_string(),
                    node_id: node.nodeid.clone(),
                    node_alias: node.alias.clone(),
                    referenced_id,
                });
            }
        }
    }
    let mut cache = lookups.into_found();
    cache.extensions = extension_entries;
    ValueCacheBuild {
        cache,
        unknown_references,
        warnings,
    }
}

/// An extension value whose handler adds no entries: what its
/// [`index_spec`](ExtensionTypeRegistry::index_spec) names, cached as core's
/// own are. `Link` keys are related resources; `ConceptHierarchical` keys are
/// concept ids, in the spec's collection, else the node's. Any other class
/// caches nothing.
fn cache_indexed(
    registry: &ExtensionTypeRegistry,
    datatype: &str,
    value: &Value,
    node: &StaticNode,
    config: Option<&Value>,
    lookups: &CacheLookups,
) {
    let Some(spec) = registry.index_spec(datatype, value, config) else {
        return;
    };
    match &spec.class {
        crate::IndexClass::Link => {
            for id in &spec.keys {
                lookups.resource(id);
            }
        }
        crate::IndexClass::ConceptHierarchical { collection } => {
            if let Some(collection_id) = collection.as_deref().or_else(|| node_collection_id(node))
            {
                for concept_id in &spec.keys {
                    lookups.concept_by_id(collection_id, concept_id);
                }
            }
        }
        _ => {}
    }
}

/// The resource ids a resource-instance(-list) value refers to, in order:
/// Arches keeps a list of `{"resourceId": ...}`.
pub fn resource_ids(value: &Value) -> impl Iterator<Item = &str> {
    value
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|entry| entry.get("resourceId").and_then(Value::as_str))
}

/// The value ids a concept(-list) value holds: one, or a list.
fn concept_value_ids(value: &Value) -> Vec<&str> {
    match value {
        Value::String(id) => vec![id.as_str()],
        Value::Array(ids) => ids.iter().filter_map(Value::as_str).collect(),
        _ => Vec::new(),
    }
}

// =============================================================================
// The loader's stores
// =============================================================================

/// Concepts loaded from value caches: the subsets resources use, kept apart
/// from the RDM cache, which holds whole collections. A collection here is
/// partial, so a concept it lacks is unknown, not absent: only renderers look
/// here, never validation or coercion.
static CACHED_CONCEPTS: RwLock<Option<RdmCache>> = RwLock::new(None);

/// Extension entries loaded from value caches, by store and key.
static EXTENSION_CACHE: RwLock<ExtensionEntries> = RwLock::new(BTreeMap::new());

/// Take `cache`'s concepts and extension entries into the loader's stores,
/// over those loaded before (an entry loaded later replaces one before it).
/// Its related resources go into a resource store, by
/// [`merge_from_resources`](crate::StaticResourceRegistry::merge_from_resources).
pub fn load_value_cache(cache: &ValueCache) {
    if !cache.concepts.is_empty() {
        if let Ok(mut guard) = CACHED_CONCEPTS.write() {
            let store = guard.get_or_insert_with(RdmCache::new);
            for collection in cache.concepts.values() {
                store.add_collection(collection.clone());
            }
        }
    }
    if !cache.extensions.is_empty() {
        if let Ok(mut guard) = EXTENSION_CACHE.write() {
            for (store, entries) in &cache.extensions {
                guard
                    .entry(store.clone())
                    .or_default()
                    .extend(entries.iter().map(|(k, v)| (k.clone(), v.clone())));
            }
        }
    }
}

/// Label `value_id` of `collection_id` as value caches loaded it: what a
/// renderer shows for a concept without its collection loaded.
pub fn cached_concept_value(collection_id: &str, value_id: &str) -> Option<RdmValueInfo> {
    CACHED_CONCEPTS
        .read()
        .ok()?
        .as_ref()?
        .lookup_value_info(collection_id, value_id)
}

/// Concept `concept_id` of `collection_id` as value caches loaded it.
pub fn cached_concept(collection_id: &str, concept_id: &str) -> Option<RdmConcept> {
    CACHED_CONCEPTS
        .read()
        .ok()?
        .as_ref()?
        .lookup_concept(collection_id, concept_id)
        .cloned()
}

/// Extension entry `key` of `store` as value caches loaded it.
pub fn extension_cache_entry(store: &str, key: &str) -> Option<Value> {
    EXTENSION_CACHE.read().ok()?.get(store)?.get(key).cloned()
}

/// Empty the loader's stores.
pub fn clear_loaded_value_caches() {
    if let Ok(mut guard) = CACHED_CONCEPTS.write() {
        *guard = None;
    }
    if let Ok(mut guard) = EXTENSION_CACHE.write() {
        guard.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::extension_type_registry::{
        ExtensionError, ExtensionTypeHandler, HandlerCapabilities,
    };
    use crate::graph::StaticGraph;
    use serde_json::json;
    use std::sync::Arc;

    fn graph() -> StaticGraph {
        let node = |id: &str, datatype: &str, config: Value| {
            json!({"nodeid": id, "alias": id, "name": id, "datatype": datatype,
                   "graph_id": "g", "nodegroup_id": "ng", "config": config})
        };
        serde_json::from_value(json!({
            "graphid": "g",
            "name": {"en": "G"},
            "root": {"nodeid": "root", "name": "Root", "datatype": "semantic", "graph_id": "g"},
            "nodes": [
                {"nodeid": "root", "name": "Root", "datatype": "semantic", "graph_id": "g"},
                node("place", "resource-instance", json!({})),
                node("people", "resource-instance-list", json!({})),
                node("kind", "concept", json!({"rdmCollection": "terms"})),
                node("styled", "styled-map", json!({})),
                node("text", "linked-text", json!({})),
                node("term", "term", json!({})),
            ],
            "edges": [],
            "nodegroups": [{"nodegroupid": "ng", "cardinality": "n"}],
        }))
        .unwrap()
    }

    fn tile(id: Option<&str>, data: Value) -> StaticTile {
        serde_json::from_value(json!({
            "tileid": id, "nodegroup_id": "ng", "resourceinstance_id": "r", "data": data,
        }))
        .unwrap()
    }

    /// Holds one related resource, "known".
    struct Held;
    impl ResourceLookup for Held {
        fn related_entry(&self, id: &str) -> Option<RelatedResourceEntry> {
            (id == "known").then(|| RelatedResourceEntry {
                datatype: "resource-instance".into(),
                id: id.into(),
                resource_type: "Place".into(),
                graph_id: "places".into(),
                title: Some("Known".into()),
                descriptors: None,
                meta: None,
            })
        }
    }

    /// A map datatype keying its style in tile data: its entries are the
    /// style's configuration, once per style. A style "bad" fails it.
    struct StyledMap;
    impl ExtensionTypeHandler for StyledMap {
        fn capabilities(&self) -> HandlerCapabilities {
            HandlerCapabilities::default()
        }
        fn cache_entries(
            &self,
            tile_data: &Value,
            _config: Option<&Value>,
            _lookups: &CacheLookups,
        ) -> Result<Option<ExtensionEntries>, ExtensionError> {
            let style = tile_data["styleId"].as_str().unwrap();
            if style == "bad" {
                return Err(ExtensionError::new("no style 'bad'"));
            }
            let entries = BTreeMap::from([(style.to_string(), json!({"basemap": "osm"}))]);
            Ok(Some(BTreeMap::from([("geo.styles".to_string(), entries)])))
        }
    }

    /// A linked-text datatype with no entries of its own: its index spec
    /// names the resources it links to.
    struct LinkedText;
    impl ExtensionTypeHandler for LinkedText {
        fn capabilities(&self) -> HandlerCapabilities {
            HandlerCapabilities {
                can_index: true,
                ..Default::default()
            }
        }
        fn index_spec(
            &self,
            tile_data: &Value,
            _config: Option<&Value>,
        ) -> Result<Option<crate::IndexSpec>, ExtensionError> {
            Ok(Some(crate::IndexSpec {
                class: crate::IndexClass::Link,
                keys: serde_json::from_value(tile_data["links"].clone()).unwrap(),
            }))
        }
    }

    /// A list datatype storing concept ids, in collection "terms".
    struct Term;
    impl ExtensionTypeHandler for Term {
        fn capabilities(&self) -> HandlerCapabilities {
            HandlerCapabilities {
                can_index: true,
                ..Default::default()
            }
        }
        fn index_spec(
            &self,
            tile_data: &Value,
            _config: Option<&Value>,
        ) -> Result<Option<crate::IndexSpec>, ExtensionError> {
            Ok(Some(crate::IndexSpec {
                class: crate::IndexClass::ConceptHierarchical {
                    collection: Some("terms".into()),
                },
                keys: serde_json::from_value(tile_data.clone()).unwrap(),
            }))
        }
    }

    fn terms() -> RdmCache {
        let terms = RdmCollection::from_concepts_json(
            "terms".to_string(),
            r#"[{"id":"c-mill","pref_label":{"en":{"id":"v-mill","value":"Mill"}}},
                {"id":"c-kiln","pref_label":{"en":{"id":"v-kiln","value":"Kiln"}}},
                {"id":"c-unused","pref_label":{"en":{"id":"v-unused","value":"Unused"}}}]"#,
        )
        .unwrap();
        let mut cache = RdmCache::new();
        cache.add_collection(terms);
        cache
    }

    fn build(tiles: &[StaticTile]) -> ValueCacheBuild {
        let mut registry = ExtensionTypeRegistry::new();
        registry.register("styled-map", Arc::new(StyledMap));
        registry.register("linked-text", Arc::new(LinkedText));
        registry.register("term", Arc::new(Term));
        let rdm = terms();
        let concepts = ConceptSources::new(Some(&rdm), None);
        build_value_cache("r", tiles, &graph(), &Held, &concepts, Some(&registry))
    }

    #[test]
    fn each_related_resource_and_concept_is_kept_once() {
        let built = build(&[
            tile(
                Some("t1"),
                json!({"place": [{"resourceId": "known"}], "kind": "v-mill"}),
            ),
            tile(
                None,
                json!({"people": [{"resourceId": "known"}, {"resourceId": "elsewhere"}],
                       "kind": "v-mill"}),
            ),
        ]);
        assert_eq!(built.cache.resources.keys().collect::<Vec<_>>(), ["known"]);
        assert_eq!(
            built.cache.resources["known"].title.as_deref(),
            Some("Known")
        );
        let terms = &built.cache.concepts["terms"];
        assert_eq!(terms.get_concept_ids(), ["c-mill"]);
        let unknown: Vec<(&str, &str)> = built
            .unknown_references
            .iter()
            .map(|u| (u.node_id.as_str(), u.referenced_id.as_str()))
            .collect();
        assert_eq!(unknown, [("people", "elsewhere")]);
    }

    #[test]
    fn an_extension_keys_its_entries_once_per_key() {
        let built = build(&[
            tile(Some("t1"), json!({"styled": {"styleId": "s1"}})),
            tile(Some("t2"), json!({"styled": {"styleId": "s1"}})),
        ]);
        assert_eq!(
            serde_json::to_value(&built.cache.extensions).unwrap(),
            json!({"geo.styles": {"s1": {"basemap": "osm"}}})
        );
        assert!(built.warnings.is_empty());
    }

    #[test]
    fn a_failing_extension_is_a_warning_and_no_entries() {
        let built = build(&[tile(Some("t"), json!({"styled": {"styleId": "bad"}}))]);
        assert!(built.cache.extensions.is_empty());
        assert_eq!(built.warnings.len(), 1);
        assert!(
            built.warnings[0].contains("no style 'bad'"),
            "{:?}",
            built.warnings
        );
    }

    #[test]
    fn an_extension_indexing_links_has_its_resources_cached() {
        let built = build(&[tile(
            Some("t"),
            json!({"text": {"en": "See [[known]], [[elsewhere]]", "links": ["known", "elsewhere"]}}),
        )]);
        assert_eq!(built.cache.resources.keys().collect::<Vec<_>>(), ["known"]);
        assert_eq!(built.unknown_references[0].referenced_id, "elsewhere");
    }

    #[test]
    fn an_extension_indexing_concepts_has_them_cached() {
        let built = build(&[tile(Some("t"), json!({"term": ["c-kiln", "c-missing"]}))]);
        assert_eq!(built.cache.concepts["terms"].get_concept_ids(), ["c-kiln"]);
    }

    #[test]
    fn absorbing_keeps_or_replaces_by_key() {
        let entry = |title: &str| RelatedResourceEntry {
            title: Some(title.into()),
            ..Held.related_entry("known").unwrap()
        };
        let mut held = ValueCache::default();
        held.resources.insert("known".into(), entry("Old"));
        held.extensions
            .entry("s".into())
            .or_default()
            .insert("other".into(), json!(1));
        let mut newer = ValueCache::default();
        newer.resources.insert("known".into(), entry("New"));

        let mut kept = held.clone();
        kept.absorb(newer.clone(), false);
        assert_eq!(kept.resources["known"].title.as_deref(), Some("Old"));
        held.absorb(newer, true);
        assert_eq!(held.resources["known"].title.as_deref(), Some("New"));
        assert_eq!(held.extensions["s"]["other"], json!(1));
    }

    #[test]
    fn a_cache_of_another_shape_reads_as_empty() {
        let old = json!({"tile-1": {"node-1": {"datatype": "resource-instance", "id": "x"}}});
        assert!(ValueCache::of(Some(&old)).is_empty());
    }
}
