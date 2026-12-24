//! WASM bindings for alizarin-datetime-core: the `duration` and
//! `relative-time` handlers' callbacks, for `@alizarin/datetime` to register
//! with `registerExtensionHandler`, once per datatype. Each takes the datatype
//! first, as the native handlers' callbacks are the same code for both.

use serde_json::Value;
use wasm_bindgen::prelude::*;

fn from_js(value: JsValue, what: &str) -> Result<Value, JsError> {
    alizarin_extension_api::js_json::from_value(value)
        .map_err(|e| JsError::new(&format!("Failed to parse {what}: {e}")))
}

fn to_js(value: &impl serde::Serialize) -> Result<JsValue, JsError> {
    alizarin_extension_api::js_json::to_value(value)
        .map_err(|e| JsError::new(&format!("Failed to serialize result: {e}")))
}

fn optional(value: JsValue, what: &str) -> Result<Option<Value>, JsError> {
    if value.is_null() || value.is_undefined() {
        return Ok(None);
    }
    from_js(value, what).map(Some)
}

fn parse(text: &str, what: &str) -> Result<Value, JsError> {
    serde_json::from_str(text).map_err(|e| JsError::new(&format!("Failed to parse {what}: {e}")))
}

fn coerced(tile: Value, display: Value) -> Value {
    serde_json::json!({ "tileData": tile, "displayValue": display })
}

/// What the datatypes declare, as the native handlers do.
#[wasm_bindgen(js_name = datetimeDeclarations)]
pub fn datetime_declarations() -> Result<JsValue, JsError> {
    to_js(&parse(
        alizarin_datetime_core::DECLARATIONS,
        "declarations",
    )?)
}

/// Coerce a value against its node's config: `{ tileData, displayValue }`.
/// Throws for text that isn't an ISO 8601 duration on the node's scale.
#[wasm_bindgen(js_name = coerceDatetime)]
pub fn coerce_datetime(
    datatype: &str,
    value: JsValue,
    node_config: JsValue,
) -> Result<JsValue, JsError> {
    let (tile, display) = alizarin_datetime_core::coerce(
        datatype,
        &from_js(value, "value")?,
        optional(node_config, "config")?.as_ref(),
    )
    .map_err(|e| JsError::new(&e))?;
    to_js(&coerced(tile, display))
}

/// [`coerce_datetime`] over JSON text, for the host's `coerceJson`.
#[wasm_bindgen(js_name = coerceDatetimeJson)]
pub fn coerce_datetime_json(
    datatype: &str,
    value: &str,
    node_config: Option<String>,
) -> Result<String, JsError> {
    let config = node_config.map(|c| parse(&c, "config")).transpose()?;
    let (tile, display) =
        alizarin_datetime_core::coerce(datatype, &parse(value, "value")?, config.as_ref())
            .map_err(|e| JsError::new(&e))?;
    serde_json::to_string(&coerced(tile, display))
        .map_err(|e| JsError::new(&format!("Failed to serialize result: {e}")))
}

fn display(text: Option<String>) -> JsValue {
    text.map_or(JsValue::NULL, |t| JsValue::from_str(&t))
}

/// A value's display text, on its node's scale: its ISO 8601 duration, or
/// null for no value.
#[wasm_bindgen(
    js_name = renderDatetimeDisplay,
    unchecked_return_type = "string | null"
)]
pub fn render_datetime_display(
    datatype: &str,
    value: JsValue,
    node_config: JsValue,
) -> Result<JsValue, JsError> {
    let Some(value) = optional(value, "value")? else {
        return Ok(JsValue::NULL);
    };
    alizarin_datetime_core::render_display(
        datatype,
        &value,
        optional(node_config, "config")?.as_ref(),
    )
    .map(display)
    .map_err(|e| JsError::new(&e))
}

/// [`render_datetime_display`] over JSON text, for the host's
/// `renderDisplayJson`.
#[wasm_bindgen(
    js_name = renderDatetimeDisplayJson,
    unchecked_return_type = "string | null"
)]
pub fn render_datetime_display_json(
    datatype: &str,
    value: Option<String>,
    node_config: Option<String>,
) -> Result<JsValue, JsError> {
    let Some(value) = value else {
        return Ok(JsValue::NULL);
    };
    let config = node_config.map(|c| parse(&c, "config")).transpose()?;
    alizarin_datetime_core::render_display(datatype, &parse(&value, "value")?, config.as_ref())
        .map(display)
        .map_err(|e| JsError::new(&e))
}

/// A value's `Ordered` index spec, or null (no value, or a `relative-time` on
/// another epoch than its node's).
#[wasm_bindgen(js_name = datetimeIndexSpec)]
pub fn datetime_index_spec(
    datatype: &str,
    value: JsValue,
    node_config: JsValue,
) -> Result<JsValue, JsError> {
    let spec = alizarin_datetime_core::index_spec(
        datatype,
        &from_js(value, "value")?,
        optional(node_config, "config")?.as_ref(),
    )
    .map_err(|e| JsError::new(&e))?;
    to_js(&spec)
}

/// Whether a node may take config `new`, given its current `old` (null for a
/// new node): why not, as the host's `checkNodeConfig` reads a string, or
/// null.
#[wasm_bindgen(js_name = checkDatetimeConfig, unchecked_return_type = "string | null")]
pub fn check_datetime_config(
    datatype: &str,
    old: JsValue,
    new: JsValue,
) -> Result<JsValue, JsError> {
    let old = optional(old, "old config")?;
    let new = optional(new, "config")?.unwrap_or(Value::Null);
    Ok(
        match alizarin_datetime_core::check_node_config(datatype, old.as_ref(), &new) {
            Ok(()) => JsValue::NULL,
            Err(e) => JsValue::from_str(&e),
        },
    )
}
