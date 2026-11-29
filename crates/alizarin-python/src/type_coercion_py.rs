//! Python bindings for core's type coercion configuration: the current
//! language.
//!
//! No binding has standalone `coerce_*` functions: the ORM coerces through
//! core as values are assigned and edits committed, and the CSV loaders as
//! they read, on Python as on WASM and NAPI.
use alizarin_core::type_coercion::{get_current_language, set_current_language};
use pyo3::prelude::*;
use pyo3::types::PyModule;

/// Register the language functions with the Python module
pub fn register_module(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(pyo3::wrap_pyfunction!(py_get_current_language, m)?)?;
    m.add_function(pyo3::wrap_pyfunction!(py_set_current_language, m)?)?;
    Ok(())
}

// =============================================================================
// Language configuration
// =============================================================================

/// Get the current language setting
#[pyfunction]
#[pyo3(name = "get_current_language")]
pub fn py_get_current_language() -> String {
    get_current_language()
}

/// Set the current language
#[pyfunction]
#[pyo3(name = "set_current_language")]
pub fn py_set_current_language(language: &str) {
    set_current_language(language);
}
