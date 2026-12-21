//! WASM bindings for alizarin-linked-text-core: the `linked-text` handler's
//! callbacks and its render Derive function, for `@alizarin/linked-text` to
//! register with `registerExtensionHandler` and `registerDeriveProvider`.

use wasm_bindgen::prelude::*;

fn from_js(value: JsValue, what: &str) -> Result<serde_json::Value, JsError> {
    alizarin_extension_api::js_json::from_value(value)
        .map_err(|e| JsError::new(&format!("Failed to parse {what}: {e}")))
}

fn to_js(value: &impl serde::Serialize) -> Result<JsValue, JsError> {
    alizarin_extension_api::js_json::to_value(value)
        .map_err(|e| JsError::new(&format!("Failed to serialize result: {e}")))
}

fn config(config: JsValue) -> Result<Option<serde_json::Value>, JsError> {
    if config.is_null() || config.is_undefined() {
        return Ok(None);
    }
    from_js(config, "config").map(Some)
}

/// What the `linked-text` datatype declares, as the native handlers do.
#[wasm_bindgen(js_name = linkedTextDeclarations)]
pub fn linked_text_declarations() -> Result<JsValue, JsError> {
    let declarations: serde_json::Value =
        serde_json::from_str(alizarin_linked_text_core::DECLARATIONS)
            .map_err(|e| JsError::new(&e.to_string()))?;
    to_js(&declarations)
}

/// Coerce a linked-text value against its node's config:
/// `{ tileData, displayValue }`. Throws for a link it can't resolve.
#[wasm_bindgen(js_name = coerceLinkedText)]
pub fn coerce_linked_text(value: JsValue, node_config: JsValue) -> Result<JsValue, JsError> {
    let (tile, resolved) =
        alizarin_linked_text_core::coerce(&from_js(value, "value")?, config(node_config)?.as_ref())
            .map_err(|e| JsError::new(&e))?;
    to_js(&serde_json::json!({ "tileData": tile, "displayValue": resolved }))
}

/// A linked-text value's display text: links as labels, embeds as written.
#[wasm_bindgen(js_name = renderLinkedTextDisplay)]
pub fn render_linked_text_display(value: JsValue, language: &str) -> Result<String, JsError> {
    alizarin_linked_text_core::render_display(&from_js(value, "value")?, Some(language))
        .map_err(|e| JsError::new(&e))
}

/// A linked-text value's search text: plain text, or null.
#[wasm_bindgen(js_name = renderLinkedTextSearch)]
pub fn render_linked_text_search(value: JsValue, language: &str) -> Result<JsValue, JsError> {
    let text = alizarin_linked_text_core::render_search(&from_js(value, "value")?, Some(language))
        .map_err(|e| JsError::new(&e))?;
    to_js(&text)
}

/// The resources a linked-text value links to, as a `Link` index spec, or null.
#[wasm_bindgen(js_name = linkedTextIndexSpec)]
pub fn linked_text_index_spec(value: JsValue, node_config: JsValue) -> Result<JsValue, JsError> {
    let spec = alizarin_linked_text_core::index_spec(
        &from_js(value, "value")?,
        config(node_config)?.as_ref(),
    )
    .map_err(|e| JsError::new(&e))?;
    to_js(&spec)
}

/// The render Derive function, for `registerDeriveProvider("linked-text", …)`.
#[wasm_bindgen(js_name = linkedTextDerive)]
pub fn linked_text_derive(
    resource_id: &str,
    tiles: JsValue,
    config: JsValue,
    lookup: &js_sys::Function,
) -> Result<JsValue, JsError> {
    let ask = |kind: u32, key: &str| -> Option<serde_json::Value> {
        let found = lookup
            .call2(
                &JsValue::NULL,
                &JsValue::from(kind),
                &JsValue::from_str(key),
            )
            .ok()?;
        if found.is_null() || found.is_undefined() {
            return None;
        }
        alizarin_extension_api::js_json::from_value(found).ok()
    };
    let derived = alizarin_linked_text_core::render::derive_json(
        resource_id,
        from_js(tiles, "tiles")?,
        from_js(config, "config")?,
        ask,
    )
    .map_err(|e| JsError::new(&e))?;
    to_js(&derived)
}
