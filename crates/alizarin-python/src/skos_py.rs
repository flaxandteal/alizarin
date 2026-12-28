//! Python bindings for SKOS parsing functions.
//!
//! Provides PyO3 bindings for SKOS RDF/XML parsing and serialization,
//! matching the WASM API for cross-platform consistency.

use pyo3::prelude::*;
use pyo3_stub_gen::derive::*;

use alizarin_core::skos::{
    collection_to_skos_xml, collections_to_skos_xml, parse_skos_to_collections, SkosCollection,
};

/// Parse SKOS RDF/XML and return collections as JSON string.
///
/// Args:
///     xml_content: SKOS RDF/XML content as string
///     base_uri: Base URI for resolving relative URIs
///
/// Returns:
///     JSON string containing array of SkosCollection objects
///
/// Raises:
///     ValueError: If XML parsing fails
#[gen_stub_pyfunction]
#[pyfunction]
pub fn parse_skos_xml(xml_content: &str, base_uri: &str) -> PyResult<String> {
    let collections = parse_skos_to_collections(xml_content, base_uri)
        .map_err(PyErr::new::<pyo3::exceptions::PyValueError, _>)?;

    serde_json::to_string(&collections).map_err(|e| {
        PyErr::new::<pyo3::exceptions::PyValueError, _>(format!("Serialization error: {}", e))
    })
}

/// Parse SKOS RDF/XML and return a single collection as JSON string.
///
/// Args:
///     xml_content: SKOS RDF/XML content as string
///     base_uri: Base URI for resolving relative URIs
///
/// Returns:
///     JSON string containing a single SkosCollection object
///
/// Raises:
///     ValueError: If XML parsing fails or no ConceptScheme found
#[gen_stub_pyfunction]
#[pyfunction]
pub fn parse_skos_xml_to_collection(xml_content: &str, base_uri: &str) -> PyResult<String> {
    let mut collections = parse_skos_to_collections(xml_content, base_uri)
        .map_err(PyErr::new::<pyo3::exceptions::PyValueError, _>)?;

    if collections.is_empty() {
        return Err(PyErr::new::<pyo3::exceptions::PyValueError, _>(
            "No SKOS ConceptScheme found in XML",
        ));
    }

    let collection = collections.remove(0);
    serde_json::to_string(&collection).map_err(|e| {
        PyErr::new::<pyo3::exceptions::PyValueError, _>(format!("Serialization error: {}", e))
    })
}

/// Serialize a SkosCollection to SKOS RDF/XML.
///
/// Args:
///     collection_json: JSON string containing a SkosCollection object
///     base_uri: Base URI for the output XML
///
/// Returns:
///     SKOS RDF/XML string
///
/// Raises:
///     ValueError: If JSON parsing fails
#[gen_stub_pyfunction]
#[pyfunction]
#[pyo3(name = "collection_to_skos_xml")]
pub fn skos_collection_to_xml(collection_json: &str, base_uri: &str) -> PyResult<String> {
    let collection: SkosCollection = serde_json::from_str(collection_json).map_err(|e| {
        PyErr::new::<pyo3::exceptions::PyValueError, _>(format!(
            "Failed to deserialize collection: {}",
            e
        ))
    })?;

    Ok(collection_to_skos_xml(&collection, base_uri))
}

/// Serialize multiple SkosCollections to SKOS RDF/XML.
///
/// Args:
///     collections_json: JSON string containing array of SkosCollection objects
///     base_uri: Base URI for the output XML
///
/// Returns:
///     SKOS RDF/XML string
///
/// Raises:
///     ValueError: If JSON parsing fails
#[gen_stub_pyfunction]
#[pyfunction]
#[pyo3(name = "collections_to_skos_xml")]
pub fn skos_collections_to_xml(collections_json: &str, base_uri: &str) -> PyResult<String> {
    let collections: Vec<SkosCollection> = serde_json::from_str(collections_json).map_err(|e| {
        PyErr::new::<pyo3::exceptions::PyValueError, _>(format!(
            "Failed to deserialize collections: {}",
            e
        ))
    })?;

    Ok(collections_to_skos_xml(&collections, base_uri))
}

/// Read the SKOS collection JSON in `json` (one, or an array): core's
/// `{"collections", "dropped"}`, each label and note in core's shape
/// whatever shape it was written in, and each field it could not read as
/// `concept <id>: <field>`. As WASM's and NAPI's `readSkosCollectionJson`;
/// ValueError if `json` is not a SkosCollection or a list of them.
#[gen_stub_pyfunction]
#[pyfunction]
pub fn read_skos_collection_json(py: Python, json: &str) -> PyResult<Py<PyAny>> {
    let value_error = |e: String| PyErr::new::<pyo3::exceptions::PyValueError, _>(e);
    let read = alizarin_core::read_skos_collections_json(json).map_err(value_error)?;
    pythonize::pythonize(py, &read)
        .map(Bound::unbind)
        .map_err(|e| value_error(e.to_string()))
}

/// Register SKOS functions with the Python module
pub fn register_module(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(read_skos_collection_json, m)?)?;
    m.add_function(wrap_pyfunction!(parse_skos_xml, m)?)?;
    m.add_function(wrap_pyfunction!(parse_skos_xml_to_collection, m)?)?;
    m.add_function(wrap_pyfunction!(skos_collection_to_xml, m)?)?;
    m.add_function(wrap_pyfunction!(skos_collections_to_xml, m)?)?;
    Ok(())
}
