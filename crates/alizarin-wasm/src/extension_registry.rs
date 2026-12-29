//! Extension registry for WASM
//!
//! Provides a global registry for JS extensions to register type handlers.
//! This uses the unified ExtensionTypeRegistry from alizarin-core.
//!
//! # Usage from JS
//!
//! ```javascript
//! import { registerExtensionHandler } from 'alizarin-wasm';
//!
//! registerExtensionHandler('reference', {
//!     coerce: (value, config) => ({ tileData: {...}, displayValue: {...} }),
//!     renderDisplay: (tileData, language) => 'Label',
//!     resolveMarkers: (tileData, language) => resolvedTileData,
//! });
//! ```

use alizarin_core::extension_type_registry::{RemoveStep, ValidationResult};
use alizarin_core::{
    CoercionResult, ExtensionError, ExtensionTypeHandler, ExtensionTypeRegistry,
    HandlerCapabilities,
};
use serde_json::Value;
use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::Arc;
use wasm_bindgen::prelude::*;

// Thread-local registry of JS callbacks
// WASM is single-threaded, so thread_local is safe and avoids Send/Sync requirements
thread_local! {
    static JS_TYPE_HANDLERS: RefCell<HashMap<String, JsHandlerCallbacks>> =
        RefCell::new(HashMap::new());
}

/// JS callbacks for a type handler
struct JsHandlerCallbacks {
    coerce_fn: Option<js_sys::Function>,
    /// `coerce` over JSON text, used in its place when given.
    coerce_json_fn: Option<js_sys::Function>,
    render_display_fn: Option<js_sys::Function>,
    /// `renderDisplay` over JSON text, used in its place when given.
    render_display_json_fn: Option<js_sys::Function>,
    resolve_markers_fn: Option<js_sys::Function>,
    validate_fn: Option<js_sys::Function>,
    node_config_fn: Option<js_sys::Function>,
    check_node_config_fn: Option<js_sys::Function>,
    merge_node_configs_fn: Option<js_sys::Function>,
    display_as_list_fn: Option<js_sys::Function>,
    fold_identity_fn: Option<js_sys::Function>,
    fold_fn: Option<js_sys::Function>,
    fold_merge_fn: Option<js_sys::Function>,
    fold_remove_fn: Option<js_sys::Function>,
    fold_may_match_fn: Option<js_sys::Function>,
    rewrite_concepts_fn: Option<js_sys::Function>,
    index_spec_fn: Option<js_sys::Function>,
    cache_entries_fn: Option<js_sys::Function>,
    render_leaves_json_fn: Option<js_sys::Function>,
}

/// An argument to a JS callback: a value converted for this call, or the
/// node's config, converted once per node ([`config_to_js`]).
enum JsArg<'a> {
    Value(Option<&'a Value>),
    Config(Option<&'a Value>),
}

/// Call one of a datatype's JS callbacks with JSON arguments, returning its
/// result. A missing callback or a JS exception is an [`ExtensionError`].
fn call_js(
    datatype: &str,
    name: &str,
    pick: impl Fn(&JsHandlerCallbacks) -> Option<&js_sys::Function>,
    args: &[JsArg],
) -> Result<Option<JsValue>, ExtensionError> {
    JS_TYPE_HANDLERS.with(|handlers| {
        let handlers = handlers.borrow();
        let Some(callback) = handlers.get(datatype).and_then(&pick) else {
            return Ok(None);
        };
        let js_args = js_sys::Array::new();
        for arg in args {
            let js = match arg {
                JsArg::Value(Some(value)) => json_to_js(value).ok_or_else(|| {
                    ExtensionError::new(format!("{datatype}: {name}: argument is not JSON"))
                })?,
                JsArg::Value(None) => JsValue::NULL,
                JsArg::Config(config) => config_to_js(*config),
            };
            js_args.push(&js);
        }
        callback
            .apply(&JsValue::NULL, &js_args)
            .map(Some)
            .map_err(|e| {
                let message = e
                    .as_string()
                    .or_else(|| {
                        js_sys::Reflect::get(&e, &JsValue::from_str("message"))
                            .ok()?
                            .as_string()
                    })
                    .unwrap_or_else(|| "JS error".to_string());
                ExtensionError::new(format!("{datatype}: {name}: {message}"))
            })
    })
}

/// An optional callback from a handler options object.
fn optional_callback(options: &JsValue, name: &str) -> Result<Option<js_sys::Function>, JsValue> {
    let value = js_sys::Reflect::get(options, &JsValue::from_str(name)).map_err(|_| {
        JsValue::from_str(&format!(
            "options must be an object (failed to read '{name}')"
        ))
    })?;
    Ok(value.dyn_into::<js_sys::Function>().ok())
}

/// JSON to a JS value (via JSON text, as the other callbacks do).
fn json_to_js(value: &Value) -> Option<JsValue> {
    js_sys::JSON::parse(&serde_json::to_string(value).ok()?).ok()
}

/// How many node configs [`config_to_js`] holds converted before it starts over.
const JS_CONFIG_CACHE_LIMIT: usize = 512;

thread_local! {
    /// Node configs already converted for JS, by the address of core's
    /// `Value`, each with a copy of the `Value` it was made from.
    static JS_CONFIGS: RefCell<HashMap<usize, (Value, JsValue)>> = RefCell::new(HashMap::new());
}

/// Freeze `js` and everything in it, as `value` describes it.
fn deep_freeze(js: &JsValue, value: &Value) {
    match value {
        Value::Object(map) => {
            for key in map.keys() {
                if let Ok(child) = js_sys::Reflect::get(js, &JsValue::from_str(key)) {
                    deep_freeze(&child, &map[key]);
                }
            }
        }
        Value::Array(items) => {
            for (i, item) in items.iter().enumerate() {
                if let Ok(child) = js_sys::Reflect::get_u32(js, i as u32) {
                    deep_freeze(&child, item);
                }
            }
        }
        _ => return,
    }
    js_sys::Object::freeze(js.unchecked_ref::<js_sys::Object>());
}

/// A node's config for a JS handler, converted once and reused for every
/// value of the node: a handler is called per value, its node's config is
/// the same each time. Core holds each node's config in one place, so it is
/// found by address; the copy kept beside it is compared before reuse, so a
/// freed and reused address with another config converts afresh. Frozen, as
/// every call shares it: a handler cannot change it for the next.
fn config_to_js(config: Option<&Value>) -> JsValue {
    let Some(config) = config.filter(|c| !c.is_null()) else {
        return JsValue::NULL;
    };
    let key = config as *const Value as usize;
    JS_CONFIGS.with(|cache| {
        if let Some((held, js)) = cache.borrow().get(&key) {
            if held == config {
                return js.clone();
            }
        }
        let Some(js) = json_to_js(config) else {
            return JsValue::NULL;
        };
        deep_freeze(&js, config);
        let mut cache = cache.borrow_mut();
        if cache.len() >= JS_CONFIG_CACHE_LIMIT {
            cache.clear();
        }
        cache.insert(key, (config.clone(), js.clone()));
        js
    })
}

/// A JSON argument as JSON text for a `*Json` callback; `null` for none.
fn json_text(value: Option<&Value>) -> Result<JsValue, ExtensionError> {
    match value.filter(|v| !v.is_null()) {
        None => Ok(JsValue::NULL),
        Some(v) => serde_json::to_string(v)
            .map(|text| JsValue::from_str(&text))
            .map_err(|e| ExtensionError::new(format!("Failed to serialize argument: {e}"))),
    }
}

/// What `coerceJson` returns, as JSON text.
#[derive(serde::Deserialize)]
struct CoercedJson {
    #[serde(rename = "tileData")]
    tile_data: Value,
    #[serde(rename = "displayValue")]
    display_value: Value,
}

/// `coerceJson(valueJson, configJson) => resultJson`: the value and config
/// go in as JSON text and the result comes back as it, so neither side
/// builds a JS object only for the other to take apart again. The value is
/// serialised once and the result parsed once.
fn coerce_json(
    coerce_fn: &js_sys::Function,
    value: &Value,
    config: Option<&Value>,
) -> Result<CoercionResult, ExtensionError> {
    let value_text = serde_json::to_string(value)
        .map_err(|e| ExtensionError::new(format!("Failed to serialize value: {e}")))?;
    let result = coerce_fn
        .call2(
            &JsValue::NULL,
            &JsValue::from_str(&value_text),
            &json_text(config)?,
        )
        .map_err(|e| callback_error(&e, "coerceJson"))?;
    let text = result
        .as_string()
        .ok_or_else(|| ExtensionError::new("coerceJson must return JSON text".to_string()))?;
    let coerced: CoercedJson = serde_json::from_str(&text)
        .map_err(|e| ExtensionError::new(format!("Failed to parse coerceJson's result: {e}")))?;
    Ok(CoercionResult::success(
        coerced.tile_data,
        coerced.display_value,
    ))
}

/// `renderDisplayJson(tileJson, language, configJson) => string | null`.
fn render_display_json(
    render_fn: &js_sys::Function,
    tile_data: &Value,
    language: &str,
    config: Option<&Value>,
) -> Result<Option<String>, ExtensionError> {
    let tile_text = json_text(Some(tile_data))?;
    let result = render_fn
        .call3(
            &JsValue::NULL,
            &tile_text,
            &JsValue::from_str(language),
            &json_text(config)?,
        )
        .map_err(|e| callback_error(&e, "renderDisplayJson"))?;
    if result.is_null() || result.is_undefined() {
        Ok(None)
    } else if let Some(s) = result.as_string() {
        Ok(Some(s))
    } else {
        Err(ExtensionError::new(
            "renderDisplayJson must return a string, null, or undefined".to_string(),
        ))
    }
}

/// A JS value back to JSON; `None` for `undefined`/`null` or unserialisable.
fn js_to_json(value: &JsValue) -> Option<Value> {
    if value.is_undefined() || value.is_null() {
        return None;
    }
    serde_json::from_str(&js_sys::JSON::stringify(value).ok()?.as_string()?).ok()
}

/// The concept as the C ABI's lookup callbacks hand it an extension.
fn concept_js(concept: &alizarin_core::rdm_cache::RdmConcept) -> JsValue {
    crate::js_json::to_value(&serde_json::json!({
        "id": concept.id,
        "uri": concept.uri,
        "pref_label": concept.pref_label,
        "alt_labels": concept.alt_labels,
        "scope_notes": concept.scope_note,
        "narrower": concept.narrower,
    }))
    .unwrap_or(JsValue::NULL)
}

type LookupFn = dyn FnMut(String, String) -> JsValue;

/// `{byId, byLabel}` for a JS handler's `resolveMarkers`, over a call's
/// `ConceptSources`. The closures hold a pointer to them, so must not outlive
/// the call: dropping this (at its end) invalidates them in JS.
struct ConceptLookups {
    object: JsValue,
    _by_id: Closure<LookupFn>,
    _by_label: Closure<LookupFn>,
}

impl ConceptLookups {
    fn new(concepts: &alizarin_core::label_resolution::ConceptSources) -> Self {
        // SAFETY: `sources` outlives the closures: both are dropped with this
        // struct before `resolve_markers` (which borrows `concepts`) returns,
        // and wasm-bindgen refuses a call through a dropped closure. The
        // `'static` only erases that borrow's lifetime for the closures' type.
        let sources = (concepts as *const alizarin_core::label_resolution::ConceptSources<'_>)
            .cast::<alizarin_core::label_resolution::ConceptSources<'static>>();
        let by_id = Closure::wrap(Box::new(move |collection_id: String, concept_id: String| {
            unsafe { &*sources }
                .cache_for(&collection_id)
                .and_then(|cache| cache.lookup_concept(&collection_id, &concept_id))
                .map_or(JsValue::NULL, concept_js)
        }) as Box<LookupFn>);
        let by_label = Closure::wrap(Box::new(move |collection_id: String, label: String| {
            unsafe { &*sources }
                .cache_for(&collection_id)
                .and_then(|cache| cache.lookup_by_label(&collection_id, &label))
                .map_or(JsValue::NULL, concept_js)
        }) as Box<LookupFn>);
        let object = js_sys::Object::new();
        let _ = js_sys::Reflect::set(&object, &"byId".into(), by_id.as_ref());
        let _ = js_sys::Reflect::set(&object, &"byLabel".into(), by_label.as_ref());
        ConceptLookups {
            object: object.into(),
            _by_id: by_id,
            _by_label: by_label,
        }
    }
}

/// What a JS callback threw, as the native handlers' errors carry it: an
/// `Error`'s message, or a thrown string; otherwise `<callback> failed`.
fn callback_error(thrown: &JsValue, callback: &str) -> ExtensionError {
    let message = thrown
        .dyn_ref::<js_sys::Error>()
        .map(|e| String::from(e.message()))
        .or_else(|| thrown.as_string())
        .unwrap_or_else(|| format!("JS {callback} callback failed"));
    ExtensionError::new(message)
}

// =============================================================================
// New Unified Extension Handler API
// =============================================================================

/// Register an extension type handler from JS.
///
/// The options object can have any of these callbacks:
/// - `coerce(value, config) => { tileData, displayValue }` - for ETL coercion
/// - `coerceJson(valueJson, configJson) => resultJson` - optional, used in
///   place of `coerce`: the same, over JSON text (`configJson` is null when
///   the node has none). For a handler whose logic is itself WASM, which
///   would otherwise turn a JS object into text and its result back into a
///   JS object, only for the host to do the same again.
/// - `renderDisplay(tileData, language) => string | null` - for display rendering
/// - `renderDisplayJson(tileJson, language, configJson) => string | null` -
///   optional, used in place of `renderDisplay`: the same, over JSON text
/// - `resolveMarkers(tileData, language) => resolvedTileData` - for marker resolution
/// - `nodeConfig(rawConfig) => config | null` - this datatype's node config
/// - `displayAsList(rawConfig) => boolean` - whether values display as a list
/// - `foldIdentity(config) => summary | null`, `fold(acc, values, config) => summary`,
///   `foldMerge(a, b, config) => summary`, and optionally
///   `foldRemove(acc, values, config) => { summary, exact } | null` - this
///   datatype's fold (see `alizarin_core::datatype_fold`). `values` is a batch, so
///   a fold crosses into JS once per batch; throwing fails the fold.
/// - `foldMayMatch(summary, predicate, config) => boolean` - optional,
///   conservative: `false` only if no value folded into `summary` can match
///   `predicate`. A missing callback, a throw or a non-boolean is "maybe".
/// - `rewriteConcepts(value, config, rewrite) => value` - optional: the value
///   with the concepts a realignment changed rewritten (`rewrite` is
///   `{replace, concepts}`, as core's `ExtensionTypeHandler::rewrite_concepts`
///   takes it): `null` if dropped, the value as it was if it holds none
/// - `indexSpec(value, config) => { class, keys } | null` - optional: what the
///   value points to, as core's `IndexSpec` (`class` is `"Link"`,
///   `{"ConceptHierarchical": {collection}}`, `"Ordered"`, `"SpatialBbox"` or
///   `"DetailOnly"`). `Link` keys are cached as related resources and
///   `ConceptHierarchical` keys as concepts when there is no `cacheEntries`
///   (or it gives null)
/// - `cacheEntries(value, config, lookups) => {store: {key: entry}} | null` -
///   optional: what the value needs kept in a resource's value cache
///   (`__cache`) to be rendered without fetching, by a store the extension
///   names (`"geo.styles"`) and the key the value holds, so each is kept
///   once. Loaded, an entry is found with `extensionCacheEntry(store, key)`.
///   `lookups.resource(id)` is a related resource's cache entry (`{datatype,
///   id, type, graphId, title, ...}`), cached with the resource, or null,
///   when the id is reported as an unknown reference; `lookups.byId` and
///   `lookups.byLabel` are `resolveMarkers`'. Throwing is a warning and no
///   entries.
/// - `renderLeavesJson(valuesJson, language, configJson) => leavesJson` -
///   optional, over JSON text only: a node's values (an array) as core's
///   render tree shows them, one entry each, in order: a leaf
///   (`{"@kind", ...}`, e.g. a `concept_value`) or a list of them, for the
///   renderers to link, or null for a text leaf from `renderDisplay`. A
///   render calls it once per node with each distinct value once, so it is
///   crossed once per node, not per value.
///
/// @param datatype - The datatype name (e.g., "reference")
/// @param options - Object with callback functions
#[wasm_bindgen(js_name = registerExtensionHandler)]
pub fn register_extension_handler(datatype: &str, options: JsValue) -> Result<(), JsValue> {
    let coerce_fn = js_sys::Reflect::get(&options, &JsValue::from_str("coerce"))
        .map_err(|_| JsValue::from_str("options must be an object (failed to read 'coerce')"))?;
    let coerce_fn = if coerce_fn.is_function() {
        Some(coerce_fn.dyn_into::<js_sys::Function>().unwrap())
    } else {
        None
    };

    let render_display_fn = js_sys::Reflect::get(&options, &JsValue::from_str("renderDisplay"))
        .map_err(|_| {
            JsValue::from_str("options must be an object (failed to read 'renderDisplay')")
        })?;
    let render_display_fn = if render_display_fn.is_function() {
        Some(render_display_fn.dyn_into::<js_sys::Function>().unwrap())
    } else {
        None
    };

    let resolve_markers_fn = js_sys::Reflect::get(&options, &JsValue::from_str("resolveMarkers"))
        .map_err(|_| {
        JsValue::from_str("options must be an object (failed to read 'resolveMarkers')")
    })?;
    let resolve_markers_fn = if resolve_markers_fn.is_function() {
        Some(resolve_markers_fn.dyn_into::<js_sys::Function>().unwrap())
    } else {
        None
    };

    let validate_fn = js_sys::Reflect::get(&options, &JsValue::from_str("validate"))
        .map_err(|_| JsValue::from_str("options must be an object (failed to read 'validate')"))?;
    let validate_fn = if validate_fn.is_function() {
        Some(validate_fn.dyn_into::<js_sys::Function>().unwrap())
    } else {
        None
    };

    let coerce_json_fn = optional_callback(&options, "coerceJson")?;
    let render_display_json_fn = optional_callback(&options, "renderDisplayJson")?;
    let node_config_fn = optional_callback(&options, "nodeConfig")?;
    let check_node_config_fn = optional_callback(&options, "checkNodeConfig")?;
    let merge_node_configs_fn = optional_callback(&options, "mergeNodeConfigs")?;
    let display_as_list_fn = optional_callback(&options, "displayAsList")?;
    let fold_identity_fn = optional_callback(&options, "foldIdentity")?;
    let fold_fn = optional_callback(&options, "fold")?;
    let fold_merge_fn = optional_callback(&options, "foldMerge")?;
    let fold_remove_fn = optional_callback(&options, "foldRemove")?;
    let fold_may_match_fn = optional_callback(&options, "foldMayMatch")?;
    let rewrite_concepts_fn = optional_callback(&options, "rewriteConcepts")?;
    let index_spec_fn = optional_callback(&options, "indexSpec")?;
    let cache_entries_fn = optional_callback(&options, "cacheEntries")?;
    let render_leaves_json_fn = optional_callback(&options, "renderLeavesJson")?;

    if fold_identity_fn.is_some() && (fold_fn.is_none() || fold_merge_fn.is_none()) {
        return Err(JsValue::from_str(
            "foldIdentity needs fold and foldMerge as well (the three form the fold)",
        ));
    }

    if coerce_fn.is_none()
        && coerce_json_fn.is_none()
        && render_display_fn.is_none()
        && render_display_json_fn.is_none()
        && resolve_markers_fn.is_none()
        && validate_fn.is_none()
        && node_config_fn.is_none()
        && fold_identity_fn.is_none()
        && index_spec_fn.is_none()
        && cache_entries_fn.is_none()
    {
        return Err(JsValue::from_str(
            "At least one callback (coerce, coerceJson, renderDisplay, renderDisplayJson, resolveMarkers, validate, nodeConfig, foldIdentity, indexSpec, cacheEntries) is required",
        ));
    }

    // What the datatype brings with it (`{list, widgets, widget_for_datatype}`),
    // as a native handler's TypeHandlerInfo declares it: core applies it.
    let declarations =
        js_sys::Reflect::get(&options, &JsValue::from_str("declarations")).map_err(|_| {
            JsValue::from_str("options must be an object (failed to read 'declarations')")
        })?;
    if !declarations.is_undefined() && !declarations.is_null() {
        let declarations: serde_json::Value = crate::js_json::from_value(declarations)
            .map_err(|e| JsValue::from_str(&format!("invalid declarations: {e}")))?;
        alizarin_core::apply_handler_declarations(datatype, &declarations)
            .map_err(|e| JsValue::from_str(&e))?;
    }

    JS_TYPE_HANDLERS.with(|handlers| {
        handlers.borrow_mut().insert(
            datatype.to_string(),
            JsHandlerCallbacks {
                coerce_fn,
                coerce_json_fn,
                render_display_fn,
                render_display_json_fn,
                resolve_markers_fn,
                validate_fn,
                node_config_fn,
                check_node_config_fn,
                merge_node_configs_fn,
                display_as_list_fn,
                fold_identity_fn,
                fold_fn,
                fold_merge_fn,
                fold_remove_fn,
                fold_may_match_fn,
                rewrite_concepts_fn,
                index_spec_fn,
                cache_entries_fn,
                render_leaves_json_fn,
            },
        );
    });
    // Core's edit and conversion paths read the global registry, as the C-ABI
    // registration on NAPI and Python fills it.
    alizarin_core::set_global_extension_registry(build_extension_registry());
    alizarin_core::extension_type_registry::bump_handlers_generation();

    Ok(())
}

/// Check if an extension handler is registered for a datatype.
#[wasm_bindgen(js_name = hasExtensionHandler)]
pub fn has_extension_handler(datatype: &str) -> bool {
    JS_TYPE_HANDLERS.with(|handlers| handlers.borrow().contains_key(datatype))
}

/// Unregister an extension handler. Whether there was one to remove.
#[wasm_bindgen(js_name = unregisterExtensionHandler)]
pub fn unregister_extension_handler(datatype: &str) -> bool {
    let removed =
        JS_TYPE_HANDLERS.with(|handlers| handlers.borrow_mut().remove(datatype).is_some());
    if removed {
        alizarin_core::set_global_extension_registry(build_extension_registry());
        alizarin_core::extension_type_registry::bump_handlers_generation();
    }
    removed
}

/// Whether the extension handler for `datatype` renders display strings.
#[wasm_bindgen(js_name = hasDisplayRenderer)]
pub fn has_display_renderer(datatype: &str) -> bool {
    build_extension_registry().has_display_renderer(datatype)
}

/// Coerce a value with the extension handler for `datatype`:
/// `{ tileData, displayValue, warnings }` (core's `ExtensionCoercion`, as
/// NAPI's and Python's), or null if no handler coerces it.
#[wasm_bindgen(js_name = extensionCoerce)]
pub fn extension_coerce(
    datatype: &str,
    value: JsValue,
    config: Option<js_sys::Object>,
) -> Result<JsValue, JsError> {
    let value: Value =
        crate::js_json::from_value(value).map_err(|e| JsError::new(&e.to_string()))?;
    let config = config.and_then(|c| js_to_json(&c));
    let result = build_extension_registry()
        .coerce_output(datatype, &value, config.as_ref())
        .map_err(|e| JsError::new(&e.message))?;
    crate::js_json::to_value(&result).map_err(|e| JsError::new(&e.to_string()))
}

/// Render tile data to a display string with the extension handler for
/// `datatype`, given the node's `config` if its display depends on it, or
/// null if none renders it.
#[wasm_bindgen(js_name = extensionRenderDisplay, unchecked_return_type = "string | null")]
pub fn extension_render_display(
    datatype: &str,
    tile_data: JsValue,
    language: &str,
    config: Option<js_sys::Object>,
) -> Result<JsValue, JsError> {
    let tile_data: Value =
        crate::js_json::from_value(tile_data).map_err(|e| JsError::new(&e.to_string()))?;
    let config = config.and_then(|c| js_to_json(&c));
    let display = build_extension_registry()
        .render_display_with_config(datatype, &tile_data, language, config.as_ref())
        .map_err(|e| JsError::new(&e.message))?;
    Ok(crate::js_json::or_null(display))
}

/// Resolve the RDM markers in tile data with the extension handler for
/// `datatype`, given the node's `config` (where a bare id's collection is), if
/// any; unchanged if none resolves them.
#[wasm_bindgen(js_name = extensionResolveMarkers)]
pub fn extension_resolve_markers(
    datatype: &str,
    tile_data: JsValue,
    language: &str,
    config: Option<js_sys::Object>,
) -> Result<JsValue, JsError> {
    let tile_data: Value =
        crate::js_json::from_value(tile_data).map_err(|e| JsError::new(&e.to_string()))?;
    let config = config.and_then(|c| js_to_json(&c));
    let concepts = alizarin_core::ConceptSources::new(None, None);
    let resolved = build_extension_registry()
        .resolve_markers(datatype, &tile_data, language, config.as_ref(), &concepts)
        .map_err(|e| JsError::new(&e.message))?;
    crate::js_json::to_value(resolved.as_ref().unwrap_or(&tile_data))
        .map_err(|e| JsError::new(&e.to_string()))
}

// Core's datatype and widget registries, as NAPI's and Python's. An extension
// handler's `declarations` fill them as it registers; these read them, and set
// them directly.

/// Mark `datatype`'s tile value as a list: an array is its one value.
#[wasm_bindgen(js_name = registerListDatatype)]
pub fn register_list_datatype(datatype: &str) {
    alizarin_core::register_list_datatype(datatype);
}

/// Whether `datatype`'s tile value is a list.
#[wasm_bindgen(js_name = isListDatatype)]
pub fn is_list_datatype(datatype: &str) -> bool {
    alizarin_core::is_list_datatype(datatype)
}

/// Every list datatype, sorted.
#[wasm_bindgen(js_name = listDatatypes)]
pub fn list_datatypes() -> Vec<String> {
    alizarin_core::list_datatypes()
}

/// Register a widget (`defaultConfigJson`, its default config as JSON).
#[wasm_bindgen(js_name = registerWidget)]
pub fn register_widget(
    widget_id: &str,
    widget_name: &str,
    datatype: &str,
    default_config_json: &str,
) {
    alizarin_core::register_widget(alizarin_core::RegisteredWidget::new(
        widget_id,
        widget_name,
        datatype,
        default_config_json,
    ));
}

/// Every registered widget's name, sorted.
#[wasm_bindgen(js_name = registeredWidgets)]
pub fn registered_widgets() -> Vec<String> {
    alizarin_core::registered_widgets()
}

/// Map `datatype` to the widget `widgetName` for new nodes' cards.
#[wasm_bindgen(js_name = registerWidgetForDatatype)]
pub fn register_widget_for_datatype(datatype: &str, widget_name: &str) {
    alizarin_core::register_widget_for_datatype(datatype, widget_name);
}

/// The widget mapped to `datatype`, or null.
#[wasm_bindgen(js_name = getWidgetForDatatype, unchecked_return_type = "string | null")]
pub fn get_widget_for_datatype(datatype: &str) -> JsValue {
    crate::js_json::or_null(alizarin_core::get_widget_for_datatype(datatype))
}

/// Every `[datatype, widgetName]` mapping, by datatype.
#[wasm_bindgen(js_name = widgetMappings)]
pub fn widget_mappings() -> Result<JsValue, JsValue> {
    crate::js_json::to_value(&alizarin_core::widget_mappings())
        .map_err(|e| JsValue::from_str(&e.to_string()))
}

/// Whether any value folded into `summary` (a `datatype` fold summary, e.g. an
/// Aggregate node value) could match `predicate`. Conservative: `false` only
/// when certain, so whatever the summary covers can be skipped. Predicates:
/// `{range: {min, max}}` for number/date/edtf, or a handler's own (geo:
/// `{bbox: [minx, miny, maxx, maxy]}`); anything undecidable gives `true`. A
/// null summary folded nothing. Equivalent to NAPI's and Python's.
#[wasm_bindgen(js_name = foldMayMatch)]
pub fn fold_may_match_js(
    datatype: &str,
    summary: JsValue,
    predicate: JsValue,
    config: Option<js_sys::Object>,
) -> bool {
    let config = config.map(JsValue::from).unwrap_or(JsValue::NULL);
    let summary = js_to_json(&summary).unwrap_or(Value::Null);
    let Some(predicate) = js_to_json(&predicate) else {
        return true;
    };
    alizarin_core::datatype_fold::fold_may_match(
        datatype,
        &summary,
        &predicate,
        js_to_json(&config).as_ref(),
        Some(&build_extension_registry()),
    )
}

/// Get the list of registered extension handler datatypes.
#[wasm_bindgen(js_name = getRegisteredExtensionHandlers)]
pub fn get_registered_extension_handlers() -> js_sys::Array {
    JS_TYPE_HANDLERS.with(|handlers| {
        let arr = js_sys::Array::new();
        for datatype in alizarin_core::sorted_serde::sorted_keys(handlers.borrow().keys()) {
            arr.push(&JsValue::from_str(&datatype));
        }
        arr
    })
}

/// Build a fresh extension registry from the JS-registered handlers.
///
/// Coercion/display handlers (e.g. CLM, file-list, geo) register themselves from
/// JS via `registerExtensionHandler`. The base WASM crate carries no extension
/// crates — extensions plug in over the JS/ABI surface, not by compile-time
/// dependency.
pub fn build_extension_registry() -> ExtensionTypeRegistry {
    let mut registry = ExtensionTypeRegistry::new();

    JS_TYPE_HANDLERS.with(|handlers| {
        for datatype in handlers.borrow().keys() {
            registry.register(
                datatype.clone(),
                Arc::new(JsExtensionTypeHandler::new(datatype.clone())),
            );
        }
    });

    registry
}

/// Check if any extension handlers are registered from JS.
pub fn has_registered_handlers() -> bool {
    JS_TYPE_HANDLERS.with(|handlers| !handlers.borrow().is_empty())
}

/// A type handler that delegates to JS callbacks.
///
/// Note: This struct is created fresh each time we need to use the callbacks
/// because JS functions aren't Send+Sync. We use thread_local storage instead.
pub struct JsExtensionTypeHandler {
    datatype: String,
    capabilities: HandlerCapabilities,
}

impl JsExtensionTypeHandler {
    pub fn new(datatype: String) -> Self {
        let capabilities = JS_TYPE_HANDLERS.with(|handlers| {
            let handlers = handlers.borrow();
            if let Some(cbs) = handlers.get(&datatype) {
                HandlerCapabilities {
                    can_coerce: cbs.coerce_fn.is_some() || cbs.coerce_json_fn.is_some(),
                    can_render_display: cbs.render_display_fn.is_some()
                        || cbs.render_display_json_fn.is_some(),
                    can_render_search: false,
                    can_resolve_markers: cbs.resolve_markers_fn.is_some(),
                    can_index: cbs.index_spec_fn.is_some(),
                    can_validate: cbs.validate_fn.is_some(),
                }
            } else {
                HandlerCapabilities::default()
            }
        });

        Self {
            datatype,
            capabilities,
        }
    }
}

// Note: We need Send+Sync for ExtensionTypeHandler, but JS functions aren't thread-safe.
// Since WASM is single-threaded, this is safe.
unsafe impl Send for JsExtensionTypeHandler {}
unsafe impl Sync for JsExtensionTypeHandler {}

impl ExtensionTypeHandler for JsExtensionTypeHandler {
    fn capabilities(&self) -> HandlerCapabilities {
        self.capabilities.clone()
    }

    fn coerce(
        &self,
        value: &Value,
        config: Option<&Value>,
    ) -> Result<CoercionResult, ExtensionError> {
        JS_TYPE_HANDLERS.with(|handlers| {
            let handlers = handlers.borrow();

            if let Some(cbs) = handlers.get(&self.datatype) {
                if let Some(ref coerce_json_fn) = cbs.coerce_json_fn {
                    return coerce_json(coerce_json_fn, value, config);
                }
                if let Some(ref coerce_fn) = cbs.coerce_fn {
                    // Convert value to JsValue
                    let js_value = serde_json::to_string(value)
                        .map_err(|e| {
                            ExtensionError::new(format!("Failed to serialize value: {}", e))
                        })
                        .and_then(|json| {
                            js_sys::JSON::parse(&json).map_err(|_| {
                                ExtensionError::new(
                                    "Failed to parse serialized value as JS".to_string(),
                                )
                            })
                        })?;

                    let js_config = config_to_js(config);

                    // Call JS coerce function
                    match coerce_fn.call2(&JsValue::NULL, &js_value, &js_config) {
                        Ok(result) => {
                            let tile_data_js =
                                js_sys::Reflect::get(&result, &JsValue::from_str("tileData"))
                                    .map_err(|_| {
                                        ExtensionError::new(
                                            "Failed to get tileData from coerce result".to_string(),
                                        )
                                    })?;
                            let tile_data_json = js_sys::JSON::stringify(&tile_data_js)
                                .map_err(|_| {
                                    ExtensionError::new(
                                        "Failed to stringify coerce tileData".to_string(),
                                    )
                                })?
                                .as_string()
                                .ok_or_else(|| {
                                    ExtensionError::new(
                                        "Coerce tileData stringify returned non-string".to_string(),
                                    )
                                })?;
                            let tile_data: Value =
                                serde_json::from_str(&tile_data_json).map_err(|e| {
                                    ExtensionError::new(format!(
                                        "Failed to parse coerce tileData: {}",
                                        e
                                    ))
                                })?;

                            let display_value_js =
                                js_sys::Reflect::get(&result, &JsValue::from_str("displayValue"))
                                    .map_err(|_| {
                                    ExtensionError::new(
                                        "Failed to get displayValue from coerce result".to_string(),
                                    )
                                })?;
                            let display_value_json = js_sys::JSON::stringify(&display_value_js)
                                .map_err(|_| {
                                    ExtensionError::new(
                                        "Failed to stringify coerce displayValue".to_string(),
                                    )
                                })?
                                .as_string()
                                .ok_or_else(|| {
                                    ExtensionError::new(
                                        "Coerce displayValue stringify returned non-string"
                                            .to_string(),
                                    )
                                })?;
                            let display_value: Value = serde_json::from_str(&display_value_json)
                                .map_err(|e| {
                                    ExtensionError::new(format!(
                                        "Failed to parse coerce displayValue: {}",
                                        e
                                    ))
                                })?;

                            Ok(CoercionResult::success(tile_data, display_value))
                        }
                        Err(e) => Err(callback_error(&e, "coerce")),
                    }
                } else {
                    Ok(CoercionResult::success(value.clone(), value.clone()))
                }
            } else {
                Ok(CoercionResult::success(value.clone(), value.clone()))
            }
        })
    }

    fn render_display(
        &self,
        tile_data: &Value,
        language: &str,
        ctx: Option<&alizarin_core::type_serialization::SerializationContext>,
    ) -> Result<Option<String>, ExtensionError> {
        // The node's raw config, as a native handler gets it (ABI 12).
        let config = ctx
            .and_then(|c| c.node_config)
            .and_then(|nc| nc.as_extension());
        JS_TYPE_HANDLERS.with(|handlers| {
            let handlers = handlers.borrow();

            if let Some(cbs) = handlers.get(&self.datatype) {
                if let Some(ref render_json_fn) = cbs.render_display_json_fn {
                    return render_display_json(render_json_fn, tile_data, language, config);
                }
                if let Some(ref render_fn) = cbs.render_display_fn {
                    let js_config = config_to_js(config);
                    let js_tile_data = serde_json::to_string(tile_data)
                        .map_err(|e| {
                            ExtensionError::new(format!("Failed to serialize tile_data: {}", e))
                        })
                        .and_then(|json| {
                            js_sys::JSON::parse(&json).map_err(|_| {
                                ExtensionError::new(
                                    "Failed to parse serialized tile_data as JS".to_string(),
                                )
                            })
                        })?;

                    let js_language = JsValue::from_str(language);

                    match render_fn.call3(&JsValue::NULL, &js_tile_data, &js_language, &js_config) {
                        Ok(result) => {
                            if result.is_null() || result.is_undefined() {
                                Ok(None)
                            } else if let Some(s) = result.as_string() {
                                Ok(Some(s))
                            } else {
                                Err(ExtensionError::new(
                                    "renderDisplay must return a string, null, or undefined"
                                        .to_string(),
                                ))
                            }
                        }
                        Err(e) => Err(callback_error(&e, "renderDisplay")),
                    }
                } else {
                    Ok(None)
                }
            } else {
                Ok(None)
            }
        })
    }

    /// A JS handler's `resolveMarkers(tileData, language, lookups, config)`
    /// gets `lookups.byId(collectionId, conceptId)` and
    /// `lookups.byLabel(collectionId, label)`, each giving a concept
    /// (`{id, uri, pref_label, alt_labels, scope_notes, narrower}`) or null:
    /// the C ABI's RDM callbacks for JS, against the same `concepts` core's
    /// own coercion uses. They work only during the call. `config` is the
    /// node's raw config, or null.
    fn resolve_markers(
        &self,
        tile_data: &Value,
        language: &str,
        config: Option<&Value>,
        concepts: &alizarin_core::label_resolution::ConceptSources,
    ) -> Result<Option<Value>, ExtensionError> {
        JS_TYPE_HANDLERS.with(|handlers| {
            let handlers = handlers.borrow();
            let Some(resolve_fn) = handlers
                .get(&self.datatype)
                .and_then(|cbs| cbs.resolve_markers_fn.as_ref())
            else {
                return Ok(None);
            };

            let to_js = |json: &str| {
                js_sys::JSON::parse(json)
                    .map_err(|_| ExtensionError::new("Failed to parse as JS".to_string()))
            };
            let tile_json = serde_json::to_string(tile_data).map_err(|e| {
                ExtensionError::new(format!("Failed to serialize tile_data: {}", e))
            })?;
            let js_config = config_to_js(config);
            let lookups = ConceptLookups::new(concepts);
            let args = js_sys::Array::of4(
                &to_js(&tile_json)?,
                &JsValue::from_str(language),
                &lookups.object,
                &js_config,
            );
            let result = resolve_fn
                .apply(&JsValue::NULL, &args)
                .map_err(|e| callback_error(&e, "resolveMarkers"))?;
            let json = js_sys::JSON::stringify(&result)
                .ok()
                .and_then(|s| s.as_string())
                .ok_or_else(|| {
                    ExtensionError::new("resolveMarkers result was not JSON".to_string())
                })?;
            // The value went in as `tile_json`, so an untouched one comes back
            // as the same text: unchanged, nothing to parse
            if json == tile_json {
                return Ok(None);
            }
            serde_json::from_str(&json)
                .map(Some)
                .map_err(|e| ExtensionError::new(format!("Failed to parse resolved data: {}", e)))
        })
    }

    fn validate(
        &self,
        value: &Value,
        config: Option<&Value>,
    ) -> Result<ValidationResult, ExtensionError> {
        JS_TYPE_HANDLERS.with(|handlers| {
            let handlers = handlers.borrow();
            let Some(cbs) = handlers.get(&self.datatype) else {
                return Ok(ValidationResult::valid());
            };
            let Some(ref validate_fn) = cbs.validate_fn else {
                return Ok(ValidationResult::valid());
            };

            let to_js = |v: &Value| -> Result<JsValue, ExtensionError> {
                let json = serde_json::to_string(v)
                    .map_err(|e| ExtensionError::new(format!("Failed to serialize: {}", e)))?;
                js_sys::JSON::parse(&json)
                    .map_err(|_| ExtensionError::new("Failed to parse as JS".to_string()))
            };
            let js_value = to_js(value)?;
            let js_config = config_to_js(config);

            let result = validate_fn
                .call2(&JsValue::NULL, &js_value, &js_config)
                .map_err(|e| callback_error(&e, "validate"))?;
            // The callback returns a ValidationResult-shaped object; parse it back.
            let json: String = js_sys::JSON::stringify(&result)
                .ok()
                .and_then(|s| s.as_string())
                .ok_or_else(|| {
                    ExtensionError::new(
                        "validate must return a ValidationResult object".to_string(),
                    )
                })?;
            serde_json::from_str(&json).map_err(|e| {
                ExtensionError::new(format!(
                    "validate returned an invalid ValidationResult: {}",
                    e
                ))
            })
        })
    }

    fn node_config(&self, config: &Value) -> Option<Value> {
        JS_TYPE_HANDLERS.with(|handlers| {
            let handlers = handlers.borrow();
            let callback = handlers.get(&self.datatype)?.node_config_fn.as_ref()?;
            let result = callback.call1(&JsValue::NULL, &json_to_js(config)?).ok()?;
            js_to_json(&result)
        })
    }

    /// `checkNodeConfig(old, new)`: a string it returns, or an exception it
    /// throws, refuses the config; anything else accepts it.
    fn check_node_config(&self, old: Option<&Value>, new: &Value) -> Result<(), String> {
        JS_TYPE_HANDLERS.with(|handlers| {
            let handlers = handlers.borrow();
            let Some(callback) = handlers
                .get(&self.datatype)
                .and_then(|cbs| cbs.check_node_config_fn.as_ref())
            else {
                return Ok(());
            };
            let js_old = old.and_then(json_to_js).unwrap_or(JsValue::NULL);
            let js_new = json_to_js(new).unwrap_or(JsValue::NULL);
            match callback.call2(&JsValue::NULL, &js_old, &js_new) {
                Ok(result) => result.as_string().map_or(Ok(()), Err),
                Err(e) => Err(callback_error(&e, "checkNodeConfig").to_string()),
            }
        })
    }

    /// `mergeNodeConfigs(configs)`: the merged config it returns, or an
    /// exception it throws refusing the merge. Without one, no merge.
    fn merge_node_configs(&self, configs: &[Value]) -> Option<Result<Value, String>> {
        JS_TYPE_HANDLERS.with(|handlers| {
            let handlers = handlers.borrow();
            let callback = handlers
                .get(&self.datatype)
                .and_then(|cbs| cbs.merge_node_configs_fn.as_ref())?;
            let js_configs = json_to_js(&Value::Array(configs.to_vec())).unwrap_or(JsValue::NULL);
            Some(match callback.call1(&JsValue::NULL, &js_configs) {
                Ok(result) => js_to_json(&result)
                    .ok_or_else(|| "mergeNodeConfigs: did not return JSON".to_string()),
                Err(e) => Err(callback_error(&e, "mergeNodeConfigs").to_string()),
            })
        })
    }

    fn display_as_list(&self, config: Option<&Value>) -> bool {
        JS_TYPE_HANDLERS.with(|handlers| {
            let handlers = handlers.borrow();
            let Some(callback) = handlers
                .get(&self.datatype)
                .and_then(|cbs| cbs.display_as_list_fn.as_ref())
            else {
                return false;
            };
            let js_config = config_to_js(config);
            callback
                .call1(&JsValue::NULL, &js_config)
                .is_ok_and(|result| result.is_truthy())
        })
    }

    fn can_render_leaves(&self) -> bool {
        JS_TYPE_HANDLERS.with(|handlers| {
            handlers
                .borrow()
                .get(&self.datatype)
                .is_some_and(|cbs| cbs.render_leaves_json_fn.is_some())
        })
    }

    fn render_leaves(
        &self,
        values: &[&Value],
        language: &str,
        config: Option<&Value>,
    ) -> Result<Vec<Option<Value>>, ExtensionError> {
        let callback = JS_TYPE_HANDLERS.with(|handlers| {
            handlers
                .borrow()
                .get(&self.datatype)
                .and_then(|cbs| cbs.render_leaves_json_fn.clone())
        });
        let Some(callback) = callback else {
            return Ok(vec![None; values.len()]);
        };
        let values_text = serde_json::to_string(values)
            .map_err(|e| ExtensionError::new(format!("Failed to serialize values: {e}")))?;
        // Called outside the handlers' borrow: the callback may reach the
        // registry itself.
        let result = callback
            .call3(
                &JsValue::NULL,
                &JsValue::from_str(&values_text),
                &JsValue::from_str(language),
                &json_text(config)?,
            )
            .map_err(|e| callback_error(&e, "renderLeavesJson"))?;
        let text = result.as_string().ok_or_else(|| {
            ExtensionError::new("renderLeavesJson must return JSON text".to_string())
        })?;
        let leaves: Vec<Option<Value>> = serde_json::from_str(&text).map_err(|e| {
            ExtensionError::new(format!("Failed to parse renderLeavesJson's result: {e}"))
        })?;
        if leaves.len() != values.len() {
            return Err(ExtensionError::new(format!(
                "renderLeavesJson gave {} leaves for {} values",
                leaves.len(),
                values.len()
            )));
        }
        Ok(leaves)
    }

    fn index_spec(
        &self,
        tile_data: &Value,
        config: Option<&Value>,
    ) -> Result<Option<alizarin_core::IndexSpec>, ExtensionError> {
        let result = call_js(
            &self.datatype,
            "indexSpec",
            |cbs| cbs.index_spec_fn.as_ref(),
            &[JsArg::Value(Some(tile_data)), JsArg::Config(config)],
        )?;
        let Some(spec) = result
            .filter(|r| !r.is_null() && !r.is_undefined())
            .as_ref()
            .and_then(js_to_json)
        else {
            return Ok(None);
        };
        serde_json::from_value(spec).map(Some).map_err(|e| {
            ExtensionError::new(format!(
                "{}: indexSpec: not an index spec: {e}",
                self.datatype
            ))
        })
    }

    /// A JS handler's `cacheEntries(value, config, lookups)` gets
    /// `lookups.resource(id)`, a related resource's cache entry or null, and
    /// `resolveMarkers`' `byId`/`byLabel`. They work only during the call. It
    /// returns entries by store and key, `{"<store>": {"<key>": value}}`, or
    /// null.
    fn cache_entries(
        &self,
        tile_data: &Value,
        config: Option<&Value>,
        lookups: &alizarin_core::CacheLookups,
    ) -> Result<Option<alizarin_core::value_cache::ExtensionEntries>, ExtensionError> {
        JS_TYPE_HANDLERS.with(|handlers| {
            let handlers = handlers.borrow();
            let Some(cache_entries_fn) = handlers
                .get(&self.datatype)
                .and_then(|cbs| cbs.cache_entries_fn.as_ref())
            else {
                return Ok(None);
            };
            let to_js = |value: &Value| {
                json_to_js(value).ok_or_else(|| {
                    ExtensionError::new(format!(
                        "{}: cacheEntries: argument is not JSON",
                        self.datatype
                    ))
                })
            };
            let concept_lookups = ConceptLookups::new(lookups.concepts());
            // SAFETY: as `ConceptLookups`': the closure is dropped at the end
            // of this call, before `lookups` (which it points to) can be.
            let resources = (lookups as *const alizarin_core::CacheLookups<'_>)
                .cast::<alizarin_core::CacheLookups<'static>>();
            let resource = Closure::wrap(Box::new(move |id: String| {
                unsafe { &*resources }
                    .resource(&id)
                    .and_then(|entry| crate::js_json::to_value(&entry).ok())
                    .unwrap_or(JsValue::NULL)
            }) as Box<dyn FnMut(String) -> JsValue>);
            let _ = js_sys::Reflect::set(
                &concept_lookups.object,
                &"resource".into(),
                resource.as_ref(),
            );
            let js_config = config_to_js(config);
            let result = cache_entries_fn
                .call3(
                    &JsValue::NULL,
                    &to_js(tile_data)?,
                    &js_config,
                    &concept_lookups.object,
                )
                .map_err(|e| callback_error(&e, "cacheEntries"))?;
            drop(resource);
            if result.is_null() || result.is_undefined() {
                return Ok(None);
            }
            let not_entries = |why: String| {
                ExtensionError::new(format!(
                    "{}: cacheEntries: not entries by store and key: {why}",
                    self.datatype
                ))
            };
            let entries = js_to_json(&result).ok_or_else(|| not_entries("not JSON".into()))?;
            serde_json::from_value(entries)
                .map(Some)
                .map_err(|e| not_entries(e.to_string()))
        })
    }

    fn can_rewrite_concepts(&self) -> bool {
        JS_TYPE_HANDLERS.with(|handlers| {
            handlers
                .borrow()
                .get(&self.datatype)
                .is_some_and(|cbs| cbs.rewrite_concepts_fn.is_some())
        })
    }

    fn rewrite_concepts(
        &self,
        value: &Value,
        config: Option<&Value>,
        rewrite: &Value,
    ) -> Result<Option<Value>, ExtensionError> {
        let result = call_js(
            &self.datatype,
            "rewriteConcepts",
            |cbs| cbs.rewrite_concepts_fn.as_ref(),
            &[
                JsArg::Value(Some(value)),
                JsArg::Config(config),
                JsArg::Value(Some(rewrite)),
            ],
        )?;
        // The callback returns the value, rewritten or as it was (null is a
        // dropped value, so it can't also mean "unchanged").
        let Some(result) = result else {
            return Ok(None);
        };
        if result.is_null() || result.is_undefined() {
            return Ok((!value.is_null()).then_some(Value::Null));
        }
        let out = js_to_json(&result).ok_or_else(|| {
            ExtensionError::new(format!(
                "{}: rewriteConcepts: result is not JSON",
                self.datatype
            ))
        })?;
        Ok((out != *value).then_some(out))
    }

    fn fold_identity(&self, config: Option<&Value>) -> Option<Value> {
        call_js(
            &self.datatype,
            "foldIdentity",
            |cbs| cbs.fold_identity_fn.as_ref(),
            &[JsArg::Config(config)],
        )
        .ok()
        .flatten()
        .as_ref()
        .and_then(js_to_json)
    }

    fn fold(
        &self,
        acc: Value,
        values: &[&Value],
        config: Option<&Value>,
    ) -> Result<Value, ExtensionError> {
        let batch = Value::Array(values.iter().map(|v| (*v).clone()).collect());
        let result = call_js(
            &self.datatype,
            "fold",
            |cbs| cbs.fold_fn.as_ref(),
            &[
                JsArg::Value(Some(&acc)),
                JsArg::Value(Some(&batch)),
                JsArg::Config(config),
            ],
        )?;
        result.as_ref().and_then(js_to_json).ok_or_else(|| {
            ExtensionError::new(format!("{}: fold returned no summary", self.datatype))
        })
    }

    fn fold_merge(
        &self,
        a: Value,
        b: Value,
        config: Option<&Value>,
    ) -> Result<Value, ExtensionError> {
        let result = call_js(
            &self.datatype,
            "foldMerge",
            |cbs| cbs.fold_merge_fn.as_ref(),
            &[
                JsArg::Value(Some(&a)),
                JsArg::Value(Some(&b)),
                JsArg::Config(config),
            ],
        )?;
        result.as_ref().and_then(js_to_json).ok_or_else(|| {
            ExtensionError::new(format!("{}: foldMerge returned no summary", self.datatype))
        })
    }

    fn fold_remove(
        &self,
        acc: Value,
        values: &[&Value],
        config: Option<&Value>,
    ) -> Result<Option<RemoveStep>, ExtensionError> {
        let batch = Value::Array(values.iter().map(|v| (*v).clone()).collect());
        let Some(result) = call_js(
            &self.datatype,
            "foldRemove",
            |cbs| cbs.fold_remove_fn.as_ref(),
            &[
                JsArg::Value(Some(&acc)),
                JsArg::Value(Some(&batch)),
                JsArg::Config(config),
            ],
        )?
        else {
            return Ok(None); // no callback: the caller re-folds
        };
        let Some(step) = js_to_json(&result) else {
            return Ok(None);
        };
        let summary = step.get("summary").cloned().ok_or_else(|| {
            ExtensionError::new(format!(
                "{}: foldRemove result has no summary",
                self.datatype
            ))
        })?;
        let exact = step.get("exact").and_then(Value::as_bool).ok_or_else(|| {
            ExtensionError::new(format!(
                "{}: foldRemove result has no exact flag",
                self.datatype
            ))
        })?;
        Ok(Some(RemoveStep { summary, exact }))
    }

    fn fold_may_match(&self, summary: &Value, predicate: &Value, config: Option<&Value>) -> bool {
        // A missing callback, a throw or a non-boolean answer is "maybe".
        match call_js(
            &self.datatype,
            "foldMayMatch",
            |cbs| cbs.fold_may_match_fn.as_ref(),
            &[
                JsArg::Value(Some(summary)),
                JsArg::Value(Some(predicate)),
                JsArg::Config(config),
            ],
        ) {
            Ok(Some(result)) => result.as_bool().unwrap_or(true),
            _ => true,
        }
    }

    fn description(&self) -> &str {
        "JS extension type handler"
    }
}
