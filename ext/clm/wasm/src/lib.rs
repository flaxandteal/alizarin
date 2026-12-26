//! WASM bindings for alizarin-clm-core.
//!
//! Exposes `reference` (CLM) coercion, display rendering and node config to
//! JavaScript, delegating to the shared Rust implementation. The `@alizarin/clm`
//! JS package uses these in a handler registered via `registerExtensionHandler`,
//! so the logic lives once in `alizarin-clm-core` rather than reimplemented in
//! TypeScript. (Marker resolution is lazy in JS against the runtime RDM cache.)

use wasm_bindgen::prelude::*;

/// Render a `reference` tile value to a display string.
///
/// Tolerates unresolved `__needs_rdm_label_lookup` markers (falls back to the
/// marker's `label`), matching the browser's lazy-resolution path.
///
/// @param tileData - The reference tile data (array of references / markers, a
///                   single reference object, or null)
/// @param language - Language code for display (e.g. "en")
/// @returns Display string, or null when nothing is renderable
#[wasm_bindgen(js_name = renderReferenceDisplay, unchecked_return_type = "string | null")]
pub fn render_reference_display(tile_data: JsValue, language: &str) -> Result<JsValue, JsError> {
    let json: serde_json::Value = alizarin_extension_api::js_json::from_value(tile_data)
        .map_err(|e| JsError::new(&format!("Failed to parse tile data: {}", e)))?;

    let display = alizarin_clm_core::render_reference_display_tile(&json, Some(language));
    Ok(alizarin_extension_api::js_json::or_null(
        Some(display).filter(|d| !d.is_empty()),
    ))
}

/// A reference node's config from its raw node config:
/// `{controlledList, rdmCollection, multiValue, collectionId}`. The same shape
/// the NAPI and Python handlers supply (one implementation, in
/// `alizarin-clm-core`).
#[wasm_bindgen(js_name = referenceNodeConfig)]
pub fn reference_node_config(config: JsValue) -> Result<JsValue, JsError> {
    let json: serde_json::Value = alizarin_extension_api::js_json::from_value(config)
        .map_err(|e| JsError::new(&format!("Failed to parse node config: {}", e)))?;
    let out = alizarin_clm_core::reference_node_config(&json);
    alizarin_extension_api::js_json::to_value(&out)
        .map_err(|e| JsError::new(&format!("Failed to serialize node config: {}", e)))
}

/// A reference value's index spec: its concepts, in the node's list, as the
/// NAPI and Python handlers' `index_spec` gives it. Core caches them from it.
#[wasm_bindgen(js_name = referenceIndexSpec)]
pub fn reference_index_spec(value: JsValue, config: JsValue) -> Result<JsValue, JsError> {
    let value: serde_json::Value = alizarin_extension_api::js_json::from_value(value)
        .map_err(|e| JsError::new(&format!("Failed to parse value: {e}")))?;
    let config: Option<serde_json::Value> = alizarin_extension_api::js_json::from_value(config)
        .map_err(|e| JsError::new(&format!("Failed to parse node config: {e}")))?;
    let spec = alizarin_clm_core::reference_index_spec(&value, config.as_ref());
    alizarin_extension_api::js_json::to_value(&spec)
        .map_err(|e| JsError::new(&format!("Failed to serialize index spec: {e}")))
}

/// A node's reference values' render leaves (each a `concept_value`, a list
/// of them, or null), over JSON text: `valuesJson` is the values' array,
/// `configJson` the node's config (null for none). As the NAPI and Python
/// handlers' `render_leaves`; the host's `renderLeavesJson`, so no JS
/// object is built on either side.
#[wasm_bindgen(js_name = referenceRenderLeavesJson)]
pub fn reference_render_leaves_json(
    values_json: &str,
    language: &str,
    config_json: Option<String>,
) -> Result<String, JsError> {
    let values: Vec<serde_json::Value> = serde_json::from_str(values_json)
        .map_err(|e| JsError::new(&format!("Failed to parse values: {e}")))?;
    let config: Option<serde_json::Value> = config_json
        .as_deref()
        .map(serde_json::from_str)
        .transpose()
        .map_err(|e| JsError::new(&format!("Failed to parse node config: {e}")))?;
    let values: Vec<&serde_json::Value> = values.iter().collect();
    let leaves =
        alizarin_clm_core::reference_render_leaves(&values, config.as_ref(), Some(language));
    serde_json::to_string(&leaves)
        .map_err(|e| JsError::new(&format!("Failed to serialize render leaves: {e}")))
}

/// Set the base URI reference item URIs are built on, as Python's
/// `set_clm_base_uri` does (e.g. Arches' `PUBLIC_SERVER_ADDRESS` +
/// `plugins/controlled-list-manager/item/`).
#[wasm_bindgen(js_name = setClmBaseUri)]
pub fn set_clm_base_uri(uri: &str) {
    alizarin_clm_core::set_clm_base_uri(uri);
}

/// The base URI set with `setClmBaseUri`, or null.
#[wasm_bindgen(js_name = getClmBaseUri, unchecked_return_type = "string | null")]
pub fn get_clm_base_uri() -> JsValue {
    alizarin_extension_api::js_json::or_null(alizarin_clm_core::get_clm_base_uri())
}

/// Clear the base URI, back to clm's default.
#[wasm_bindgen(js_name = clearClmBaseUri)]
pub fn clear_clm_base_uri() {
    alizarin_clm_core::clear_clm_base_uri();
}

/// The URI of the list item `itemId` (a UUID), on the base URI: what a
/// reference gets when its concept has no URI of its own.
#[wasm_bindgen(js_name = buildItemUri)]
pub fn build_item_uri(item_id: &str) -> Result<String, JsError> {
    alizarin_clm_core::try_build_item_uri(item_id).map_err(|e| JsError::new(&e))
}

/// `clm.reference_change_collection` on `graph` (a StaticGraph's JSON):
/// the mutated graph. The same Rust as the NAPI and Python handlers; JS
/// registers it with `registerExtensionMutation`.
#[wasm_bindgen(js_name = referenceChangeCollection)]
pub fn reference_change_collection(graph: JsValue, params: JsValue) -> Result<JsValue, JsError> {
    let mut graph: serde_json::Value = alizarin_extension_api::js_json::from_value(graph)
        .map_err(|e| JsError::new(&format!("Failed to parse graph: {}", e)))?;
    let params: serde_json::Value = alizarin_extension_api::js_json::from_value(params)
        .map_err(|e| JsError::new(&format!("Failed to parse params: {}", e)))?;
    alizarin_clm_core::mutation::reference_change_collection(&mut graph, &params)
        .map_err(|e| JsError::new(&e))?;
    alizarin_extension_api::js_json::to_value(&graph)
        .map_err(|e| JsError::new(&format!("Failed to serialize graph: {}", e)))
}

/// Coerce a `reference` value (a label, a list item id, or an array of them)
/// to its tile data, as the native handlers' `coerce` does: the same Rust, so
/// a pre-formed reference object is refused on every binding.
///
/// @param value - A label string, list item UUID, or an array of them
/// @param config - The node's config (`controlledList`, `multiValue`), or null
/// @returns `{ tileData, displayValue }`
#[wasm_bindgen(js_name = coerceReference)]
pub fn coerce_reference(value: JsValue, config: JsValue) -> Result<JsValue, JsError> {
    let value: serde_json::Value = alizarin_extension_api::js_json::from_value(value)
        .map_err(|e| JsError::new(&format!("Failed to parse value: {e}")))?;
    let config: alizarin_clm_core::ReferenceNodeConfig =
        if config.is_null() || config.is_undefined() {
            Default::default()
        } else {
            alizarin_extension_api::js_json::from_value(config).unwrap_or_default()
        };
    let (tile_data, display_value) =
        alizarin_clm_core::coerce_reference_value(&value, &config).map_err(|e| JsError::new(&e))?;
    alizarin_extension_api::js_json::to_value(&serde_json::json!({
        "tileData": tile_data,
        "displayValue": display_value,
    }))
    .map_err(|e| JsError::new(&format!("Failed to serialize result: {e}")))
}

/// [`coerce_reference`] over JSON text, for the host's `coerceJson`: the
/// value and config in as text, the `{ tileData, displayValue }` out as text.
#[wasm_bindgen(js_name = coerceReferenceJson)]
pub fn coerce_reference_json(value: &str, config: Option<String>) -> Result<String, JsError> {
    let value: serde_json::Value = serde_json::from_str(value)
        .map_err(|e| JsError::new(&format!("Failed to parse value: {e}")))?;
    let config: alizarin_clm_core::ReferenceNodeConfig = config
        .and_then(|c| serde_json::from_str(&c).ok())
        .unwrap_or_default();
    let (tile_data, display_value) =
        alizarin_clm_core::coerce_reference_value(&value, &config).map_err(|e| JsError::new(&e))?;
    serde_json::to_string(&serde_json::json!({
        "tileData": tile_data,
        "displayValue": display_value,
    }))
    .map_err(|e| JsError::new(&format!("Failed to serialize result: {e}")))
}

/// [`render_reference_display`] over JSON text, for the host's
/// `renderDisplayJson`.
#[wasm_bindgen(
    js_name = renderReferenceDisplayJson,
    unchecked_return_type = "string | null"
)]
pub fn render_reference_display_json(
    tile_data: Option<String>,
    language: &str,
) -> Result<JsValue, JsError> {
    let Some(tile_data) = tile_data else {
        return Ok(JsValue::NULL);
    };
    let json: serde_json::Value = serde_json::from_str(&tile_data)
        .map_err(|e| JsError::new(&format!("Failed to parse tile data: {e}")))?;
    let display = alizarin_clm_core::render_reference_display_tile(&json, Some(language));
    Ok(alizarin_extension_api::js_json::or_null(
        Some(display).filter(|d| !d.is_empty()),
    ))
}

/// Resolve a `reference` tile's RDM markers (from `coerceReference`) to
/// references, as the native handlers' `resolve_markers` does: the same Rust,
/// looking concepts up through the host's `lookups` (`byId(collectionId,
/// conceptId)`, `byLabel(collectionId, label)`), which the host's
/// `resolveMarkers` call hands the handler. A marker nothing matches stays. A
/// bare id resolves in the node's collection, `config.controlledList` (G-15).
/// Unchanged, the tile data comes back as it went in.
#[wasm_bindgen(js_name = resolveReferenceMarkers)]
pub fn resolve_reference_markers(
    tile_data: JsValue,
    language: &str,
    lookups: JsValue,
    config: JsValue,
) -> Result<JsValue, JsError> {
    let value: serde_json::Value =
        alizarin_extension_api::js_json::from_value(tile_data.clone())
            .map_err(|e| JsError::new(&format!("Failed to parse tile data: {e}")))?;
    // Only the collection is needed: read it off the JS object, no conversion
    let collection = (!config.is_null() && !config.is_undefined())
        .then(|| js_sys::Reflect::get(&config, &JsValue::from_str("controlledList")).ok())
        .flatten()
        .and_then(|c| c.as_string());
    let lookup = |name: &str| -> Result<js_sys::Function, JsError> {
        js_sys::Reflect::get(&lookups, &JsValue::from_str(name))
            .ok()
            .and_then(|f| f.dyn_into::<js_sys::Function>().ok())
            .ok_or_else(|| JsError::new(&format!("lookups.{name} must be a function")))
    };
    let (by_id, by_label) = (lookup("byId")?, lookup("byLabel")?);
    let call = |f: &js_sys::Function, collection_id: &str, key: &str| {
        f.call2(&JsValue::NULL, &collection_id.into(), &key.into())
            .ok()
            .filter(|v| !v.is_null() && !v.is_undefined())
            .and_then(|v| alizarin_extension_api::js_json::from_value(v).ok())
    };
    let resolved = alizarin_clm_core::resolve_reference_markers_with_lookups(
        &value,
        language,
        collection.as_deref(),
        |collection_id, concept_id| call(&by_id, collection_id, concept_id),
        |collection_id, label| call(&by_label, collection_id, label),
    )
    .map_err(|e| JsError::new(&e))?;
    match resolved {
        Some(resolved) => alizarin_extension_api::js_json::to_value(&resolved)
            .map_err(|e| JsError::new(&format!("Failed to serialize result: {e}"))),
        None => Ok(tile_data),
    }
}

/// What the `reference` datatype brings with it (its value is a list; its
/// widget), for the handler's `declarations`: the same as the native handlers'.
#[wasm_bindgen(js_name = referenceDeclarations)]
pub fn reference_declarations() -> Result<JsValue, JsError> {
    let declarations: serde_json::Value = serde_json::from_str(alizarin_clm_core::DECLARATIONS)
        .map_err(|e| JsError::new(&e.to_string()))?;
    alizarin_extension_api::js_json::to_value(&declarations)
        .map_err(|e| JsError::new(&e.to_string()))
}

/// Whether a reference node displays as a list (it is multi-valued).
#[wasm_bindgen(js_name = referenceDisplayAsList)]
pub fn reference_display_as_list(config: JsValue) -> bool {
    alizarin_extension_api::js_json::from_value::<serde_json::Value>(config)
        .map(|c| alizarin_clm_core::reference_node_config(&c)["multiValue"] == true)
        .unwrap_or(false)
}

/// The value with the references a realignment changed rewritten (`null` if
/// dropped; the value as it was if it holds none of them; `rewrite` is
/// `{replace, concepts}`): the same Rust as the native handlers'
/// `rewrite_concepts`.
#[wasm_bindgen(js_name = rewriteReferenceConcepts)]
pub fn rewrite_reference_concepts(value: JsValue, rewrite: JsValue) -> Result<JsValue, JsError> {
    let value: serde_json::Value = alizarin_extension_api::js_json::from_value(value)
        .map_err(|e| JsError::new(&e.to_string()))?;
    let rewrite: serde_json::Value = alizarin_extension_api::js_json::from_value(rewrite)
        .map_err(|e| JsError::new(&e.to_string()))?;
    let out = alizarin_clm_core::rewrite_reference_concepts(&value, &rewrite)
        .map_err(|e| JsError::new(&e))?;
    alizarin_extension_api::js_json::to_value(out.as_ref().unwrap_or(&value))
        .map_err(|e| JsError::new(&e.to_string()))
}
