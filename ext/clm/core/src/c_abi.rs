//! C-ABI [`TypeHandlerInfo`] for the CLM `reference` handler.
//!
//! The `extern "C"` wrappers (coerce / render / resolve-markers) + the
//! process-static `TypeHandlerInfo` live here so both bindings share one copy:
//! the Python build hands the pointer to the host via `PyCapsule`, the NAPI build
//! via a `BigInt`. Values cross by pointer/JSON as the ABI requires — no extra
//! serialization.

use std::ffi::c_void;
use std::sync::Once;

use serde::Deserialize;
use serde_json::Value;

use alizarin_extension_api::{
    abi_fingerprint, alizarin_free_coerce_result, alizarin_free_render_display_result,
    alizarin_free_resolve_markers_result, CoerceFn, CoerceResult, ConceptLookupByIdFn,
    ConceptLookupByLabelFn, DisplayAsListFn, FreeConceptJsonFn, FreeDisplayFn, FreeFn,
    FreeIndexSpecFn, FreeNodeConfigFn, FreeRenderLeavesFn, FreeResolveMarkersFn,
    FreeRewriteConceptsFn, HasCollectionFn, IndexSpecFn, IndexSpecResult, NodeConfigFn,
    NodeConfigResult, RenderDisplayFn, RenderDisplayResult, RenderLeavesFn, RenderLeavesResult,
    ResolveMarkersFn, ResolveMarkersResult, RewriteConceptsFn, RewriteConceptsResult,
    TypeHandlerInfo,
};

use crate::{
    coerce_reference_value, reference_index_spec, render_reference_display_tile,
    ReferenceNodeConfig,
};

unsafe extern "C" fn coerce_reference(
    value_ptr: *const c_void,
    config_ptr: *const c_void,
) -> CoerceResult {
    if value_ptr.is_null() {
        return CoerceResult::error("null value pointer".to_string());
    }
    let value = &*(value_ptr as *const Value);
    // Read from the host's config in place: no copy, no parse.
    let config = if config_ptr.is_null() {
        ReferenceNodeConfig::default()
    } else {
        ReferenceNodeConfig::deserialize(&*(config_ptr as *const Value)).unwrap_or_default()
    };

    match coerce_reference_value(value, &config) {
        Ok((tile_data, resolved)) => {
            match (
                serde_json::to_vec(&tile_data),
                serde_json::to_vec(&resolved),
            ) {
                (Ok(tile_json), Ok(resolved_json)) => {
                    CoerceResult::success(tile_json, resolved_json)
                }
                (Err(e), _) | (_, Err(e)) => {
                    CoerceResult::error(format!("Failed to serialize coerced value: {}", e))
                }
            }
        }
        Err(e) => CoerceResult::error(e),
    }
}

/// C ABI display render function for reference type
unsafe extern "C" fn render_reference_display(
    value_ptr: *const c_void,
    lang_ptr: *const u8,
    lang_len: usize,
    _config_ptr: *const c_void,
) -> RenderDisplayResult {
    if value_ptr.is_null() {
        return RenderDisplayResult::error("null value pointer".to_string());
    }
    let resolved = &*(value_ptr as *const Value);
    let lang_slice = std::slice::from_raw_parts(lang_ptr, lang_len);
    let lang = std::str::from_utf8(lang_slice).ok();

    // The renderer WASM's package calls: a marker left unresolved (its concept
    // not in the cache) shows its label on every binding.
    RenderDisplayResult::success(render_reference_display_tile(resolved, lang))
}

// =========================================================================
// Marker Resolution (delegates to core's resolve_reference_markers)
// =========================================================================

/// Call an FFI concept lookup callback: the host lends the concept as a
/// `serde_json::Value`, copied here before it's freed (no JSON).
///
/// # Safety
/// All pointer arguments must be valid for the lifetime of this call.
unsafe fn call_concept_lookup(
    lookup_fn: unsafe extern "C" fn(
        *mut c_void,
        *const u8,
        usize,
        *const u8,
        usize,
        *mut *const c_void,
    ) -> bool,
    free_fn: FreeConceptJsonFn,
    user_data: *mut c_void,
    collection_id: &str,
    key: &str,
) -> Option<Value> {
    let mut concept_ptr: *const c_void = std::ptr::null();
    let found = lookup_fn(
        user_data,
        collection_id.as_ptr(),
        collection_id.len(),
        key.as_ptr(),
        key.len(),
        &mut concept_ptr,
    );
    if !found || concept_ptr.is_null() {
        return None;
    }
    let concept = (*(concept_ptr as *const Value)).clone();
    free_fn(concept_ptr);
    Some(concept)
}

/// C ABI marker resolution function for reference type.
///
/// Uses the provided RDM lookup callbacks to resolve markers, bridging
/// the shared library boundary (the CLM .so has its own copy of the global
/// RDM cache, so we must use the callbacks from the alizarin Python binding
/// which has the populated cache).
unsafe extern "C" fn resolve_reference_markers(
    value_ptr: *const c_void,
    config_ptr: *const c_void,
    lang_ptr: *const u8,
    lang_len: usize,
    _has_collection: HasCollectionFn,
    lookup_by_id: ConceptLookupByIdFn,
    lookup_by_label: ConceptLookupByLabelFn,
    free_concept_json: FreeConceptJsonFn,
    lookup_user_data: *mut c_void,
) -> ResolveMarkersResult {
    // Borrowed from the host for the call (the AbiFingerprint matched at
    // load): read in place, nothing parsed.
    if value_ptr.is_null() {
        return ResolveMarkersResult::error("null value pointer".to_string());
    }
    let value = &*(value_ptr as *const Value);
    let config = (!config_ptr.is_null()).then(|| &*(config_ptr as *const Value));

    let language = if lang_len > 0 && !lang_ptr.is_null() {
        std::str::from_utf8(std::slice::from_raw_parts(lang_ptr, lang_len)).unwrap_or("en")
    } else {
        "en"
    };

    let resolved = match crate::resolve_reference_markers_with_lookups(
        value,
        language,
        crate::config_collection(config),
        |collection_id, concept_id| unsafe {
            call_concept_lookup(
                lookup_by_id,
                free_concept_json,
                lookup_user_data,
                collection_id,
                concept_id,
            )
        },
        |collection_id, label| unsafe {
            call_concept_lookup(
                lookup_by_label,
                free_concept_json,
                lookup_user_data,
                collection_id,
                label,
            )
        },
    ) {
        Ok(v) => v,
        // Malformed reference data (e.g. a non-UUID concept id) is an input
        // problem — surface it rather than emitting/keeping bad data.
        Err(e) => return ResolveMarkersResult::error(e),
    };

    match resolved {
        Some(value) => ResolveMarkersResult::success(value),
        None => ResolveMarkersResult::unchanged(),
    }
}

// =========================================================================
// Index Spec (delegates to core's reference_index_spec)
// =========================================================================

/// C ABI index-spec function for the reference type. `value_ptr`/`config_ptr`
/// cross by pointer (`*const serde_json::Value`, config null for none); returns
/// a serialized `Option<IndexSpec>` (always `Some` — a ConceptHierarchical spec).
unsafe extern "C" fn index_spec_reference(
    value_ptr: *const c_void,
    config_ptr: *const c_void,
) -> IndexSpecResult {
    if value_ptr.is_null() {
        return IndexSpecResult::error("null value pointer".to_string());
    }
    let value = &*(value_ptr as *const Value);
    let config = if config_ptr.is_null() {
        None
    } else {
        Some(&*(config_ptr as *const Value))
    };

    let spec = Some(reference_index_spec(value, config));
    match serde_json::to_vec(&spec) {
        Ok(json) => IndexSpecResult::success(json),
        Err(e) => IndexSpecResult::error(format!("Failed to serialize index spec: {}", e)),
    }
}

/// Free an [`IndexSpecResult`] allocated by [`index_spec_reference`].
unsafe extern "C" fn free_index_spec_reference(result: IndexSpecResult) {
    if !result.json_ptr.is_null() {
        let _ = Box::from_raw(std::ptr::slice_from_raw_parts_mut(
            result.json_ptr,
            result.json_len,
        ));
    }
    if !result.error_ptr.is_null() {
        let _ = Box::from_raw(std::ptr::slice_from_raw_parts_mut(
            result.error_ptr,
            result.error_len,
        ));
    }
}

// =========================================================================
// Node config + list display (the reference config, supplied at runtime)
// =========================================================================

/// C ABI node-config function: the reference config from a node's raw
/// config (`*const serde_json::Value`). Freed by [`free_index_spec_reference`]
/// (same result layout).
unsafe extern "C" fn node_config_reference(config_ptr: *const c_void) -> NodeConfigResult {
    if config_ptr.is_null() {
        return NodeConfigResult::error("null config pointer".to_string());
    }
    let config = crate::reference_node_config(&*(config_ptr as *const Value));
    match serde_json::to_vec(&Some(config)) {
        Ok(json) => NodeConfigResult::success(json),
        Err(e) => NodeConfigResult::error(format!("Failed to serialize node config: {}", e)),
    }
}

/// C ABI list-display function: whether a reference node is multi-valued.
/// The value with the references a realignment changed rewritten, as JSON
/// (`null` if dropped; the value as it was if it holds none of them), for
/// `rewrite` (`{replace, concepts}`). Freed by [`free_index_spec_reference`]
/// (one result layout).
unsafe extern "C" fn rewrite_reference_concepts(
    value_ptr: *const c_void,
    _config_ptr: *const c_void,
    rewrite_ptr: *const c_void,
) -> RewriteConceptsResult {
    if value_ptr.is_null() || rewrite_ptr.is_null() {
        return RewriteConceptsResult::error("null value or rewrite pointer".to_string());
    }
    let value = &*(value_ptr as *const Value);
    let rewrite = &*(rewrite_ptr as *const Value);
    match crate::rewrite_reference_concepts(value, rewrite) {
        Ok(out) => match serde_json::to_vec(out.as_ref().unwrap_or(value)) {
            Ok(json) => RewriteConceptsResult::success(json),
            Err(e) => RewriteConceptsResult::error(format!("Failed to serialize: {e}")),
        },
        Err(e) => RewriteConceptsResult::error(e),
    }
}

/// C ABI render-leaves function (ABI 13): a node's values' render leaves
/// ([`crate::reference_render_leaves`]), one each, `null` for none. Values
/// and config by pointer (config null for none).
unsafe extern "C" fn render_reference_leaves(
    values_ptr: *const *const c_void,
    values_len: usize,
    config_ptr: *const c_void,
    lang_ptr: *const u8,
    lang_len: usize,
) -> RenderLeavesResult {
    if values_ptr.is_null() && values_len > 0 {
        return RenderLeavesResult::error("null values pointer".to_string());
    }
    let pointers = if values_len == 0 {
        &[][..]
    } else {
        std::slice::from_raw_parts(values_ptr, values_len)
    };
    if pointers.iter().any(|ptr| ptr.is_null()) {
        return RenderLeavesResult::error("null value pointer".to_string());
    }
    let values: Vec<&Value> = pointers
        .iter()
        .map(|ptr| &*(*ptr as *const Value))
        .collect();
    let config = (!config_ptr.is_null()).then(|| &*(config_ptr as *const Value));
    let lang = std::str::from_utf8(std::slice::from_raw_parts(lang_ptr, lang_len)).ok();
    match serde_json::to_vec(&crate::reference_render_leaves(&values, config, lang)) {
        Ok(json) => RenderLeavesResult::success(json),
        Err(e) => RenderLeavesResult::error(format!("Failed to serialize render leaves: {e}")),
    }
}

/// Free a [`RenderLeavesResult`] allocated by [`render_reference_leaves`].
unsafe extern "C" fn free_render_reference_leaves(result: RenderLeavesResult) {
    if !result.json_ptr.is_null() {
        let _ = Box::from_raw(std::ptr::slice_from_raw_parts_mut(
            result.json_ptr,
            result.json_len,
        ));
    }
    if !result.error_ptr.is_null() {
        let _ = Box::from_raw(std::ptr::slice_from_raw_parts_mut(
            result.error_ptr,
            result.error_len,
        ));
    }
}

unsafe extern "C" fn display_reference_as_list(config_ptr: *const c_void) -> bool {
    if config_ptr.is_null() {
        return false;
    }
    serde_json::from_value::<ReferenceNodeConfig>((*(config_ptr as *const Value)).clone())
        .is_ok_and(|c| c.is_multi_value())
}

// =========================================================================
// PyCapsule Registration
// =========================================================================

static mut HANDLER_INFO: Option<TypeHandlerInfo> = None;
static INIT: Once = Once::new();

/// Pointer to the process-static CLM `reference` `TypeHandlerInfo` (coerce +
/// display + resolve-markers + index-spec). A binding hands this to the host for
/// registration.
pub fn reference_handler_type_info() -> *const TypeHandlerInfo {
    static TYPE_NAME: &[u8] = b"reference";
    INIT.call_once(|| unsafe {
        HANDLER_INFO = Some(TypeHandlerInfo {
            type_name_ptr: TYPE_NAME.as_ptr(),
            type_name_len: TYPE_NAME.len(),
            coerce_fn: Some(coerce_reference as CoerceFn),
            free_fn: Some(alizarin_free_coerce_result as FreeFn),
            render_display_fn: Some(render_reference_display as RenderDisplayFn),
            free_display_fn: Some(alizarin_free_render_display_result as FreeDisplayFn),
            resolve_markers_fn: Some(resolve_reference_markers as ResolveMarkersFn),
            free_resolve_markers_fn: Some(
                alizarin_free_resolve_markers_result as FreeResolveMarkersFn,
            ),
            validate_fn: None,
            free_validate_fn: None,
            render_search_fn: None,
            free_render_search_fn: None,
            index_spec_fn: Some(index_spec_reference as IndexSpecFn),
            free_index_spec_fn: Some(free_index_spec_reference as FreeIndexSpecFn),
            node_config_fn: Some(node_config_reference as NodeConfigFn),
            free_node_config_fn: Some(free_index_spec_reference as FreeNodeConfigFn),
            check_node_config_fn: None,
            free_check_node_config_fn: None,
            display_as_list_fn: Some(display_reference_as_list as DisplayAsListFn),
            fold_identity_fn: None,
            fold_fn: None,
            fold_merge_fn: None,
            fold_remove_fn: None,
            fold_may_match_fn: None,
            free_fold_fn: None,
            rewrite_concepts_fn: Some(rewrite_reference_concepts as RewriteConceptsFn),
            free_rewrite_concepts_fn: Some(free_index_spec_reference as FreeRewriteConceptsFn),
            cache_entries_fn: None,
            free_cache_entries_fn: None,
            set_host_fn: None,
            render_leaves_fn: Some(render_reference_leaves as RenderLeavesFn),
            free_render_leaves_fn: Some(free_render_reference_leaves as FreeRenderLeavesFn),
            merge_node_configs_fn: None,
            free_merge_node_configs_fn: None,
            declarations_ptr: crate::DECLARATIONS.as_ptr(),
            declarations_len: crate::DECLARATIONS.len(),
            abi: abi_fingerprint(),
            user_data: std::ptr::null_mut(),
        });
    });
    // SAFETY: HANDLER_INFO is initialised unconditionally in the Once above and
    // never mutated afterwards.
    #[allow(static_mut_refs)]
    unsafe {
        HANDLER_INFO
            .as_ref()
            .expect("HANDLER_INFO initialised in Once::call_once") as *const TypeHandlerInfo
    }
}

// =========================================================================
// The reference_change_collection mutation
// =========================================================================

/// `clm.reference_change_collection`'s handler fn: the extension API's glue
/// around [`crate::mutation::ReferenceChangeCollection`].
///
/// # Safety
/// Called by the host with a `MutationHandlerFn`'s arguments, live for the call.
unsafe extern "C" fn reference_change_collection(
    graph_ptr: *const u8,
    graph_len: usize,
    params_ptr: *const u8,
    params_len: usize,
    output_ptr: *mut *mut u8,
    output_len: *mut usize,
) -> alizarin_extension_api::MutationResult {
    alizarin_extension_api::mutate_with(
        &crate::mutation::ReferenceChangeCollection,
        graph_ptr,
        graph_len,
        params_ptr,
        params_len,
        output_ptr,
        output_len,
    )
}

/// Pointer to the process-static `MutationHandlerInfo` for
/// `clm.reference_change_collection`. A binding hands this to the host's
/// `registerExtensionMutation`: Python via `PyCapsule`, NAPI via a `BigInt`.
pub fn reference_change_collection_info() -> *const alizarin_extension_api::MutationHandlerInfo {
    static INFO: std::sync::OnceLock<alizarin_extension_api::MutationHandlerInfo> =
        std::sync::OnceLock::new();
    INFO.get_or_init(|| {
        alizarin_extension_api::mutation_handler_info(
            crate::mutation::REFERENCE_CHANGE_COLLECTION,
            reference_change_collection,
            alizarin_extension_api::MutationConformanceLevel::AlwaysConformant,
        )
    })
}
