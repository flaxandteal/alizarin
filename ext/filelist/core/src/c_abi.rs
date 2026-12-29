//! C-ABI [`TypeHandlerInfo`] for the file-list handler.
//!
//! The `extern "C"` wrappers (coerce / render) + the process-static
//! `TypeHandlerInfo` live here so both bindings share one copy: Python via
//! `PyCapsule`, NAPI via a `BigInt`.

use std::ffi::c_void;
use std::sync::Once;

use serde_json::Value;

use alizarin_extension_api::{
    abi_fingerprint, alizarin_free_coerce_result, alizarin_free_render_display_result, CoerceFn,
    CoerceResult, FreeDisplayFn, FreeFn, FreeRenderLeavesFn, RenderDisplayFn, RenderDisplayResult,
    RenderLeavesFn, RenderLeavesResult, TypeHandlerInfo,
};

use crate::{coerce_filelist_value, filelist_render_leaves, render_filelist_display_value};

/// C ABI coercion function for file-list type.
unsafe extern "C" fn coerce_filelist(
    value_ptr: *const c_void,
    _config_ptr: *const c_void,
) -> CoerceResult {
    if value_ptr.is_null() {
        return CoerceResult::error("null value pointer".to_string());
    }
    let value = &*(value_ptr as *const Value);

    match coerce_filelist_value(value) {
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

/// C ABI display render function for file-list type.
unsafe extern "C" fn render_filelist_display(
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

    match render_filelist_display_value(resolved, lang) {
        Ok(s) => RenderDisplayResult::success(s),
        Err(e) => RenderDisplayResult::error(e),
    }
}

/// C ABI render-leaves function (ABI 13): a node's values' render leaves
/// ([`filelist_render_leaves`]), one each, `null` for none. Values by
/// pointer; the config is unused.
unsafe extern "C" fn render_filelist_leaves(
    values_ptr: *const *const c_void,
    values_len: usize,
    _config_ptr: *const c_void,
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
    let lang = std::str::from_utf8(std::slice::from_raw_parts(lang_ptr, lang_len)).ok();
    match serde_json::to_vec(&filelist_render_leaves(&values, lang)) {
        Ok(json) => RenderLeavesResult::success(json),
        Err(e) => RenderLeavesResult::error(format!("Failed to serialize render leaves: {e}")),
    }
}

/// Free a [`RenderLeavesResult`] allocated by [`render_filelist_leaves`].
unsafe extern "C" fn free_render_filelist_leaves(result: RenderLeavesResult) {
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

static mut HANDLER_INFO: Option<TypeHandlerInfo> = None;
static INIT: Once = Once::new();

/// Pointer to the process-static file-list `TypeHandlerInfo` (coerce + display).
/// A binding hands this to the host for registration.
pub fn filelist_handler_type_info() -> *const TypeHandlerInfo {
    static TYPE_NAME: &[u8] = b"file-list";
    INIT.call_once(|| unsafe {
        HANDLER_INFO = Some(TypeHandlerInfo {
            type_name_ptr: TYPE_NAME.as_ptr(),
            type_name_len: TYPE_NAME.len(),
            coerce_fn: Some(coerce_filelist as CoerceFn),
            free_fn: Some(alizarin_free_coerce_result as FreeFn),
            render_display_fn: Some(render_filelist_display as RenderDisplayFn),
            free_display_fn: Some(alizarin_free_render_display_result as FreeDisplayFn),
            resolve_markers_fn: None,
            free_resolve_markers_fn: None,
            validate_fn: None,
            free_validate_fn: None,
            render_search_fn: None,
            free_render_search_fn: None,
            index_spec_fn: None,
            free_index_spec_fn: None,
            node_config_fn: None,
            free_node_config_fn: None,
            check_node_config_fn: None,
            free_check_node_config_fn: None,
            display_as_list_fn: None,
            fold_identity_fn: None,
            fold_fn: None,
            fold_merge_fn: None,
            fold_remove_fn: None,
            fold_may_match_fn: None,
            free_fold_fn: None,
            rewrite_concepts_fn: None,
            free_rewrite_concepts_fn: None,
            cache_entries_fn: None,
            free_cache_entries_fn: None,
            set_host_fn: None,
            render_leaves_fn: Some(render_filelist_leaves as RenderLeavesFn),
            free_render_leaves_fn: Some(free_render_filelist_leaves as FreeRenderLeavesFn),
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
