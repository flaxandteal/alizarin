//! C-ABI [`TypeHandlerInfo`]s for the `duration` and `relative-time`
//! handlers, shared by both native bindings (Python via `PyCapsule`, NAPI via
//! a `BigInt`). One info per datatype; the callbacks are the same code, told
//! apart by the datatype each info names.

use std::ffi::c_void;
use std::sync::OnceLock;

use serde_json::Value;

use alizarin_extension_api::{
    alizarin_free_coerce_result, alizarin_free_render_display_result, CheckNodeConfigFn,
    CheckNodeConfigResult, CoerceFn, CoerceResult, FreeCheckNodeConfigFn, FreeDisplayFn, FreeFn,
    FreeIndexSpecFn, IndexSpecFn, IndexSpecResult, RenderDisplayFn, RenderDisplayResult,
    TypeHandlerInfo,
};

use crate::{
    check_node_config, coerce, index_spec, render_display, DECLARATIONS, DURATION, RELATIVE_TIME,
};

/// # Safety
/// `ptr` must point at a `serde_json::Value`, or be null.
unsafe fn value_arg<'a>(ptr: *const c_void) -> Option<&'a Value> {
    (!ptr.is_null()).then(|| &*(ptr as *const Value))
}

/// # Safety
/// As [`value_arg`], for the value and config.
unsafe fn coerce_as(
    datatype: &str,
    value_ptr: *const c_void,
    config_ptr: *const c_void,
) -> CoerceResult {
    let Some(value) = value_arg(value_ptr) else {
        return CoerceResult::error(format!("{datatype}: null value pointer"));
    };
    match coerce(datatype, value, value_arg(config_ptr)) {
        Ok((tile, display)) => match (serde_json::to_vec(&tile), serde_json::to_vec(&display)) {
            (Ok(tile), Ok(display)) => CoerceResult::success(tile, display),
            (Err(e), _) | (_, Err(e)) => CoerceResult::error(format!("{datatype}: {e}")),
        },
        Err(e) => CoerceResult::error(e),
    }
}

/// # Safety
/// As [`value_arg`].
unsafe fn render_as(
    datatype: &str,
    value_ptr: *const c_void,
    config_ptr: *const c_void,
) -> RenderDisplayResult {
    let Some(value) = value_arg(value_ptr) else {
        return RenderDisplayResult::error(format!("{datatype}: null value pointer"));
    };
    match render_display(datatype, value, value_arg(config_ptr)) {
        Ok(Some(text)) => RenderDisplayResult::success(text),
        Ok(None) => RenderDisplayResult::success(String::new()),
        Err(e) => RenderDisplayResult::error(e),
    }
}

/// # Safety
/// As [`value_arg`].
unsafe fn index_spec_as(
    datatype: &str,
    value_ptr: *const c_void,
    config_ptr: *const c_void,
) -> IndexSpecResult {
    let Some(value) = value_arg(value_ptr) else {
        return IndexSpecResult::error("null value pointer".to_string());
    };
    match index_spec(datatype, value, value_arg(config_ptr))
        .and_then(|spec| serde_json::to_vec(&spec).map_err(|e| e.to_string()))
    {
        Ok(json) => IndexSpecResult::success(json),
        Err(e) => IndexSpecResult::error(e),
    }
}

/// # Safety
/// As [`value_arg`].
unsafe fn check_as(
    datatype: &str,
    old_ptr: *const c_void,
    new_ptr: *const c_void,
) -> CheckNodeConfigResult {
    let Some(new) = value_arg(new_ptr) else {
        return CheckNodeConfigResult::error(format!("{datatype}: no config to check"));
    };
    match check_node_config(datatype, value_arg(old_ptr), new) {
        Ok(()) => CheckNodeConfigResult::success(b"null".to_vec()),
        Err(e) => CheckNodeConfigResult::error(e),
    }
}

/// The `extern "C"` callbacks for one datatype, named for it.
macro_rules! callbacks {
    ($datatype:expr, $coerce:ident, $render:ident, $index:ident, $check:ident) => {
        unsafe extern "C" fn $coerce(
            value_ptr: *const c_void,
            config_ptr: *const c_void,
        ) -> CoerceResult {
            coerce_as($datatype, value_ptr, config_ptr)
        }

        unsafe extern "C" fn $render(
            value_ptr: *const c_void,
            _lang_ptr: *const u8,
            _lang_len: usize,
            config_ptr: *const c_void,
        ) -> RenderDisplayResult {
            render_as($datatype, value_ptr, config_ptr)
        }

        unsafe extern "C" fn $index(
            value_ptr: *const c_void,
            config_ptr: *const c_void,
        ) -> IndexSpecResult {
            index_spec_as($datatype, value_ptr, config_ptr)
        }

        unsafe extern "C" fn $check(
            old_ptr: *const c_void,
            new_ptr: *const c_void,
        ) -> CheckNodeConfigResult {
            check_as($datatype, old_ptr, new_ptr)
        }
    };
}

callbacks!(
    DURATION,
    coerce_duration,
    render_duration,
    duration_index_spec,
    check_duration_config
);
callbacks!(
    RELATIVE_TIME,
    coerce_relative_time,
    render_relative_time,
    relative_time_index_spec,
    check_relative_time_config
);

/// Free a buffer pair an index-spec or config-check result owns.
///
/// # Safety
/// Each pointer must be null or come from `Box<[u8]>` of its length.
unsafe extern "C" fn free_json_result(result: IndexSpecResult) {
    for (ptr, len) in [
        (result.json_ptr, result.json_len),
        (result.error_ptr, result.error_len),
    ] {
        if !ptr.is_null() {
            let _ = Box::from_raw(std::ptr::slice_from_raw_parts_mut(ptr, len));
        }
    }
}

struct Info(TypeHandlerInfo);
// SAFETY: the info is built once and never mutated; its pointers are to
// 'static data and functions, and `user_data` is null.
unsafe impl Send for Info {}
unsafe impl Sync for Info {}

fn info(
    datatype: &'static str,
    coerce_fn: CoerceFn,
    render_fn: RenderDisplayFn,
    index_fn: IndexSpecFn,
    check_fn: CheckNodeConfigFn,
) -> Info {
    let mut info = TypeHandlerInfo::new(datatype, coerce_fn, alizarin_free_coerce_result as FreeFn)
        .with_declarations(DECLARATIONS);
    info.render_display_fn = Some(render_fn);
    info.free_display_fn = Some(alizarin_free_render_display_result as FreeDisplayFn);
    info.index_spec_fn = Some(index_fn);
    info.free_index_spec_fn = Some(free_json_result as FreeIndexSpecFn);
    info.check_node_config_fn = Some(check_fn);
    info.free_check_node_config_fn = Some(free_json_result as FreeCheckNodeConfigFn);
    Info(info)
}

/// Pointer to the process-static `duration` `TypeHandlerInfo`.
pub fn duration_handler_type_info() -> *const TypeHandlerInfo {
    static INFO: OnceLock<Info> = OnceLock::new();
    &INFO
        .get_or_init(|| {
            info(
                DURATION,
                coerce_duration,
                render_duration,
                duration_index_spec,
                check_duration_config,
            )
        })
        .0
}

/// Pointer to the process-static `relative-time` `TypeHandlerInfo`.
pub fn relative_time_handler_type_info() -> *const TypeHandlerInfo {
    static INFO: OnceLock<Info> = OnceLock::new();
    &INFO
        .get_or_init(|| {
            info(
                RELATIVE_TIME,
                coerce_relative_time,
                render_relative_time,
                relative_time_index_spec,
                check_relative_time_config,
            )
        })
        .0
}
