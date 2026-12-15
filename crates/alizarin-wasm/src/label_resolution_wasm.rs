//! WASM bindings for label resolution functions.
//!
//! These wrappers expose the platform-agnostic label resolution logic
//! from alizarin-core to TypeScript/JavaScript via WASM.
//!
//! The approach is designed to work with JS-managed collections:
//! 1. JS calls `buildAliasToCollectionMap` to get alias -> collectionId mapping
//! 2. JS calls `findNeededCollections` to identify which collections to load
//! 3. JS loads them into an `RdmCache` and calls its `resolveLabels`

use alizarin_core::label_resolution::{self, find_needed_collections};
use std::collections::HashMap;
use wasm_bindgen::prelude::*;

/// Build a mapping from node alias to collection ID.
///
/// @param graphJson - JSON string of the graph definition
/// @param resolvableDatatypes - Array of datatypes to resolve (default: concept, concept-list)
/// @param configKeys - Array of config keys to check (default: rdmCollection).
///   An extension datatype with a registered handler names its own collection.
/// @returns Map<string, string> of alias -> collectionId
#[wasm_bindgen(js_name = buildAliasToCollectionMap)]
pub fn wasm_build_alias_to_collection_map(
    graph_json: &str,
    resolvable_datatypes: Option<Vec<String>>,
    config_keys: Option<Vec<String>>,
) -> Result<JsValue, JsError> {
    let registry = crate::extension_registry::build_extension_registry();
    let alias_map = alizarin_core::alias_to_collection_map_from_json(
        graph_json,
        resolvable_datatypes,
        config_keys,
        Some(&registry),
    )
    .map_err(|e| JsError::new(&e))?;

    crate::js_json::to_value(&alias_map)
        .map_err(|e| JsError::new(&format!("Failed to serialize result: {}", e)))
}

/// Find which collections are needed to resolve labels in a tree.
///
/// @param treeJson - JSON string of the tree to scan
/// @param aliasToCollection - Map<string, string> from buildAliasToCollectionMap
/// @returns Array<string> of collection IDs that need to be loaded
#[wasm_bindgen(js_name = findNeededCollections)]
pub fn wasm_find_needed_collections(
    tree_json: &str,
    alias_to_collection: JsValue,
) -> Result<Vec<String>, JsError> {
    let tree: serde_json::Value = serde_json::from_str(tree_json)
        .map_err(|e| JsError::new(&format!("Invalid tree JSON: {}", e)))?;

    let alias_map: HashMap<String, String> = crate::js_json::from_value(alias_to_collection)
        .map_err(|e| JsError::new(&format!("Invalid alias map: {}", e)))?;

    let needed = find_needed_collections(&tree, &alias_map);

    Ok(needed.into_iter().collect())
}

/// The collections a tree's values are looked up in, against the registered
/// graph `graphId` (extension datatypes included), sorted: core's
/// `collections_for_tree_json`, as NAPI's and Python's. js/rdm.ts's
/// `RDM.loadCollectionsForTree` uses it.
#[wasm_bindgen(js_name = collectionsForTree)]
pub fn wasm_collections_for_tree(tree_json: &str, graph_id: &str) -> Result<Vec<String>, JsError> {
    alizarin_core::collections_for_tree_json(tree_json, graph_id).map_err(|e| JsError::new(&e))
}

/// Check if a string is a valid UUID.
///
/// @param s - String to check
/// @returns true if valid UUID
#[wasm_bindgen(js_name = isValidUuid)]
pub fn wasm_is_valid_uuid(s: &str) -> bool {
    label_resolution::is_valid_uuid(s)
}

/// Get the default resolvable datatypes.
///
/// @returns Array of datatype strings: ["concept", "concept-list"]
#[wasm_bindgen(js_name = getDefaultResolvableDatatypes)]
pub fn wasm_get_default_resolvable_datatypes() -> Vec<String> {
    label_resolution::DEFAULT_RESOLVABLE_DATATYPES
        .iter()
        .map(|s| s.to_string())
        .collect()
}

/// Get the default config keys for collection ID lookup.
///
/// @returns Array of config key strings: ["rdmCollection"]
#[wasm_bindgen(js_name = getDefaultConfigKeys)]
pub fn wasm_get_default_config_keys() -> Vec<String> {
    label_resolution::DEFAULT_CONFIG_KEYS
        .iter()
        .map(|s| s.to_string())
        .collect()
}
