//! C-ABI [`TypeHandlerInfo`] for the linked-text handler, and the
//! [`DeriveProviderInfo`](alizarin_extension_api::DeriveProviderInfo) for its
//! render function: shared by both native bindings (Python via `PyCapsule`,
//! NAPI via a `BigInt`).

use std::ffi::c_void;
use std::sync::OnceLock;

use serde_json::Value;

use alizarin_extension_api::{
    abi_fingerprint, alizarin_free_coerce_result, alizarin_free_render_display_result, CoerceFn,
    CoerceResult, DeriveProviderInfo, FreeDisplayFn, FreeFn, FreeIndexSpecFn,
    FreeMergeNodeConfigsFn, FreeRenderSearchFn, HostGraph, IndexSpecFn, IndexSpecResult,
    MergeNodeConfigsFn, MergeNodeConfigsResult, RenderDisplayFn, RenderDisplayResult,
    RenderSearchFn, RenderSearchResult, TypeHandlerInfo,
};

use crate::{
    coerce, index_spec, merge_node_configs, render_display, render_search, DATATYPE_NAME,
    DECLARATIONS,
};

/// # Safety
/// `ptr` must be valid for `len` bytes, or null.
unsafe fn str_arg<'a>(ptr: *const u8, len: usize) -> Option<&'a str> {
    if ptr.is_null() {
        return None;
    }
    std::str::from_utf8(std::slice::from_raw_parts(ptr, len)).ok()
}

/// # Safety
/// `ptr` must point at a `serde_json::Value`, or be null.
unsafe fn value_arg<'a>(ptr: *const c_void) -> Option<&'a Value> {
    (!ptr.is_null()).then(|| &*(ptr as *const Value))
}

unsafe extern "C" fn coerce_linked_text(
    value_ptr: *const c_void,
    config_ptr: *const c_void,
) -> CoerceResult {
    let Some(value) = value_arg(value_ptr) else {
        return CoerceResult::error("linked-text: null value pointer".to_string());
    };
    match coerce(value, value_arg(config_ptr)) {
        Ok((tile, resolved)) => match (serde_json::to_vec(&tile), serde_json::to_vec(&resolved)) {
            (Ok(tile), Ok(resolved)) => CoerceResult::success(tile, resolved),
            (Err(e), _) | (_, Err(e)) => CoerceResult::error(format!("linked-text: {e}")),
        },
        Err(e) => CoerceResult::error(e),
    }
}

unsafe extern "C" fn render_linked_text_display(
    value_ptr: *const c_void,
    lang_ptr: *const u8,
    lang_len: usize,
    _config_ptr: *const c_void,
) -> RenderDisplayResult {
    let Some(resolved) = value_arg(value_ptr) else {
        return RenderDisplayResult::error("linked-text: null value pointer".to_string());
    };
    match render_display(resolved, str_arg(lang_ptr, lang_len)) {
        Ok(text) => RenderDisplayResult::success(text),
        Err(e) => RenderDisplayResult::error(e),
    }
}

unsafe extern "C" fn render_linked_text_search(
    value_ptr: *const c_void,
    lang_ptr: *const u8,
    lang_len: usize,
) -> RenderSearchResult {
    let Some(value) = value_arg(value_ptr) else {
        return RenderSearchResult::error("null value pointer".to_string());
    };
    match render_search(value, str_arg(lang_ptr, lang_len))
        .and_then(|v| serde_json::to_vec(&Some(v)).map_err(|e| e.to_string()))
    {
        Ok(json) => RenderSearchResult::success(json),
        Err(e) => RenderSearchResult::error(e),
    }
}

unsafe extern "C" fn linked_text_index_spec(
    value_ptr: *const c_void,
    config_ptr: *const c_void,
) -> IndexSpecResult {
    let Some(value) = value_arg(value_ptr) else {
        return IndexSpecResult::error("null value pointer".to_string());
    };
    match index_spec(value, value_arg(config_ptr))
        .and_then(|spec| serde_json::to_vec(&spec).map_err(|e| e.to_string()))
    {
        Ok(json) => IndexSpecResult::success(json),
        Err(e) => IndexSpecResult::error(e),
    }
}

unsafe extern "C" fn merge_linked_text_node_configs(
    configs_ptr: *const c_void,
) -> MergeNodeConfigsResult {
    let Some(configs) = value_arg(configs_ptr).and_then(Value::as_array) else {
        return MergeNodeConfigsResult::error("linked-text: node configs are not a list".into());
    };
    match merge_node_configs(configs)
        .and_then(|merged| serde_json::to_vec(&merged).map_err(|e| e.to_string()))
    {
        Ok(json) => MergeNodeConfigsResult::success(json),
        Err(e) => MergeNodeConfigsResult::error(e),
    }
}

/// Free a buffer pair a search or index-spec result owns.
///
/// # Safety
/// Each pointer must be null or come from `Box<[u8]>` of its length.
unsafe fn free_buffers(json: (*mut u8, usize), error: (*mut u8, usize)) {
    for (ptr, len) in [json, error] {
        if !ptr.is_null() {
            let _ = Box::from_raw(std::ptr::slice_from_raw_parts_mut(ptr, len));
        }
    }
}

unsafe extern "C" fn free_search(result: RenderSearchResult) {
    free_buffers(
        (result.json_ptr, result.json_len),
        (result.error_ptr, result.error_len),
    );
}

unsafe extern "C" fn free_index_spec(result: IndexSpecResult) {
    free_buffers(
        (result.json_ptr, result.json_len),
        (result.error_ptr, result.error_len),
    );
}

struct Info(TypeHandlerInfo);
// SAFETY: the info is built once and never mutated; its pointers are to
// 'static data and functions, and `user_data` is null.
unsafe impl Send for Info {}
unsafe impl Sync for Info {}

/// Pointer to the process-static linked-text `TypeHandlerInfo`. A binding
/// hands this to the host for registration.
pub fn linked_text_handler_type_info() -> *const TypeHandlerInfo {
    static INFO: OnceLock<Info> = OnceLock::new();
    &INFO
        .get_or_init(|| {
            Info(TypeHandlerInfo {
                type_name_ptr: DATATYPE_NAME.as_ptr(),
                type_name_len: DATATYPE_NAME.len(),
                coerce_fn: Some(coerce_linked_text as CoerceFn),
                free_fn: Some(alizarin_free_coerce_result as FreeFn),
                render_display_fn: Some(render_linked_text_display as RenderDisplayFn),
                free_display_fn: Some(alizarin_free_render_display_result as FreeDisplayFn),
                resolve_markers_fn: None,
                free_resolve_markers_fn: None,
                validate_fn: None,
                free_validate_fn: None,
                render_search_fn: Some(render_linked_text_search as RenderSearchFn),
                free_render_search_fn: Some(free_search as FreeRenderSearchFn),
                index_spec_fn: Some(linked_text_index_spec as IndexSpecFn),
                free_index_spec_fn: Some(free_index_spec as FreeIndexSpecFn),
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
                render_leaves_fn: None,
                free_render_leaves_fn: None,
                merge_node_configs_fn: Some(merge_linked_text_node_configs as MergeNodeConfigsFn),
                free_merge_node_configs_fn: Some(free_index_spec as FreeMergeNodeConfigsFn),
                declarations_ptr: DECLARATIONS.as_ptr(),
                declarations_len: DECLARATIONS.len(),
                abi: abi_fingerprint(),
                user_data: std::ptr::null_mut(),
            })
        })
        .0
}

unsafe extern "C" fn render_derive(
    resource_id_ptr: *const u8,
    resource_id_len: usize,
    tiles_ptr: *const c_void,
    config_ptr: *const c_void,
    graph: *const HostGraph,
) -> alizarin_extension_api::DeriveResult {
    alizarin_extension_api::derive_with(
        &crate::render::RenderProvider,
        resource_id_ptr,
        resource_id_len,
        tiles_ptr,
        config_ptr,
        graph,
    )
}

unsafe extern "C" fn render_merge_declarations(
    configs_ptr: *const c_void,
) -> alizarin_extension_api::DeriveResult {
    alizarin_extension_api::merge_declarations_with(&crate::render::RenderProvider, configs_ptr)
}

/// Pointer to the render Derive function's process-static `DeriveProviderInfo`.
pub fn render_derive_provider_info() -> *const DeriveProviderInfo {
    static INFO: OnceLock<DeriveProviderInfo> = OnceLock::new();
    INFO.get_or_init(|| {
        alizarin_extension_api::derive_provider_info_with_merge(
            crate::render::PROVIDER_KEY,
            render_derive,
            render_merge_declarations,
        )
    })
}
