//! WASM RDM Cache for concept lookups
//!
//! This module wraps the platform-agnostic RdmCache from alizarin-core
//! with wasm-bindgen bindings for JavaScript interop.
//!
//! Usage from JavaScript:
//! ```javascript
//! const cache = new WasmRdmCache();
//! cache.addCollectionFromJson(collectionId, conceptsJson);
//! const label = cache.lookupLabel(collectionId, conceptId, "en");
//! ```

use alizarin_core::rdm_cache::{RdmCache, RdmCollection};
use alizarin_core::rdm_editing::{NestedLabels, RdmLabel};
use wasm_bindgen::prelude::*;

fn to_js<T: serde::Serialize + ?Sized>(value: &T) -> Result<JsValue, JsError> {
    crate::js_json::to_value(value).map_err(|e| JsError::new(&format!("Serialization error: {e}")))
}

fn to_js_or_null<T: serde::Serialize>(value: Option<&T>) -> Result<JsValue, JsError> {
    value.map_or(Ok(JsValue::NULL), to_js)
}

/// Labels (strings or `{language: label}` objects) as core's `RdmLabel`s.
fn rdm_labels(labels: JsValue) -> Result<Vec<RdmLabel>, JsError> {
    crate::js_json::from_value(labels)
        .map_err(|_| JsError::new("labels must be strings or objects of {language: label}"))
}

/// A nested label structure, through its JSON text so its key order holds.
fn nested_labels(structure: &JsValue) -> Result<NestedLabels, JsError> {
    let json = js_sys::JSON::stringify(structure)
        .map_err(|_| JsError::new("Invalid nested labels: not JSON"))?;
    NestedLabels::from_json(&String::from(json)).map_err(|e| JsError::new(&e))
}

// =============================================================================
// RDM Cache (WASM-exported); lookupValue returns core's RdmValueInfo
// =============================================================================

/// Cache for RDM collections, enabling concept UUID -> label lookups
#[wasm_bindgen]
pub struct WasmRdmCache {
    inner: RdmCache,
}

#[wasm_bindgen]
impl WasmRdmCache {
    /// Create a new empty cache
    #[wasm_bindgen(constructor)]
    pub fn new() -> Self {
        Self {
            inner: RdmCache::new(),
        }
    }

    /// Add a collection from JSON
    ///
    /// @param collectionId - The collection identifier
    /// @param conceptsJson - JSON array of concepts with {id, prefLabel: {lang: label}}
    #[wasm_bindgen(js_name = addCollectionFromJson)]
    pub fn add_collection_from_json(
        &mut self,
        collection_id: &str,
        concepts_json: &str,
    ) -> Result<(), JsError> {
        self.inner
            .add_collection_from_json(collection_id, concepts_json)
            .map_err(|e| JsError::new(&e))
    }

    /// Check if a collection is loaded
    #[wasm_bindgen(js_name = hasCollection)]
    pub fn has_collection(&self, collection_id: &str) -> bool {
        self.inner.has_collection(collection_id)
    }

    /// Get all loaded collection IDs
    #[wasm_bindgen(js_name = getCollectionIds)]
    pub fn get_collection_ids(&self) -> Vec<String> {
        self.inner.get_collection_ids()
    }

    /// Look up the label for a concept
    ///
    /// @param collectionId - The collection to search in
    /// @param conceptId - The concept UUID
    /// @param language - The language code (e.g., "en")
    /// @returns The label string, or null if not found
    #[wasm_bindgen(js_name = lookupLabel, unchecked_return_type = "string | null")]
    pub fn lookup_label(&self, collection_id: &str, concept_id: &str, language: &str) -> JsValue {
        crate::js_json::or_null(self.inner.lookup_label(collection_id, concept_id, language))
    }

    /// Look up full concept info
    ///
    /// @param collectionId - The collection to search in
    /// @param conceptId - The concept UUID
    /// @returns JSON object with concept info, or null if not found
    #[wasm_bindgen(js_name = lookupConcept)]
    pub fn lookup_concept(
        &self,
        collection_id: &str,
        concept_id: &str,
    ) -> Result<JsValue, JsError> {
        match self.inner.lookup_concept(collection_id, concept_id) {
            Some(concept) => crate::js_json::to_value(concept)
                .map_err(|e| JsError::new(&format!("Serialization error: {}", e))),
            None => Ok(JsValue::NULL),
        }
    }

    /// Get the first parent ID for a concept
    ///
    /// @param collectionId - The collection to search in
    /// @param conceptId - The concept UUID
    /// @returns The parent concept ID, or null if no parent (top-level concept)
    #[wasm_bindgen(js_name = getParentId, unchecked_return_type = "string | null")]
    pub fn get_parent_id(&self, collection_id: &str, concept_id: &str) -> JsValue {
        crate::js_json::or_null(self.inner.get_parent_id(collection_id, concept_id))
    }

    // =========================================================================
    // Value ID Lookups (for StaticValue compatibility)
    // =========================================================================

    /// Look up a value by its VALUE ID
    ///
    /// This is the primary lookup method used by ViewModels.
    /// Returns full value info including concept ID and language.
    ///
    /// @param collectionId - The collection to search in
    /// @param valueId - The value UUID (not concept UUID)
    /// @returns RdmValueInfo object, or null if not found
    #[wasm_bindgen(js_name = lookupValue)]
    pub fn lookup_value(&self, collection_id: &str, value_id: &str) -> Result<JsValue, JsError> {
        match self.inner.lookup_value_info(collection_id, value_id) {
            Some(info) => crate::js_json::to_value(&info)
                .map_err(|e| JsError::new(&format!("Serialization error: {}", e))),
            None => Ok(JsValue::NULL),
        }
    }

    /// Get concept ID from value ID
    ///
    /// Returns the concept ID that contains the given value ID.
    ///
    /// @param collectionId - The collection to search in
    /// @param valueId - The value UUID
    /// @returns The concept ID, or null if not found
    #[wasm_bindgen(js_name = getConceptIdForValue, unchecked_return_type = "string | null")]
    pub fn get_concept_id_for_value(&self, collection_id: &str, value_id: &str) -> JsValue {
        crate::js_json::or_null(
            self.inner
                .get_concept_id_for_value(collection_id, value_id)
                .map(|s| s.to_string()),
        )
    }

    /// Validate that a value exists in a collection
    ///
    /// @param collectionId - The collection to check
    /// @param valueId - The value UUID to validate
    /// @returns true if the value exists
    #[wasm_bindgen(js_name = validateValue)]
    pub fn validate_value(&self, collection_id: &str, value_id: &str) -> bool {
        self.inner.validate_value(collection_id, value_id)
    }

    /// Add collection(s) from SKOS RDF/XML.
    ///
    /// Parses the XML, converts each ConceptScheme/Collection to an
    /// RdmCollection, and inserts them into the cache.  Returns the
    /// list of collection IDs that were added.
    ///
    /// This is the XML counterpart to `addCollectionFromJson` — use it
    /// as a fallback when the JSON endpoint is unavailable.
    #[wasm_bindgen(js_name = addCollectionsFromSkosXml)]
    pub fn add_collections_from_skos_xml(
        &mut self,
        xml_content: &str,
        base_uri: &str,
    ) -> Result<Vec<String>, JsError> {
        use alizarin_core::skos::parse_skos_to_collections;
        let collections =
            parse_skos_to_collections(xml_content, base_uri).map_err(|e| JsError::new(&e))?;
        Ok(self.inner.add_from_skos_collections(&collections))
    }

    // =========================================================================
    // Collections and editing: core's, as NAPI's and Python's
    // =========================================================================

    /// Add (merging into any of the same id) a collection as `getCollection`
    /// gives it: `{id, name, concepts}`.
    #[wasm_bindgen(js_name = addCollection)]
    pub fn add_collection(&mut self, collection: JsValue) -> Result<(), JsError> {
        let collection: RdmCollection = crate::js_json::from_value(collection)
            .map_err(|e| JsError::new(&format!("Invalid collection: {e}")))?;
        self.inner.add_collection(collection);
        Ok(())
    }

    /// A collection as core serialises it, `{id, name, concepts}`, or null.
    #[wasm_bindgen(js_name = getCollection)]
    pub fn get_collection(&self, collection_id: &str) -> Result<JsValue, JsError> {
        to_js_or_null(self.inner.get_collection(collection_id))
    }

    /// Remove a collection, as `removeCollection` without its result.
    #[wasm_bindgen(js_name = clearCollection)]
    pub fn clear_collection(&mut self, collection_id: &str) {
        self.inner.remove_collection(collection_id);
    }

    /// Whether a concept is in a collection.
    #[wasm_bindgen(js_name = validateConcept)]
    pub fn validate_concept(&self, collection_id: &str, concept_id: &str) -> bool {
        self.inner.validate_concept(collection_id, concept_id)
    }

    /// The one concept with label `label` in a collection, or null if none or
    /// several.
    #[wasm_bindgen(js_name = lookupByLabel)]
    pub fn lookup_by_label(&self, collection_id: &str, label: &str) -> Result<JsValue, JsError> {
        to_js_or_null(self.inner.lookup_by_label(collection_id, label))
    }

    /// Every concept with label `label` in a collection.
    #[wasm_bindgen(js_name = lookupAllByLabel)]
    pub fn lookup_all_by_label(
        &self,
        collection_id: &str,
        label: &str,
    ) -> Result<JsValue, JsError> {
        to_js(&self.inner.lookup_all_by_label(collection_id, label))
    }

    /// Every concept matching `query` in any collection, as `[collectionId,
    /// concept]` pairs.
    #[wasm_bindgen(js_name = searchAll)]
    pub fn search_all(&self, query: &str, language: Option<String>) -> Result<JsValue, JsError> {
        to_js(&self.inner.search_all_owned(query, language.as_deref()))
    }

    /// Add `labels` (strings or `{language: label}` objects) to a collection as
    /// top-level concepts, skipping those already there: how many were added.
    #[wasm_bindgen(js_name = updateCollection)]
    pub fn update_collection(
        &mut self,
        collection_id: &str,
        labels: JsValue,
    ) -> Result<usize, JsError> {
        self.inner
            .update_collection(collection_id, &rdm_labels(labels)?)
            .map_err(|e| JsError::new(&e))
    }

    /// Add a nested `{label: null | {child: …}}` structure to a collection, in
    /// its key order, skipping labels already there: how many were added.
    #[wasm_bindgen(js_name = updateCollectionNested)]
    pub fn update_collection_nested(
        &mut self,
        collection_id: &str,
        structure: JsValue,
    ) -> Result<usize, JsError> {
        self.inner
            .update_collection_nested(collection_id, &nested_labels(&structure)?)
            .map_err(|e| JsError::new(&e))
    }

    /// The free `treeToTiles` (same arguments), its concept values resolving
    /// against this cache first.
    #[wasm_bindgen(js_name = treeToTiles)]
    #[allow(clippy::too_many_arguments)]
    pub fn tree_to_tiles(
        &self,
        tree_json: &str,
        graph_id: &str,
        resource_id: Option<String>,
        id_key: Option<String>,
        from_camel: Option<bool>,
        strict: Option<bool>,
        random_ids: Option<bool>,
        scopes: Option<String>,
        tile_namespace: Option<String>,
    ) -> Result<JsValue, JsError> {
        crate::batch_conversion::tree_to_tiles_against(
            Some(&self.inner),
            tree_json,
            graph_id,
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
    #[wasm_bindgen(js_name = batchTreesToTiles)]
    #[allow(clippy::too_many_arguments)]
    pub fn batch_trees_to_tiles(
        &self,
        trees_json: &str,
        graph_id: &str,
        id_keys: Option<Vec<String>>,
        from_camel: Option<bool>,
        strict: Option<bool>,
        random_ids: Option<bool>,
        resolve_markers: Option<bool>,
        scopes: Option<String>,
        skip_extensions: Option<bool>,
        tile_namespace: Option<String>,
    ) -> Result<JsValue, JsError> {
        crate::batch_conversion::batch_trees_to_tiles_against(
            Some(&self.inner),
            trees_json,
            graph_id,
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
    #[wasm_bindgen(js_name = validateConceptValues)]
    pub fn validate_concept_values(
        &self,
        resources_json: &str,
        graph_id: &str,
    ) -> Result<JsValue, JsError> {
        crate::batch_conversion::validate_concept_values_against(
            resources_json,
            graph_id,
            Some(&self.inner),
        )
    }

    /// Add the SKOS collection in `jsonStr` (one, or an array), as NAPI's:
    /// the fields it could not read, as `concept <id>: <field>`.
    #[wasm_bindgen(js_name = loadCollectionJson)]
    pub fn load_collection_json(&mut self, json_str: &str) -> Result<Vec<String>, JsError> {
        self.inner
            .load_skos_json(json_str)
            .map_err(|e| JsError::new(&e))
    }

    /// Add the SKOS collections in `jsonStr` (an array, or one), as NAPI's:
    /// the fields they could not read.
    #[wasm_bindgen(js_name = loadFromSkosJson)]
    pub fn load_from_skos_json(&mut self, json_str: &str) -> Result<Vec<String>, JsError> {
        self.load_collection_json(json_str)
    }

    /// Clear all cached collections
    #[wasm_bindgen]
    pub fn clear(&mut self) {
        self.inner.clear();
    }

    /// Remove a specific collection from the cache
    #[wasm_bindgen(js_name = removeCollection)]
    pub fn remove_collection(&mut self, collection_id: &str) -> bool {
        self.inner.remove_collection(collection_id)
    }

    /// Get number of cached collections
    #[wasm_bindgen(getter)]
    pub fn length(&self) -> usize {
        self.inner.len()
    }
}

impl Default for WasmRdmCache {
    fn default() -> Self {
        Self::new()
    }
}

// =============================================================================
// Internal API for use by instance_wrapper
// =============================================================================

impl WasmRdmCache {
    /// Get the inner RdmCache (for internal use)
    pub(crate) fn inner(&self) -> &RdmCache {
        &self.inner
    }
}

// =============================================================================
// Global RDM Cache (delegates to alizarin_core)
// =============================================================================

/// Set the global RDM cache from a WasmRdmCache instance.
#[wasm_bindgen(js_name = setGlobalRdmCache)]
pub fn set_global_rdm_cache(cache: &WasmRdmCache) {
    alizarin_core::set_global_rdm_cache(cache.inner.clone());
}

/// Check if a global RDM cache has been set.
#[wasm_bindgen(js_name = hasGlobalRdmCache)]
pub fn has_global_rdm_cache() -> bool {
    alizarin_core::has_global_rdm_cache()
}

/// Clear the global RDM cache.
#[wasm_bindgen(js_name = clearGlobalRdmCache)]
pub fn clear_global_rdm_cache() {
    alizarin_core::clear_global_rdm_cache();
}

// =============================================================================
// What loaded value caches (`__cache`) hold
// =============================================================================

/// Value `valueId` of collection `collectionId` as loaded value caches hold
/// it, `{id, value, conceptId, language}`, or null: a renderer's fallback
/// when the RDM cache lacks the collection. A cache holds only the concepts
/// its resource uses, so null is "not cached", not "not in the collection".
#[wasm_bindgen(js_name = cachedConceptValue)]
pub fn cached_concept_value(collection_id: &str, value_id: &str) -> Result<JsValue, JsError> {
    crate::js_json::to_value(&alizarin_core::value_cache::cached_concept_value(
        collection_id,
        value_id,
    ))
    .map_err(|e| JsError::new(&format!("Failed to serialize result: {}", e)))
}

/// Entry `key` of extension store `store` as loaded value caches hold it
/// (what a handler's `cacheEntries` gave for that key), or null.
#[wasm_bindgen(js_name = extensionCacheEntry)]
pub fn extension_cache_entry(store: &str, key: &str) -> Result<JsValue, JsError> {
    crate::js_json::to_value(&alizarin_core::value_cache::extension_cache_entry(
        store, key,
    ))
    .map_err(|e| JsError::new(&format!("Failed to serialize result: {}", e)))
}

/// Forget the concepts and extension entries value caches loaded.
#[wasm_bindgen(js_name = clearLoadedValueCaches)]
pub fn clear_loaded_value_caches() {
    alizarin_core::value_cache::clear_loaded_value_caches();
}

/// Add SKOS XML collections to the global RDM cache (auto-creates if needed).
#[wasm_bindgen(js_name = addToGlobalRdmCacheFromSkosXml)]
pub fn add_to_global_rdm_cache_from_skos_xml(
    xml_content: &str,
    base_uri: &str,
) -> Result<Vec<String>, JsError> {
    alizarin_core::add_to_global_rdm_cache_from_skos_xml(xml_content, base_uri)
        .map_err(|e| JsError::new(&e))
}

/// Add a collection (`{id, name, concepts}`, as a cache's `addCollection`
/// takes it) to the global RDM cache (auto-creates if needed).
#[wasm_bindgen(js_name = addCollectionToGlobalRdmCache)]
pub fn add_collection_to_global_rdm_cache(collection: JsValue) -> Result<(), JsError> {
    let collection: RdmCollection = crate::js_json::from_value(collection)
        .map_err(|e| JsError::new(&format!("Invalid collection: {e}")))?;
    alizarin_core::add_collection_to_global_rdm_cache(collection);
    Ok(())
}

/// Remove a collection from the global RDM cache.
#[wasm_bindgen(js_name = removeFromGlobalRdmCache)]
pub fn remove_from_global_rdm_cache(collection_id: &str) -> bool {
    alizarin_core::remove_from_global_rdm_cache(collection_id)
}

/// Lookup a label in the global RDM cache.
#[wasm_bindgen(js_name = globalRdmLookupLabel, unchecked_return_type = "string | null")]
pub fn global_rdm_lookup_label(collection_id: &str, concept_id: &str, language: &str) -> JsValue {
    crate::js_json::or_null(alizarin_core::global_rdm_lookup_label(
        collection_id,
        concept_id,
        language,
    ))
}

/// Check if a collection exists in the global RDM cache.
#[wasm_bindgen(js_name = globalRdmHasCollection)]
pub fn global_rdm_has_collection(collection_id: &str) -> bool {
    alizarin_core::global_rdm_has_collection(collection_id)
}

/// Get parent concept ID from the global RDM cache.
#[wasm_bindgen(js_name = globalRdmGetParentId, unchecked_return_type = "string | null")]
pub fn global_rdm_get_parent_id(collection_id: &str, concept_id: &str) -> JsValue {
    crate::js_json::or_null(alizarin_core::global_rdm_get_parent_id(
        collection_id,
        concept_id,
    ))
}

/// Get all collection IDs from the global RDM cache.
#[wasm_bindgen(js_name = globalRdmGetCollectionIds)]
pub fn global_rdm_get_collection_ids() -> Vec<String> {
    alizarin_core::global_rdm_get_collection_ids()
}

// Global-cache reads and editing: core's, as NAPI's and Python's.

/// A copy of the global RDM cache, or null if none is set.
#[wasm_bindgen(js_name = getGlobalRdmCache, unchecked_return_type = "WasmRdmCache | null")]
pub fn get_global_rdm_cache() -> JsValue {
    alizarin_core::get_global_rdm_cache()
        .map_or(JsValue::NULL, |inner| WasmRdmCache { inner }.into())
}

/// Value `valueId` of a collection in the global RDM cache, as
/// `{id, value, conceptId, language}`, or null.
#[wasm_bindgen(js_name = globalRdmLookupValue)]
pub fn global_rdm_lookup_value(collection_id: &str, value_id: &str) -> Result<JsValue, JsError> {
    to_js_or_null(alizarin_core::global_rdm_lookup_value(collection_id, value_id).as_ref())
}

/// A concept's preferred label in `language` (else English, else its first)
/// in the global RDM cache, as `{id, value, conceptId, language}`, or null.
#[wasm_bindgen(js_name = globalRdmConceptPrefLabel)]
pub fn global_rdm_concept_pref_label(
    collection_id: &str,
    concept_id: &str,
    language: &str,
) -> Result<JsValue, JsError> {
    to_js_or_null(
        alizarin_core::global_rdm_concept_pref_label(collection_id, concept_id, language).as_ref(),
    )
}

/// Add the SKOS collections in `jsonContent` (one or an array) to the global
/// RDM cache: their ids.
#[wasm_bindgen(js_name = addToGlobalRdmCacheFromSkosJson)]
pub fn add_from_skos_json_to_global_cache(json_content: &str) -> Result<Vec<String>, JsError> {
    alizarin_core::add_to_global_rdm_cache_from_skos_json(json_content)
        .map_err(|e| JsError::new(&e))
}

/// Fold `sourceIds` into collection `targetId` in the global RDM cache,
/// removing the other sources: how many were removed.
#[wasm_bindgen(js_name = composeCollectionsInGlobalRdmCache)]
pub fn compose_collections_in_global_cache(
    target_id: &str,
    source_ids: Vec<String>,
    target_name: Option<String>,
) -> usize {
    alizarin_core::compose_collections_in_global_rdm_cache(target_id, target_name, &source_ids)
}

/// The compositions in a CSV (`target`, `sources`, `name`) applied to the
/// global RDM cache: each composed target's id.
#[wasm_bindgen(js_name = composeCollectionsFromCsvInGlobalRdmCache)]
pub fn compose_collections_from_csv_in_global_cache(
    csv_text: &str,
) -> Result<Vec<String>, JsError> {
    alizarin_core::compose_collections_from_csv_in_global_rdm_cache(csv_text)
        .map_err(|e| JsError::new(&e))
}

/// `updateCollection` on the global RDM cache's collection.
#[wasm_bindgen(js_name = updateCollectionInGlobalRdmCache)]
pub fn update_collection_in_global_cache(
    collection_id: &str,
    labels: JsValue,
) -> Result<usize, JsError> {
    alizarin_core::update_collection_in_global_rdm_cache(collection_id, &rdm_labels(labels)?)
        .map_err(|e| JsError::new(&e))
}

/// `updateCollectionNested` on the global RDM cache's collection.
#[wasm_bindgen(js_name = updateCollectionNestedInGlobalRdmCache)]
pub fn update_collection_nested_in_global_cache(
    collection_id: &str,
    structure: JsValue,
) -> Result<usize, JsError> {
    alizarin_core::update_collection_nested_in_global_rdm_cache(
        collection_id,
        &nested_labels(&structure)?,
    )
    .map_err(|e| JsError::new(&e))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_concept_label_lookup() {
        let mut cache = WasmRdmCache::new();

        let concepts_json = r#"[
            {
                "id": "concept-1",
                "prefLabel": {"en": "English Label", "de": "German Label"}
            },
            {
                "id": "concept-2",
                "prefLabel": {"en": "Second Concept"}
            }
        ]"#;

        cache
            .add_collection_from_json("collection-1", concepts_json)
            .unwrap();

        assert!(cache.has_collection("collection-1"));
        assert!(!cache.has_collection("collection-2"));

        // The binding returns a JsValue (null when absent): check the lookup it
        // wraps, which native tests can call.
        assert_eq!(
            cache.inner.lookup_label("collection-1", "concept-1", "en"),
            Some("English Label".to_string())
        );
        assert_eq!(
            cache.inner.lookup_label("collection-1", "concept-1", "de"),
            Some("German Label".to_string())
        );
        // Fallback to en
        assert_eq!(
            cache.inner.lookup_label("collection-1", "concept-1", "fr"),
            Some("English Label".to_string())
        );
        // Not found
        assert_eq!(
            cache.inner.lookup_label("collection-1", "concept-3", "en"),
            None
        );
    }

    #[test]
    fn test_clear_cache() {
        let mut cache = WasmRdmCache::new();

        cache
            .add_collection_from_json("coll-1", r#"[{"id": "c1", "prefLabel": {"en": "C1"}}]"#)
            .unwrap();
        cache
            .add_collection_from_json("coll-2", r#"[{"id": "c2", "prefLabel": {"en": "C2"}}]"#)
            .unwrap();

        assert_eq!(cache.get_collection_ids().len(), 2);

        cache.clear();
        assert_eq!(cache.get_collection_ids().len(), 0);
    }

    #[test]
    fn test_value_id_methods() {
        let mut cache = WasmRdmCache::new();

        // JSON with explicit value IDs
        let concepts_json = r#"[
            {
                "id": "concept-1",
                "prefLabels": {
                    "en": { "id": "value-1-en", "value": "English Label" }
                }
            }
        ]"#;

        cache
            .add_collection_from_json("coll-1", concepts_json)
            .unwrap();

        // Test get_concept_id_for_value
        assert_eq!(
            cache.inner.get_concept_id_for_value("coll-1", "value-1-en"),
            Some("concept-1")
        );
        assert_eq!(
            cache
                .inner
                .get_concept_id_for_value("coll-1", "nonexistent"),
            None
        );

        // Test validate_value
        assert!(cache.validate_value("coll-1", "value-1-en"));
        assert!(!cache.validate_value("coll-1", "nonexistent"));

        // Note: lookup_value returns JsValue which can't be easily tested
        // outside WASM context. The underlying logic is tested in alizarin-core.
    }

    #[test]
    fn test_get_parent_id() {
        let mut cache = WasmRdmCache::new();

        let concepts_json = r#"[
            {
                "id": "parent-concept",
                "prefLabel": {"en": "Parent"}
            },
            {
                "id": "child-concept",
                "prefLabel": {"en": "Child"},
                "broader": ["parent-concept"]
            }
        ]"#;

        cache
            .add_collection_from_json("coll-1", concepts_json)
            .unwrap();

        // Child should have parent
        assert_eq!(
            cache.inner.get_parent_id("coll-1", "child-concept"),
            Some("parent-concept".to_string())
        );

        // Parent has no parent (top-level)
        assert_eq!(cache.inner.get_parent_id("coll-1", "parent-concept"), None);
    }
}
