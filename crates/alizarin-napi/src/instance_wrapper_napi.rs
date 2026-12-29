/// NAPI bindings for ResourceInstanceWrapperCore
///
/// Provides the same public interface as WASMResourceInstanceWrapper so that
/// the TypeScript ViewModel layer (ResourceInstanceWrapper / PseudoValue / PseudoList)
/// can work with either backend.
use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;

use napi::bindgen_prelude::*;
use napi_derive::napi;

use alizarin_core::extension_type_registry::ExtensionTypeRegistry;
use alizarin_core::graph::{StaticGraph, StaticResource, StaticTile};
use alizarin_core::instance_wrapper_core::ModelAccess;
use alizarin_core::instance_wrapper_core::{
    ResourceInstanceWrapperCore, SemanticChildError, SemanticChildResult,
};
use alizarin_core::node_config::NodeConfigManager;
use alizarin_core::permissions::PermissionRule;
use alizarin_core::pseudo_value_core::{PseudoListCore, PseudoValueCore, VisitorContext};
use alizarin_core::rdm_cache::RdmCache;
use alizarin_core::renderers::{render_resource, RenderFormat, RenderRequest};
use alizarin_core::type_serialization::{SerializationContext, SerializationOptions};
use alizarin_core::GraphModelAccess;

// =============================================================================
// Helpers
// =============================================================================

fn ext_registry() -> ExtensionTypeRegistry {
    crate::extension_registry()
}

/// What a render resolves through besides core's global RDM cache (as on
/// WASM and Python): the node configs and the resource registry.
struct Render<'a> {
    node_config_manager: &'a NapiNodeConfigManager,
    resource_registry: Option<&'a crate::RegistryHandle>,
}

fn sc_err(e: SemanticChildError) -> napi::Error {
    napi::Error::from_reason(e.to_string())
}

fn to_json<T: serde::Serialize + ?Sized>(value: &T) -> Result<serde_json::Value> {
    serde_json::to_value(value).map_err(|e| napi::Error::from_reason(e.to_string()))
}

fn to_json_opt<T: serde::Serialize>(value: Option<&T>) -> Result<Option<crate::js::Value>> {
    value.map(|v| to_json(v).map(crate::js::Value)).transpose()
}

/// Labels (strings or `{language: label}` objects) as core's `RdmLabel`s.
fn rdm_labels(labels: crate::JsonArg) -> Result<Vec<alizarin_core::RdmLabel>> {
    serde_json::from_value(labels.0).map_err(|_| {
        napi::Error::from_reason("labels must be strings or objects of {language: label}")
    })
}

/// A nested label structure, from its JSON text so its key order holds.
fn nested_labels(structure: crate::JsonText) -> Result<alizarin_core::NestedLabels> {
    alizarin_core::NestedLabels::from_json(&structure.0).map_err(napi::Error::from_reason)
}

/// The resolvers and language a display-mode card serialization uses.
struct CardDisplay<'a> {
    rdm: &'a RdmCache,
    ncm: &'a NodeConfigManager,
    registry: Option<&'a alizarin_core::StaticResourceRegistry>,
    language: String,
}

// =============================================================================
// NapiRdmCache
// =============================================================================

#[napi]
pub struct NapiRdmCache {
    pub(crate) inner: RdmCache,
}

impl NapiRdmCache {
    /// Crate-internal accessor (field not directly accessible through #[napi] macro).
    pub(crate) fn inner(&self) -> &RdmCache {
        &self.inner
    }
}

#[napi]
impl NapiRdmCache {
    #[napi(constructor)]
    pub fn new() -> Self {
        NapiRdmCache {
            inner: RdmCache::new(),
        }
    }

    /// Add the SKOS collections in `jsonStr` (an array, or one): core's, as
    /// WASM's and Python's: the fields they could not read.
    #[napi]
    pub fn load_from_skos_json(&mut self, json_str: String) -> Result<Vec<String>> {
        self.load_collection_json(json_str)
    }

    /// Add the SKOS collection in `jsonStr` (one, or an array): core's, as
    /// WASM's and Python's: the fields it could not read, as
    /// `concept <id>: <field>`.
    #[napi]
    pub fn load_collection_json(&mut self, json_str: String) -> Result<Vec<String>> {
        self.inner
            .load_skos_json(&json_str)
            .map_err(napi::Error::from_reason)
    }

    // Collections and editing: core's, as WASM's and Python's.

    /// Add (merging into any of the same id) a collection as `getCollection`
    /// gives it: `{id, name, concepts}`.
    #[napi]
    pub fn add_collection(
        &mut self,
        #[napi(ts_arg_type = "any")] collection: crate::JsonArg,
    ) -> Result<()> {
        let collection: alizarin_core::RdmCollection = serde_json::from_value(collection.0)
            .map_err(|e| napi::Error::from_reason(format!("Invalid collection: {e}")))?;
        self.inner.add_collection(collection);
        Ok(())
    }

    /// A collection as core serialises it, `{id, name, concepts}`, or null.
    #[napi]
    pub fn get_collection(&self, collection_id: String) -> Result<Option<crate::js::Value>> {
        to_json_opt(self.inner.get_collection(&collection_id))
    }

    /// Remove a collection, as `removeCollection` without its result.
    #[napi]
    pub fn clear_collection(&mut self, collection_id: String) {
        self.inner.remove_collection(&collection_id);
    }

    /// Whether a concept is in a collection.
    #[napi]
    pub fn validate_concept(&self, collection_id: String, concept_id: String) -> bool {
        self.inner.validate_concept(&collection_id, &concept_id)
    }

    /// The one concept with label `label` in a collection, or null if none or
    /// several.
    #[napi]
    pub fn lookup_by_label(
        &self,
        collection_id: String,
        label: String,
    ) -> Result<Option<crate::js::Value>> {
        to_json_opt(self.inner.lookup_by_label(&collection_id, &label))
    }

    /// Every concept with label `label` in a collection.
    #[napi]
    pub fn lookup_all_by_label(
        &self,
        collection_id: String,
        label: String,
    ) -> Result<crate::js::Value> {
        to_json(&self.inner.lookup_all_by_label(&collection_id, &label)).map(crate::js::Value)
    }

    /// Every concept matching `query` in any collection, as `[collectionId,
    /// concept]` pairs.
    #[napi]
    pub fn search_all(&self, query: String, language: Option<String>) -> Result<crate::js::Value> {
        to_json(&self.inner.search_all_owned(&query, language.as_deref())).map(crate::js::Value)
    }

    /// Add `labels` (strings or `{language: label}` objects) to a collection as
    /// top-level concepts, skipping those already there: how many were added.
    #[napi]
    pub fn update_collection(
        &mut self,
        collection_id: String,
        #[napi(ts_arg_type = "Array<string | Record<string, string>>")] labels: crate::JsonArg,
    ) -> Result<u32> {
        self.inner
            .update_collection(&collection_id, &rdm_labels(labels)?)
            .map(|n| n as u32)
            .map_err(napi::Error::from_reason)
    }

    /// Add a nested `{label: null | {child: …}}` structure to a collection, in
    /// its key order, skipping labels already there: how many were added.
    #[napi]
    pub fn update_collection_nested(
        &mut self,
        collection_id: String,
        #[napi(ts_arg_type = "Record<string, any>")] structure: crate::JsonText,
    ) -> Result<u32> {
        self.inner
            .update_collection_nested(&collection_id, &nested_labels(structure)?)
            .map(|n| n as u32)
            .map_err(napi::Error::from_reason)
    }

    #[napi(getter)]
    pub fn collection_count(&self) -> u32 {
        self.inner.len() as u32
    }

    /// Check if a collection is already in the cache.
    #[napi]
    pub fn has_collection(&self, collection_id: String) -> bool {
        self.inner.has_collection(&collection_id)
    }

    /// Add a collection from a JSON string of concepts.
    #[napi]
    pub fn add_collection_from_json(
        &mut self,
        collection_id: String,
        concepts_json: String,
    ) -> Result<()> {
        self.inner
            .add_collection_from_json(&collection_id, &concepts_json)
            .map_err(|e| napi::Error::from_reason(format!("Failed to add collection: {e}")))
    }

    /// Get the parent concept ID for a concept within a collection.
    #[napi]
    pub fn get_parent_id(&self, collection_id: String, concept_id: String) -> Option<String> {
        self.inner.get_parent_id(&collection_id, &concept_id)
    }

    /// Remove a collection from the cache.
    #[napi]
    pub fn remove_collection(&mut self, collection_id: String) -> bool {
        self.inner.remove_collection(&collection_id)
    }

    /// Clear all collections from the cache.
    #[napi]
    pub fn clear(&mut self) {
        self.inner.clear();
    }

    /// The free `treeToTiles` (same arguments), its concept values resolving
    /// against this cache first.
    #[napi]
    #[allow(clippy::too_many_arguments)]
    pub fn tree_to_tiles(
        &self,
        tree_json: String,
        graph_id: String,
        resource_id: Option<String>,
        id_key: Option<String>,
        from_camel: Option<bool>,
        strict: Option<bool>,
        random_ids: Option<bool>,
        scopes: Option<String>,
        tile_namespace: Option<String>,
    ) -> Result<crate::JsonOut> {
        crate::tree_to_tiles_against(
            Some(&self.inner),
            &tree_json,
            &graph_id,
            resource_id,
            id_key,
            from_camel,
            strict,
            random_ids,
            scopes,
            tile_namespace,
        )
    }

    /// The free `batchTreesToTiles` (same arguments), its concept values
    /// resolving against this cache first.
    #[napi]
    #[allow(clippy::too_many_arguments)]
    pub fn batch_trees_to_tiles(
        &self,
        trees_json: String,
        graph_id: String,
        id_keys: Option<Vec<String>>,
        from_camel: Option<bool>,
        strict: Option<bool>,
        random_ids: Option<bool>,
        resolve_markers: Option<bool>,
        scopes: Option<String>,
        skip_extensions: Option<bool>,
        tile_namespace: Option<String>,
    ) -> Result<crate::JsonOut> {
        crate::batch_trees_to_tiles_against(
            Some(&self.inner),
            &trees_json,
            &graph_id,
            id_keys,
            from_camel,
            strict,
            random_ids,
            resolve_markers,
            scopes,
            skip_extensions,
            tile_namespace,
        )
    }

    /// Business data's concept values (JSON) checked against this cache, else
    /// the global one, each in its node's collection on registered graph
    /// `graphId`: the free `validateConceptValues`, with this cache first.
    #[napi]
    pub fn validate_concept_values(
        &self,
        resources_json: String,
        graph_id: String,
    ) -> Result<crate::js::Value> {
        crate::validate_concept_values_against(&resources_json, &graph_id, Some(&self.inner))
            .map(crate::js::Value)
    }

    // As WASM's WasmRdmCache and Python's RustRdmCache: lookups, all core's.

    /// Every loaded collection's id.
    #[napi]
    pub fn get_collection_ids(&self) -> Vec<String> {
        self.inner.get_collection_ids()
    }

    /// A concept's label in a language, if any.
    #[napi]
    pub fn lookup_label(
        &self,
        collection_id: String,
        concept_id: String,
        language: String,
    ) -> Option<String> {
        self.inner
            .lookup_label(&collection_id, &concept_id, &language)
    }

    /// A concept as JSON, if any.
    #[napi]
    pub fn lookup_concept(
        &self,
        collection_id: String,
        concept_id: String,
    ) -> Result<Option<crate::js::Value>> {
        self.inner
            .lookup_concept(&collection_id, &concept_id)
            .map(|v| serde_json::to_value(v).map(crate::js::Value))
            .transpose()
            .map_err(|e| napi::Error::from_reason(e.to_string()))
    }

    /// A label value by its value id: `{id, value, conceptId, language}`.
    #[napi]
    pub fn lookup_value(
        &self,
        collection_id: String,
        value_id: String,
    ) -> Result<Option<crate::js::Value>> {
        self.inner
            .lookup_value_info(&collection_id, &value_id)
            .map(|v| serde_json::to_value(v).map(crate::js::Value))
            .transpose()
            .map_err(|e| napi::Error::from_reason(e.to_string()))
    }

    /// The concept a value id belongs to, if any.
    #[napi]
    pub fn get_concept_id_for_value(
        &self,
        collection_id: String,
        value_id: String,
    ) -> Option<String> {
        self.inner
            .get_concept_id_for_value(&collection_id, &value_id)
            .map(|s| s.to_string())
    }

    /// Whether a value id is in a collection.
    #[napi]
    pub fn validate_value(&self, collection_id: String, value_id: String) -> bool {
        self.inner.validate_value(&collection_id, &value_id)
    }

    /// Add the collections in SKOS RDF/XML: their ids.
    #[napi]
    pub fn add_collections_from_skos_xml(
        &mut self,
        xml_content: String,
        base_uri: String,
    ) -> Result<Vec<String>> {
        let collections = alizarin_core::skos::parse_skos_to_collections(&xml_content, &base_uri)
            .map_err(napi::Error::from_reason)?;
        Ok(self.inner.add_from_skos_collections(&collections))
    }
}

// =============================================================================
// Global RDM cache: core's, as WASM's and Python's. Tree conversion resolves
// concept labels against it.
// =============================================================================

/// Set the global RDM cache to a copy of `cache`.
#[napi]
pub fn set_global_rdm_cache(cache: &NapiRdmCache) {
    alizarin_core::set_global_rdm_cache(cache.inner.clone());
}

/// Whether a global RDM cache is set.
#[napi]
pub fn has_global_rdm_cache() -> bool {
    alizarin_core::has_global_rdm_cache()
}

/// Clear the global RDM cache.
#[napi]
pub fn clear_global_rdm_cache() {
    alizarin_core::clear_global_rdm_cache();
}

/// Value `value_id` of collection `collection_id` as loaded value caches
/// (`__cache`) hold it, `{id, value, conceptId, language}`, or null: not
/// cached, which is not "not in the collection".
#[napi]
pub fn cached_concept_value(collection_id: String, value_id: String) -> Result<crate::js::Value> {
    serde_json::to_value(alizarin_core::value_cache::cached_concept_value(
        &collection_id,
        &value_id,
    ))
    .map_err(|e| napi::Error::from_reason(format!("Failed to serialize result: {e}")))
    .map(crate::js::Value)
}

/// Entry `key` of extension store `store` as loaded value caches hold it
/// (what a handler's `cache_entries` gave for that key), or null.
#[napi]
pub fn extension_cache_entry(store: String, key: String) -> crate::js::Value {
    crate::js::Value(
        alizarin_core::value_cache::extension_cache_entry(&store, &key)
            .unwrap_or(serde_json::Value::Null),
    )
}

/// Forget the concepts and extension entries value caches loaded.
#[napi]
pub fn clear_loaded_value_caches() {
    alizarin_core::value_cache::clear_loaded_value_caches();
}

/// Add SKOS XML collections to the global RDM cache: their ids.
#[napi]
pub fn add_to_global_rdm_cache_from_skos_xml(
    xml_content: String,
    base_uri: String,
) -> Result<Vec<String>> {
    alizarin_core::add_to_global_rdm_cache_from_skos_xml(&xml_content, &base_uri)
        .map_err(napi::Error::from_reason)
}

/// Add a collection (`{id, name, concepts}`, as a cache's `addCollection`
/// takes it) to the global RDM cache.
#[napi]
pub fn add_collection_to_global_rdm_cache(
    #[napi(ts_arg_type = "any")] collection: crate::JsonArg,
) -> Result<()> {
    let collection: alizarin_core::RdmCollection = serde_json::from_value(collection.0)
        .map_err(|e| napi::Error::from_reason(format!("Invalid collection: {e}")))?;
    alizarin_core::add_collection_to_global_rdm_cache(collection);
    Ok(())
}

/// Remove a collection from the global RDM cache: whether it was there.
#[napi]
pub fn remove_from_global_rdm_cache(collection_id: String) -> bool {
    alizarin_core::remove_from_global_rdm_cache(&collection_id)
}

/// A concept's label in the global RDM cache, if any.
#[napi]
pub fn global_rdm_lookup_label(
    collection_id: String,
    concept_id: String,
    language: String,
) -> Option<String> {
    alizarin_core::global_rdm_lookup_label(&collection_id, &concept_id, &language)
}

/// Whether the global RDM cache has a collection.
#[napi]
pub fn global_rdm_has_collection(collection_id: String) -> bool {
    alizarin_core::global_rdm_has_collection(&collection_id)
}

/// A concept's parent in the global RDM cache, if any.
#[napi]
pub fn global_rdm_get_parent_id(collection_id: String, concept_id: String) -> Option<String> {
    alizarin_core::global_rdm_get_parent_id(&collection_id, &concept_id)
}

/// The global RDM cache's collection ids.
#[napi]
pub fn global_rdm_get_collection_ids() -> Vec<String> {
    alizarin_core::global_rdm_get_collection_ids()
}

// Global-cache reads and editing: core's, as WASM's and Python's.

/// A copy of the global RDM cache, or null if none is set.
#[napi]
pub fn get_global_rdm_cache() -> Option<NapiRdmCache> {
    alizarin_core::get_global_rdm_cache().map(|inner| NapiRdmCache { inner })
}

/// Value `valueId` of a collection in the global RDM cache, as
/// `{id, value, conceptId, language}`, or null.
#[napi]
pub fn global_rdm_lookup_value(
    collection_id: String,
    value_id: String,
) -> Result<Option<crate::js::Value>> {
    to_json_opt(alizarin_core::global_rdm_lookup_value(&collection_id, &value_id).as_ref())
}

/// A concept's preferred label in `language` (else English, else its first)
/// in the global RDM cache, as `{id, value, conceptId, language}`, or null.
#[napi]
pub fn global_rdm_concept_pref_label(
    collection_id: String,
    concept_id: String,
    language: String,
) -> Result<Option<crate::js::Value>> {
    to_json_opt(
        alizarin_core::global_rdm_concept_pref_label(&collection_id, &concept_id, &language)
            .as_ref(),
    )
}

/// Add the SKOS collections in `jsonContent` (one or an array) to the global
/// RDM cache: their ids.
#[napi]
pub fn add_to_global_rdm_cache_from_skos_json(json_content: String) -> Result<Vec<String>> {
    alizarin_core::add_to_global_rdm_cache_from_skos_json(&json_content)
        .map_err(napi::Error::from_reason)
}

/// Fold `sourceIds` into collection `targetId` in the global RDM cache,
/// removing the other sources: how many were removed.
#[napi]
pub fn compose_collections_in_global_rdm_cache(
    target_id: String,
    source_ids: Vec<String>,
    target_name: Option<String>,
) -> u32 {
    alizarin_core::compose_collections_in_global_rdm_cache(&target_id, target_name, &source_ids)
        as u32
}

/// The compositions in a CSV (`target`, `sources`, `name`) applied to the
/// global RDM cache: each composed target's id.
#[napi]
pub fn compose_collections_from_csv_in_global_rdm_cache(csv_text: String) -> Result<Vec<String>> {
    alizarin_core::compose_collections_from_csv_in_global_rdm_cache(&csv_text)
        .map_err(napi::Error::from_reason)
}

/// `updateCollection` on the global RDM cache's collection.
#[napi]
pub fn update_collection_in_global_rdm_cache(
    collection_id: String,
    #[napi(ts_arg_type = "Array<string | Record<string, string>>")] labels: crate::JsonArg,
) -> Result<u32> {
    alizarin_core::update_collection_in_global_rdm_cache(&collection_id, &rdm_labels(labels)?)
        .map(|n| n as u32)
        .map_err(napi::Error::from_reason)
}

/// `updateCollectionNested` on the global RDM cache's collection.
#[napi]
pub fn update_collection_nested_in_global_rdm_cache(
    collection_id: String,
    #[napi(ts_arg_type = "Record<string, any>")] structure: crate::JsonText,
) -> Result<u32> {
    alizarin_core::update_collection_nested_in_global_rdm_cache(
        &collection_id,
        &nested_labels(structure)?,
    )
    .map(|n| n as u32)
    .map_err(napi::Error::from_reason)
}

// =============================================================================
// NapiNodeConfigManager
// =============================================================================

#[napi]
pub struct NapiNodeConfigManager {
    inner: NodeConfigManager,
}

#[napi]
impl NapiNodeConfigManager {
    #[napi(constructor)]
    pub fn new() -> Self {
        NapiNodeConfigManager {
            inner: NodeConfigManager::new(),
        }
    }

    /// Build node configs from a graph JSON string.
    #[napi]
    pub fn build_from_graph_json(&mut self, graph_json: String) -> Result<()> {
        self.inner
            .from_graph_json(&graph_json)
            .map_err(napi::Error::from_reason)
    }

    /// Build node configs from a GraphHandle.
    #[napi]
    pub fn build_from_graph(&mut self, graph: &crate::GraphHandle) -> Result<()> {
        self.inner.build_from_graph(graph.inner_ref());
        Ok(())
    }

    /// Build node configs from a registered graph, plain or layered (every
    /// layer's nodes), by its id. As WASM's.
    #[napi(js_name = "loadRegisteredGraph")]
    pub fn load_registered_graph(&mut self, graph_id: String) -> Result<()> {
        self.inner
            .build_from_registered(&graph_id)
            .map_err(napi::Error::from_reason)
    }

    // The readers below mirror `WasmNodeConfigManager` name for name, so the
    // shared TypeScript `NodeConfigManager` works on both backends.

    /// Boolean config for a node, or null.
    #[napi(js_name = "getBoolean")]
    pub fn get_boolean(
        &self,
        nodeid: String,
    ) -> Option<crate::node_config_napi::NapiNodeConfigBoolean> {
        self.inner.get_boolean(&nodeid).map(Into::into)
    }

    /// Concept config for a node, or null.
    #[napi(js_name = "getConcept")]
    pub fn get_concept(
        &self,
        nodeid: String,
    ) -> Option<crate::node_config_napi::NapiNodeConfigConcept> {
        self.inner.get_concept(&nodeid).map(Into::into)
    }

    /// An extension datatype's node config, as its registered handler supplies
    /// it (a plain object; its shape is the extension's), or null if the node
    /// has none or no handler for its datatype is registered.
    #[napi(js_name = "getExtensionConfig")]
    pub fn get_extension_config(&self, nodeid: String) -> Option<crate::js::Value> {
        let registry = alizarin_core::build_extension_registry_from_registered();
        self.inner
            .get_extension_config(&nodeid, Some(&registry))
            .map(crate::js::Value)
    }

    /// Domain config for a node, or null.
    #[napi(js_name = "getDomain")]
    pub fn get_domain(
        &self,
        nodeid: String,
    ) -> Option<crate::node_config_napi::NapiNodeConfigDomain> {
        self.inner.get_domain(&nodeid).map(Into::into)
    }

    /// A domain value by id, or null.
    #[napi(js_name = "lookupDomainValue")]
    pub fn lookup_domain_value(
        &self,
        nodeid: String,
        value_id: String,
    ) -> Option<crate::node_config_napi::NapiStaticDomainValue> {
        self.inner
            .lookup_domain_value(&nodeid, &value_id)
            .map(Into::into)
    }

    /// Whether a node has config.
    #[napi(js_name = "hasConfig")]
    pub fn has_config(&self, nodeid: String) -> bool {
        self.inner.has_config(&nodeid)
    }

    /// The config type for a node, or null.
    #[napi(js_name = "getConfigType")]
    pub fn get_config_type(&self, nodeid: String) -> Option<String> {
        self.inner.get_config_type(&nodeid).map(str::to_string)
    }

    /// Clear all cached configs.
    #[napi]
    pub fn clear(&mut self) {
        self.inner.clear();
    }

    /// Number of cached configs.
    #[napi(getter)]
    pub fn length(&self) -> u32 {
        self.inner.len() as u32
    }
}

// =============================================================================
// TileHandle — Rust-owned tile; js/backend.ts gives it a write-through
// `data` Map, as WASM's StaticTile
// =============================================================================

#[napi]
pub struct TileHandle {
    tileid: Option<String>,
    nodegroup_id: String,
    sortorder: Option<i32>,
    resourceinstance_id: String,
    parenttile_id: Option<String>,
    provisionaledits: Option<Vec<serde_json::Value>>,
    data: BTreeMap<String, serde_json::Value>,
}

#[napi]
impl TileHandle {
    #[napi(constructor)]
    pub fn new(
        nodegroup_id: String,
        tileid: Option<String>,
        sortorder: Option<i32>,
        resourceinstance_id: Option<String>,
        parenttile_id: Option<String>,
        #[napi(ts_arg_type = "any[] | null")] provisionaledits: Option<crate::JsonArg>,
    ) -> Self {
        TileHandle {
            tileid,
            nodegroup_id,
            sortorder,
            resourceinstance_id: resourceinstance_id.unwrap_or_default(),
            parenttile_id,
            provisionaledits: match provisionaledits {
                Some(crate::JsonArg(serde_json::Value::Array(edits))) => Some(edits),
                _ => None,
            },
            data: BTreeMap::new(),
        }
    }

    /// A copy of the tile's data, keys sorted. js/backend.ts builds the
    /// write-through `tile.data` Map from it, as from WASM's copy.
    #[napi(getter)]
    pub fn data(&self) -> crate::JsonOut {
        crate::JsonOut(serde_json::to_value(&self.data).unwrap_or(serde_json::Value::Null))
    }

    /// Replace the tile's data with an object's entries (js/backend.ts passes
    /// a Map as one). Anything else is ignored, as by WASM's setter.
    #[napi(setter)]
    pub fn set_data(&mut self, #[napi(ts_arg_type = "any")] value: crate::JsonArg) {
        if let serde_json::Value::Object(entries) = value.0 {
            self.data = entries.into_iter().collect();
        }
    }

    /// Set one entry of the tile's data, as WASM's `setDataEntry`.
    #[napi(js_name = "setDataEntry")]
    pub fn set_data_entry(
        &mut self,
        key: String,
        #[napi(ts_arg_type = "any")] value: crate::JsonArg,
    ) {
        self.data.insert(key, value.0);
    }

    /// Remove one entry of the tile's data; true if it was there.
    #[napi(js_name = "deleteDataEntry")]
    pub fn delete_data_entry(&mut self, key: String) -> bool {
        self.data.remove(&key).is_some()
    }

    #[napi(getter)]
    pub fn tileid(&self) -> Option<String> {
        self.tileid.clone()
    }

    #[napi(setter)]
    pub fn set_tileid(&mut self, value: Option<String>) {
        self.tileid = value;
    }

    // Tile fields keep their snake_case names, as on WASM's StaticTile and in
    // the TS that reads them.
    #[napi(getter, js_name = "nodegroup_id")]
    pub fn nodegroup_id(&self) -> String {
        self.nodegroup_id.clone()
    }

    // Every field has a setter, as on WASM's tile handle.
    #[napi(setter, js_name = "nodegroup_id")]
    pub fn set_nodegroup_id(&mut self, value: String) {
        self.nodegroup_id = value;
    }

    #[napi(getter)]
    pub fn sortorder(&self) -> Option<i32> {
        self.sortorder
    }

    #[napi(setter)]
    pub fn set_sortorder(&mut self, value: Option<i32>) {
        self.sortorder = value;
    }

    #[napi(getter, js_name = "resourceinstance_id")]
    pub fn resourceinstance_id(&self) -> String {
        self.resourceinstance_id.clone()
    }

    #[napi(setter, js_name = "resourceinstance_id")]
    pub fn set_resourceinstance_id(&mut self, value: String) {
        self.resourceinstance_id = value;
    }

    #[napi(getter, js_name = "parenttile_id")]
    pub fn parenttile_id(&self) -> Option<String> {
        self.parenttile_id.clone()
    }

    #[napi(setter, js_name = "parenttile_id")]
    pub fn set_parenttile_id(&mut self, value: Option<String>) {
        self.parenttile_id = value;
    }

    #[napi(getter)]
    pub fn provisionaledits(&self) -> crate::js::Value {
        match &self.provisionaledits {
            Some(edits) => {
                crate::js::Value(serde_json::to_value(edits).unwrap_or(serde_json::Value::Null))
            }
            None => crate::js::Value(serde_json::Value::Null),
        }
    }

    /// A list of edits, or null (anything not a list) for none, as the
    /// constructor takes it.
    #[napi(setter)]
    pub fn set_provisionaledits(
        &mut self,
        #[napi(ts_arg_type = "any[] | null")] value: Option<crate::JsonArg>,
    ) {
        self.provisionaledits = match value {
            Some(crate::JsonArg(serde_json::Value::Array(edits))) => Some(edits),
            _ => None,
        };
    }

    /// Generate a tile ID if not already set.
    #[napi(js_name = "ensureId")]
    pub fn ensure_id(&mut self) -> String {
        if self.tileid.is_none() {
            self.tileid = Some(uuid::Uuid::new_v4().to_string());
        }
        self.tileid.clone().unwrap()
    }

    /// Core's serialisation, as WASM's tile uses, so empty fields follow the
    /// one rule (see `StaticTile` in core). Without it a tile stringified as `{}`.
    #[napi(js_name = "toJSON")]
    pub fn to_json(&self) -> crate::js::Value {
        crate::js::Value(
            serde_json::to_value(self.to_static_tile()).unwrap_or(serde_json::Value::Null),
        )
    }
}

impl TileHandle {
    /// Convert to core StaticTile for storage in PseudoValueCore.
    pub(crate) fn to_static_tile(&self) -> StaticTile {
        let data = self.data.clone();
        StaticTile {
            tileid: self.tileid.clone(),
            nodegroup_id: self.nodegroup_id.clone(),
            sortorder: self.sortorder,
            resourceinstance_id: self.resourceinstance_id.clone(),
            parenttile_id: self.parenttile_id.clone(),
            provisionaledits: self.provisionaledits.clone(),
            data,
        }
    }

    /// Create from a core StaticTile.
    pub(crate) fn from_static_tile(tile: &StaticTile) -> Self {
        TileHandle {
            tileid: tile.tileid.clone(),
            nodegroup_id: tile.nodegroup_id.clone(),
            sortorder: tile.sortorder,
            resourceinstance_id: tile.resourceinstance_id.clone(),
            parenttile_id: tile.parenttile_id.clone(),
            provisionaledits: tile.provisionaledits.clone(),
            data: tile.data.clone(),
        }
    }
}

// =============================================================================
// NapiPseudoValue
// =============================================================================

#[napi]
pub struct NapiPseudoValue {
    inner: PseudoValueCore,
}

#[napi]
impl NapiPseudoValue {
    // -- Node metadata getters --

    #[napi(getter)]
    pub fn node(&self) -> crate::js::Value {
        crate::js::Value(serde_json::to_value(&*self.inner.node).unwrap_or(serde_json::Value::Null))
    }

    #[napi(getter)]
    pub fn node_id(&self) -> Option<String> {
        Some(self.inner.node.nodeid.clone())
    }

    #[napi(getter)]
    pub fn node_alias(&self) -> Option<String> {
        self.inner.node.alias.clone()
    }

    #[napi(getter)]
    pub fn datatype(&self) -> String {
        self.inner.node.datatype.clone()
    }

    #[napi(getter)]
    pub fn nodegroup_id(&self) -> Option<String> {
        self.inner.node.nodegroup_id.clone()
    }

    #[napi(getter)]
    pub fn is_collector(&self) -> bool {
        self.inner.is_collector
    }

    #[napi(getter)]
    pub fn independent(&self) -> bool {
        self.inner.independent
    }

    // The node's own fields are on `node`, not repeated here.

    /// Core's structural flags, as on WASM and Python.
    #[napi(getter)]
    pub fn has_tile(&self) -> bool {
        self.inner.has_tile()
    }

    #[napi(getter)]
    pub fn is_inner(&self) -> bool {
        self.inner.is_inner
    }

    #[napi(getter)]
    pub fn is_outer(&self) -> bool {
        self.inner.is_outer()
    }

    #[napi(getter)]
    pub fn name(&self) -> crate::js::Value {
        crate::js::Value(
            serde_json::to_value(&self.inner.node.name).unwrap_or(serde_json::Value::Null),
        )
    }

    // -- Tile data getters --

    #[napi(getter)]
    pub fn tile_id(&self) -> Option<String> {
        self.inner.tile.as_ref().and_then(|t| t.tileid.clone())
    }

    #[napi(getter)]
    pub fn tile_data(&self) -> crate::js::Value {
        crate::js::Value(
            self.inner
                .tile_data
                .clone()
                .unwrap_or(serde_json::Value::Null),
        )
    }

    #[napi]
    pub fn is_iterable(&self) -> bool {
        alizarin_core::is_iterable_datatype(&self.inner.node.datatype)
    }

    /// Snapshot all properties in one call (avoids multiple N-API boundary crossings)
    #[napi]
    pub fn to_snapshot(&self) -> crate::js::Value {
        // Core's (its datatype an inner's "semantic"), as on WASM, with
        // NAPI's runtime state added.
        let mut map = self.inner.snapshot();
        map.insert("accessed".to_string(), serde_json::Value::Bool(false));
        map.insert(
            "valueLoaded".to_string(),
            serde_json::Value::Bool(self.inner.has_tile()),
        );
        crate::js::Value(serde_json::Value::Object(map))
    }

    /// Clear tile data
    #[napi]
    pub fn clear(&mut self) {
        self.inner.tile_data = None;
    }

    // -- Tile getter/setter (TileHandle, Rust-owned) --

    #[napi(getter, js_name = "tile")]
    pub fn get_tile(&self) -> Option<TileHandle> {
        self.inner
            .tile
            .as_ref()
            .map(|t| TileHandle::from_static_tile(t.as_ref()))
    }

    #[napi(setter, js_name = "tile")]
    pub fn set_tile(&mut self, tile: Option<&TileHandle>) {
        // Core's, keeping tileData in step, as on WASM.
        self.inner
            .set_tile(tile.map(|t| Arc::new(t.to_static_tile())));
    }

    // -- Inner (outer/inner pattern) --

    /// Get the inner PseudoValueCore wrapped as NapiPseudoValue.
    #[napi(getter)]
    pub fn inner(&self) -> Option<NapiPseudoValue> {
        self.inner
            .inner
            .as_ref()
            .map(|i| NapiPseudoValue { inner: *i.clone() })
    }
}

// =============================================================================
// NapiPseudoList
// =============================================================================

#[napi]
pub struct NapiPseudoList {
    inner: PseudoListCore,
}

#[napi]
impl NapiPseudoList {
    #[napi(getter)]
    pub fn node_alias(&self) -> String {
        self.inner.node_alias.clone()
    }

    #[napi(getter)]
    pub fn total_values(&self) -> u32 {
        self.inner.values.len() as u32
    }

    #[napi(getter)]
    pub fn is_loaded(&self) -> bool {
        self.inner.is_loaded
    }

    #[napi(getter)]
    pub fn is_single(&self) -> bool {
        self.inner.is_single
    }

    #[napi]
    pub fn is_iterable(&self) -> bool {
        !self.inner.is_single
    }

    #[napi]
    pub fn get_value(&self, value_index: u32) -> Option<NapiPseudoValue> {
        self.inner
            .values
            .get(value_index as usize)
            .map(|v| NapiPseudoValue { inner: v.clone() })
    }

    /// The values under a parent tile (null: at the root), core's
    /// `matching_entries`, as WASM's and Python's.
    #[napi]
    pub fn matching_entries(
        &self,
        parent_tile_id: Option<String>,
        nodegroup_id: Option<String>,
        parent_nodegroup_id: Option<String>,
    ) -> Vec<NapiPseudoValue> {
        use alizarin_core::pseudo_value_core::PseudoListLike;
        self.inner
            .matching_entries(
                None,
                parent_tile_id.as_ref(),
                nodegroup_id.as_ref(),
                parent_nodegroup_id.as_ref(),
            )
            .into_iter()
            .map(|v| NapiPseudoValue { inner: v.clone() })
            .collect()
    }

    #[napi]
    pub fn get_all_values(&self) -> Vec<NapiPseudoValue> {
        self.inner
            .values
            .iter()
            .map(|v| NapiPseudoValue { inner: v.clone() })
            .collect()
    }
}

// =============================================================================
// NapiPopulateResult
// =============================================================================

#[napi]
pub struct NapiPopulateResult {
    values: HashMap<String, PseudoListCore>,
    all_values_map: HashMap<String, Option<bool>>,
    all_nodegroups_map: HashMap<String, bool>,
}

#[napi]
impl NapiPopulateResult {
    #[napi]
    pub fn get_value_aliases(&self) -> Vec<String> {
        alizarin_core::sorted_serde::sorted_keys(self.values.keys())
    }

    #[napi]
    pub fn get_value(&self, alias: String) -> Option<NapiPseudoList> {
        self.values
            .get(&alias)
            .map(|l| NapiPseudoList { inner: l.clone() })
    }

    /// Every value list by alias, in one boundary crossing: an object of
    /// `NapiPseudoList`s, as WASM's `getAllValues` gives its PseudoLists.
    #[napi]
    pub fn get_all_values(&self) -> HashMap<String, NapiPseudoList> {
        self.values
            .iter()
            .map(|(alias, list)| {
                let list = NapiPseudoList {
                    inner: list.clone(),
                };
                (alias.clone(), list)
            })
            .collect()
    }

    #[napi(getter)]
    pub fn all_values_map(&self) -> crate::js::Value {
        crate::js::Value(
            serde_json::to_value(&self.all_values_map).unwrap_or(serde_json::Value::Null),
        )
    }

    #[napi(getter)]
    pub fn all_nodegroups_map(&self) -> crate::js::Value {
        crate::js::Value(
            serde_json::to_value(&self.all_nodegroups_map).unwrap_or(serde_json::Value::Null),
        )
    }
}

// =============================================================================
// NapiResourceInstanceWrapper
// =============================================================================

/// The shared model core holds for `graph_id`, registered by its model wrapper.
fn model_for(graph_id: &str) -> Result<Arc<GraphModelAccess>> {
    alizarin_core::get_model(graph_id).ok_or_else(|| {
        napi::Error::from_reason(format!(
            "No model registered for graph '{graph_id}'. Create its model wrapper first."
        ))
    })
}

/// A resource instance. It holds no model of its own: it looks up its graph's
/// shared model on each use, so it sees permission changes and prunes made
/// after it was created.
#[napi]
pub struct NapiResourceInstanceWrapper {
    inner: ResourceInstanceWrapperCore,
}

#[napi]
impl NapiResourceInstanceWrapper {
    // =========================================================================
    // Construction
    // =========================================================================

    /// Create a wrapper for a given graph (must be registered).
    ///
    /// If `resource_id` is provided, a minimal resource metadata is created so
    /// the tile-source fast path can look up tiles by resource.
    /// `graph_id` may be a model wrapper's `modelId`: the instance then uses
    /// that model; a graph id uses the graph's latest.
    #[napi(constructor)]
    pub fn new(graph_id: String, resource_id: Option<String>) -> Result<Self> {
        // Its model must be registered; the instance builds nothing.
        model_for(&graph_id)?;

        let mut core = ResourceInstanceWrapperCore::for_model(&graph_id);
        let graph_id = core.graph_id.clone();

        // Set minimal resource metadata so tile source can resolve this instance.
        if let Some(rid) = resource_id {
            use alizarin_core::graph::{StaticResourceDescriptors, StaticResourceMetadata};
            core.resource_instance = Some(StaticResourceMetadata {
                resourceinstanceid: rid,
                graph_id,
                name: String::new(),
                descriptors: StaticResourceDescriptors::default(),
                publication_id: None,
                principaluser_id: None,
                legacyid: None,
                graph_publication_id: None,
                createdtime: None,
                lastmodified: None,
                resource_instance_lifecycle_state_id: None,
                lifecycle_state_conflict: Vec::new(),
            });
        }

        Ok(NapiResourceInstanceWrapper { inner: core })
    }

    // =========================================================================
    // Tile loading
    // =========================================================================

    /// Load tiles from a JSON string (single-pass deserialization). Unless
    /// `assumeTilesComprehensiveForNodegroup` is false, they are the resource's
    /// complete set, so every nodegroup counts as loaded (as on WASM).
    #[napi]
    pub fn load_tiles(
        &mut self,
        tiles: String,
        assume_tiles_comprehensive_for_nodegroup: Option<bool>,
    ) -> Result<()> {
        let tiles: Vec<StaticTile> = serde_json::from_str(&tiles)
            .map_err(|e| napi::Error::from_reason(format!("Invalid tiles JSON: {e}")))?;
        let model = self.model()?;
        self.inner.load_permitted_tiles(tiles, &model);
        if assume_tiles_comprehensive_for_nodegroup.unwrap_or(true) {
            self.inner.mark_loaded_comprehensively(&model);
        }
        Ok(())
    }

    /// Load tiles from a `ResourceHandle` (read in Rust) or a resource's
    /// JSON text; comprehensive unless told otherwise, as `loadTiles`.
    #[napi]
    pub fn load_tiles_from_resource(
        &mut self,
        #[napi(ts_arg_type = "ResourceHandle | string")] resource: Either<
            ClassInstance<crate::static_resource_napi::ResourceHandle>,
            String,
        >,
        assume_tiles_comprehensive_for_nodegroup: Option<bool>,
    ) -> Result<()> {
        let resource: StaticResource = match resource {
            Either::A(handle) => handle.inner.clone(),
            Either::B(json) => serde_json::from_str(&json)
                .map_err(|e| napi::Error::from_reason(format!("Invalid resource JSON: {e}")))?,
        };
        let model = self.model()?;
        self.inner.load_resource(
            resource,
            &model,
            assume_tiles_comprehensive_for_nodegroup.unwrap_or(true),
        );
        Ok(())
    }

    /// Load tiles directly from a RegistryHandle by resource ID.
    /// This avoids the JS round-trip of serializing tiles to JS and back.
    #[napi]
    pub fn load_from_registry(
        &mut self,
        resource_id: String,
        registry: &crate::RegistryHandle,
        assume_tiles_comprehensive_for_nodegroup: Option<bool>,
    ) -> Result<bool> {
        let resource = match registry.inner.get_full(&resource_id) {
            Some(r) => r.clone(),
            None => return Ok(false),
        };
        let model = self.model()?;
        self.inner.load_resource(
            resource,
            &model,
            assume_tiles_comprehensive_for_nodegroup.unwrap_or(true),
        );
        Ok(true)
    }

    /// Append tiles incrementally (for lazy loading); comprehensive unless
    /// told otherwise, as WASM's `appendTiles` is.
    #[napi]
    pub fn append_tiles(
        &mut self,
        #[napi(ts_arg_type = "any")] tiles: crate::JsonArg,
        assume_tiles_comprehensive_for_nodegroup: Option<bool>,
    ) -> Result<()> {
        let tiles: Vec<StaticTile> = serde_json::from_value(tiles.0)
            .map_err(|e| napi::Error::from_reason(format!("Invalid tiles JSON: {e}")))?;
        let model = self.model()?;
        self.inner.merge_permitted_tiles(tiles, &model);
        if assume_tiles_comprehensive_for_nodegroup.unwrap_or(true) {
            self.inner.mark_loaded_comprehensively(&model);
        }
        Ok(())
    }

    /// Append the tiles a lazy fetch returned for `nodegroupId` (null: the
    /// whole resource), marking just that nodegroup loaded, even if it had no
    /// tiles. Core's, as WASM and Python use.
    #[napi]
    pub fn append_fetched_tiles(
        &mut self,
        #[napi(ts_arg_type = "any")] tiles: crate::JsonArg,
        nodegroup_id: Option<String>,
    ) -> Result<()> {
        let tiles: Vec<StaticTile> = serde_json::from_value(tiles.0)
            .map_err(|e| napi::Error::from_reason(format!("Invalid tiles JSON: {e}")))?;
        let model = self.model()?;
        self.inner
            .merge_fetched_tiles(tiles, nodegroup_id.as_deref(), &model);
        Ok(())
    }

    /// Export all tiles as a JSON string.
    /// Returns the wrapper's stored tiles as they now stand (edits committed by
    /// `applyEdits` included; on-load derived tiles left out).
    /// Returned as a string for fast boundary crossing — call JSON.parse() on the JS side.
    #[napi]
    pub fn export_tiles_json(&self) -> Result<String> {
        let tiles: Vec<&StaticTile> = self.inner.stored_tiles();
        serde_json::to_string(&tiles).map_err(|e| napi::Error::from_reason(e.to_string()))
    }

    /// Prune tiles to only keep those in permitted nodegroups.
    #[napi(js_name = "pruneResourceTiles")]
    pub fn prune_resource_tiles(&mut self) -> Result<()> {
        // Core's, as on WASM and Python: the tiles and their index entries.
        let model = self.model()?;
        self.inner
            .prune_to_permitted(&model)
            .map_err(napi::Error::from_reason)
    }

    #[napi]
    pub fn tiles_loaded(&self) -> bool {
        // Core's, as on WASM.
        self.inner.tiles_loaded()
    }

    #[napi]
    pub fn get_tile(&self, tile_id: String) -> Result<crate::js::Value> {
        let tile = self
            .inner
            .get_tile(&tile_id)
            .ok_or_else(|| napi::Error::from_reason(format!("Tile '{}' not found", tile_id)))?;
        serde_json::to_value(tile)
            .map_err(|e| napi::Error::from_reason(e.to_string()))
            .map(crate::js::Value)
    }

    // =========================================================================
    // Lazy loading state
    // =========================================================================

    #[napi]
    pub fn set_lazy(&mut self, lazy: bool) {
        self.inner.set_lazy(lazy);
    }

    /// Whether tiles arrive per nodegroup as lookups need them. Core's, as on
    /// WASM and Python.
    #[napi]
    pub fn is_lazy(&self) -> bool {
        self.inner.is_lazy()
    }

    #[napi]
    pub fn is_nodegroup_loaded(&self, nodegroup_id: String) -> bool {
        self.inner.is_nodegroup_loaded(&nodegroup_id)
    }

    #[napi]
    pub fn get_missing_nodegroups_for_children(&self, parent_node_id: String) -> Vec<String> {
        let Ok(model) = self.model() else {
            return Vec::new();
        };
        self.inner
            .missing_nodegroups_for_children(&parent_node_id, &*model, self.inner.is_lazy())
    }

    /// The nodegroups to fetch before `nodegroupId` can be read (in lazy mode;
    /// none otherwise): itself and, for an on-load Derive target, its unloaded
    /// sources. Core's, as on WASM and Python.
    #[napi]
    pub fn nodegroups_to_fetch(&self, nodegroup_id: String) -> Result<Vec<String>> {
        let model = self.model()?;
        Ok(self.inner.nodegroups_to_fetch(&nodegroup_id, &*model))
    }

    /// Throws if node `alias` can't be given a value here (unknown, semantic,
    /// derived, or a lazy nodegroup not loaded): what the ORM checks on
    /// assignment. Core's, as on WASM and Python.
    #[napi]
    pub fn check_editable(&self, alias: String) -> Result<()> {
        let model = self.model()?;
        self.inner
            .check_editable(&alias, &model)
            .map_err(napi::Error::from_reason)
    }

    /// Apply and commit a batch of edits as the ORM recorded them
    /// (`[{op: "set" | "add" | "remove", ...}]`), all or nothing, returning
    /// `{upserted, removed}`. Core's, as on WASM and Python.
    #[napi]
    pub fn apply_edits(
        &mut self,
        #[napi(ts_arg_type = "any")] ops: crate::JsonArg,
    ) -> Result<crate::js::Value> {
        let ops: Vec<alizarin_core::EditOp> = serde_json::from_value(ops.0)
            .map_err(|e| napi::Error::from_reason(format!("invalid edits: {e}")))?;
        let model = self.model()?;
        let delta = self
            .inner
            .apply_edits(&ops, &model)
            .map_err(napi::Error::from_reason)?;
        serde_json::to_value(delta)
            .map_err(|e| napi::Error::from_reason(e.to_string()))
            .map(crate::js::Value)
    }

    /// Fetch `nodegroupIds` from the compiled-in tile source, if there is one,
    /// returning those still for the host's loader. Core's, as on WASM and
    /// Python.
    #[napi]
    pub fn fetch_from_tile_source(&mut self, nodegroup_ids: Vec<String>) -> Result<Vec<String>> {
        let model = self.model()?;
        self.inner
            .fetch_from_tile_source(&nodegroup_ids, &model)
            .map_err(|e| napi::Error::from_reason(format!("TileSource error: {e}")))
    }

    // =========================================================================
    // Resource metadata
    // =========================================================================

    #[napi]
    pub fn get_resource_id(&self) -> Option<String> {
        self.inner
            .resource_instance
            .as_ref()
            .map(|ri| ri.resourceinstanceid.clone())
    }

    #[napi]
    pub fn get_name(&self) -> String {
        self.inner.display_name()
    }

    /// The cached descriptors, built from the tiles (and cached) if `recompute`
    /// (default false) or none are cached: core's, as WASM uses.
    #[napi]
    pub fn get_descriptors(&mut self, recompute: Option<bool>) -> Result<crate::js::Value> {
        let model_id = self.inner.model_id.clone();
        let descriptors = self
            .inner
            .descriptors(recompute.unwrap_or(false), || {
                // A layered model's descriptors are its base's.
                let model = model_for(&model_id).map_err(|e| e.reason)?;
                Ok((model.get_graph().base_arc().clone(), ext_registry()))
            })
            .map_err(napi::Error::from_reason)?;
        serde_json::to_value(&descriptors)
            .map_err(|e| napi::Error::from_reason(format!("Serialization failed: {}", e)))
            .map(crate::js::Value)
    }

    /// This resource's reference in `language` (default: the current
    /// language): core's `StaticResourceReference` from its metadata and
    /// descriptors, `root` null; `null` without metadata. `forJson`'s and
    /// `forDisplayJson`'s once loaded. As WASM and Python give it.
    #[napi]
    pub fn get_reference(&mut self, language: Option<String>) -> Result<crate::js::Value> {
        let model_id = self.inner.model_id.clone();
        let reference = self
            .inner
            .reference(language.as_deref(), || {
                let model = model_for(&model_id).map_err(|e| e.reason)?;
                Ok((model.get_graph().base_arc().clone(), ext_registry()))
            })
            .map_err(napi::Error::from_reason)?;
        serde_json::to_value(&reference)
            .map_err(|e| napi::Error::from_reason(format!("Serialization failed: {}", e)))
            .map(crate::js::Value)
    }

    // =========================================================================
    // Populate & tree building
    // =========================================================================

    /// Populate the pseudo cache for the given nodegroups.
    #[napi]
    pub fn populate(
        &self,
        lazy: bool,
        nodegroup_ids: Vec<String>,
        root_node_alias: String,
    ) -> Result<NapiPopulateResult> {
        let model = self.model()?;
        let result = self
            .inner
            .populate(lazy, &nodegroup_ids, &root_node_alias, &*model)
            .map_err(sc_err)?;

        Ok(NapiPopulateResult {
            values: result.values,
            all_values_map: result.all_values_map,
            all_nodegroups_map: result.all_nodegroups_map,
        })
    }

    // =========================================================================
    // Path resolution
    // =========================================================================

    /// Resolve a dot-separated path to its target node metadata without needing tiles.
    ///
    /// Returns { nodegroupId, isSingle, targetNodeId } — enough for the JS layer to
    /// lazy-load just that nodegroup's tiles before calling getValuesAtPath.
    #[napi(js_name = "resolvePath")]
    pub fn resolve_path(&self, path: String) -> Result<crate::js::Value> {
        let model = self.model()?;
        let info = self
            .inner
            .resolve_path(&path, &*model)
            .map_err(|e| napi::Error::from_reason(e.to_string()))?;
        serde_json::to_value(alizarin_core::ResolvedPath::from(&info))
            .map_err(|e| napi::Error::from_reason(e.to_string()))
            .map(crate::js::Value)
    }

    /// Resolve a dot-separated path and return a PseudoList.
    #[napi]
    pub fn get_values_at_path(
        &self,
        path: String,
        filter_tile_id: Option<String>,
    ) -> Result<NapiPseudoList> {
        let model = self.model()?;
        let result = self
            .inner
            .get_values_at_path(&path, &*model, filter_tile_id.as_deref())
            .map_err(|e| napi::Error::from_reason(e.to_string()))?;
        Ok(NapiPseudoList { inner: result })
    }

    // =========================================================================
    // Semantic child traversal
    // =========================================================================

    /// Get semantic child value for a parent/child relationship.
    /// Returns a NapiPseudoList (or null for empty). Singles are wrapped in a
    /// single-element list so the JS `wrapRustPseudo` path works uniformly.
    #[napi]
    pub fn get_semantic_child_value(
        &self,
        parent_tile_id: Option<String>,
        parent_node_id: String,
        parent_nodegroup_id: Option<String>,
        child_alias: String,
    ) -> Result<Option<NapiPseudoList>> {
        let model = self.model()?;
        let result = self
            .inner
            .get_semantic_child_value(
                parent_tile_id.as_ref(),
                &parent_node_id,
                parent_nodegroup_id.as_ref(),
                &child_alias,
                &*model,
            )
            .map_err(sc_err)?;

        match result {
            SemanticChildResult::List(list) => Ok(Some(NapiPseudoList { inner: list })),
            SemanticChildResult::Single(val) => {
                // Wrap single value in a PseudoListCore so JS sees a uniform interface
                let list = alizarin_core::PseudoListCore {
                    node_alias: val.node.alias.clone().unwrap_or_default(),
                    is_single: true,
                    is_loaded: true,
                    values: vec![val],
                };
                Ok(Some(NapiPseudoList { inner: list }))
            }
            SemanticChildResult::Empty => Ok(None),
        }
    }

    /// Get all semantic child values for a parent node, by alias (`null` for
    /// none). Errors propagate: in lazy mode, `TILES_NOT_LOADED:<nodegroup>`.
    #[napi]
    pub fn get_all_semantic_child_values(
        &self,
        parent_tile_id: Option<String>,
        parent_node_id: String,
        parent_nodegroup_id: Option<String>,
    ) -> Result<crate::js::Value> {
        let model = self.model()?;
        let values = self
            .inner
            .get_all_semantic_child_values(
                parent_tile_id.as_ref(),
                &parent_node_id,
                parent_nodegroup_id.as_ref(),
                &*model,
            )
            .map_err(sc_err)?;
        let results = values
            .into_iter()
            .map(|(alias, value)| {
                let json = match value {
                    SemanticChildResult::List(list) => {
                        serde_json::to_value(NapiPseudoListJson::from(&list))
                    }
                    SemanticChildResult::Single(val) => {
                        serde_json::to_value(NapiPseudoValueJson::from(&val))
                    }
                    SemanticChildResult::Empty => Ok(serde_json::Value::Null),
                }
                .map_err(|e| napi::Error::from_reason(e.to_string()))?;
                Ok((alias, json))
            })
            .collect::<Result<serde_json::Map<_, _>>>()?;
        Ok(crate::js::Value(serde_json::Value::Object(results)))
    }

    // =========================================================================
    // Pseudo cache management
    // =========================================================================

    #[napi]
    pub fn get_cached_pseudo(&self, alias: String) -> Option<NapiPseudoList> {
        self.inner
            .get_cached_pseudo(&alias)
            .map(|l| NapiPseudoList { inner: l })
    }

    #[napi]
    pub fn get_root_pseudo(&self) -> Option<NapiPseudoValue> {
        let model = self.model().ok()?;
        let root = model.get_root_node().ok()?;
        let alias = root.alias.as_deref()?;
        let cached = self.inner.get_cached_pseudo(alias)?;
        cached
            .values
            .first()
            .map(|v| NapiPseudoValue { inner: v.clone() })
    }

    /// Construct the pseudo for `alias` (for the TS wrapper): core's, as WASM
    /// uses — a list, a value, or null (TS: PseudoUnavailable) when not
    /// permitted.
    #[napi]
    pub fn make_pseudo_value(
        &self,
        alias: String,
        tile_id: Option<String>,
        is_permitted: bool,
        is_single: bool,
    ) -> Result<Option<Either<NapiPseudoList, NapiPseudoValue>>> {
        let model = self.model()?;
        let result = self
            .inner
            .make_pseudo_value(&alias, tile_id.as_deref(), is_permitted, is_single, &*model)
            .map_err(napi::Error::from_reason)?;
        Ok(match result {
            SemanticChildResult::List(list) => Some(Either::A(NapiPseudoList { inner: list })),
            SemanticChildResult::Single(value) => Some(Either::B(NapiPseudoValue { inner: value })),
            SemanticChildResult::Empty => None,
        })
    }

    // =========================================================================
    // JSON serialization
    // =========================================================================

    /// Serialize to JSON (tile_data mode — raw values), populating from the
    /// loaded tiles first if needed. As on WASM and Python.
    #[napi]
    pub fn to_json(&self) -> Result<crate::js::Value> {
        self.ensure_populated()?;
        self.serialize_with_options(SerializationOptions::tile_data(), None, None, None)
            .map(crate::js::Value)
    }

    /// Serialize to display JSON (resolved labels), populating from the loaded
    /// tiles first if needed. Concepts are labelled through core's global RDM
    /// cache (fill it with `RDM.addToGlobalCache()`), as the renderers' are.
    /// Core's `display_tree`, as on WASM and Python.
    #[napi]
    #[allow(
        clippy::wrong_self_convention,
        reason = "rendering runs the on-render Derive functions, which add tiles"
    )]
    pub fn to_display_json(
        &mut self,
        node_config_manager: &NapiNodeConfigManager,
        language: Option<String>,
        resource_registry: Option<&crate::RegistryHandle>,
    ) -> Result<crate::js::Value> {
        let model = self.model()?;
        self.inner.derive_on_render(&model);
        let lang = language.unwrap_or_else(|| "en".to_string());
        let ext_reg = ext_registry();
        self.inner
            .display_tree(
                &model,
                &lang,
                Some(&node_config_manager.inner),
                resource_registry.map(|r| &r.inner),
                Some(&ext_reg),
            )
            .map(crate::js::Value)
            .map_err(napi::Error::from_reason)
    }

    /// The render tree (core's `serialize_tree` in Render mode): each value
    /// a leaf `{"@kind", ...}`. `options` is core's `RenderRequest` (`node`,
    /// `tile`, `maxDepth`, `language`, ...; null for the whole tree).
    /// Concepts resolve through core's global RDM cache. As on WASM and
    /// Python.
    #[napi]
    #[allow(
        clippy::wrong_self_convention,
        reason = "rendering runs the on-render Derive functions, which add tiles"
    )]
    pub fn to_render_json(
        &mut self,
        node_config_manager: &NapiNodeConfigManager,
        options: crate::json_arg::JsonArg,
        resource_registry: Option<&crate::RegistryHandle>,
    ) -> Result<crate::js::Value> {
        let render = Render {
            node_config_manager,
            resource_registry,
        };
        self.render_as(RenderFormat::Tree, render, options)
    }

    /// Core's `render_markdown`: the tree (or `options.node`'s subtree) as
    /// markdown in its shape, links from `options.templates`. To change a
    /// value's link or markup, edit `toRenderJson`'s tree and render it with
    /// `renderMarkdownTree`. As on WASM and Python.
    #[napi]
    pub fn render_markdown(
        &mut self,
        node_config_manager: &NapiNodeConfigManager,
        options: crate::json_arg::JsonArg,
        resource_registry: Option<&crate::RegistryHandle>,
    ) -> Result<crate::js::Value> {
        let render = Render {
            node_config_manager,
            resource_registry,
        };
        self.render_as(RenderFormat::Markdown, render, options)
    }

    /// Core's `render_flat_markdown`: `FlatMarkdownRenderer`'s block, as a
    /// string. As `renderMarkdown`.
    #[napi]
    pub fn render_flat_markdown(
        &mut self,
        node_config_manager: &NapiNodeConfigManager,
        options: crate::json_arg::JsonArg,
        resource_registry: Option<&crate::RegistryHandle>,
    ) -> Result<crate::js::Value> {
        let render = Render {
            node_config_manager,
            resource_registry,
        };
        self.render_as(RenderFormat::FlatMarkdown, render, options)
    }

    /// Core's `render_elements`: custom elements (`<az-node>`, ...), well-
    /// formed XML and HTML both, as a string; `options.elementPrefix` for
    /// another prefix. As `renderMarkdown`.
    #[napi]
    pub fn render_elements(
        &mut self,
        node_config_manager: &NapiNodeConfigManager,
        options: crate::json_arg::JsonArg,
        resource_registry: Option<&crate::RegistryHandle>,
    ) -> Result<crate::js::Value> {
        let render = Render {
            node_config_manager,
            resource_registry,
        };
        self.render_as(RenderFormat::Elements, render, options)
    }

    /// `options.node`'s own value as one `{text, clean}` fragment, or null.
    /// As `renderMarkdown`.
    #[napi]
    pub fn render_value(
        &mut self,
        node_config_manager: &NapiNodeConfigManager,
        options: crate::json_arg::JsonArg,
        resource_registry: Option<&crate::RegistryHandle>,
    ) -> Result<crate::js::Value> {
        let render = Render {
            node_config_manager,
            resource_registry,
        };
        self.render_as(RenderFormat::Value, render, options)
    }

    // =========================================================================
    // Card serialization (core's, as on WASM and Python)
    // =========================================================================

    /// Serialize card `cardId` from the pseudo cache (populate the nodegroups
    /// `nodegroupIdsForCard` lists first). `maxDepth`: null for unlimited, 0
    /// for this card only.
    #[napi]
    pub fn serialize_card(
        &self,
        card_id: String,
        parent_tile_id: Option<String>,
        parent_nodegroup_id: Option<String>,
        max_depth: Option<u32>,
    ) -> Result<crate::js::Value> {
        self.serialize_cards_with(
            Some(&card_id),
            parent_tile_id.as_deref(),
            parent_nodegroup_id.as_deref(),
            max_depth,
            None,
        )
        .map(crate::js::Value)
    }

    /// Serialize every root card from the pseudo cache.
    #[napi]
    pub fn serialize_root_cards(&self, max_depth: Option<u32>) -> Result<crate::js::Value> {
        self.serialize_cards_with(None, None, None, max_depth, None)
            .map(crate::js::Value)
    }

    /// Serialize card `cardId` in display mode (labels for UUIDs).
    #[allow(clippy::too_many_arguments)]
    #[napi]
    pub fn serialize_card_display(
        &self,
        card_id: String,
        rdm_cache: &NapiRdmCache,
        node_config_manager: &NapiNodeConfigManager,
        parent_tile_id: Option<String>,
        parent_nodegroup_id: Option<String>,
        max_depth: Option<u32>,
        language: Option<String>,
        resource_registry: Option<&crate::RegistryHandle>,
    ) -> Result<crate::js::Value> {
        self.serialize_cards_with(
            Some(&card_id),
            parent_tile_id.as_deref(),
            parent_nodegroup_id.as_deref(),
            max_depth,
            Some(CardDisplay {
                rdm: &rdm_cache.inner,
                ncm: &node_config_manager.inner,
                registry: resource_registry.map(|r| &r.inner),
                language: language.unwrap_or_else(|| "en".to_string()),
            }),
        )
        .map(crate::js::Value)
    }

    /// This resource's value cache from its loaded tiles, as core builds it
    /// for every route, over `existing` (its `__cache` as it was, or null):
    /// `{cache, unknownReferences, warnings}`. Related resources come from
    /// `resource_registry`, concepts from the global RDM cache, an extension
    /// datatype's entries from its handler.
    #[napi]
    pub fn value_cache(
        &self,
        resource_registry: &crate::RegistryHandle,
        existing: Option<crate::json_arg::JsonArg>,
    ) -> Result<crate::js::Value> {
        let existing = existing.map(|arg| arg.0).filter(|v| !v.is_null());
        let build = self
            .inner
            .value_cache(&resource_registry.inner, existing.as_ref())
            .map_err(napi::Error::from_reason)?;
        serde_json::to_value(&build)
            .map_err(|e| napi::Error::from_reason(format!("Serialization failed: {}", e)))
            .map(crate::js::Value)
    }

    /// Serialize every root card in display mode.
    #[napi]
    pub fn serialize_root_cards_display(
        &self,
        rdm_cache: &NapiRdmCache,
        node_config_manager: &NapiNodeConfigManager,
        max_depth: Option<u32>,
        language: Option<String>,
        resource_registry: Option<&crate::RegistryHandle>,
    ) -> Result<crate::js::Value> {
        self.serialize_cards_with(
            None,
            None,
            None,
            max_depth,
            Some(CardDisplay {
                rdm: &rdm_cache.inner,
                ncm: &node_config_manager.inner,
                registry: resource_registry.map(|r| &r.inner),
                language: language.unwrap_or_else(|| "en".to_string()),
            }),
        )
        .map(crate::js::Value)
    }

    /// The nodegroups card `cardId` and its descendants (to `maxDepth`) need
    /// populated before `serializeCard`.
    #[napi]
    pub fn nodegroup_ids_for_card(
        &self,
        card_id: String,
        max_depth: Option<u32>,
    ) -> Result<Vec<String>> {
        let model = self.model()?;
        ResourceInstanceWrapperCore::nodegroup_ids_for_card(
            &card_id,
            max_depth.map(|d| d as usize),
            &model,
        )
        .map_err(napi::Error::from_reason)
    }

    // =========================================================================
    // Cleanup
    // =========================================================================

    #[napi]
    pub fn release(&mut self) {
        self.inner.release();
    }
}

// =============================================================================
// Private helpers
// =============================================================================

impl NapiResourceInstanceWrapper {
    /// This instance's model, as it is now.
    fn model(&self) -> Result<Arc<GraphModelAccess>> {
        model_for(&self.inner.model_id)
    }

    /// Core's `render_resource` as `format`, after the on-render derives:
    /// the one call every render method makes.
    fn render_as(
        &mut self,
        format: RenderFormat,
        render: Render,
        options: crate::json_arg::JsonArg,
    ) -> Result<crate::js::Value> {
        let model = self.model()?;
        self.inner.derive_on_render(&model);
        let request = RenderRequest::from_json(options.0).map_err(napi::Error::from_reason)?;
        let ext_reg = ext_registry();
        let global_rdm = alizarin_core::get_global_rdm_cache_arc();
        let ser_ctx = SerializationContext {
            node_config: None,
            external_resolver: global_rdm
                .as_deref()
                .map(|c| c as &dyn alizarin_core::type_serialization::ExternalResolver),
            concept_lookup: None,
            resource_resolver: render.resource_registry.map(|r| {
                &r.inner as &dyn alizarin_core::type_serialization::ResourceDisplayResolver
            }),
            extension_registry: Some(&ext_reg),
        };
        render_resource(
            &self.inner,
            &model,
            format,
            &request,
            ser_ctx,
            Some(&render.node_config_manager.inner),
        )
        .map(crate::js::Value)
        .map_err(napi::Error::from_reason)
    }

    /// Set a compiled-in tile source, tried before the host's loader
    /// (`fetchFromTileSource`). Rust-only, as on WASM and Python: for a binary
    /// that compiles alizarin and a tile backend together.
    pub fn set_tile_source(&mut self, source: Arc<dyn alizarin_core::TileSource>) {
        self.inner.tile_source = Some(source);
    }

    /// Remove the compiled-in tile source.
    pub fn clear_tile_source(&mut self) {
        self.inner.tile_source = None;
    }

    /// Core's, as WASM and Python serialise.
    fn ensure_populated(&self) -> Result<()> {
        let model = self.model()?;
        self.inner.ensure_populated(&*model).map_err(sc_err)
    }

    /// Core's `serialize_cards`, in display mode with `display`'s resolvers.
    fn serialize_cards_with(
        &self,
        card_id: Option<&str>,
        parent_tile_id: Option<&str>,
        parent_nodegroup_id: Option<&str>,
        max_depth: Option<u32>,
        display: Option<CardDisplay>,
    ) -> Result<serde_json::Value> {
        let model = self.model()?;
        let max_depth = max_depth.map(|d| d as usize);
        let Some(display) = display else {
            return self
                .inner
                .serialize_cards(
                    card_id,
                    parent_tile_id,
                    parent_nodegroup_id,
                    max_depth,
                    &model,
                    None,
                )
                .map_err(napi::Error::from_reason);
        };
        let opts = SerializationOptions::display(&display.language);
        let ext_reg = ext_registry();
        let ser_ctx = SerializationContext {
            node_config: None,
            external_resolver: Some(
                display.rdm as &dyn alizarin_core::type_serialization::ExternalResolver,
            ),
            concept_lookup: None,
            resource_resolver: display
                .registry
                .map(|r| r as &dyn alizarin_core::type_serialization::ResourceDisplayResolver),
            extension_registry: Some(&ext_reg),
        };
        self.inner
            .serialize_cards(
                card_id,
                parent_tile_id,
                parent_nodegroup_id,
                max_depth,
                &model,
                Some(alizarin_core::card_traversal::CardSerializationParams {
                    opts: &opts,
                    ser_ctx: &ser_ctx,
                    node_config_manager: Some(display.ncm),
                }),
            )
            .map_err(napi::Error::from_reason)
    }

    fn serialize_with_options(
        &self,
        options: SerializationOptions,
        rdm: Option<&RdmCache>,
        ncm: Option<&NodeConfigManager>,
        resource_registry: Option<&alizarin_core::StaticResourceRegistry>,
    ) -> Result<serde_json::Value> {
        let cache = self
            .inner
            .pseudo_cache
            .read()
            .map_err(|_| napi::Error::from_reason("Failed to lock pseudo cache"))?;

        let model = self.model()?;
        // Get root alias
        let root_node = model.get_root_node().map_err(napi::Error::from_reason)?;
        let root_alias = root_node
            .alias
            .as_deref()
            .ok_or_else(|| napi::Error::from_reason("Root node has no alias"))?;

        let root_list = cache.get(root_alias).ok_or_else(|| {
            napi::Error::from_reason("Root pseudo not found — call populate() first")
        })?;

        // Build graph indices for VisitorContext
        let nodes_by_alias = model
            .get_nodes_by_alias_arc()
            .ok_or_else(|| napi::Error::from_reason("Nodes by alias not built"))?;
        let edges = model
            .get_edges_arc()
            .ok_or_else(|| napi::Error::from_reason("Edges not built"))?;

        let ext_reg = ext_registry();

        let ser_ctx = SerializationContext {
            node_config: None,
            external_resolver: rdm
                .map(|r| r as &dyn alizarin_core::type_serialization::ExternalResolver),
            concept_lookup: None,
            resource_resolver: resource_registry
                .map(|r| r as &dyn alizarin_core::type_serialization::ResourceDisplayResolver),
            extension_registry: Some(&ext_reg),
        };

        let ctx = VisitorContext {
            pseudo_cache: &*cache,
            nodes_by_alias: &nodes_by_alias,
            edges: &edges,
            depth: 0,
            max_depth: 50,
            serialization_options: options,
            serialization_context: ser_ctx,
            node_config_manager: ncm,
            matches: Default::default(),
            nodes_by_id: Default::default(),
            render_leaves: None,
        };

        Ok(root_list.to_json(&ctx))
    }
}

// =============================================================================
// JSON serialization helpers for SemanticChildResult
// =============================================================================

#[derive(serde::Serialize)]
struct NapiPseudoValueJson {
    node_id: String,
    alias: Option<String>,
    datatype: String,
    nodegroup_id: Option<String>,
    tile_id: Option<String>,
    tile_data: Option<serde_json::Value>,
    is_collector: bool,
    independent: bool,
    child_node_ids: Vec<String>,
}

impl From<&PseudoValueCore> for NapiPseudoValueJson {
    fn from(v: &PseudoValueCore) -> Self {
        NapiPseudoValueJson {
            node_id: v.node.nodeid.clone(),
            alias: v.node.alias.clone(),
            datatype: v.node.datatype.clone(),
            nodegroup_id: v.node.nodegroup_id.clone(),
            tile_id: v.tile.as_ref().and_then(|t| t.tileid.clone()),
            tile_data: v.tile_data.clone(),
            is_collector: v.is_collector,
            independent: v.independent,
            child_node_ids: v.child_node_ids.to_vec(),
        }
    }
}

#[derive(serde::Serialize)]
struct NapiPseudoListJson {
    node_alias: String,
    is_single: bool,
    is_loaded: bool,
    values: Vec<NapiPseudoValueJson>,
}

impl From<&PseudoListCore> for NapiPseudoListJson {
    fn from(l: &PseudoListCore) -> Self {
        NapiPseudoListJson {
            node_alias: l.node_alias.clone(),
            is_single: l.is_single,
            is_loaded: l.is_loaded,
            values: l.values.iter().map(NapiPseudoValueJson::from).collect(),
        }
    }
}

// =============================================================================
// NapiPseudoNode
// =============================================================================

/// A graph node for navigating a model's structure (`NodeViewModel`): core's
/// [`alizarin_core::PseudoNodeCore`], with the same names as WASM's
/// `PseudoNode`.
#[napi]
pub struct NapiPseudoNode {
    core: alizarin_core::PseudoNodeCore,
}

#[napi]
impl NapiPseudoNode {
    #[napi(js_name = "isIterable")]
    pub fn is_iterable(&self) -> bool {
        self.core.is_iterable()
    }

    /// The path from where navigation started (`.group.basic_info`), with
    /// `[*]` after a list node.
    #[napi(js_name = "getNodePlaceholder")]
    pub fn get_node_placeholder(&self) -> String {
        self.core.placeholder()
    }

    #[napi(getter)]
    pub fn node(&self) -> crate::js::Value {
        crate::js::Value(serde_json::to_value(&*self.core.node).unwrap_or(serde_json::Value::Null))
    }

    #[napi(getter)]
    pub fn size(&self) -> u32 {
        self.core.child_nodes.len() as u32
    }

    #[napi(getter, js_name = "childNodeAliases")]
    pub fn child_node_aliases(&self) -> Vec<String> {
        alizarin_core::sorted_serde::sorted_keys(self.core.child_nodes.keys())
    }

    /// Children by alias, as a `Map` (as on WASM).
    #[napi(getter, js_name = "childNodes", ts_return_type = "Map<string, any>")]
    pub fn child_nodes(&self, env: Env) -> Result<napi::JsObject> {
        let map_ctor: napi::JsFunction = env.get_global()?.get_named_property("Map")?;
        let map = map_ctor.new_instance::<napi::JsUnknown>(&[])?;
        let set: napi::JsFunction = map.get_named_property("set")?;
        for (alias, node) in self.core.child_nodes.iter() {
            let key = env.create_string(alias)?.into_unknown();
            let value = crate::json_arg::to_js(&env, &**node)?;
            set.call(Some(&map), &[key, value])?;
        }
        Ok(map)
    }

    #[napi(getter)]
    pub fn nodeid(&self) -> String {
        self.core.node.nodeid.clone()
    }

    #[napi(getter)]
    pub fn alias(&self) -> String {
        self.core.node.alias.clone().unwrap_or_default()
    }

    #[napi(getter)]
    pub fn name(&self) -> String {
        self.core.node.name.clone()
    }

    #[napi(getter)]
    pub fn description(&self) -> crate::js::Value {
        crate::js::Value(
            self.core
                .node
                .description
                .as_ref()
                .and_then(|d| serde_json::to_value(d.to_json()).ok())
                .unwrap_or(serde_json::Value::Null),
        )
    }

    #[napi(getter, js_name = "graphId")]
    pub fn graph_id(&self) -> String {
        self.core.node.graph_id.clone()
    }

    #[napi(getter)]
    pub fn ontologyclass(&self) -> crate::js::Value {
        match self.core.node.ontologyclass.as_deref() {
            None | Some([]) => crate::js::Value(serde_json::Value::Null),
            Some([class]) => crate::js::Value(serde_json::Value::String(class.clone())),
            Some(classes) => crate::js::Value(serde_json::json!(classes)),
        }
    }

    #[napi(getter, js_name = "nodegroup_id")]
    pub fn nodegroup_id(&self) -> Option<String> {
        self.core.node.nodegroup_id.clone()
    }

    #[napi(getter)]
    pub fn fieldname(&self) -> Option<String> {
        self.core.node.fieldname.clone()
    }

    #[napi(getter)]
    pub fn parentproperty(&self) -> Option<String> {
        self.core.node.parentproperty.clone()
    }

    #[napi(getter, js_name = "sourcebranchpublicationId")]
    pub fn sourcebranchpublication_id(&self) -> Option<String> {
        self.core.node.sourcebranchpublication_id.clone()
    }

    #[napi(getter)]
    pub fn exportable(&self) -> bool {
        self.core.node.exportable
    }

    #[napi(getter)]
    pub fn hascustomalias(&self) -> bool {
        self.core.node.hascustomalias
    }

    #[napi(getter, js_name = "isCollector")]
    pub fn is_collector(&self) -> bool {
        self.core.node.is_collector
    }

    #[napi(getter)]
    pub fn isrequired(&self) -> bool {
        self.core.node.isrequired
    }

    #[napi(getter)]
    pub fn issearchable(&self) -> bool {
        self.core.node.issearchable
    }

    #[napi(getter)]
    pub fn istopnode(&self) -> bool {
        self.core.node.istopnode
    }

    #[napi(getter)]
    pub fn sortorder(&self) -> Option<i32> {
        self.core.node.sortorder
    }

    #[napi(getter)]
    pub fn config(&self) -> crate::js::Value {
        crate::js::Value(
            serde_json::to_value(&self.core.node.config).unwrap_or(serde_json::Value::Null),
        )
    }

    /// The datatype, read as `semantic` on an inner node.
    #[napi(getter)]
    pub fn datatype(&self) -> String {
        self.core.datatype().to_string()
    }

    #[napi(getter, js_name = "isOuter")]
    pub fn is_outer(&self) -> bool {
        self.core.is_outer()
    }

    #[napi(getter)]
    pub fn inner(&self) -> Result<NapiPseudoNode> {
        self.core
            .inner
            .as_ref()
            .map(|inner| NapiPseudoNode {
                core: (**inner).clone(),
            })
            .ok_or_else(|| napi::Error::from_reason("No inner node"))
    }

    #[napi(getter, js_name = "isInner")]
    pub fn is_inner(&self) -> bool {
        self.core.is_inner
    }

    #[napi(js_name = "toJSON")]
    pub fn to_json(&self) -> crate::js::Value {
        crate::js::Value(
            serde_json::to_value(self.core.node.to_json()).unwrap_or(serde_json::Value::Null),
        )
    }
}

// =============================================================================
// NapiResourceModelWrapper
// =============================================================================

/// NAPI equivalent of WASMResourceModelWrapper.
///
/// Provides graph schema access (nodes, edges, nodegroups, permissions, pruning)
/// so that the TS ResourceModelWrapper can delegate to either this or the WASM
/// model wrapper via the backend abstraction.
///
/// A handle on its graph's model in core's registry, which instance wrappers
/// share: it reads that model and changes it only through core.
#[napi]
pub struct NapiResourceModelWrapper {
    graph_id: String,
}

#[napi]
impl NapiResourceModelWrapper {
    /// Create a model wrapper from a graph JSON string.
    ///
    /// The graph is also registered in the core GRAPH_REGISTRY so that
    /// NapiResourceInstanceWrapper can look it up by graph_id.
    #[napi(constructor)]
    pub fn new(graph_json: String, default_allow: bool) -> Result<Self> {
        let mut graph: StaticGraph = serde_json::from_str(&graph_json)
            .map_err(|e| napi::Error::from_reason(format!("Invalid graph JSON: {}", e)))?;

        graph.build_indices();
        Self::register(Arc::new(graph), default_allow)
    }

    /// Create from an already-loaded GraphHandle.
    #[napi(factory)]
    pub fn from_graph(graph: &crate::GraphHandle, default_allow: bool) -> Result<Self> {
        let mut cloned = graph.inner_ref().clone();
        cloned.build_indices();
        Self::register(Arc::new(cloned), default_allow)
    }

    /// A new model over the graph registered under `graphId`, plain or
    /// layered, without registering it again (the constructor and
    /// `fromGraph` register the graph they are given, which would replace a
    /// layered one). As WASM's.
    #[napi(factory)]
    pub fn for_registered_graph(graph_id: String, default_allow: bool) -> Result<Self> {
        let graph = alizarin_core::registered_graph(&graph_id).map_err(napi::Error::from_reason)?;
        Self::register(graph, default_allow)
    }

    /// The registered model for `graphId`, or null. As on WASM and Python.
    #[napi(js_name = "getModelByGraphId")]
    pub fn get_model_by_graph_id(graph_id: String) -> Option<NapiResourceModelWrapper> {
        Self::is_model_registered(graph_id.clone()).then_some(NapiResourceModelWrapper { graph_id })
    }

    /// Whether a model is registered for `graphId`. As on WASM and Python.
    #[napi(js_name = "isModelRegistered")]
    pub fn is_model_registered(graph_id: String) -> bool {
        alizarin_core::get_model(&graph_id).is_some()
    }

    // =========================================================================
    // Graph getter/setter
    // =========================================================================

    /// The model's graph, as a `GraphHandle` (as WASM gives its StaticGraph);
    /// an error for a layered model, which has no one graph.
    #[napi(getter)]
    pub fn graph(&self) -> Result<crate::GraphHandle> {
        let model = self.model()?;
        let graph = model
            .get_graph()
            .require_static("its graph")
            .map_err(napi::Error::from_reason)?;
        Ok(crate::GraphHandle::from_inner((**graph).clone()))
    }

    #[napi(setter)]
    pub fn set_graph(&mut self, graph_json: String) -> Result<()> {
        let graph: StaticGraph = serde_json::from_str(&graph_json)
            .map_err(|e| napi::Error::from_reason(format!("Invalid graph JSON: {}", e)))?;
        self.update(|model| {
            model.rebuild_from_graph(&graph);
            Ok(())
        })
    }

    // =========================================================================
    // Node accessors
    // =========================================================================

    /// Get the root node of the graph.
    #[napi(js_name = "getRootNode")]
    pub fn get_root_node(&self) -> Result<crate::js::Value> {
        let model = self.model()?;
        let root = model.get_root_node().map_err(napi::Error::from_reason)?;
        serde_json::to_value(&*root)
            .map_err(|e| napi::Error::from_reason(e.to_string()))
            .map(crate::js::Value)
    }

    /// The model's tree of aliases (core's `alias_tree`), as WASM's and
    /// Python's.
    #[napi(js_name = "asTree")]
    pub fn as_tree(&self) -> Result<crate::js::Value> {
        self.model()?
            .alias_tree()
            .map_err(napi::Error::from_reason)
            .map(crate::js::Value)
    }

    /// A pseudo node to navigate from: the root, or the node with `alias`.
    /// Core's, as WASM and Python use.
    #[napi(js_name = "createPseudoNode")]
    pub fn create_pseudo_node(&self, alias: Option<String>) -> Result<NapiPseudoNode> {
        let model = self.model()?;
        match alias {
            Some(alias) => alizarin_core::PseudoNodeCore::by_alias(&alias, &*model),
            None => alizarin_core::PseudoNodeCore::root(&*model),
        }
        .map(|core| NapiPseudoNode { core })
        .map_err(napi::Error::from_reason)
    }

    /// `parent`'s child `child`, which records `parent` as its parent.
    #[napi(js_name = "createPseudoNodeChild")]
    pub fn create_pseudo_node_child(
        &self,
        child: String,
        parent: &NapiPseudoNode,
    ) -> Result<NapiPseudoNode> {
        let model = self.model()?;
        parent
            .core
            .child(&child, &*model)
            .map(|core| NapiPseudoNode { core })
            .map_err(napi::Error::from_reason)
    }

    /// Get all nodes as a Map<string, StaticNode>.
    #[napi(js_name = "getNodeObjects")]
    pub fn get_node_objects(&self) -> Result<HashMap<String, crate::js::Value>> {
        let model = self.model()?;
        let nodes = model
            .get_nodes()
            .ok_or_else(|| napi::Error::from_reason("Nodes not available"))?;
        let mut result = HashMap::new();
        for (k, v) in nodes {
            result.insert(k.clone(), crate::js::Value(to_json(&**v)?));
        }
        Ok(result)
    }

    /// Get all nodes indexed by alias.
    #[napi(js_name = "getNodeObjectsByAlias")]
    pub fn get_node_objects_by_alias(&self) -> Result<HashMap<String, crate::js::Value>> {
        let model = self.model()?;
        let nodes = model
            .get_nodes_by_alias()
            .ok_or_else(|| napi::Error::from_reason("Nodes by alias not available"))?;
        let mut result = HashMap::new();
        for (k, v) in nodes {
            result.insert(k.clone(), crate::js::Value(to_json(&**v)?));
        }
        Ok(result)
    }

    /// Get a single node by alias.
    #[napi(js_name = "getNodeObjectFromAlias")]
    pub fn get_node_object_from_alias(&self, alias: String) -> Result<crate::js::Value> {
        let model = self.model()?;
        let nodes = model
            .get_nodes_by_alias()
            .ok_or_else(|| napi::Error::from_reason("Nodes by alias not available"))?;
        let node = nodes.get(&alias).ok_or_else(|| {
            napi::Error::from_reason(format!("Node not found for alias: {}", alias))
        })?;
        serde_json::to_value(&**node)
            .map_err(|e| napi::Error::from_reason(e.to_string()))
            .map(crate::js::Value)
    }

    /// Get a single node by node ID.
    #[napi(js_name = "getNodeObjectFromId")]
    pub fn get_node_object_from_id(&self, id: String) -> Result<crate::js::Value> {
        let model = self.model()?;
        let nodes = model
            .get_nodes()
            .ok_or_else(|| napi::Error::from_reason("Nodes not available"))?;
        let node = nodes
            .get(&id)
            .ok_or_else(|| napi::Error::from_reason(format!("Node not found: {}", id)))?;
        serde_json::to_value(&**node)
            .map_err(|e| napi::Error::from_reason(e.to_string()))
            .map(crate::js::Value)
    }

    /// Get child nodes for a parent node ID.
    #[napi(js_name = "getChildNodes")]
    pub fn get_child_nodes(
        &self,
        node_id: String,
    ) -> Result<std::collections::BTreeMap<String, crate::js::Value>> {
        let model = self.model()?;
        let children = model.get_child_nodes(&node_id);
        let mut result = std::collections::BTreeMap::new();
        for (alias, node) in children.iter() {
            result.insert(alias.clone(), crate::js::Value(to_json(&**node)?));
        }
        Ok(result)
    }

    /// Get child node aliases (just strings, not full objects).
    #[napi(js_name = "getChildNodeAliases")]
    pub fn get_child_node_aliases(&self, node_id: String) -> Vec<String> {
        self.model()
            .map(|model| {
                alizarin_core::sorted_serde::sorted_keys(model.get_child_nodes(&node_id).keys())
            })
            .unwrap_or_default()
    }

    // =========================================================================
    // Edge accessors
    // =========================================================================

    /// Get edges as Map<parent_id, [child_ids]>.
    #[napi(js_name = "getEdges")]
    pub fn get_edges(&self) -> Result<HashMap<String, Vec<String>>> {
        let model = self.model()?;
        let edges = model
            .get_edges()
            .ok_or_else(|| napi::Error::from_reason("Edges not available"))?;
        Ok(edges.clone())
    }

    // =========================================================================
    // Nodegroup accessors
    // =========================================================================

    /// Get all nodegroups.
    #[napi(js_name = "getNodegroupObjects")]
    pub fn get_nodegroup_objects(&self) -> Result<HashMap<String, crate::js::Value>> {
        let model = self.model()?;
        let nodegroups = model
            .get_nodegroups()
            .ok_or_else(|| napi::Error::from_reason("Nodegroups not available"))?;
        let mut result = HashMap::new();
        for (k, v) in nodegroups {
            result.insert(k.clone(), crate::js::Value(to_json(&**v)?));
        }
        Ok(result)
    }

    /// Get nodegroup IDs.
    #[napi(js_name = "getNodegroupIds")]
    pub fn get_nodegroup_ids(&self) -> Vec<String> {
        self.model()
            .ok()
            .and_then(|model| {
                model
                    .get_nodegroups()
                    .map(|ng| alizarin_core::sorted_serde::sorted_keys(ng.keys()))
            })
            .unwrap_or_default()
    }

    /// Get nodegroup name (actually the name of the root node for that nodegroup).
    #[napi(js_name = "getNodegroupName")]
    pub fn get_nodegroup_name(&self, nodegroup_id: String) -> Result<String> {
        self.model()?
            .nodegroup_name(&nodegroup_id)
            .map_err(napi::Error::from_reason)
    }

    /// Get node ID from alias.
    #[napi(js_name = "getNodeIdFromAlias")]
    pub fn get_node_id_from_alias(&self, alias: String) -> Result<String> {
        let model = self.model()?;
        let nodes = model
            .get_nodes_by_alias()
            .ok_or_else(|| napi::Error::from_reason("Nodes by alias not available"))?;
        let node = nodes.get(&alias).ok_or_else(|| {
            napi::Error::from_reason(format!("Node not found for alias: {}", alias))
        })?;
        Ok(node.nodeid.clone())
    }

    // =========================================================================
    // Property getters (matching WASM's getter properties)
    // =========================================================================

    #[napi(getter)]
    pub fn nodes(&self) -> Result<HashMap<String, crate::js::Value>> {
        self.get_node_objects()
    }

    #[napi(getter, js_name = "nodesByAlias")]
    pub fn nodes_by_alias(&self) -> Result<HashMap<String, crate::js::Value>> {
        self.get_node_objects_by_alias()
    }

    #[napi(getter)]
    pub fn edges(&self) -> Result<HashMap<String, Vec<String>>> {
        self.get_edges()
    }

    #[napi(getter)]
    pub fn nodegroups(&self) -> Result<HashMap<String, crate::js::Value>> {
        self.get_nodegroup_objects()
    }

    // =========================================================================
    // Permission management
    // =========================================================================

    /// Each nodegroup's effective rule (its own, else the default) and the
    /// root's, as core's `PermissionRule::rules_to_json`, as on WASM and Python.
    #[napi(js_name = "getPermittedNodegroups")]
    pub fn get_permitted_nodegroups(&self) -> Result<crate::js::Value> {
        let model = self.model()?;
        Ok(crate::js::Value(PermissionRule::rules_to_json(
            model.get_permitted_nodegroups_rules(),
        )))
    }

    /// Check if a nodegroup is permitted.
    #[napi(js_name = "isNodegroupPermitted")]
    pub fn is_nodegroup_permitted(&self, nodegroup_id: String) -> bool {
        self.model()
            .is_ok_and(|model| model.is_nodegroup_permitted(&nodegroup_id))
    }

    /// Set permitted nodegroups. Accepts an object with boolean values or
    /// conditional rule objects { path, allowed }.
    #[napi(js_name = "setPermittedNodegroups")]
    pub fn set_permitted_nodegroups(
        &mut self,
        #[napi(ts_arg_type = "any")] permissions: crate::JsonArg,
    ) -> Result<()> {
        let perms =
            PermissionRule::rules_from_json(&permissions.0).map_err(napi::Error::from_reason)?;
        alizarin_core::set_model_permissions(&self.graph_id, perms)
            .map_err(napi::Error::from_reason)
    }

    #[napi(js_name = "setDefaultAllowAllNodegroups")]
    pub fn set_default_allow_all_nodegroups(&mut self, default_allow: bool) -> Result<()> {
        alizarin_core::set_model_default_allow(&self.graph_id, default_allow)
            .map_err(napi::Error::from_reason)
    }

    // =========================================================================
    // Graph pruning
    // =========================================================================

    /// Prune graph to only include permitted nodegroups and their dependencies.
    #[napi(js_name = "pruneGraph")]
    pub fn prune_graph(&mut self, keep_functions: Option<Vec<String>>) -> Result<()> {
        self.update(|model| model.prune_graph(keep_functions.as_deref()))
    }

    /// This wrapper's core model id: instance wrappers made with it use this
    /// model (its permissions and prunes), not the graph's latest.
    #[napi(getter, js_name = "modelId")]
    pub fn model_id(&self) -> String {
        self.graph_id.clone()
    }
}

// Private helpers for NapiResourceModelWrapper
impl NapiResourceModelWrapper {
    /// Register `graph` and a model of its own with core; the graph id then
    /// names this model (its latest), and `graph_id` holds the model's id.
    fn register(
        graph: impl Into<alizarin_core::RegisteredGraph>,
        default_allow: bool,
    ) -> Result<Self> {
        let (graph_id, _) = alizarin_core::register_model_with_id(graph, default_allow)
            .map_err(napi::Error::from_reason)?;
        Ok(NapiResourceModelWrapper { graph_id })
    }

    /// The graph's shared model, as it is now.
    fn model(&self) -> Result<Arc<GraphModelAccess>> {
        model_for(&self.graph_id)
    }

    /// Change the graph's shared model through core (copy-on-write).
    fn update<R>(
        &self,
        f: impl FnOnce(&mut GraphModelAccess) -> std::result::Result<R, String>,
    ) -> Result<R> {
        alizarin_core::update_model(&self.graph_id, f).map_err(napi::Error::from_reason)
    }
}
