//! NAPI binding for the Alizarin linked-text extension.
//!
//! Exposes the linked-text handler's C-ABI [`TypeHandlerInfo`] pointer and its
//! render function's `DeriveProviderInfo` pointer as `BigInt`s, for
//! `@alizarin/napi`'s `registerExtensionHandler` and `registerDeriveProvider`
//! (the NAPI analogue of Python's `PyCapsule`).
//!
//! [`TypeHandlerInfo`]: alizarin_linked_text_core::c_abi

use napi::bindgen_prelude::*;
use napi_derive::napi;

/// The linked-text handler's `TypeHandlerInfo` pointer, as a `BigInt`.
#[napi(js_name = "linkedTextHandlerPtr")]
pub fn linked_text_handler_ptr() -> BigInt {
    BigInt::from(alizarin_linked_text_core::c_abi::linked_text_handler_type_info() as usize as u64)
}

/// The render Derive function's `DeriveProviderInfo` pointer, as a `BigInt`.
#[napi(js_name = "linkedTextDeriveProviderPtr")]
pub fn linked_text_derive_provider_ptr() -> BigInt {
    BigInt::from(alizarin_linked_text_core::c_abi::render_derive_provider_info() as usize as u64)
}
