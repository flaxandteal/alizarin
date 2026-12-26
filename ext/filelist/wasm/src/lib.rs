//! WASM bindings for alizarin-filelist-core.
//!
//! Exposes file-list coercion and display rendering to JavaScript,
//! delegating to the shared Rust implementation.

use wasm_bindgen::prelude::*;

/// What the `file-list` datatype brings with it (its value is a list), for
/// the handler's `declarations`: the same as the native handlers'.
#[wasm_bindgen(js_name = fileListDeclarations)]
pub fn file_list_declarations() -> Result<JsValue, JsError> {
    let declarations: serde_json::Value =
        serde_json::from_str(alizarin_filelist_core::DECLARATIONS)
            .map_err(|e| JsError::new(&e.to_string()))?;
    alizarin_extension_api::js_json::to_value(&declarations)
        .map_err(|e| JsError::new(&e.to_string()))
}

/// Coerce a file-list value, sanitizing metadata fields.
///
/// Handles: null metadata → omitted, bare strings → i18n dicts,
/// missing index → auto-assigned.
///
/// @param value - Array of file objects, single file object, or null
/// @returns `{ tileData, displayValue }` with sanitized file-list data
#[wasm_bindgen(js_name = coerceFileList)]
pub fn coerce_file_list(value: JsValue) -> Result<JsValue, JsError> {
    let json: serde_json::Value = alizarin_extension_api::js_json::from_value(value)
        .map_err(|e| JsError::new(&format!("Failed to parse value: {}", e)))?;

    let (tile_data, display_value) =
        alizarin_filelist_core::coerce_filelist_value(&json).map_err(|e| JsError::new(&e))?;

    let result = serde_json::json!({
        "tileData": tile_data,
        "displayValue": display_value,
    });

    alizarin_extension_api::js_json::to_value(&result)
        .map_err(|e| JsError::new(&format!("Failed to serialize result: {}", e)))
}

/// Render a file-list value to a display string.
///
/// @param tileData - The file-list tile data (array or single object)
/// @param language - Language code for display (e.g. "en")
/// @returns Display string or null
#[wasm_bindgen(js_name = renderFileListDisplay, unchecked_return_type = "string | null")]
pub fn render_file_list_display(tile_data: JsValue, language: &str) -> Result<JsValue, JsError> {
    let json: serde_json::Value = alizarin_extension_api::js_json::from_value(tile_data)
        .map_err(|e| JsError::new(&format!("Failed to parse tile data: {}", e)))?;

    let display = alizarin_filelist_core::render_filelist_display_value(&json, Some(language))
        .map_err(|e| JsError::new(&e))?;
    Ok(alizarin_extension_api::js_json::or_null(
        Some(display).filter(|d| !d.is_empty()),
    ))
}

/// [`coerce_file_list`] over JSON text, for the host's `coerceJson`: the
/// value in as text, the `{ tileData, displayValue }` out as text.
#[wasm_bindgen(js_name = coerceFileListJson)]
pub fn coerce_file_list_json(value: &str) -> Result<String, JsError> {
    let json: serde_json::Value = serde_json::from_str(value)
        .map_err(|e| JsError::new(&format!("Failed to parse value: {e}")))?;
    let (tile_data, display_value) =
        alizarin_filelist_core::coerce_filelist_value(&json).map_err(|e| JsError::new(&e))?;
    serde_json::to_string(&serde_json::json!({
        "tileData": tile_data,
        "displayValue": display_value,
    }))
    .map_err(|e| JsError::new(&format!("Failed to serialize result: {e}")))
}

/// [`render_file_list_display`] over JSON text, for the host's
/// `renderDisplayJson`.
#[wasm_bindgen(
    js_name = renderFileListDisplayJson,
    unchecked_return_type = "string | null"
)]
pub fn render_file_list_display_json(
    tile_data: Option<String>,
    language: &str,
) -> Result<JsValue, JsError> {
    let Some(tile_data) = tile_data else {
        return Ok(JsValue::NULL);
    };
    let json: serde_json::Value = serde_json::from_str(&tile_data)
        .map_err(|e| JsError::new(&format!("Failed to parse tile data: {e}")))?;
    // As the object path's `tileData ? render(...) : null`: nothing to show
    // for a falsy value.
    if alizarin_extension_api::js_json::is_falsy(&json) {
        return Ok(JsValue::NULL);
    }
    let display = alizarin_filelist_core::render_filelist_display_value(&json, Some(language))
        .map_err(|e| JsError::new(&e))?;
    Ok(alizarin_extension_api::js_json::or_null(
        Some(display).filter(|d| !d.is_empty()),
    ))
}

/// A node's file-list values' render leaves (each a list of `file` leaves,
/// or null), over JSON text: `valuesJson` is the values' array. As the NAPI
/// and Python handlers' `render_leaves`; the host's `renderLeavesJson`, so
/// no JS object is built on either side.
#[wasm_bindgen(js_name = fileListRenderLeavesJson)]
pub fn file_list_render_leaves_json(values_json: &str, language: &str) -> Result<String, JsError> {
    let values: Vec<serde_json::Value> = serde_json::from_str(values_json)
        .map_err(|e| JsError::new(&format!("Failed to parse values: {e}")))?;
    let values: Vec<&serde_json::Value> = values.iter().collect();
    let leaves = alizarin_filelist_core::filelist_render_leaves(&values, Some(language));
    serde_json::to_string(&leaves)
        .map_err(|e| JsError::new(&format!("Failed to serialize render leaves: {e}")))
}
