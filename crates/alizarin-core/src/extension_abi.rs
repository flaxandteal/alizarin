//! Shared C-ABI extension-handler machinery.
//!
//! Wraps a raw [`TypeHandlerInfo`] (fn-pointers exported by an extension's
//! cdylib) as an [`ExtensionTypeHandler`], so every binding (Python via
//! `PyCapsule`, NAPI via a pointer passed from JS) shares ONE copy of this
//! `unsafe` plumbing instead of duplicating it. Values cross the boundary by
//! pointer where possible — no per-value serialization beyond what each fn needs.
//!
//! Lifted from the per-binding implementations; `core` depends on the leaf
//! `alizarin-extension-api` crate for the ABI types, so extensions themselves
//! still only need `alizarin-extension-api` (not all of core).

use std::collections::HashMap;
use std::ffi::c_void;
use std::sync::{Arc, RwLock};

use alizarin_extension_api::{
    abi_fingerprint, CacheEntriesFn, CheckNodeConfigFn, CoerceFn, DisplayAsListFn, FoldFn,
    FoldIdentityFn, FoldMayMatchFn, FoldMergeFn, FoldRemoveFn, FoldResult, FreeCacheEntriesFn,
    FreeCheckNodeConfigFn, FreeDisplayFn, FreeFn, FreeFoldFn, FreeIndexSpecFn,
    FreeMergeNodeConfigsFn, FreeNodeConfigFn, FreeRenderLeavesFn, FreeRenderSearchFn,
    FreeResolveMarkersFn, FreeRewriteConceptsFn, FreeValidateFn, HostBytes, HostCacheLookups,
    HostServices, IndexSpecFn, MergeNodeConfigsFn, NodeConfigFn, RenderDisplayFn, RenderLeavesFn,
    RenderSearchFn, ResolveMarkersFn, RewriteConceptsFn, TypeHandlerInfo, ValidateFn,
};

use crate::extension_type_registry::{
    ExtensionError, ExtensionTypeHandler, ExtensionTypeRegistry, HandlerCapabilities, RemoveStep,
};

lazy_static::lazy_static! {
    /// Registered C-ABI handlers, keyed by datatype name.
    static ref TYPE_HANDLERS: RwLock<HashMap<String, RegisteredHandler>> =
        RwLock::new(HashMap::new());
}

struct RegisteredHandler {
    /// Coercion (None for a validate-only handler; core then coerces this type).
    coerce_fn: Option<CoerceFn>,
    free_fn: Option<FreeFn>,
    /// Optional display renderer (for toDisplayJson support)
    render_display_fn: Option<RenderDisplayFn>,
    free_display_fn: Option<FreeDisplayFn>,
    /// Optional marker resolver (for resolving __needs_rdm_lookup etc.)
    resolve_markers_fn: Option<ResolveMarkersFn>,
    free_resolve_markers_fn: Option<FreeResolveMarkersFn>,
    /// Optional validator (value passed by pointer — no per-value serialization).
    validate_fn: Option<ValidateFn>,
    free_validate_fn: Option<FreeValidateFn>,
    /// Optional search renderer (value by pointer; returns search-indexable JSON).
    render_search_fn: Option<RenderSearchFn>,
    free_render_search_fn: Option<FreeRenderSearchFn>,
    /// Optional index-spec declarer (value by pointer; returns class + raw keys).
    index_spec_fn: Option<IndexSpecFn>,
    free_index_spec_fn: Option<FreeIndexSpecFn>,
    /// Optional node-config supplier (raw config by pointer; returns JSON).
    node_config_fn: Option<NodeConfigFn>,
    free_node_config_fn: Option<FreeNodeConfigFn>,
    /// Optional node-config check (old and new raw config by pointer).
    check_node_config_fn: Option<CheckNodeConfigFn>,
    free_check_node_config_fn: Option<FreeCheckNodeConfigFn>,
    /// Optional list-display test (raw config by pointer).
    display_as_list_fn: Option<DisplayAsListFn>,
    /// Optional fold (values by pointer; returns JSON summaries).
    fold_identity_fn: Option<FoldIdentityFn>,
    fold_fn: Option<FoldFn>,
    fold_merge_fn: Option<FoldMergeFn>,
    fold_remove_fn: Option<FoldRemoveFn>,
    fold_may_match_fn: Option<FoldMayMatchFn>,
    free_fold_fn: Option<FreeFoldFn>,
    /// Optional concept rewrite (value, config and rewrite by pointer).
    rewrite_concepts_fn: Option<RewriteConceptsFn>,
    free_rewrite_concepts_fn: Option<FreeRewriteConceptsFn>,
    /// Optional value cache entries (value and config by pointer, host lookups).
    cache_entries_fn: Option<CacheEntriesFn>,
    free_cache_entries_fn: Option<FreeCacheEntriesFn>,
    /// Optional render leaves (a node's values and config by pointer).
    render_leaves_fn: Option<RenderLeavesFn>,
    free_render_leaves_fn: Option<FreeRenderLeavesFn>,
    /// Optional node-config merge across layers (configs by pointer).
    merge_node_configs_fn: Option<MergeNodeConfigsFn>,
    free_merge_node_configs_fn: Option<FreeMergeNodeConfigsFn>,
}

/// A `*const serde_json::Value` for the ABI, or null.
fn value_ptr(value: Option<&serde_json::Value>) -> *const c_void {
    value
        .map(|v| v as *const serde_json::Value as *const c_void)
        .unwrap_or(std::ptr::null())
}

/// Read a JSON result (a fold's, a concept rewrite's: one layout) or its
/// error, then free it.
///
/// # Safety
/// `result` must come from the extension's function paired with `free`.
unsafe fn take_json_result(
    result: FoldResult,
    free: FreeFoldFn,
) -> Result<serde_json::Value, ExtensionError> {
    let out = if !result.error_ptr.is_null() {
        let message = std::slice::from_raw_parts(result.error_ptr, result.error_len);
        Err(ExtensionError::new(
            String::from_utf8_lossy(message).into_owned(),
        ))
    } else if result.json_ptr.is_null() {
        Err(ExtensionError::new("the handler returned no result"))
    } else {
        let json = std::slice::from_raw_parts(result.json_ptr, result.json_len);
        serde_json::from_slice(json)
            .map_err(|e| ExtensionError::new(format!("invalid handler result: {e}")))
    };
    free(result);
    out
}

// =============================================================================
// ExtensionTypeHandler Implementation for Python
// =============================================================================

/// Wrapper that implements ExtensionTypeHandler using C ABI callbacks.
///
/// This allows Python extension handlers to be used with the unified
/// ExtensionTypeRegistry from alizarin-core.
pub struct AbiExtensionTypeHandler {
    type_name: String,
}

impl AbiExtensionTypeHandler {
    pub fn new(type_name: String) -> Self {
        Self { type_name }
    }

    /// One of the registered fold functions (picked by `pick`) with the shared
    /// free function, if both are present.
    fn fold_fns<F: Copy>(
        &self,
        pick: impl Fn(&RegisteredHandler) -> Option<F>,
    ) -> Option<(F, FreeFoldFn)> {
        let handlers = TYPE_HANDLERS.read().unwrap();
        let h = handlers.get(&self.type_name)?;
        Some((pick(h)?, h.free_fold_fn?))
    }
}

// The C ABI callbacks are thread-safe (they're compiled code)
unsafe impl Send for AbiExtensionTypeHandler {}
unsafe impl Sync for AbiExtensionTypeHandler {}

impl ExtensionTypeHandler for AbiExtensionTypeHandler {
    fn capabilities(&self) -> HandlerCapabilities {
        let handlers = TYPE_HANDLERS.read().unwrap();
        if let Some(handler) = handlers.get(&self.type_name) {
            HandlerCapabilities {
                can_coerce: handler.coerce_fn.is_some(),
                can_render_display: handler.render_display_fn.is_some(),
                can_render_search: handler.render_search_fn.is_some(),
                can_resolve_markers: handler.resolve_markers_fn.is_some(),
                can_index: handler.index_spec_fn.is_some(),
                can_validate: handler.validate_fn.is_some(),
            }
        } else {
            HandlerCapabilities::default()
        }
    }

    fn coerce(
        &self,
        value: &serde_json::Value,
        config: Option<&serde_json::Value>,
    ) -> Result<crate::CoercionResult, ExtensionError> {
        let handlers = TYPE_HANDLERS.read().unwrap();

        if let Some(handler) = handlers.get(&self.type_name) {
            let (Some(coerce_fn), Some(free_fn)) = (handler.coerce_fn, handler.free_fn) else {
                return Err(ExtensionError::new(format!(
                    "handler '{}' has no coerce function",
                    self.type_name
                )));
            };
            // SAFETY: the value and config are borrowed by pointer for the
            // call (the ABI fingerprint confirmed both sides' serde_json at
            // registration). The extension owns the result; it is read, then
            // freed by its own free_fn on every path.
            unsafe {
                let result = (coerce_fn)(value_ptr(Some(value)), value_ptr(config));
                let read = if result.error_ptr.is_null() {
                    let bytes = |ptr: *const u8, len: usize| std::slice::from_raw_parts(ptr, len);
                    let parse = |what: &str, ptr, len| {
                        serde_json::from_slice::<serde_json::Value>(bytes(ptr, len)).map_err(|e| {
                            ExtensionError::new(format!("Failed to parse {what}: {e}"))
                        })
                    };
                    let tile_bytes = bytes(result.json_ptr, result.json_len);
                    let display_bytes = bytes(result.resolved_ptr, result.resolved_len);
                    parse("tile_data", result.json_ptr, result.json_len).and_then(|tile| {
                        // A handler's display value is often its tile data
                        // (filelist's always is): parsed once, then copied.
                        if display_bytes == tile_bytes {
                            let display = tile.clone();
                            return Ok(crate::CoercionResult::success(tile, display));
                        }
                        parse("display_value", result.resolved_ptr, result.resolved_len)
                            .map(|display| crate::CoercionResult::success(tile, display))
                    })
                } else {
                    Err(ExtensionError::new(
                        String::from_utf8_lossy(std::slice::from_raw_parts(
                            result.error_ptr,
                            result.error_len,
                        ))
                        .into_owned(),
                    ))
                };
                (free_fn)(result);
                read
            }
        } else {
            // No handler - pass through
            Ok(crate::CoercionResult::success(value.clone(), value.clone()))
        }
    }

    fn render_display(
        &self,
        tile_data: &serde_json::Value,
        language: &str,
        ctx: Option<&crate::type_serialization::SerializationContext>,
    ) -> Result<Option<String>, ExtensionError> {
        let config = ctx
            .and_then(|c| c.node_config)
            .and_then(|nc| nc.as_extension());
        let handlers = TYPE_HANDLERS.read().unwrap();

        if let Some(handler) = handlers.get(&self.type_name) {
            if let (Some(render_fn), Some(free_fn)) =
                (handler.render_display_fn, handler.free_display_fn)
            {
                // SAFETY: the value and config are borrowed by pointer for the
                // call. The handler owns the result memory and we free it via
                // free_fn before returning.
                unsafe {
                    let result = render_fn(
                        value_ptr(Some(tile_data)),
                        language.as_ptr(),
                        language.len(),
                        value_ptr(config),
                    );

                    if result.error_ptr.is_null() {
                        if result.display_ptr.is_null() {
                            free_fn(result);
                            return Ok(None);
                        }

                        let display_str = std::str::from_utf8_unchecked(
                            std::slice::from_raw_parts(result.display_ptr, result.display_len),
                        )
                        .to_string();

                        free_fn(result);
                        Ok(Some(display_str))
                    } else {
                        let error_msg = std::str::from_utf8_unchecked(std::slice::from_raw_parts(
                            result.error_ptr,
                            result.error_len,
                        ))
                        .to_string();

                        free_fn(result);
                        Err(ExtensionError::new(error_msg))
                    }
                }
            } else {
                Ok(None)
            }
        } else {
            Ok(None)
        }
    }

    fn resolve_markers(
        &self,
        tile_data: &serde_json::Value,
        language: &str,
        config: Option<&serde_json::Value>,
        concepts: &crate::label_resolution::ConceptSources,
    ) -> Result<Option<serde_json::Value>, ExtensionError> {
        let handlers = TYPE_HANDLERS.read().unwrap();
        let Some((resolve_fn, free_fn)) = handlers
            .get(&self.type_name)
            .and_then(|h| h.resolve_markers_fn.zip(h.free_resolve_markers_fn))
        else {
            return Ok(None);
        };

        // SAFETY: the extension's AbiFingerprint matched at load, so the value
        // and config pointers (borrowed for the call) are `serde_json::Value`s
        // it reads in place. sources_ptr points to `concepts`, borrowed for the
        // call; the RDM callbacks (rdm_has_collection, rdm_lookup_by_id, ...)
        // are extern "C" functions in this crate that read it back as a
        // `ConceptSources`. The result is the extension's, read here and then
        // freed with its free_fn.
        unsafe {
            let sources_ptr =
                concepts as *const crate::label_resolution::ConceptSources as *mut c_void;
            let result = resolve_fn(
                tile_data as *const serde_json::Value as *const c_void,
                value_ptr(config),
                language.as_ptr(),
                language.len(),
                rdm_has_collection,
                rdm_lookup_by_id,
                rdm_lookup_by_label,
                free_concept_json,
                sources_ptr,
            );

            let outcome = if !result.error_ptr.is_null() {
                Err(ExtensionError::new(
                    std::str::from_utf8_unchecked(std::slice::from_raw_parts(
                        result.error_ptr,
                        result.error_len,
                    ))
                    .to_string(),
                ))
            } else if result.modified && !result.value_ptr.is_null() {
                Ok(Some(
                    (*(result.value_ptr as *const serde_json::Value)).clone(),
                ))
            } else {
                Ok(None)
            };
            free_fn(result);
            outcome
        }
    }

    fn validate(
        &self,
        value: &serde_json::Value,
        config: Option<&serde_json::Value>,
    ) -> Result<crate::extension_type_registry::ValidationResult, ExtensionError> {
        use crate::extension_type_registry::ValidationResult;

        // Copy out the fn pointers, then drop the lock before crossing the FFI.
        let (validate_fn, free_validate_fn) = {
            let handlers = TYPE_HANDLERS.read().unwrap();
            match handlers.get(&self.type_name) {
                Some(h) => (h.validate_fn, h.free_validate_fn),
                None => return Ok(ValidationResult::valid()),
            }
        };
        let (Some(validate_fn), Some(free_validate_fn)) = (validate_fn, free_validate_fn) else {
            return Ok(ValidationResult::valid());
        };

        // Pass the value (and config) BY POINTER — no serialization on the hot
        // path. Sound because the ABI handshake at load confirmed the extension's
        // `serde_json::Value` layout matches ours.
        let value_ptr = value as *const serde_json::Value as *const c_void;
        let config_ptr = config
            .map(|c| c as *const serde_json::Value as *const c_void)
            .unwrap_or(std::ptr::null());

        // SAFETY: value_ptr/config_ptr point to live `serde_json::Value`s for the
        // duration of this call; the ext casts them back to the same type (ABI
        // confirmed). The small result is freed via free_validate_fn.
        unsafe {
            let result = validate_fn(value_ptr, config_ptr);
            if !result.error_ptr.is_null() {
                let msg = std::str::from_utf8_unchecked(std::slice::from_raw_parts(
                    result.error_ptr,
                    result.error_len,
                ))
                .to_string();
                free_validate_fn(result);
                return Err(ExtensionError::new(msg));
            }
            let json = std::str::from_utf8_unchecked(std::slice::from_raw_parts(
                result.json_ptr,
                result.json_len,
            ));
            let parsed: Result<ValidationResult, ExtensionError> = serde_json::from_str(json)
                .map_err(|e| {
                    ExtensionError::new(format!("Failed to parse ValidationResult: {}", e))
                });
            free_validate_fn(result);
            parsed
        }
    }

    fn render_search(
        &self,
        tile_data: &serde_json::Value,
        language: &str,
    ) -> Result<Option<serde_json::Value>, ExtensionError> {
        let (render_search_fn, free_render_search_fn) = {
            let handlers = TYPE_HANDLERS.read().unwrap();
            match handlers.get(&self.type_name) {
                Some(h) => (h.render_search_fn, h.free_render_search_fn),
                None => return Ok(None),
            }
        };
        let (Some(render_search_fn), Some(free_render_search_fn)) =
            (render_search_fn, free_render_search_fn)
        else {
            return Ok(None);
        };

        // Value BY POINTER (ABI-confirmed); language as UTF-8 bytes.
        let value_ptr = tile_data as *const serde_json::Value as *const c_void;
        // SAFETY: pointers are live for the call; the ext casts the value back to
        // the same `serde_json::Value` type; the result is freed below.
        unsafe {
            let result = render_search_fn(value_ptr, language.as_ptr(), language.len());
            if !result.error_ptr.is_null() {
                let msg = std::str::from_utf8_unchecked(std::slice::from_raw_parts(
                    result.error_ptr,
                    result.error_len,
                ))
                .to_string();
                free_render_search_fn(result);
                return Err(ExtensionError::new(msg));
            }
            let json = std::str::from_utf8_unchecked(std::slice::from_raw_parts(
                result.json_ptr,
                result.json_len,
            ));
            let parsed: Result<Option<serde_json::Value>, ExtensionError> =
                serde_json::from_str(json).map_err(|e| {
                    ExtensionError::new(format!("Failed to parse render_search result: {}", e))
                });
            free_render_search_fn(result);
            parsed
        }
    }

    fn can_render_leaves(&self) -> bool {
        let handlers = TYPE_HANDLERS.read().unwrap();
        handlers
            .get(&self.type_name)
            .is_some_and(|h| h.render_leaves_fn.is_some() && h.free_render_leaves_fn.is_some())
    }

    fn render_leaves(
        &self,
        values: &[&serde_json::Value],
        language: &str,
        config: Option<&serde_json::Value>,
    ) -> Result<Vec<Option<serde_json::Value>>, ExtensionError> {
        let fns = {
            let handlers = TYPE_HANDLERS.read().unwrap();
            handlers
                .get(&self.type_name)
                .and_then(|h| h.render_leaves_fn.zip(h.free_render_leaves_fn))
        };
        let Some((render_leaves_fn, free_render_leaves_fn)) = fns else {
            return Ok(vec![None; values.len()]);
        };
        let pointers: Vec<*const c_void> = values.iter().map(|v| value_ptr(Some(v))).collect();
        // SAFETY: the values and config are borrowed by pointer for the call
        // (the ABI fingerprint confirmed both sides' serde_json at
        // registration); the language is UTF-8 bytes. The extension owns the
        // result; it is read, then freed by its own free function on every
        // path.
        let read: Result<Vec<Option<serde_json::Value>>, ExtensionError> = unsafe {
            let result = render_leaves_fn(
                pointers.as_ptr(),
                pointers.len(),
                value_ptr(config),
                language.as_ptr(),
                language.len(),
            );
            let read = if !result.error_ptr.is_null() {
                let message = std::slice::from_raw_parts(result.error_ptr, result.error_len);
                Err(ExtensionError::new(
                    String::from_utf8_lossy(message).into_owned(),
                ))
            } else if result.json_ptr.is_null() {
                Err(ExtensionError::new("render_leaves returned no result"))
            } else {
                let json = std::slice::from_raw_parts(result.json_ptr, result.json_len);
                serde_json::from_slice(json).map_err(|e| {
                    ExtensionError::new(format!("Failed to parse render_leaves result: {e}"))
                })
            };
            free_render_leaves_fn(result);
            read
        };
        let leaves = read?;
        if leaves.len() != values.len() {
            return Err(ExtensionError::new(format!(
                "render_leaves gave {} leaves for {} values",
                leaves.len(),
                values.len()
            )));
        }
        Ok(leaves)
    }

    fn index_spec(
        &self,
        tile_data: &serde_json::Value,
        config: Option<&serde_json::Value>,
    ) -> Result<Option<crate::extension_type_registry::IndexSpec>, ExtensionError> {
        use crate::extension_type_registry::IndexSpec;

        let (index_spec_fn, free_index_spec_fn) = {
            let handlers = TYPE_HANDLERS.read().unwrap();
            match handlers.get(&self.type_name) {
                Some(h) => (h.index_spec_fn, h.free_index_spec_fn),
                None => return Ok(None),
            }
        };
        let (Some(index_spec_fn), Some(free_index_spec_fn)) = (index_spec_fn, free_index_spec_fn)
        else {
            return Ok(None);
        };

        // Value and config BY POINTER (ABI-confirmed).
        let value_ptr = tile_data as *const serde_json::Value as *const c_void;
        let config_ptr = config
            .map(|c| c as *const serde_json::Value as *const c_void)
            .unwrap_or(std::ptr::null());
        // SAFETY: pointers live for the call; the ext casts them back to the same
        // type; the result is freed below.
        unsafe {
            let result = index_spec_fn(value_ptr, config_ptr);
            if !result.error_ptr.is_null() {
                let msg = std::str::from_utf8_unchecked(std::slice::from_raw_parts(
                    result.error_ptr,
                    result.error_len,
                ))
                .to_string();
                free_index_spec_fn(result);
                return Err(ExtensionError::new(msg));
            }
            let json = std::str::from_utf8_unchecked(std::slice::from_raw_parts(
                result.json_ptr,
                result.json_len,
            ));
            let parsed: Result<Option<IndexSpec>, ExtensionError> = serde_json::from_str(json)
                .map_err(|e| {
                    ExtensionError::new(format!("Failed to parse IndexSpec result: {}", e))
                });
            free_index_spec_fn(result);
            parsed
        }
    }

    fn node_config(&self, config: &serde_json::Value) -> Option<serde_json::Value> {
        let (node_config_fn, free_node_config_fn) = {
            let handlers = TYPE_HANDLERS.read().unwrap();
            let h = handlers.get(&self.type_name)?;
            (h.node_config_fn?, h.free_node_config_fn?)
        };
        // SAFETY: the config pointer lives for the call; the ext casts it back to
        // the same type; the result is freed below.
        unsafe {
            let result = node_config_fn(config as *const serde_json::Value as *const c_void);
            let parsed = if result.error_ptr.is_null() && !result.json_ptr.is_null() {
                let json = std::slice::from_raw_parts(result.json_ptr, result.json_len);
                serde_json::from_slice::<Option<serde_json::Value>>(json)
                    .ok()
                    .flatten()
            } else {
                None
            };
            free_node_config_fn(result);
            parsed
        }
    }

    fn check_node_config(
        &self,
        old: Option<&serde_json::Value>,
        new: &serde_json::Value,
    ) -> Result<(), String> {
        let (check_fn, free_fn) = {
            let handlers = TYPE_HANDLERS.read().unwrap();
            match handlers
                .get(&self.type_name)
                .and_then(|h| h.check_node_config_fn.zip(h.free_check_node_config_fn))
            {
                Some(fns) => fns,
                None => return Ok(()),
            }
        };
        // SAFETY: both config pointers live for the call; the ext casts them
        // back to the same type; the result is freed below.
        unsafe {
            let result = check_fn(value_ptr(old), value_ptr(Some(new)));
            let refusal = (!result.error_ptr.is_null()).then(|| {
                String::from_utf8_lossy(std::slice::from_raw_parts(
                    result.error_ptr,
                    result.error_len,
                ))
                .into_owned()
            });
            free_fn(result);
            refusal.map_or(Ok(()), Err)
        }
    }

    fn merge_node_configs(
        &self,
        configs: &[serde_json::Value],
    ) -> Option<Result<serde_json::Value, String>> {
        let (merge_fn, free_fn) = {
            let handlers = TYPE_HANDLERS.read().unwrap();
            handlers
                .get(&self.type_name)
                .and_then(|h| h.merge_node_configs_fn.zip(h.free_merge_node_configs_fn))?
        };
        let configs = serde_json::Value::Array(configs.to_vec());
        // SAFETY: the configs live for the call; the ext casts the pointer
        // back to the same type; the result is freed below.
        unsafe {
            let result = merge_fn(value_ptr(Some(&configs)));
            let merged = if !result.error_ptr.is_null() {
                Err(String::from_utf8_lossy(std::slice::from_raw_parts(
                    result.error_ptr,
                    result.error_len,
                ))
                .into_owned())
            } else if !result.json_ptr.is_null() {
                serde_json::from_slice(std::slice::from_raw_parts(result.json_ptr, result.json_len))
                    .map_err(|e| format!("{}: merged node config: {e}", self.type_name))
            } else {
                Err(format!("{}: no merged node config", self.type_name))
            };
            free_fn(result);
            Some(merged)
        }
    }

    fn display_as_list(&self, config: Option<&serde_json::Value>) -> bool {
        let display_as_list_fn = {
            let handlers = TYPE_HANDLERS.read().unwrap();
            match handlers
                .get(&self.type_name)
                .and_then(|h| h.display_as_list_fn)
            {
                Some(f) => f,
                None => return false,
            }
        };
        let config_ptr = config
            .map(|c| c as *const serde_json::Value as *const c_void)
            .unwrap_or(std::ptr::null());
        // SAFETY: the config pointer (or null) lives for the call.
        unsafe { display_as_list_fn(config_ptr) }
    }

    fn can_rewrite_concepts(&self) -> bool {
        let handlers = TYPE_HANDLERS.read().unwrap();
        handlers.get(&self.type_name).is_some_and(|h| {
            h.rewrite_concepts_fn.is_some() && h.free_rewrite_concepts_fn.is_some()
        })
    }

    fn rewrite_concepts(
        &self,
        value: &serde_json::Value,
        config: Option<&serde_json::Value>,
        rewrite: &serde_json::Value,
    ) -> Result<Option<serde_json::Value>, ExtensionError> {
        let fns = {
            let handlers = TYPE_HANDLERS.read().unwrap();
            handlers
                .get(&self.type_name)
                .and_then(|h| Some((h.rewrite_concepts_fn?, h.free_rewrite_concepts_fn?)))
        };
        let Some((rewrite_fn, free)) = fns else {
            return Err(ExtensionError::new(format!(
                "the {} handler can't rewrite concepts",
                self.type_name
            )));
        };
        // The extension returns the value, rewritten or as it was (null is a
        // dropped value, so it can't also mean "unchanged").
        // SAFETY: the three pointers live for the call; the result is read and
        // freed by `take_json_result` (one layout for both result types).
        let out = unsafe {
            take_json_result(
                rewrite_fn(
                    value_ptr(Some(value)),
                    value_ptr(config),
                    value_ptr(Some(rewrite)),
                ),
                free,
            )
        }?;
        Ok((out != *value).then_some(out))
    }

    fn fold_identity(&self, config: Option<&serde_json::Value>) -> Option<serde_json::Value> {
        let (identity_fn, free) = {
            let handlers = TYPE_HANDLERS.read().unwrap();
            let h = handlers.get(&self.type_name)?;
            (h.fold_identity_fn?, h.free_fold_fn?)
        };
        // SAFETY: the config pointer (or null) lives for the call; the result is
        // freed by `take_json_result`.
        let summary = unsafe { take_json_result(identity_fn(value_ptr(config)), free) }.ok()?;
        (!summary.is_null()).then_some(summary)
    }

    fn fold(
        &self,
        acc: serde_json::Value,
        values: &[&serde_json::Value],
        config: Option<&serde_json::Value>,
    ) -> Result<serde_json::Value, ExtensionError> {
        let (fold_fn, free) = self
            .fold_fns(|h| h.fold_fn)
            .ok_or_else(|| ExtensionError::new(format!("{}: no fold function", self.type_name)))?;
        let ptrs: Vec<*const c_void> = values.iter().map(|v| value_ptr(Some(v))).collect();
        // SAFETY: acc, every value and config live for the call; the result is
        // freed by `take_json_result`.
        unsafe {
            take_json_result(
                fold_fn(
                    value_ptr(Some(&acc)),
                    ptrs.as_ptr(),
                    ptrs.len(),
                    value_ptr(config),
                ),
                free,
            )
        }
    }

    fn fold_merge(
        &self,
        a: serde_json::Value,
        b: serde_json::Value,
        config: Option<&serde_json::Value>,
    ) -> Result<serde_json::Value, ExtensionError> {
        let (merge_fn, free) = self.fold_fns(|h| h.fold_merge_fn).ok_or_else(|| {
            ExtensionError::new(format!("{}: no fold merge function", self.type_name))
        })?;
        // SAFETY: as for `fold`.
        unsafe {
            take_json_result(
                merge_fn(value_ptr(Some(&a)), value_ptr(Some(&b)), value_ptr(config)),
                free,
            )
        }
    }

    fn fold_remove(
        &self,
        acc: serde_json::Value,
        values: &[&serde_json::Value],
        config: Option<&serde_json::Value>,
    ) -> Result<Option<RemoveStep>, ExtensionError> {
        let Some((remove_fn, free)) = self.fold_fns(|h| h.fold_remove_fn) else {
            return Ok(None); // no removal: the caller re-folds
        };
        let ptrs: Vec<*const c_void> = values.iter().map(|v| value_ptr(Some(v))).collect();
        // SAFETY: as for `fold`.
        let step = unsafe {
            take_json_result(
                remove_fn(
                    value_ptr(Some(&acc)),
                    ptrs.as_ptr(),
                    ptrs.len(),
                    value_ptr(config),
                ),
                free,
            )?
        };
        if step.is_null() {
            return Ok(None);
        }
        let bad = || {
            ExtensionError::new(format!(
                "{}: fold remove result is not {{summary, exact}}",
                self.type_name
            ))
        };
        let exact = step
            .get("exact")
            .and_then(serde_json::Value::as_bool)
            .ok_or_else(bad)?;
        let summary = step.get("summary").cloned().ok_or_else(bad)?;
        Ok(Some(RemoveStep { summary, exact }))
    }

    fn fold_may_match(
        &self,
        summary: &serde_json::Value,
        predicate: &serde_json::Value,
        config: Option<&serde_json::Value>,
    ) -> bool {
        let may_match_fn = {
            let handlers = TYPE_HANDLERS.read().unwrap();
            match handlers
                .get(&self.type_name)
                .and_then(|h| h.fold_may_match_fn)
            {
                Some(f) => f,
                None => return true, // can't decide: maybe
            }
        };
        // SAFETY: every pointer (or null) lives for the call.
        unsafe {
            may_match_fn(
                value_ptr(Some(summary)),
                value_ptr(Some(predicate)),
                value_ptr(config),
            )
        }
    }

    fn cache_entries(
        &self,
        tile_data: &serde_json::Value,
        config: Option<&serde_json::Value>,
        lookups: &crate::value_cache::CacheLookups,
    ) -> Result<Option<crate::value_cache::ExtensionEntries>, ExtensionError> {
        let fns = {
            let handlers = TYPE_HANDLERS.read().unwrap();
            handlers
                .get(&self.type_name)
                .and_then(|h| Some((h.cache_entries_fn?, h.free_cache_entries_fn?)))
        };
        let Some((cache_entries_fn, free)) = fns else {
            return Ok(None);
        };
        let context = CacheLookupContext {
            lookups,
            entries: std::cell::RefCell::new(Vec::new()),
        };
        let host = HostCacheLookups {
            ctx: &context as *const CacheLookupContext as *const c_void,
            resource: cache_resource_lookup,
            concepts_user_data: lookups.concepts() as *const crate::label_resolution::ConceptSources
                as *mut c_void,
            has_collection: rdm_has_collection,
            lookup_by_id: rdm_lookup_by_id,
            lookup_by_label: rdm_lookup_by_label,
            free_concept_json,
        };
        // SAFETY: the value and config pointers, `host` and the context it
        // points to all live for the call; `cache_resource_lookup` and the
        // RDM callbacks read them back as the types they were made from. The
        // result is the extension's, read and freed by `take_json_result`
        // (the same layout as a fold's).
        let entries = unsafe {
            take_json_result(
                cache_entries_fn(value_ptr(Some(tile_data)), value_ptr(config), &host),
                free,
            )
        }?;
        if entries.is_null() {
            return Ok(None);
        }
        serde_json::from_value(entries).map(Some).map_err(|e| {
            ExtensionError::new(format!(
                "{}: cache_entries: not entries by store and key: {e}",
                self.type_name
            ))
        })
    }

    fn description(&self) -> &str {
        "Python extension type handler (C ABI)"
    }
}

/// What the host gives an extension at registration, for its `host` helpers.
static HOST_SERVICES: HostServices = HostServices {
    extension_cache_entry: host_extension_cache_entry,
    free_bytes: host_free_bytes,
};

/// [`HostServices::extension_cache_entry`]: the loaded entry as JSON bytes,
/// or null.
unsafe extern "C" fn host_extension_cache_entry(
    store_ptr: *const u8,
    store_len: usize,
    key_ptr: *const u8,
    key_len: usize,
) -> HostBytes {
    let none = HostBytes {
        ptr: std::ptr::null_mut(),
        len: 0,
    };
    let text = |ptr: *const u8, len: usize| {
        (!ptr.is_null())
            .then(|| std::str::from_utf8(std::slice::from_raw_parts(ptr, len)).ok())
            .flatten()
    };
    let (Some(store), Some(key)) = (text(store_ptr, store_len), text(key_ptr, key_len)) else {
        return none;
    };
    let Some(bytes) = crate::value_cache::extension_cache_entry(store, key)
        .and_then(|entry| serde_json::to_vec(&entry).ok())
    else {
        return none;
    };
    let len = bytes.len();
    HostBytes {
        ptr: Box::into_raw(bytes.into_boxed_slice()) as *mut u8,
        len,
    }
}

/// [`HostServices::free_bytes`]: bytes [`host_extension_cache_entry`] gave.
unsafe extern "C" fn host_free_bytes(bytes: HostBytes) {
    if !bytes.ptr.is_null() {
        drop(Box::from_raw(std::ptr::slice_from_raw_parts_mut(
            bytes.ptr, bytes.len,
        )));
    }
}

/// What [`HostCacheLookups::ctx`] points to for an extension's
/// `cache_entries`: the call's lookups, and the entries handed out, kept
/// until the call returns.
struct CacheLookupContext<'a> {
    lookups: &'a crate::value_cache::CacheLookups<'a>,
    // Boxed so each entry keeps its address while the Vec grows: the
    // extension holds pointers to them until the call returns.
    #[allow(clippy::vec_box)]
    entries: std::cell::RefCell<Vec<Box<serde_json::Value>>>,
}

/// [`HostCacheLookups::resource`]: related resource `id`'s cache entry, or
/// null (the lookups note it as unknown).
unsafe extern "C" fn cache_resource_lookup(
    ctx: *const c_void,
    id_ptr: *const u8,
    id_len: usize,
) -> *const c_void {
    if ctx.is_null() {
        return std::ptr::null();
    }
    let context = &*(ctx as *const CacheLookupContext);
    let Ok(id) = std::str::from_utf8(std::slice::from_raw_parts(id_ptr, id_len)) else {
        return std::ptr::null();
    };
    let Some(entry) = context
        .lookups
        .resource(id)
        .and_then(|entry| serde_json::to_value(entry).ok())
    else {
        return std::ptr::null();
    };
    // Boxed, so the address holds as more are handed out.
    let entry = Box::new(entry);
    let ptr = &*entry as *const serde_json::Value as *const c_void;
    context.entries.borrow_mut().push(entry);
    ptr
}

/// Build a fresh [`ExtensionTypeRegistry`] from the registered C-ABI handlers.
pub fn build_extension_registry_from_registered() -> ExtensionTypeRegistry {
    let mut registry = ExtensionTypeRegistry::new();
    let handlers = TYPE_HANDLERS.read().unwrap();
    for type_name in handlers.keys() {
        registry.register(
            type_name.clone(),
            Arc::new(AbiExtensionTypeHandler::new(type_name.clone())),
        );
    }
    registry
}

/// Is a handler registered for `type_name`?
pub fn has_registered_handler(type_name: &str) -> bool {
    TYPE_HANDLERS.read().unwrap().contains_key(type_name)
}

/// The datatype names of all registered C-ABI handlers.
pub fn registered_handler_types() -> Vec<String> {
    TYPE_HANDLERS.read().unwrap().keys().cloned().collect()
}

/// Register a C-ABI type handler from a raw [`TypeHandlerInfo`] pointer, then
/// rebuild + install the global extension registry. Returns the datatype name.
///
/// # Safety
/// `ptr` must point to a valid `TypeHandlerInfo` (and its `type_name` buffer +
/// fn-pointers) that outlives this call, produced by an extension's cdylib. The
/// ABI fingerprint is checked BEFORE any fn-pointer is read or called.
pub unsafe fn register_handler_from_ptr(ptr: *const TypeHandlerInfo) -> Result<String, String> {
    if ptr.is_null() {
        return Err("null TypeHandlerInfo pointer".to_string());
    }
    let info = &*ptr;

    if info.abi != abi_fingerprint() {
        return Err(format!(
            "extension ABI mismatch: built against {:?}, host is {:?} — \
             rebuild the extension against this alizarin version.",
            info.abi,
            abi_fingerprint()
        ));
    }

    let type_name = std::str::from_utf8(std::slice::from_raw_parts(
        info.type_name_ptr,
        info.type_name_len,
    ))
    .map_err(|e| format!("handler type_name is not valid UTF-8: {e}"))?
    .to_string();

    // What the datatype brings with it (list-ness, widgets), before the
    // handler is stored: a bad declaration refuses the registration.
    if !info.declarations_ptr.is_null() {
        let declarations: serde_json::Value = serde_json::from_slice(std::slice::from_raw_parts(
            info.declarations_ptr,
            info.declarations_len,
        ))
        .map_err(|e| format!("handler '{type_name}' declarations are not JSON: {e}"))?;
        crate::registry::apply_handler_declarations(&type_name, &declarations)?;
    }

    TYPE_HANDLERS.write().unwrap().insert(
        type_name.clone(),
        RegisteredHandler {
            coerce_fn: info.coerce_fn,
            free_fn: info.free_fn,
            render_display_fn: info.render_display_fn,
            free_display_fn: info.free_display_fn,
            resolve_markers_fn: info.resolve_markers_fn,
            free_resolve_markers_fn: info.free_resolve_markers_fn,
            validate_fn: info.validate_fn,
            free_validate_fn: info.free_validate_fn,
            render_search_fn: info.render_search_fn,
            free_render_search_fn: info.free_render_search_fn,
            index_spec_fn: info.index_spec_fn,
            free_index_spec_fn: info.free_index_spec_fn,
            node_config_fn: info.node_config_fn,
            free_node_config_fn: info.free_node_config_fn,
            check_node_config_fn: info.check_node_config_fn,
            free_check_node_config_fn: info.free_check_node_config_fn,
            display_as_list_fn: info.display_as_list_fn,
            fold_identity_fn: info.fold_identity_fn,
            fold_fn: info.fold_fn,
            fold_merge_fn: info.fold_merge_fn,
            fold_remove_fn: info.fold_remove_fn,
            fold_may_match_fn: info.fold_may_match_fn,
            free_fold_fn: info.free_fold_fn,
            rewrite_concepts_fn: info.rewrite_concepts_fn,
            free_rewrite_concepts_fn: info.free_rewrite_concepts_fn,
            cache_entries_fn: info.cache_entries_fn,
            free_cache_entries_fn: info.free_cache_entries_fn,
            render_leaves_fn: info.render_leaves_fn,
            free_render_leaves_fn: info.free_render_leaves_fn,
            merge_node_configs_fn: info.merge_node_configs_fn,
            free_merge_node_configs_fn: info.free_merge_node_configs_fn,
        },
    );
    if let Some(set_host) = info.set_host_fn {
        set_host(&HOST_SERVICES);
    }

    crate::set_global_extension_registry(build_extension_registry_from_registered());
    crate::extension_type_registry::bump_handlers_generation();
    Ok(type_name)
}

/// Unregister the C-ABI handler for `type_name`, then rebuild + install the
/// global extension registry, as WASM's `unregisterExtensionHandler` does for
/// its JS handlers. What its declarations registered (a list datatype, its
/// widgets) stays. Whether there was one to remove.
pub fn unregister_handler(type_name: &str) -> bool {
    let removed = TYPE_HANDLERS.write().unwrap().remove(type_name).is_some();
    if removed {
        crate::set_global_extension_registry(build_extension_registry_from_registered());
        crate::extension_type_registry::bump_handlers_generation();
    }
    removed
}

// ---- RDM lookup callbacks passed to an extension's resolve_markers ----
//
// `user_data` points to the call's `ConceptSources` (see `resolve_markers`):
// each lookup goes to the first source holding the collection, so a handler
// resolves against the same caches core's own `concept` coercion does.

/// The source holding `collection_id`, of the `ConceptSources` at `user_data`
/// (null: none).
unsafe fn cache_for<'a>(
    user_data: *mut c_void,
    collection_id: &str,
) -> Option<&'a crate::rdm_cache::RdmCache> {
    if user_data.is_null() {
        return None;
    }
    (*(user_data as *const crate::label_resolution::ConceptSources)).cache_for(collection_id)
}

unsafe extern "C" fn rdm_lookup_by_id(
    user_data: *mut c_void,
    collection_id_ptr: *const u8,
    collection_id_len: usize,
    concept_id_ptr: *const u8,
    concept_id_len: usize,
    concept_ptr: *mut *const c_void,
) -> bool {
    let collection_id = match std::str::from_utf8(std::slice::from_raw_parts(
        collection_id_ptr,
        collection_id_len,
    )) {
        Ok(s) => s,
        Err(_) => return false,
    };
    let Some(cache) = cache_for(user_data, collection_id) else {
        return false;
    };

    let concept_id =
        match std::str::from_utf8(std::slice::from_raw_parts(concept_id_ptr, concept_id_len)) {
            Ok(s) => s,
            Err(_) => return false,
        };

    match cache.lookup_concept(collection_id, concept_id) {
        Some(concept) => write_concept(concept, concept_ptr),
        None => false,
    }
}

/// Hand an extension `concept` as a `serde_json::Value`, through the lookup
/// callbacks' out pointer (freed by [`free_concept_json`]). Its stored URI
/// goes with it, so the extension keeps it rather than synthesising one.
unsafe fn write_concept(
    concept: &crate::rdm_cache::RdmConcept,
    concept_ptr: *mut *const c_void,
) -> bool {
    let value = serde_json::json!({
        "id": concept.id,
        "uri": concept.uri,
        "pref_label": concept.pref_label,
        "alt_labels": concept.alt_labels,
        "scope_notes": concept.scope_note,
        "narrower": concept.narrower,
    });
    *concept_ptr = Box::into_raw(Box::new(value)) as *const c_void;
    true
}

/// C ABI callback to look up a concept by label in the RDM cache
///
/// The user_data pointer points to the call's `ConceptSources`
unsafe extern "C" fn rdm_lookup_by_label(
    user_data: *mut c_void,
    collection_id_ptr: *const u8,
    collection_id_len: usize,
    label_ptr: *const u8,
    label_len: usize,
    concept_ptr: *mut *const c_void,
) -> bool {
    let collection_id = match std::str::from_utf8(std::slice::from_raw_parts(
        collection_id_ptr,
        collection_id_len,
    )) {
        Ok(s) => s,
        Err(_) => return false,
    };
    let Some(cache) = cache_for(user_data, collection_id) else {
        return false;
    };

    let label = match std::str::from_utf8(std::slice::from_raw_parts(label_ptr, label_len)) {
        Ok(s) => s,
        Err(_) => return false,
    };

    match cache.lookup_by_label(collection_id, label) {
        Some(concept) => write_concept(concept, concept_ptr),
        None => false,
    }
}

/// C ABI callback to free a concept returned by lookup functions
unsafe extern "C" fn free_concept_json(concept_ptr: *const c_void) {
    if !concept_ptr.is_null() {
        let _ = Box::from_raw(concept_ptr as *mut serde_json::Value);
    }
}

unsafe extern "C" fn rdm_has_collection(
    user_data: *mut c_void,
    collection_id_ptr: *const u8,
    collection_id_len: usize,
) -> bool {
    match std::str::from_utf8(std::slice::from_raw_parts(
        collection_id_ptr,
        collection_id_len,
    )) {
        Ok(collection_id) => cache_for(user_data, collection_id).is_some(),
        Err(_) => false,
    }
}
