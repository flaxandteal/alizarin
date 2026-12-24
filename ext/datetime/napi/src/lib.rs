//! NAPI binding for the Alizarin datetime extension.
//!
//! Exposes the `duration` and `relative-time` handlers' C-ABI
//! [`TypeHandlerInfo`] pointers as `BigInt`s, for `@alizarin/napi`'s
//! `registerExtensionHandler` (the NAPI analogue of Python's `PyCapsule`).
//!
//! [`TypeHandlerInfo`]: alizarin_datetime_core::c_abi

use napi::bindgen_prelude::*;
use napi_derive::napi;

/// The `duration` handler's `TypeHandlerInfo` pointer, as a `BigInt`.
#[napi(js_name = "durationHandlerPtr")]
pub fn duration_handler_ptr() -> BigInt {
    BigInt::from(alizarin_datetime_core::c_abi::duration_handler_type_info() as usize as u64)
}

/// The `relative-time` handler's `TypeHandlerInfo` pointer, as a `BigInt`.
#[napi(js_name = "relativeTimeHandlerPtr")]
pub fn relative_time_handler_ptr() -> BigInt {
    BigInt::from(alizarin_datetime_core::c_abi::relative_time_handler_type_info() as usize as u64)
}
