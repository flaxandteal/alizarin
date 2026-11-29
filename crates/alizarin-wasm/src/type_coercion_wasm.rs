//! WASM bindings for core's type coercion configuration: the current language.
//!
//! The JS bindings have no standalone `coerce*` functions: the ORM coerces
//! through core as values are assigned and edits committed, and the CSV
//! loaders as they read, on WASM and NAPI alike. Python keeps its standalone
//! ones.

use alizarin_core::type_coercion::{get_current_language, set_current_language};
use wasm_bindgen::prelude::*;

/// Get the current language setting
#[wasm_bindgen(js_name = getCurrentLanguage)]
pub fn wasm_get_current_language() -> String {
    get_current_language()
}

/// Set the current language
#[wasm_bindgen(js_name = setCurrentLanguage)]
pub fn wasm_set_current_language(language: &str) {
    set_current_language(language);
}
