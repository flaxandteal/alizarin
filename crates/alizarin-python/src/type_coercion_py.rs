//! Python bindings for core's type coercion configuration: the current
//! language.
//!
//! No binding has standalone `coerce_*` functions: the ORM coerces through
//! core as values are assigned and edits committed, and the CSV loaders as
//! they read, on Python as on WASM and NAPI.
use alizarin_core::type_coercion::{get_current_language, set_current_language};
use pyo3::prelude::*;
use pyo3::types::PyModule;
use pyo3_stub_gen::derive::*;

/// Register the language functions with the Python module
pub fn register_module(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(pyo3::wrap_pyfunction!(py_get_current_language, m)?)?;
    m.add_function(pyo3::wrap_pyfunction!(py_set_current_language, m)?)?;
    m.add_function(pyo3::wrap_pyfunction!(py_get_descriptor_languages, m)?)?;
    m.add_function(pyo3::wrap_pyfunction!(py_set_descriptor_languages, m)?)?;
    Ok(())
}

// =============================================================================
// Language configuration
// =============================================================================

/// Get the current language setting
#[gen_stub_pyfunction]
#[pyfunction]
#[pyo3(name = "get_current_language")]
pub fn py_get_current_language() -> String {
    get_current_language()
}

/// Set the current language
#[gen_stub_pyfunction]
#[pyfunction]
#[pyo3(name = "set_current_language")]
pub fn py_set_current_language(language: &str) {
    set_current_language(language);
}

/// The languages descriptors are computed in, as on WASM and NAPI: core's,
/// process-wide, `["en"]` unless set.
#[gen_stub_pyfunction]
#[pyfunction]
#[pyo3(name = "get_descriptor_languages")]
pub fn py_get_descriptor_languages() -> Vec<String> {
    alizarin_core::type_coercion::get_descriptor_languages()
}

/// Set the languages descriptors are computed in (Arches' `LANGUAGES`); a
/// resource's own others are computed too.
#[gen_stub_pyfunction]
#[pyfunction]
#[pyo3(name = "set_descriptor_languages")]
pub fn py_set_descriptor_languages(languages: Vec<String>) -> PyResult<()> {
    alizarin_core::type_coercion::set_descriptor_languages(languages)
        .map_err(pyo3::exceptions::PyValueError::new_err)
}
