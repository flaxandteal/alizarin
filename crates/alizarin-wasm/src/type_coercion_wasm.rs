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

/// The languages descriptors are computed in, as on NAPI and Python: core's,
/// process-wide, `["en"]` unless set.
#[wasm_bindgen(js_name = getDescriptorLanguages)]
pub fn wasm_get_descriptor_languages() -> Vec<String> {
    alizarin_core::type_coercion::get_descriptor_languages()
}

/// Set the languages descriptors are computed in (Arches' `LANGUAGES`); a
/// resource's own others are computed too.
#[wasm_bindgen(js_name = setDescriptorLanguages)]
pub fn wasm_set_descriptor_languages(languages: Vec<String>) -> Result<(), JsError> {
    alizarin_core::type_coercion::set_descriptor_languages(languages).map_err(|e| JsError::new(&e))
}
