//! Shared CLM (Controlled List Manager) reference type logic.
//!
//! This crate provides the core types for the "reference" datatype, and its
//! C-ABI handler ([`c_abi`]). It is used by:
//! - `ext/clm/napi` (Node.js bindings, via the C ABI)
//! - `ext/clm/python` (Python extension, via the C ABI)
//! - `ext/clm/wasm` (the JS extension's WASM build)
//!
//! Those take it with `default-features = false`: they link no alizarin-core,
//! whose globals (RDM cache, registries) would be their own, empty, copy.
//! The `core` feature (on by default) adds the in-process
//! `ExtensionTypeHandler`, for a Rust program that links core itself.

/// Shared C-ABI `TypeHandlerInfo` builder for the python + napi bindings.
pub mod c_abi;

/// The `clm.reference_change_collection` graph mutation.
pub mod mutation;

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
#[cfg(feature = "core")]
use std::sync::Arc;
use std::sync::RwLock;

#[cfg(feature = "core")]
use alizarin_core::extension_type_registry::{ExtensionTypeHandler, HandlerCapabilities};
#[cfg(feature = "core")]
use alizarin_core::type_coercion::CoercionResult;
#[cfg(feature = "core")]
use alizarin_core::type_serialization::{ExternalResolver, SerializationContext};
#[cfg(feature = "core")]
use alizarin_extension_api::ExtensionError;
use alizarin_extension_api::{IndexClass, IndexSpec};

// =============================================================================
// CLM Base URI Configuration
// =============================================================================

lazy_static::lazy_static! {
    static ref CLM_BASE_URI: RwLock<Option<String>> = RwLock::new(None);
}

pub fn set_clm_base_uri(uri: &str) {
    let normalized = if uri.ends_with('/') {
        uri.to_string()
    } else {
        format!("{}/", uri)
    };
    if let Ok(mut guard) = CLM_BASE_URI.write() {
        *guard = Some(normalized);
    }
}

/// Get the current CLM base URI, if set.
pub fn get_clm_base_uri() -> Option<String> {
    CLM_BASE_URI.read().ok().and_then(|guard| guard.clone())
}

/// Clear the CLM base URI.
pub fn clear_clm_base_uri() {
    if let Ok(mut guard) = CLM_BASE_URI.write() {
        *guard = None;
    }
}

/// Process-wide default base for reference item URIs, used when no base has been
/// configured via [`set_clm_base_uri`]. Mirrors Arches' out-of-the-box
/// `PUBLIC_SERVER_ADDRESS` (`http://localhost:8000/`) joined with the CLM item
/// path that `ListItem.generate_uri()` produces. This keeps consumers that
/// upgrade past a127 without calling `set_clm_base_uri` producing valid item
/// URLs instead of panicking; production deployments override it via
/// `set_clm_base_uri(PUBLIC_SERVER_ADDRESS + "/plugins/controlled-list-manager/item/")`.
pub const DEFAULT_CLM_BASE_URI: &str =
    "http://localhost:8000/plugins/controlled-list-manager/item/";

/// The effective CLM base URI: the configured value, or [`DEFAULT_CLM_BASE_URI`]
/// when unset.
fn effective_clm_base_uri() -> String {
    get_clm_base_uri().unwrap_or_else(|| DEFAULT_CLM_BASE_URI.to_string())
}

/// Validate that a list item id is a UUID. Non-UUID ids were the original source
/// of malformed reference values, so reject them at the boundary.
fn ensure_uuid_item_id(item_id: &str) -> Result<(), String> {
    uuid::Uuid::parse_str(item_id)
        .map(|_| ())
        .map_err(|_| format!("list item id is not a valid UUID: {item_id:?}"))
}

/// Build the URI for a list item given its UUID.
///
/// Uses the configured CLM base URI, or [`DEFAULT_CLM_BASE_URI`] when none is
/// set. Panics if `item_id` is not a valid UUID — use [`try_build_item_uri`] for
/// the non-panicking variant.
pub fn build_item_uri(item_id: &str) -> String {
    try_build_item_uri(item_id).unwrap_or_else(|e| panic!("{e}"))
}

/// Build the URI for a list item, falling back to [`DEFAULT_CLM_BASE_URI`] when
/// no base is configured. Returns an error if `item_id` is not a valid UUID.
pub fn try_build_item_uri(item_id: &str) -> Result<String, String> {
    ensure_uuid_item_id(item_id)?;
    Ok(format!("{}{}", effective_clm_base_uri(), item_id))
}

// =============================================================================
// Static Reference Types
// =============================================================================

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StaticReferenceLabel {
    pub id: String,
    pub language_id: String,
    pub list_item_id: String,
    pub value: String,
    pub valuetype_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StaticReference {
    pub labels: Vec<StaticReferenceLabel>,
    pub list_id: String,
    pub uri: String,
}

impl StaticReference {
    /// Get the display string for this reference.
    pub fn to_display_string(&self, lang: Option<&str>) -> String {
        if self.labels.len() == 1 {
            return self.labels[0].value.clone();
        }

        let target_lang = lang.unwrap_or("en");
        let mut pref_label: Option<&str> = None;

        for label in &self.labels {
            if label.valuetype_id == "prefLabel" {
                pref_label = Some(&label.value);
                if label.language_id == target_lang {
                    return label.value.clone();
                }
            }
        }

        pref_label.unwrap_or("(undefined)").to_string()
    }
}

// =============================================================================
// Node Config for Reference Type
// =============================================================================

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ReferenceNodeConfig {
    #[serde(rename = "controlledList")]
    pub controlled_list: Option<String>,
    #[serde(rename = "rdmCollection")]
    pub rdm_collection: Option<String>,
    #[serde(rename = "multiValue")]
    pub multi_value: Option<bool>,
}

impl ReferenceNodeConfig {
    pub fn get_collection_id(&self) -> Option<&str> {
        self.controlled_list
            .as_deref()
            .or(self.rdm_collection.as_deref())
    }

    pub fn is_multi_value(&self) -> bool {
        self.multi_value.unwrap_or(false)
    }
}

// =============================================================================
// Coercion Logic
// =============================================================================

/// Coerce a value to reference tile data format.
pub fn coerce_reference_value(
    value: &Value,
    config: &ReferenceNodeConfig,
) -> Result<(Value, Value), String> {
    fn coerce_single(
        value: &Value,
        config: &ReferenceNodeConfig,
    ) -> Result<(Value, Value), String> {
        match value {
            // As arches-controlled-lists' transform_value_for_tile: an object
            // carrying a `list_item_id` (to_json's output) is that list item,
            // its display values discarded.
            Value::Object(obj) if obj.get("list_item_id").is_some_and(Value::is_string) => {
                coerce_single(&obj["list_item_id"], config)
            }
            Value::Object(obj) if obj.contains_key("labels") || obj.contains_key("list_id") => {
                Err(format!(
                    "Pre-formed reference objects are not valid input. \
                     Use a label string, a UUID or {{list_item_id}} instead. Got: {:?}",
                    value
                ))
            }

            Value::String(s) => {
                // The marker is the tile data and the display value both.
                let marker = if is_uuid(s) {
                    json!({"__needs_rdm_lookup": true, "uuid": s, "controlledList": config.controlled_list})
                } else {
                    json!({"__needs_rdm_label_lookup": true, "label": s, "controlledList": config.controlled_list})
                };
                Ok((marker.clone(), marker))
            }

            Value::Array(arr) => {
                let mut tile_data = Vec::new();
                let mut resolved = Vec::new();

                for item in arr {
                    let (item_tile, item_resolved) = coerce_single(item, config)?;
                    tile_data.push(item_tile);
                    resolved.push(item_resolved);
                }

                // Moved, not re-serialised as json!(vec) would.
                Ok((Value::Array(tile_data), Value::Array(resolved)))
            }

            Value::Null => Ok((Value::Null, Value::Null)),

            _ => Err(format!("Could not coerce value to reference: {:?}", value)),
        }
    }

    let (tile_data, resolved) = coerce_single(value, config)?;

    // Always wrap in array for tile data, even for multiValue=false
    if !matches!(tile_data, Value::Array(_) | Value::Null) {
        Ok((Value::Array(vec![tile_data]), Value::Array(vec![resolved])))
    } else {
        Ok((tile_data, resolved))
    }
}

// =============================================================================
// Index Key Extraction
// =============================================================================

/// A UUID in canonical lowercase form, `8-4-4-4-12` hex digits: what Arches
/// writes. Checked by hand rather than with `regex`, whose Unicode tables were
/// most of the clm WASM's size.
fn is_uuid(s: &str) -> bool {
    let bytes = s.as_bytes();
    bytes.len() == 36
        && bytes.iter().enumerate().all(|(i, &c)| match i {
            8 | 13 | 18 | 23 => c == b'-',
            _ => c.is_ascii_digit() || (b'a'..=b'f').contains(&c),
        })
}

/// Extract the list-item UUID(s) a reference tile value indexes on — the concept
/// ids used as `ConceptHierarchical` keys by [`ReferenceTypeHandler::index_spec`].
fn reference_index_keys(value: &Value) -> Vec<String> {
    fn push_from(value: &Value, out: &mut Vec<String>) {
        match value {
            Value::String(s) if is_uuid(s) => out.push(s.clone()),
            Value::String(_) => {}
            Value::Object(m) => {
                if let Some(u) = m.get("uuid").and_then(|v| v.as_str()) {
                    if is_uuid(u) {
                        out.push(u.to_string());
                    }
                } else if let Some(labels) = m.get("labels").and_then(|v| v.as_array()) {
                    // StaticReference: extract concept ID from first label's list_item_id
                    if let Some(list_item_id) = labels
                        .first()
                        .and_then(|l| l.get("list_item_id"))
                        .and_then(|v| v.as_str())
                    {
                        out.push(list_item_id.to_string());
                    }
                }
            }
            Value::Array(items) => {
                for item in items {
                    push_from(item, out);
                }
            }
            _ => {}
        }
    }
    let mut out = Vec::new();
    push_from(value, &mut out);
    out
}

/// Build the `ConceptHierarchical` index spec for a reference tile value: the
/// concept ids ([`reference_index_keys`]) scoped to the node's controlled list.
/// Shared by [`ReferenceTypeHandler::index_spec`] (Rust) and the C-ABI wrapper in
/// [`c_abi`] so both bindings index references identically.
pub fn reference_index_spec(value: &Value, config: Option<&Value>) -> IndexSpec {
    let collection = config
        .and_then(|c| serde_json::from_value::<ReferenceNodeConfig>(c.clone()).ok())
        .and_then(|nc| nc.get_collection_id().map(str::to_string));
    IndexSpec {
        class: IndexClass::ConceptHierarchical { collection },
        keys: reference_index_keys(value),
    }
}

// =============================================================================
// Display Rendering Logic
// =============================================================================

/// Render a reference value (single object, array, or null) to a display string.
pub fn render_reference_display_value(
    resolved: &Value,
    lang: Option<&str>,
) -> Result<String, String> {
    match resolved {
        Value::Object(_) => {
            let reference: StaticReference = serde_json::from_value(resolved.clone())
                .map_err(|e| format!("Invalid reference: {}", e))?;
            Ok(reference.to_display_string(lang))
        }

        Value::Array(arr) => {
            let mut displays = Vec::new();
            for item in arr {
                match serde_json::from_value::<StaticReference>(item.clone()) {
                    Ok(reference) => displays.push(reference.to_display_string(lang)),
                    Err(_) => continue,
                }
            }
            Ok(displays.join(", "))
        }

        Value::Null => Ok(String::new()),

        _ => Err(format!("Unexpected resolved type: {:?}", resolved)),
    }
}

/// Render a reference value's display text, the one rule every path uses: a
/// resolved reference by its label, an unresolved `__needs_rdm_label_lookup`
/// marker by its `label`, and an id (a bare list-item id, or a
/// `__needs_rdm_lookup` marker's `uuid`) through `resolve_id`, else as the id
/// itself, so an unresolved value shows rather than vanishing (G-15).
fn render_reference_display_with(
    value: &Value,
    lang: Option<&str>,
    resolve_id: &dyn Fn(&str) -> Option<String>,
) -> String {
    let render_id = |id: &str| resolve_id(id).unwrap_or_else(|| id.to_string());
    let render_one = |item: &Value| -> Option<String> {
        // A reference stored as a JSON string (some tile data is stringified)
        let parsed;
        let item = match item {
            Value::String(s) => match serde_json::from_str::<Value>(s) {
                Ok(object @ Value::Object(_)) => {
                    parsed = object;
                    &parsed
                }
                _ => return Some(render_id(s)),
            },
            other => other,
        };
        let obj = item.as_object()?;
        let label = || obj.get("label").and_then(Value::as_str).map(str::to_string);
        if obj
            .get("__needs_rdm_label_lookup")
            .and_then(Value::as_bool)
            .unwrap_or(false)
        {
            return label();
        }
        if obj.contains_key("labels") {
            return serde_json::from_value::<StaticReference>(item.clone())
                .ok()
                .map(|r| r.to_display_string(lang));
        }
        if let Some(id) = obj.get("uuid").and_then(Value::as_str) {
            return Some(render_id(id));
        }
        label()
    };

    match value {
        Value::Null => String::new(),
        Value::Array(items) => items
            .iter()
            .filter_map(render_one)
            .collect::<Vec<_>>()
            .join(", "),
        other => render_one(other).unwrap_or_default(),
    }
}

/// A node's reference values as the host's render tree shows them
/// (`render_leaves`): each value's [`reference_render_leaf`], in order.
pub fn reference_render_leaves(
    values: &[&Value],
    config: Option<&Value>,
    lang: Option<&str>,
) -> Vec<Option<Value>> {
    values
        .iter()
        .map(|value| reference_render_leaf(value, config, lang))
        .collect()
}

/// A reference value as the host's render tree shows it: each reference a
/// `concept_value` leaf, its list item's id as `id` and
/// `concept_id`, its URI as `concept_source` and its label (as display
/// gives it) as `text`. A multi-valued node's value is a list of them; any
/// other, its one reference's leaf. `None` if any reference is unresolved
/// (a marker): the host then shows display's text, which can resolve it.
pub fn reference_render_leaf(
    value: &Value,
    config: Option<&Value>,
    lang: Option<&str>,
) -> Option<Value> {
    let leaf = |item: &Value| -> Option<Value> {
        // A reference stored as a JSON string (some tile data is stringified)
        let parsed;
        let item = match item {
            Value::String(s) => {
                parsed = serde_json::from_str::<Value>(s).ok()?;
                &parsed
            }
            other => other,
        };
        let reference: StaticReference = serde_json::from_value(item.clone()).ok()?;
        let item_id = reference.labels.first()?.list_item_id.clone();
        Some(json!({
            alizarin_extension_api::rendered::KIND: "concept_value",
            "id": item_id,
            "concept_id": item_id,
            "concept_source": (!reference.uri.is_empty()).then_some(&reference.uri),
            "text": reference.to_display_string(lang),
        }))
    };
    let items: Vec<Value> = match value {
        Value::Array(items) => items.iter().map(leaf).collect::<Option<_>>()?,
        Value::Null => return None,
        other => vec![leaf(other)?],
    };
    let multi = config
        .and_then(|c| serde_json::from_value::<ReferenceNodeConfig>(c.clone()).ok())
        .is_some_and(|c| c.is_multi_value());
    match items.len() {
        1 if !multi => items.into_iter().next(),
        _ => Some(Value::Array(items)),
    }
}

/// Render display text from **tile data**, with nothing to resolve ids
/// through (see [`render_reference_display_with`]).
///
/// WASM's package renders through this, and NAPI and Python through the C
/// ABI, after resolving the markers they can (a marker whose concept isn't
/// cached still reaches here, and shows its id).
pub fn render_reference_display_tile(value: &Value, lang: Option<&str>) -> String {
    render_reference_display_with(value, lang, &|_| None)
}

/// Render a reference value to a display string, resolving bare list-item UUIDs
/// and `__needs_rdm_lookup` markers through `resolver` (the in-process
/// handler's), by the same rule as [`render_reference_display_tile`].
#[cfg(feature = "core")]
pub fn render_reference_display_value_resolved(
    tile_data: &Value,
    lang: Option<&str>,
    resolver: Option<&dyn ExternalResolver>,
    collection: Option<&str>,
) -> String {
    render_reference_display_with(tile_data, lang, &|id| {
        resolver.and_then(|r| r.resolve_concept(collection.unwrap_or(""), id, lang.unwrap_or("en")))
    })
}

// =============================================================================
// Marker resolution (build/index side)
// =============================================================================

/// Build a StaticReference JSON value from concept JSON (as returned by RDM callbacks).
///
/// Thin wrapper around `build_static_reference_from_concept` that returns
/// serialized JSON rather than a typed struct.
///
/// Returns `Err` when the concept is malformed (e.g. a non-UUID id) — that is an
/// input problem and must propagate, NOT be silently dropped. A *missing*
/// concept (lookup miss) is handled by the caller, which leaves the marker in
/// place; it never reaches here.
pub fn build_reference_from_concept_json(
    concept_json: &Value,
    collection_id: &str,
) -> Result<Value, String> {
    let sr = build_static_reference_from_concept(concept_json, collection_id)?;
    serde_json::to_value(sr).map_err(|e| format!("failed to serialize reference: {e}"))
}

/// Resolve reference markers to full `StaticReference` objects using provided lookup functions.
///
/// This is the primary resolution function, used by the FFI layer where the RDM cache
/// is accessed via callbacks rather than a global static.
///
/// Per element of the (array-wrapped) tile value:
/// - `__needs_rdm_lookup{uuid, controlledList}` -> full `StaticReference` built from
///   the concept returned by `lookup_by_id`;
/// - `__needs_rdm_label_lookup{label, controlledList}` -> full `StaticReference` built
///   from the concept returned by `lookup_by_label`;
/// - a bare id string -> full `StaticReference`, looked up as a uuid marker is,
///   in `collection` (the node's, from its config); unchanged without one (G-15);
/// - anything already resolved (e.g. a `StaticReference` object) -> left as-is.
///
/// A marker names its own collection; `collection` is the fallback. A lookup
/// *miss* (concept not in the cache) leaves the marker in place — that is
/// expected and fine. A concept that IS found but is *malformed* (e.g. a
/// non-UUID id) returns `Err`: that is an input problem and must fail the build,
/// not silently produce bad data for a downstream fixer to clean up.
///
/// `Ok(None)` when nothing changes (most values on a load): nothing is copied
/// until an element does.
pub fn resolve_reference_markers_with_lookups<F1, F2>(
    tile_data: &Value,
    _language: &str,
    collection: Option<&str>,
    lookup_by_id: F1,
    lookup_by_label: F2,
) -> Result<Option<Value>, String>
where
    F1: Fn(&str, &str) -> Option<Value>,
    F2: Fn(&str, &str) -> Option<Value>,
{
    enum Element {
        Same,
        Changed(Value),
        Dropped,
    }
    fn marker_collection<'a>(
        obj: &'a serde_json::Map<String, Value>,
        fallback: Option<&'a str>,
    ) -> Option<&'a str> {
        obj.get("controlledList")
            .and_then(Value::as_str)
            .or(fallback)
    }
    let by_id = |coll_id: &str, id: &str| -> Result<Element, String> {
        match lookup_by_id(coll_id, id) {
            // Found: build it. A build failure is malformed data.
            Some(concept) => Ok(Element::Changed(build_reference_from_concept_json(
                &concept, coll_id,
            )?)),
            // Miss: leave it to be resolved later.
            None => Ok(Element::Same),
        }
    };
    let resolve_one = |v: &Value| -> Result<Element, String> {
        match v {
            Value::Null => Ok(Element::Dropped),
            Value::String(id) => match collection {
                Some(coll_id) => by_id(coll_id, id),
                None => Ok(Element::Same),
            },
            Value::Object(obj) => {
                if obj.get("__needs_rdm_lookup").is_some() {
                    let Some(uuid) = obj.get("uuid").and_then(Value::as_str) else {
                        return Ok(Element::Dropped);
                    };
                    return match marker_collection(obj, collection) {
                        Some(coll_id) => by_id(coll_id, uuid),
                        None => Ok(Element::Same),
                    };
                }
                if obj.get("__needs_rdm_label_lookup").is_some() {
                    let Some(label) = obj.get("label").and_then(Value::as_str) else {
                        return Ok(Element::Dropped);
                    };
                    let Some(coll_id) = marker_collection(obj, collection) else {
                        return Ok(Element::Dropped);
                    };
                    return match lookup_by_label(coll_id, label) {
                        Some(concept) => Ok(Element::Changed(build_reference_from_concept_json(
                            &concept, coll_id,
                        )?)),
                        None => Ok(Element::Same),
                    };
                }
                Ok(Element::Same)
            }
            _ => Ok(Element::Same),
        }
    };

    match tile_data {
        Value::Array(items) => {
            // Copy-on-write: the output starts at the first element that changes
            let mut out: Option<Vec<Value>> = None;
            for (i, item) in items.iter().enumerate() {
                let element = resolve_one(item)?;
                if out.is_none() && !matches!(element, Element::Same) {
                    out = Some(items[..i].to_vec());
                }
                if let Some(out) = out.as_mut() {
                    match element {
                        Element::Same => out.push(item.clone()),
                        Element::Changed(value) => out.push(value),
                        Element::Dropped => {}
                    }
                }
            }
            Ok(out.map(Value::Array))
        }
        Value::Null => Ok(None),
        other => match resolve_one(other)? {
            Element::Same => Ok(None),
            Element::Changed(value) => Ok(Some(value)),
            Element::Dropped => Ok(Some(Value::Null)),
        },
    }
}

/// The collection a reference node's config names (`controlledList`), read in
/// place: no copy of the config.
pub fn config_collection(config: Option<&Value>) -> Option<&str> {
    config?.get("controlledList")?.as_str()
}

/// Resolve reference markers against `concepts`: each collection in the first
/// source holding it (the caller's cache, the global RDM cache, or a CSV
/// build's collections), as core's own `concept` coercion does. `config` is
/// the node's raw config: its `controlledList` is where a bare id resolves.
///
/// Convenience wrapper around `resolve_reference_markers_with_lookups`, for
/// standalone (non-FFI) use where core is in the same binary.
#[cfg(feature = "core")]
pub fn resolve_reference_markers(
    tile_data: &Value,
    language: &str,
    config: Option<&Value>,
    concepts: &alizarin_core::label_resolution::ConceptSources,
) -> Result<Option<Value>, String> {
    let concept_json = |c: &alizarin_core::rdm_cache::RdmConcept| {
        serde_json::json!({
            "id": c.id,
            "uri": c.uri,
            "pref_label": c.pref_label,
        })
    };
    resolve_reference_markers_with_lookups(
        tile_data,
        language,
        config_collection(config),
        |collection_id, concept_id| {
            concepts
                .cache_for(collection_id)?
                .lookup_concept(collection_id, concept_id)
                .map(concept_json)
        },
        |collection_id, label| {
            concepts
                .cache_for(collection_id)?
                .lookup_by_label(collection_id, label)
                .map(concept_json)
        },
    )
}

// =============================================================================
// Concept Building
// =============================================================================

/// Build a StaticReference from RDM concept JSON.
pub fn build_static_reference_from_concept(
    concept: &Value,
    collection_id: &str,
) -> Result<StaticReference, String> {
    let concept_id = concept
        .get("id")
        .and_then(|v| v.as_str())
        .ok_or("Missing id in concept")?;

    // The list item id must always be a UUID, whatever the URI source. Reject
    // non-UUID ids here so malformed data can't produce a reference at all.
    ensure_uuid_item_id(concept_id)?;

    // Prefer the concept's own URI (a SKOS rdf:about or external vocabulary URI
    // carried through import); only synthesize a CLM item URI when the source
    // has none — mirroring Arches' `ListItem.uri or generate_uri()`.
    let uri = match concept.get("uri").and_then(|v| v.as_str()) {
        Some(u) if !u.is_empty() => u.to_string(),
        _ => try_build_item_uri(concept_id)?,
    };

    let mut labels = Vec::new();
    if let Some(pref_label) = concept.get("pref_label").and_then(|v| v.as_object()) {
        for (lang_id, value) in pref_label {
            let label_value = if let Some(s) = value.as_str() {
                Some(s.to_string())
            } else if let Some(obj) = value.as_object() {
                obj.get("value")
                    .and_then(|v| v.as_str())
                    .map(|s| s.to_string())
            } else {
                None
            };

            if let Some(label_text) = label_value {
                let label_id = value
                    .as_object()
                    .and_then(|obj| obj.get("id"))
                    .and_then(|v| v.as_str())
                    .map(|s| s.to_string())
                    .unwrap_or_else(|| format!("{}-{}", concept_id, lang_id));

                labels.push(StaticReferenceLabel {
                    id: label_id,
                    language_id: lang_id.clone(),
                    list_item_id: concept_id.to_string(),
                    value: label_text,
                    valuetype_id: "prefLabel".to_string(),
                });
            }
        }
    }

    if labels.is_empty() {
        if let Some(label) = concept.get("label").and_then(|v| v.as_str()) {
            labels.push(StaticReferenceLabel {
                id: format!("{}-en", concept_id),
                language_id: "en".to_string(),
                list_item_id: concept_id.to_string(),
                value: label.to_string(),
                valuetype_id: "prefLabel".to_string(),
            });
        }
    }

    Ok(StaticReference {
        labels,
        list_id: collection_id.to_string(),
        uri,
    })
}

/// Rewrite the references a value holds after a realignment changed their
/// list (core's `rewrite_concepts`): `rewrite` is `{replace: {item id: item
/// id or null}, concepts: {item id: {id, uri, pref_label}}}`. A reference
/// whose item `replace` names becomes that item (null: dropped); one whose
/// item, after that, `concepts` names is rebuilt from it, keeping its
/// `list_id`. A list keeps one reference per item; a list left empty, or a
/// single reference dropped, is `null`. `None` if the value holds none of
/// those items (markers and other shapes are left alone).
pub fn rewrite_reference_concepts(value: &Value, rewrite: &Value) -> Result<Option<Value>, String> {
    let replace = rewrite.get("replace").and_then(Value::as_object);
    let concepts = rewrite.get("concepts").and_then(Value::as_object);
    // One reference: Some(new or null) if it changes
    let one = |item: &Value| -> Result<Option<Value>, String> {
        let Ok(reference) = serde_json::from_value::<StaticReference>(item.clone()) else {
            return Ok(None);
        };
        let Some(held) = reference.labels.first().map(|l| l.list_item_id.as_str()) else {
            return Ok(None);
        };
        let (id, replaced) = match replace.and_then(|r| r.get(held)) {
            Some(Value::Null) => return Ok(Some(Value::Null)),
            Some(Value::String(to)) => (to.as_str(), true),
            _ => (held, false),
        };
        match concepts.and_then(|c| c.get(id)) {
            Some(concept) => {
                let rebuilt = build_static_reference_from_concept(concept, &reference.list_id)?;
                serde_json::to_value(rebuilt)
                    .map(Some)
                    .map_err(|e| e.to_string())
            }
            None if replaced => Err(format!("no concept given for item {id}")),
            None => Ok(None),
        }
    };
    match value {
        Value::Array(items) => {
            let item_id = |v: &Value| v["labels"][0]["list_item_id"].as_str().map(str::to_string);
            let mut changed = false;
            let mut seen = std::collections::HashSet::new();
            let mut out = Vec::with_capacity(items.len());
            for item in items {
                let kept = match one(item)? {
                    None => item.clone(),
                    Some(Value::Null) => {
                        changed = true;
                        continue;
                    }
                    Some(new) => {
                        changed = true;
                        new
                    }
                };
                if item_id(&kept).is_some_and(|id| !seen.insert(id)) {
                    changed = true;
                } else {
                    out.push(kept);
                }
            }
            let out = if out.is_empty() {
                Value::Null
            } else {
                Value::Array(out)
            };
            Ok(changed.then_some(out))
        }
        Value::Object(_) => one(value),
        _ => Ok(None),
    }
}

// =============================================================================
// ExtensionTypeHandler Implementation
// =============================================================================

/// Reference type handler implementing `ExtensionTypeHandler`, in-process
/// (`core` feature).
///
/// Provides coercion and display rendering for the "reference" datatype, and
/// marker resolution through the in-process global RDM cache.
#[cfg(feature = "core")]
pub struct ReferenceTypeHandler;

#[cfg(feature = "core")]
impl ExtensionTypeHandler for ReferenceTypeHandler {
    fn capabilities(&self) -> HandlerCapabilities {
        HandlerCapabilities {
            can_coerce: true,
            can_render_display: true,
            can_render_search: false,
            can_resolve_markers: true,
            can_index: true,
            can_validate: false,
        }
    }

    /// A CLM `reference` is a controlled-list value — semantically concept-like —
    /// so it head-indexes exactly as the core `concept` datatype does:
    /// [`IndexClass::ConceptHierarchical`] scoped to the node's controlled list,
    /// with the concept ids extracted from the value. Keeping this in the handler
    /// (rather than a `reference` arm in core's built-in match) is the point of
    /// the extension ABI — the extension owns its datatype's indexing, and any
    /// consumer that trusts `datatype_index_spec` gets reference faceting for free.
    fn index_spec(
        &self,
        tile_data: &Value,
        config: Option<&Value>,
    ) -> Result<Option<IndexSpec>, ExtensionError> {
        Ok(Some(reference_index_spec(tile_data, config)))
    }

    fn coerce(
        &self,
        value: &Value,
        config: Option<&Value>,
    ) -> Result<CoercionResult, ExtensionError> {
        let node_config: ReferenceNodeConfig = match config {
            Some(c) => serde_json::from_value(c.clone())
                .map_err(|e| ExtensionError::new(format!("Invalid CLM node config: {}", e)))?,
            None => ReferenceNodeConfig::default(),
        };

        match coerce_reference_value(value, &node_config) {
            Ok((tile_data, display_value)) => Ok(CoercionResult::success(tile_data, display_value)),
            Err(e) => Err(ExtensionError::new(e)),
        }
    }

    fn render_display(
        &self,
        tile_data: &Value,
        language: &str,
        ctx: Option<&SerializationContext>,
    ) -> Result<Option<String>, ExtensionError> {
        let resolver = ctx.and_then(|c| c.external_resolver);
        let config: Option<ReferenceNodeConfig> = ctx
            .and_then(|c| c.node_config)
            .and_then(|nc| nc.as_extension())
            .and_then(|raw| serde_json::from_value(raw.clone()).ok());
        let collection = config.as_ref().and_then(|c| c.get_collection_id());
        let display = render_reference_display_value_resolved(
            tile_data,
            Some(language),
            resolver,
            collection,
        );
        if display.is_empty() {
            Ok(None)
        } else {
            Ok(Some(display))
        }
    }

    fn can_render_leaves(&self) -> bool {
        true
    }

    fn render_leaves(
        &self,
        values: &[&Value],
        language: &str,
        config: Option<&Value>,
    ) -> Result<Vec<Option<Value>>, ExtensionError> {
        Ok(reference_render_leaves(values, config, Some(language)))
    }

    fn resolve_markers(
        &self,
        tile_data: &Value,
        language: &str,
        config: Option<&Value>,
        concepts: &alizarin_core::label_resolution::ConceptSources,
    ) -> Result<Option<Value>, ExtensionError> {
        resolve_reference_markers(tile_data, language, config, concepts)
            .map_err(ExtensionError::new)
    }

    fn node_config(&self, config: &Value) -> Option<Value> {
        Some(reference_node_config(config))
    }

    fn display_as_list(&self, config: Option<&Value>) -> bool {
        config
            .and_then(|c| serde_json::from_value::<ReferenceNodeConfig>(c.clone()).ok())
            .is_some_and(|c| c.is_multi_value())
    }

    fn can_rewrite_concepts(&self) -> bool {
        true
    }

    fn rewrite_concepts(
        &self,
        value: &Value,
        _config: Option<&Value>,
        rewrite: &Value,
    ) -> Result<Option<Value>, ExtensionError> {
        rewrite_reference_concepts(value, rewrite).map_err(ExtensionError::new)
    }

    fn description(&self) -> &str {
        "CLM reference type handler"
    }
}

/// A reference node's config as every binding's `getExtensionConfig` returns
/// it: `{controlledList, rdmCollection, multiValue, collectionId}`, with absent
/// ids as `null` and `collectionId` the one a lookup should use.
pub fn reference_node_config(config: &Value) -> Value {
    let config: ReferenceNodeConfig = serde_json::from_value(config.clone()).unwrap_or_default();
    serde_json::json!({
        "controlledList": config.controlled_list,
        "rdmCollection": config.rdm_collection,
        "multiValue": config.is_multi_value(),
        "collectionId": config.get_collection_id(),
    })
}

/// Create an `Arc<dyn ExtensionTypeHandler>` for the reference type.
#[cfg(feature = "core")]
pub fn create_reference_handler() -> Arc<dyn ExtensionTypeHandler> {
    Arc::new(ReferenceTypeHandler)
}

/// The datatype name this handler registers for.
pub const DATATYPE_NAME: &str = "reference";

/// What the `reference` datatype brings with it, which the host applies when
/// it registers the handler (the C ABI's `declarations`, and the WASM
/// handler's): its value is a list of references in one tile value, as
/// arches-controlled-lists stores it (`ReferenceDataType.transform_value_for_tile`),
/// and arches-controlled-lists' select widget edits it (and `reference-list`).
pub const DECLARATIONS: &str = r#"{
    "list": true,
    "widgets": [{
        "widget_id": "19e56148-82b8-47eb-b66e-f6243639a1a8",
        "widget_name": "reference-select-widget",
        "datatype": "reference",
        "default_config": {"placeholder": "Select an option", "i18n_properties": ["placeholder"]}
    }],
    "widget_for_datatype": {
        "reference": "reference-select-widget",
        "reference-list": "reference-select-widget"
    }
}"#;

/// Register the CLM reference handler for [`DATATYPE_NAME`] into `registry`.
///
/// One-call convenience for Rust consumers wiring the `"reference"` datatype:
/// `alizarin_clm_core::register(&mut registry)`.
#[cfg(feature = "core")]
pub fn register(registry: &mut alizarin_core::extension_type_registry::ExtensionTypeRegistry) {
    registry.register(
        DATATYPE_NAME.to_string(),
        std::sync::Arc::new(ReferenceTypeHandler),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The same rule the regex it replaced had:
    /// `^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$`.
    #[test]
    fn a_uuid_is_canonical_lowercase_hex() {
        assert!(is_uuid("0a0a0a0a-0000-4000-8000-0000000000ee"));
        assert!(is_uuid("7c135419-df13-58b0-9ffe-a862d8c189c0"));
        for not in [
            "",
            "7C135419-DF13-58B0-9FFE-A862D8C189C0", // uppercase
            "7c135419df1358b09ffea862d8c189c0",     // no hyphens
            "{7c135419-df13-58b0-9ffe-a862d8c189c0}", // braces
            "7c135419-df13-58b0-9ffe-a862d8c189c",  // short
            "7c135419-df13-58b0-9ffe-a862d8c189c00", // long
            "7c135419-df13-58b0-9ffe_a862d8c189c0", // wrong separator
            "7c135419-df13-58b0-9ffe-a862d8c189cg", // not hex
            "7c135419-df13-58b0-9ffe-a862d8c18cé",  // multibyte, 36 bytes
        ] {
            assert!(!is_uuid(not), "{not:?}");
        }
    }

    /// Serializes tests that mutate the process-wide `CLM_BASE_URI`, so the
    /// global-state races don't make them flaky under the parallel test runner.
    /// Tolerates poisoning (a panicking test still releases a usable lock).
    static BASE_URI_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

    fn lock_base_uri() -> std::sync::MutexGuard<'static, ()> {
        BASE_URI_LOCK.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn stone(lang: &str, label: &str) -> Value {
        json!({
            "labels": [{"id": "label-1", "language_id": lang, "list_item_id": "item-1",
                        "value": label, "valuetype_id": "prefLabel"}],
            "list_id": "list-1",
            "uri": "http://example.org/item-1",
        })
    }

    #[test]
    fn a_reference_renders_as_a_concept_value_leaf() {
        let leaf = json!({"@kind": "concept_value", "id": "item-1", "concept_id": "item-1",
                          "concept_source": "http://example.org/item-1", "text": "Stone"});
        assert_eq!(
            reference_render_leaf(&json!([stone("en", "Stone")]), None, Some("en")),
            Some(leaf.clone())
        );
        // A multi-valued node's value stays a list; a stringified reference
        // is read as the reference.
        let multi = json!({"multiValue": true});
        let stringified = Value::String(stone("en", "Stone").to_string());
        assert_eq!(
            reference_render_leaf(&json!([stringified]), Some(&multi), Some("en")),
            Some(json!([leaf]))
        );
    }

    #[test]
    fn an_unresolved_reference_has_no_leaf() {
        let marker = json!({"__needs_rdm_lookup": true, "uuid": "item-2"});
        assert_eq!(
            reference_render_leaf(&json!([stone("en", "Stone"), marker]), None, Some("en")),
            None
        );
        assert_eq!(reference_render_leaf(&Value::Null, None, Some("en")), None);
        // A batch: one entry per value, in order.
        let (stone, null) = (json!([stone("en", "Stone")]), Value::Null);
        let leaves = reference_render_leaves(&[&null, &stone], None, Some("en"));
        assert_eq!(leaves.len(), 2);
        assert_eq!(leaves[0], None);
        assert_eq!(leaves[1].as_ref().unwrap()["text"], "Stone");
    }

    #[test]
    fn test_static_reference_display() {
        let reference = StaticReference {
            labels: vec![
                StaticReferenceLabel {
                    id: "1".to_string(),
                    language_id: "en".to_string(),
                    list_item_id: "item-1".to_string(),
                    value: "English Label".to_string(),
                    valuetype_id: "prefLabel".to_string(),
                },
                StaticReferenceLabel {
                    id: "2".to_string(),
                    language_id: "es".to_string(),
                    list_item_id: "item-1".to_string(),
                    value: "Etiqueta Española".to_string(),
                    valuetype_id: "prefLabel".to_string(),
                },
            ],
            list_id: "list-1".to_string(),
            uri: "http://example.com".to_string(),
        };

        assert_eq!(reference.to_display_string(Some("en")), "English Label");
        assert_eq!(reference.to_display_string(Some("es")), "Etiqueta Española");
        assert_eq!(reference.to_display_string(None), "English Label");
    }

    #[test]
    fn test_coerce_rejects_preformed() {
        let value = json!({
            "labels": [],
            "list_id": "list-1",
            "uri": "http://example.com"
        });
        let config = ReferenceNodeConfig::default();
        assert!(coerce_reference_value(&value, &config).is_err());
    }

    #[test]
    fn an_object_with_a_list_item_id_is_that_list_item() {
        // As arches-controlled-lists' transform_value_for_tile: to_json's
        // output, its display values discarded.
        const ITEM: &str = "550e8400-e29b-41d4-a716-446655440000";
        let value = json!({"list_item_id": ITEM, "display_value": "Noun", "labels": []});
        let config = ReferenceNodeConfig::default();
        let (tile_data, _) = coerce_reference_value(&value, &config).unwrap();
        let (from_id, _) = coerce_reference_value(&json!(ITEM), &config).unwrap();
        assert_eq!(tile_data, from_id);
    }

    #[test]
    fn test_coerce_uuid_string() {
        let value = json!("550e8400-e29b-41d4-a716-446655440000");
        let config = ReferenceNodeConfig::default();
        let (tile_data, _) = coerce_reference_value(&value, &config).unwrap();
        // Even multiValue=false should produce a one-element array
        assert!(tile_data.is_array());
        let arr = tile_data.as_array().unwrap();
        assert_eq!(arr.len(), 1);
        assert_eq!(
            arr[0].get("__needs_rdm_lookup").and_then(|v| v.as_bool()),
            Some(true)
        );
    }

    #[test]
    fn test_render_display_single() {
        let resolved = json!({
            "labels": [{"id": "1", "language_id": "en", "list_item_id": "item-1", "value": "Test Label", "valuetype_id": "prefLabel"}],
            "list_id": "list-1",
            "uri": "http://example.com"
        });
        assert_eq!(
            render_reference_display_value(&resolved, Some("en")).unwrap(),
            "Test Label"
        );
    }

    #[test]
    fn test_render_display_tile_marker_tolerant() {
        // Unresolved label marker falls back to its label (browser lazy path).
        let marker = json!([{"__needs_rdm_label_lookup": true, "label": "Pending Label"}]);
        assert_eq!(
            render_reference_display_tile(&marker, Some("en")),
            "Pending Label"
        );

        // A resolved reference renders; an unresolved uuid marker, or a bare
        // id, shows its id, as the in-process handler's does (G-15).
        let mixed = json!([
            {"labels": [{"id": "1", "language_id": "en", "list_item_id": "i", "value": "Real", "valuetype_id": "prefLabel"}], "list_id": "l", "uri": "u"},
            {"__needs_rdm_lookup": true, "uuid": "550e8400-e29b-41d4-a716-446655440000"},
            "550e8400-e29b-41d4-a716-446655440001"
        ]);
        assert_eq!(
            render_reference_display_tile(&mixed, Some("en")),
            "Real, 550e8400-e29b-41d4-a716-446655440000, 550e8400-e29b-41d4-a716-446655440001"
        );
        assert_eq!(
            render_reference_display_tile(&mixed, Some("en")),
            render_reference_display_value_resolved(&mixed, Some("en"), None, None)
        );

        // Null → empty string.
        assert_eq!(render_reference_display_tile(&json!(null), None), "");
    }

    #[test]
    fn test_render_display_array() {
        let resolved = json!([
            {"labels": [{"id": "1", "language_id": "en", "list_item_id": "a", "value": "Label A", "valuetype_id": "prefLabel"}], "list_id": "l", "uri": "u"},
            {"labels": [{"id": "2", "language_id": "en", "list_item_id": "b", "value": "Label B", "valuetype_id": "prefLabel"}], "list_id": "l", "uri": "u"}
        ]);
        assert_eq!(
            render_reference_display_value(&resolved, Some("en")).unwrap(),
            "Label A, Label B"
        );
    }

    #[test]
    fn test_render_resolves_bare_uuid_via_resolver() {
        struct MockResolver;
        impl ExternalResolver for MockResolver {
            fn resolve_concept(&self, _c: &str, id: &str, _l: &str) -> Option<String> {
                match id {
                    "9239cbe9-9571-4e5a-9c7f-000000000001" => Some("CC BY-SA 4.0".to_string()),
                    "9239cbe9-9571-4e5a-9c7f-000000000002" => Some("Public Domain".to_string()),
                    _ => None,
                }
            }
        }
        let r = MockResolver;

        let single = json!(["9239cbe9-9571-4e5a-9c7f-000000000001"]);
        assert_eq!(
            render_reference_display_value_resolved(&single, Some("en"), Some(&r), None),
            "CC BY-SA 4.0"
        );

        let multi = json!([
            "9239cbe9-9571-4e5a-9c7f-000000000001",
            "9239cbe9-9571-4e5a-9c7f-000000000002"
        ]);
        assert_eq!(
            render_reference_display_value_resolved(&multi, Some("en"), Some(&r), None),
            "CC BY-SA 4.0, Public Domain"
        );

        let unknown = json!(["deadbeef-0000-0000-0000-000000000000"]);
        assert_eq!(
            render_reference_display_value_resolved(&unknown, Some("en"), Some(&r), None),
            "deadbeef-0000-0000-0000-000000000000"
        );

        assert_eq!(
            render_reference_display_value_resolved(&single, Some("en"), None, None),
            "9239cbe9-9571-4e5a-9c7f-000000000001"
        );

        let resolved = json!([{
            "labels": [{"id": "1", "language_id": "en", "list_item_id": "i", "value": "Pre-Resolved", "valuetype_id": "prefLabel"}],
            "list_id": "l",
            "uri": "u"
        }]);
        assert_eq!(
            render_reference_display_value_resolved(&resolved, Some("en"), Some(&r), None),
            "Pre-Resolved"
        );
    }

    #[test]
    fn test_handler_trait() {
        let handler = ReferenceTypeHandler;
        let caps = handler.capabilities();
        assert!(caps.can_coerce);
        assert!(caps.can_render_display);
        assert!(caps.can_resolve_markers);

        let resolved = json!({
            "labels": [{"id": "1", "language_id": "en", "list_item_id": "i", "value": "Display", "valuetype_id": "prefLabel"}],
            "list_id": "l",
            "uri": "u"
        });
        let display = handler.render_display(&resolved, "en", None).unwrap();
        assert_eq!(display, Some("Display".to_string()));
    }

    #[test]
    fn test_resolve_markers_to_static_references() {
        use alizarin_core::{set_global_rdm_cache, RdmCache, RdmCollection};

        let _guard = lock_base_uri();
        set_clm_base_uri("http://localhost:8000/plugins/controlled-list-manager/item/");

        const NOUN: &str = "1052ed22-def2-5e6b-a5a2-ddff79e08e70";
        let coll = RdmCollection::from_concepts_json(
            "coll-pos".to_string(),
            r#"[{"id":"1052ed22-def2-5e6b-a5a2-ddff79e08e70","pref_label":{"en":{"id":"v1","value":"noun"}}}]"#,
        )
        .unwrap();
        let mut cache = RdmCache::new();
        cache.add_collection(coll);
        set_global_rdm_cache(cache);

        let handler = ReferenceTypeHandler;
        // No cache of the call's own: lookups go to the global one.
        let concepts = alizarin_core::label_resolution::ConceptSources::new(None, None);

        // Label marker → full StaticReference
        let label_marker = json!([{"__needs_rdm_label_lookup": true, "label": "noun", "controlledList": "coll-pos"}]);
        let resolve = |value: &Value, config: Option<&Value>| {
            handler
                .resolve_markers(value, "en", config, &concepts)
                .unwrap()
        };
        let resolved = resolve(&label_marker, None).expect("resolved");
        let resolved_arr = resolved.as_array().unwrap();
        assert_eq!(resolved_arr.len(), 1);
        assert!(
            resolved_arr[0].get("labels").is_some(),
            "Should be StaticReference"
        );
        assert_eq!(resolved_arr[0]["labels"][0]["list_item_id"], NOUN);
        assert_eq!(resolved_arr[0]["labels"][0]["value"], "noun");
        assert_eq!(resolved_arr[0]["list_id"], "coll-pos");
        // reference_index_keys should extract concept ID from StaticReference
        assert_eq!(reference_index_keys(&resolved), vec![NOUN.to_string()]);

        // UUID marker with controlledList → full StaticReference
        let uuid_marker =
            json!([{"__needs_rdm_lookup": true, "uuid": NOUN, "controlledList": "coll-pos"}]);
        let uuid_resolved = resolve(&uuid_marker, None).expect("resolved");
        assert!(
            uuid_resolved[0].get("labels").is_some(),
            "Should be StaticReference"
        );
        assert_eq!(reference_index_keys(&uuid_resolved), vec![NOUN.to_string()]);

        // Bare UUID string: unchanged with no node config; resolved in the
        // node's collection with one, as a uuid marker is (G-15)
        assert_eq!(resolve(&json!([NOUN]), None), None);
        let node_config = json!({"controlledList": "coll-pos", "multiValue": true});
        let bare_resolved = resolve(&json!([NOUN]), Some(&node_config)).expect("resolved");
        assert_eq!(bare_resolved, uuid_resolved);

        // Missing label → marker passed through (not dropped): unchanged
        let miss = json!([{"__needs_rdm_label_lookup": true, "label": "verb", "controlledList": "coll-pos"}]);
        assert_eq!(resolve(&miss, None), None);
        // A null is dropped, a change like any other
        assert_eq!(
            resolve(&json!([null, NOUN]), Some(&node_config)),
            Some(json!([bare_resolved[0]]))
        );

        // Coerced label → resolves to StaticReference
        let cfg = ReferenceNodeConfig {
            controlled_list: Some("coll-pos".to_string()),
            ..Default::default()
        };
        let (from_name, _) = coerce_reference_value(&json!("noun"), &cfg).unwrap();
        let from_name_resolved = resolve(&from_name, None).expect("resolved");
        assert!(from_name_resolved[0].get("labels").is_some());
        assert_eq!(
            reference_index_keys(&from_name_resolved),
            vec![NOUN.to_string()]
        );

        // Coerced UUID → resolves to StaticReference (now includes controlledList)
        let (from_id, _) = coerce_reference_value(&json!(NOUN), &cfg).unwrap();
        assert!(from_id.is_array());
        let from_id_resolved = resolve(&from_id, None).expect("resolved");
        assert!(from_id_resolved[0].get("labels").is_some());
        assert_eq!(
            reference_index_keys(&from_id_resolved),
            vec![NOUN.to_string()]
        );
    }

    #[test]
    fn test_reference_index_spec_is_concept_hierarchical() {
        const NOUN: &str = "1052ed22-def2-5e6b-a5a2-ddff79e08e70";
        let handler = ReferenceTypeHandler;

        // reference is now head-indexable, exactly like the core `concept` datatype.
        assert!(handler.capabilities().can_index);

        let resolved = json!([{
            "labels": [{"id": "1", "language_id": "en", "list_item_id": NOUN, "value": "noun", "valuetype_id": "prefLabel"}],
            "list_id": "coll-pos",
            "uri": "http://x"
        }]);
        let config = json!({ "controlledList": "coll-pos" });
        let expected = IndexClass::ConceptHierarchical {
            collection: Some("coll-pos".to_string()),
        };

        // Handler-level: ConceptHierarchical scoped to the controlled list; keys = concept ids.
        let spec = handler
            .index_spec(&resolved, Some(&config))
            .unwrap()
            .unwrap();
        assert_eq!(spec.class, expected);
        assert_eq!(spec.keys, vec![NOUN.to_string()]);

        // End-to-end via the path consumers read (incl. the ros-madair substrate):
        // `datatype_index_spec("reference", …)` must route through the registered
        // handler and return ConceptHierarchical, NOT DetailOnly.
        let mut registry = alizarin_core::extension_type_registry::ExtensionTypeRegistry::new();
        register(&mut registry);
        let via_registry = alizarin_core::datatype_index_spec(
            "reference",
            &resolved,
            Some(&config),
            Some(&registry),
        );
        assert_eq!(via_registry.class, expected);
        assert_eq!(via_registry.keys, vec![NOUN.to_string()]);
    }

    #[test]
    fn test_single_value_also_wraps() {
        // Even multiValue=false produces array tile data
        let value = json!("550e8400-e29b-41d4-a716-446655440000");
        let config = ReferenceNodeConfig {
            multi_value: Some(false),
            ..Default::default()
        };
        let (tile_data, _) = coerce_reference_value(&value, &config).unwrap();
        assert!(tile_data.is_array());
        assert_eq!(tile_data.as_array().unwrap().len(), 1);
    }

    const ITEM: &str = "1052ed22-def2-5e6b-a5a2-ddff79e08e70";

    fn concept_json(uri: Option<&str>) -> Value {
        let mut c = json!({
            "id": ITEM,
            "pref_label": {"en": {"id": "v1", "value": "noun"}}
        });
        if let Some(u) = uri {
            c["uri"] = json!(u);
        }
        c
    }

    // Happy: a concept carrying its own URI (e.g. SKOS rdf:about / external
    // vocab) uses it verbatim, NOT a synthesized CLM item URI — even when a
    // different base is configured.
    #[test]
    fn reference_uses_stored_concept_uri_verbatim() {
        let _guard = lock_base_uri();
        set_clm_base_uri("http://example.org/should-not-be-used/");
        let sr = build_static_reference_from_concept(
            &concept_json(Some("https://vocab.getty.edu/aat/300021147")),
            "coll",
        )
        .unwrap();
        assert_eq!(sr.uri, "https://vocab.getty.edu/aat/300021147");
    }

    // Happy: no stored URI + a configured base → synthesized `<base><uuid>`.
    #[test]
    fn reference_synthesizes_item_uri_when_no_stored_uri() {
        let _guard = lock_base_uri();
        set_clm_base_uri("http://my-arches.example/plugins/controlled-list-manager/item/");
        let sr = build_static_reference_from_concept(&concept_json(None), "coll").unwrap();
        assert_eq!(
            sr.uri,
            format!("http://my-arches.example/plugins/controlled-list-manager/item/{ITEM}")
        );
    }

    // Happy: no stored URI + no configured base → the process-wide default
    // (mirrors Arches' localhost PUBLIC_SERVER_ADDRESS), NOT a panic.
    #[test]
    fn reference_falls_back_to_default_base_when_unset() {
        let _guard = lock_base_uri();
        clear_clm_base_uri();
        let sr = build_static_reference_from_concept(&concept_json(None), "coll").unwrap();
        assert_eq!(sr.uri, format!("{DEFAULT_CLM_BASE_URI}{ITEM}"));
    }

    // An empty stored URI is treated as "no URI" and falls back to synthesis.
    #[test]
    fn reference_treats_empty_stored_uri_as_absent() {
        let _guard = lock_base_uri();
        set_clm_base_uri("http://host/item/");
        let sr = build_static_reference_from_concept(&concept_json(Some("")), "coll").unwrap();
        assert_eq!(sr.uri, format!("http://host/item/{ITEM}"));
    }

    // Unhappy: a non-UUID list item id is rejected regardless of URI source.
    // No base is touched, so no lock needed (validation precedes base access).
    #[test]
    fn reference_rejects_non_uuid_item_id() {
        let bad = json!({"id": "not-a-uuid", "pref_label": {"en": {"id": "v", "value": "x"}}});
        let err = build_static_reference_from_concept(&bad, "coll").unwrap_err();
        assert!(err.contains("not a valid UUID"), "got: {err}");

        // A stored URI does NOT excuse a non-UUID id.
        let bad2 = json!({"id": "42", "uri": "http://x/", "pref_label": {}});
        assert!(build_static_reference_from_concept(&bad2, "coll").is_err());
    }

    // Unhappy: the low-level builder rejects non-UUID ids too.
    #[test]
    fn try_build_item_uri_rejects_non_uuid() {
        assert!(try_build_item_uri("nope").is_err());
        assert!(try_build_item_uri(ITEM).is_ok());
    }

    #[test]
    #[should_panic(expected = "not a valid UUID")]
    fn build_item_uri_panics_on_non_uuid() {
        let _ = build_item_uri("still-not-a-uuid");
    }

    // Resolve path — lookup MISS leaves the marker untouched (expected; the
    // concept may resolve later). No error.
    #[test]
    fn resolve_passes_marker_through_on_lookup_miss() {
        let marker = json!([{"__needs_rdm_lookup": true, "uuid": ITEM, "controlledList": "coll"}]);
        let out = resolve_reference_markers_with_lookups(
            &marker,
            "en",
            None,
            |_, _| None, // miss
            |_, _| None,
        )
        .expect("a miss must not error");
        assert_eq!(out, None, "marker should pass through unchanged");
    }

    // Resolve path — a FOUND but malformed concept (non-UUID id) is an input
    // problem: hard-fail, don't emit or keep bad data.
    #[test]
    fn resolve_hard_fails_on_malformed_concept() {
        let marker = json!([{"__needs_rdm_lookup": true, "uuid": ITEM, "controlledList": "coll"}]);
        let err = resolve_reference_markers_with_lookups(
            &marker,
            "en",
            None,
            |_, _| Some(json!({"id": "not-a-uuid", "pref_label": {}})),
            |_, _| None,
        )
        .expect_err("a malformed concept must fail the build");
        assert!(err.contains("not a valid UUID"), "got: {err}");
    }

    // Resolve path — a found, well-formed concept carrying its own URI resolves
    // to a StaticReference that uses that URI verbatim.
    #[test]
    fn resolve_uses_stored_uri_from_found_concept() {
        let marker = json!([{"__needs_rdm_lookup": true, "uuid": ITEM, "controlledList": "coll"}]);
        let out = resolve_reference_markers_with_lookups(
            &marker,
            "en",
            None,
            |_, _| {
                Some(json!({
                    "id": ITEM,
                    "uri": "https://vocab.example/aat/300021147",
                    "pref_label": {"en": {"id": "v1", "value": "noun"}}
                }))
            },
            |_, _| None,
        )
        .unwrap()
        .expect("resolved");
        assert_eq!(out[0]["uri"], "https://vocab.example/aat/300021147");
    }

    #[test]
    fn handler_supplies_the_reference_node_config() {
        let handler = ReferenceTypeHandler;
        let config = json!({ "controlledList": "list-1", "multiValue": true, "other": 1 });
        assert_eq!(
            handler.node_config(&config),
            Some(json!({
                "controlledList": "list-1",
                "rdmCollection": null,
                "multiValue": true,
                "collectionId": "list-1"
            }))
        );
        assert_eq!(
            handler
                .node_config(&json!({ "rdmCollection": "rdm-1" }))
                .unwrap()["collectionId"],
            json!("rdm-1"),
            "falls back to rdmCollection"
        );
        assert!(handler.display_as_list(Some(&config)));
        assert!(!handler.display_as_list(Some(&json!({ "multiValue": false }))));
        assert!(!handler.display_as_list(None));
        // Label resolution's collection comes from the node config's collectionId.
        assert_eq!(
            handler.collection_id(&json!({ "controlledList": "list-1" })),
            Some("list-1".to_string())
        );
    }

    /// A reference node's list is one of the targets the graph mutator checks
    /// (Rós Madair's realign hand-off, item 4), through this handler's
    /// `collection_id`: one no store holds is refused under strict_ontology.
    /// (clm's own mutation, through the C ABI: the Python binding's tests.)
    #[test]
    fn the_mutator_refuses_a_reference_node_whose_list_is_unknown() {
        use alizarin_core::graph_mutator::{
            apply_mutations, create_skeleton_graph, MutatorOptions,
        };
        use alizarin_core::{RdmCache, RdmCollection};

        let mut registry = alizarin_core::extension_type_registry::ExtensionTypeRegistry::new();
        register(&mut registry);
        alizarin_core::set_global_extension_registry(registry);

        const LIST: &str = "5f6b0f2a-0000-4000-8000-0000000000d1";
        let add = |list: &str| {
            json!([{"AddNode": {
                "parent_alias": "thing", "alias": "kind", "name": "kind", "cardinality": "1",
                "datatype": "reference", "ontology_class": null, "parent_property": "",
                "description": null, "config": {"controlledList": list, "multiValue": false},
                "options": {}
            }}])
        };
        let options = |with_list: bool| MutatorOptions {
            autocreate_widget: false,
            strict_ontology: true,
            target_concepts: with_list.then(|| {
                let mut cache = RdmCache::new();
                cache.add_collection(
                    RdmCollection::from_concepts_json(LIST.to_string(), "[]").unwrap(),
                );
                std::sync::Arc::new(cache)
            }),
            ..MutatorOptions::default()
        };
        let graph = create_skeleton_graph("Thing", "thing", true, None);
        let apply = |graph, mutations: serde_json::Value, with_list| {
            apply_mutations(
                graph,
                serde_json::from_value(mutations).unwrap(),
                options(with_list),
            )
        };

        assert!(apply(&graph, add(LIST), true).is_ok(), "a known list");
        let refused = apply(&graph, add(LIST), false).unwrap_err().to_string();
        assert!(refused.contains(LIST), "{refused}");
    }

    // A realignment's rewrite: a relabelled item takes its new labels, a
    // replaced one becomes its target (one of each kept), a dropped one goes,
    // and a value holding none of them is unchanged (None)
    #[test]
    fn references_are_rewritten_for_a_changed_list() {
        const LIST: &str = "5f6b0f2a-0000-4000-8000-0000000000d1";
        const FORT: &str = "5f6b0f2a-0000-4000-8000-000000000001";
        const CASTLE: &str = "5f6b0f2a-0000-4000-8000-000000000002";
        const TOWER: &str = "5f6b0f2a-0000-4000-8000-000000000003";
        let concept = |id: &str, label: &str| {
            json!({"id": id, "uri": format!("http://example.org/{label}"),
                "pref_label": {"en": {"id": format!("v-{label}"), "value": label}}})
        };
        let reference = |id: &str, label: &str| {
            serde_json::to_value(
                build_static_reference_from_concept(&concept(id, label), LIST).unwrap(),
            )
            .unwrap()
        };
        let rewrite =
            |replace: Value, concepts: Value| json!({"replace": replace, "concepts": concepts});

        let relabel = rewrite(json!({}), json!({ CASTLE: concept(CASTLE, "Keep") }));
        assert_eq!(
            rewrite_reference_concepts(&reference(CASTLE, "Castle"), &relabel).unwrap(),
            Some(reference(CASTLE, "Keep"))
        );
        assert_eq!(
            rewrite_reference_concepts(&reference(TOWER, "Tower"), &relabel).unwrap(),
            None
        );

        let map = rewrite(
            json!({ FORT: CASTLE }),
            json!({ CASTLE: concept(CASTLE, "Castle") }),
        );
        let list = json!([
            reference(FORT, "Fort"),
            reference(CASTLE, "Castle"),
            reference(TOWER, "Tower")
        ]);
        assert_eq!(
            rewrite_reference_concepts(&list, &map).unwrap(),
            Some(json!([
                reference(CASTLE, "Castle"),
                reference(TOWER, "Tower")
            ]))
        );

        let drop = rewrite(json!({ FORT: null }), json!({}));
        assert_eq!(
            rewrite_reference_concepts(&reference(FORT, "Fort"), &drop).unwrap(),
            Some(Value::Null)
        );
        assert_eq!(
            rewrite_reference_concepts(&json!([reference(FORT, "Fort")]), &drop).unwrap(),
            Some(Value::Null)
        );
        // An unresolved marker is left alone
        let marker = json!({"__needs_rdm_label_lookup": true, "label": "Fort"});
        assert_eq!(rewrite_reference_concepts(&marker, &drop).unwrap(), None);
    }

    /// A reference embedded in rendered text (linked-text's `{{#.licence}}`)
    /// shows as a reference node does: by this handler, against the
    /// display's RdmCache in its node's collection, else as written.
    #[test]
    fn a_reference_in_rendered_text_is_shown_as_its_node_shows_it() {
        use alizarin_core::extension_type_registry::ExtensionTypeRegistry;
        use alizarin_core::node_config::NodeConfigManager;
        use alizarin_core::type_serialization::SerializationContext;

        struct Rdm;
        impl ExternalResolver for Rdm {
            fn resolve_concept(&self, collection: &str, id: &str, _: &str) -> Option<String> {
                (collection == "licences" && id == "9239cbe9-9571-4e5a-9c7f-000000000001")
                    .then(|| "CC BY-SA 4.0".to_string())
            }
        }
        let mut registry = ExtensionTypeRegistry::new();
        registry.register("reference", std::sync::Arc::new(ReferenceTypeHandler));
        let mut configs = NodeConfigManager::new();
        configs.add_node(
            "licence",
            "reference",
            &[("controlledList".to_string(), json!("licences"))].into(),
        );
        let part = |id: &str| {
            json!({"datatype": "reference", "value": [id], "node": "licence",
                   "fallback": "{{#.licence}}"})
        };
        let text = json!({"en": {"value": "as written", "direction": "ltr", "parts": [
            "under ", part("9239cbe9-9571-4e5a-9c7f-000000000001"),
            ", not ", part("deadbeef-0000-0000-0000-000000000000"),
        ]}});
        let ctx = SerializationContext {
            external_resolver: Some(&Rdm),
            extension_registry: Some(&registry),
            ..SerializationContext::empty()
        };
        let shown = alizarin_core::rendered_text::show(
            &text,
            &alizarin_core::SerializationOptions::display("en"),
            &ctx,
            Some(&configs),
        );
        assert_eq!(
            shown.as_deref(),
            Some("under CC BY-SA 4.0, not {{#.licence}}")
        );
    }
}
