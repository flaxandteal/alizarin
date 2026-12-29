/// RDM (Reference Data Manager) Cache for concept collections.
///
/// This module provides Python bindings that wrap core types from alizarin-core:
/// - RdmConcept: A concept value from a collection (wraps core::RdmConcept)
/// - RdmCollection: A collection of concepts (wraps core::RdmCollection)
/// - RdmCache: Cache for storing fetched collections (wraps core::RdmCache)
///
/// Python-specific features:
/// - Async loader callback for lazy loading
/// - Global singleton for automatic label resolution
/// - SKOS RDF/XML parsing
/// - UUID generation from labels
use pyo3::prelude::*;
use pyo3::types::PyDict;
use pyo3_stub_gen::derive::*;
use std::collections::{BTreeMap, HashMap};
use uuid::Uuid;

// Core types from alizarin-core
use alizarin_core::rdm_cache::{
    RdmCache as CoreRdmCache, RdmCollection as CoreRdmCollection, RdmConcept as CoreRdmConcept,
    RdmValue as CoreRdmValue,
};
use alizarin_core::rdm_editing::{NestedLabels, RdmLabel};
use alizarin_core::rdm_namespace::generate_collection_uuid as core_generate_collection;

// SKOS parser and serializer from core crate
use alizarin_core::skos::{collection_to_skos_xml, parse_skos_to_collections};

// For get_current_language
use alizarin_core::type_coercion::get_current_language;

// Label resolution from core
use alizarin_core::label_resolution::{self, find_needed_collections, ConceptLookup};

// =============================================================================
// Global RDM Cache — delegates to alizarin_core's global
// =============================================================================

/// Set the global RDM cache for automatic label resolution.
///
/// Once set, functions like `tree_to_tiles` will automatically
/// resolve label strings to UUIDs using this cache.
///
/// Note: This clones the cache, so you can continue using the original.
#[gen_stub_pyfunction]
#[pyfunction]
pub fn set_global_rdm_cache(cache: &RdmCache) {
    alizarin_core::set_global_rdm_cache(cache.inner.clone());
}

/// Get a clone of the global RDM cache, if set.
#[gen_stub_pyfunction]
#[pyfunction]
pub fn get_global_rdm_cache() -> Option<RdmCache> {
    alizarin_core::get_global_rdm_cache().map(|core_cache| RdmCache {
        inner: core_cache,
        loader: None,
    })
}

/// Clear the global RDM cache.
#[gen_stub_pyfunction]
#[pyfunction]
pub fn clear_global_rdm_cache() {
    alizarin_core::clear_global_rdm_cache();
}

/// Value `value_id` of collection `collection_id` as loaded value caches
/// (`__cache`) hold it, `{id, value, conceptId, language}`, or None: not
/// cached, which is not "not in the collection".
#[gen_stub_pyfunction]
#[pyfunction]
pub fn cached_concept_value(
    py: Python,
    collection_id: &str,
    value_id: &str,
) -> PyResult<Py<PyAny>> {
    pythonize::pythonize(
        py,
        &alizarin_core::value_cache::cached_concept_value(collection_id, value_id),
    )
    .map(Bound::unbind)
    .map_err(|e| pyo3::exceptions::PyValueError::new_err(format!("Failed to convert result: {e}")))
}

/// Entry `key` of extension store `store` as loaded value caches hold it
/// (what a handler's `cache_entries` gave for that key), or None.
#[gen_stub_pyfunction]
#[pyfunction]
pub fn extension_cache_entry(py: Python, store: &str, key: &str) -> PyResult<Py<PyAny>> {
    pythonize::pythonize(
        py,
        &alizarin_core::value_cache::extension_cache_entry(store, key),
    )
    .map(Bound::unbind)
    .map_err(|e| pyo3::exceptions::PyValueError::new_err(format!("Failed to convert result: {e}")))
}

/// Forget the concepts and extension entries value caches loaded.
#[gen_stub_pyfunction]
#[pyfunction]
pub fn clear_loaded_value_caches() {
    alizarin_core::value_cache::clear_loaded_value_caches();
}

/// Check if a global RDM cache is set.
#[gen_stub_pyfunction]
#[pyfunction]
pub fn has_global_rdm_cache() -> bool {
    alizarin_core::has_global_rdm_cache()
}

// Lookups in the global cache, read in place (get_global_rdm_cache copies
// the whole cache): what the ORM's concept view models resolve through.

/// A value as `{id, value, conceptId, language}`, as `RustRdmCache.lookup_value`.
/// A value as core's `RdmValueInfo`, as WASM's and NAPI's lookups give it.
fn value_dict(py: Python, value: &alizarin_core::rdm_cache::RdmValue) -> PyResult<Py<PyAny>> {
    to_py(py, &alizarin_core::RdmValueInfo::from(value))
}

/// Core's serialisation of `value`, as a Python object.
fn to_py<T: serde::Serialize + ?Sized>(py: Python, value: &T) -> PyResult<Py<PyAny>> {
    pythonize::pythonize(py, value)
        .map(Bound::unbind)
        .map_err(|e| PyErr::new::<pyo3::exceptions::PyValueError, _>(e.to_string()))
}

/// Whether the global RDM cache holds collection `collection_id`.
#[gen_stub_pyfunction]
#[pyfunction]
pub fn global_rdm_has_collection(collection_id: &str) -> bool {
    alizarin_core::global_rdm_has_collection(collection_id)
}

/// A concept's label in the global RDM cache, if any (WASM's and NAPI's
/// globalRdmLookupLabel).
#[gen_stub_pyfunction]
#[pyfunction]
pub fn global_rdm_lookup_label(
    collection_id: &str,
    concept_id: &str,
    language: &str,
) -> Option<String> {
    alizarin_core::global_rdm_lookup_label(collection_id, concept_id, language)
}

/// The global RDM cache's collection ids (none without a cache).
#[gen_stub_pyfunction]
#[pyfunction]
pub fn global_rdm_get_collection_ids() -> Vec<String> {
    alizarin_core::global_rdm_get_collection_ids()
}

/// Remove a collection from the global RDM cache: whether it was there.
#[gen_stub_pyfunction]
#[pyfunction]
pub fn remove_from_global_rdm_cache(collection_id: &str) -> bool {
    alizarin_core::remove_from_global_rdm_cache(collection_id)
}

/// Value `value_id` of collection `collection_id` in the global RDM cache, as
/// `{id, value, conceptId, language}`, or None.
#[gen_stub_pyfunction]
#[pyfunction]
pub fn global_rdm_lookup_value(
    py: Python,
    collection_id: &str,
    value_id: &str,
) -> PyResult<Option<Py<PyAny>>> {
    alizarin_core::global_rdm_lookup_value(collection_id, value_id)
        .map(|info| to_py(py, &info))
        .transpose()
}

/// The parent of concept `concept_id` in collection `collection_id` in the
/// global RDM cache, or None at the top.
#[gen_stub_pyfunction]
#[pyfunction]
pub fn global_rdm_get_parent_id(collection_id: &str, concept_id: &str) -> Option<String> {
    alizarin_core::get_global_rdm_cache_arc()?.get_parent_id(collection_id, concept_id)
}

/// Concept `concept_id`'s preferred label in `language` (else its first) in
/// the global RDM cache, as `{id, value, conceptId, language}`, or None.
#[gen_stub_pyfunction]
#[pyfunction]
pub fn global_rdm_concept_pref_label(
    py: Python,
    collection_id: &str,
    concept_id: &str,
    language: &str,
) -> PyResult<Option<Py<PyAny>>> {
    alizarin_core::global_rdm_concept_pref_label(collection_id, concept_id, language)
        .map(|info| to_py(py, &info))
        .transpose()
}

/// A collection argument: a `RustRdmCollection`, or a dict as core serialises
/// one, `{id, name, concepts}` (what WASM's and NAPI's take).
fn collection_arg(py: Python, collection: Py<PyAny>) -> PyResult<CoreRdmCollection> {
    match collection.extract::<RdmCollection>(py) {
        Ok(collection) => Ok(collection.into_inner()),
        Err(_) => pythonize::depythonize(collection.bind(py)).map_err(|e| {
            PyErr::new::<pyo3::exceptions::PyTypeError, _>(format!(
                "collection must be a RustRdmCollection or a {{id, name, concepts}} dict: {e}"
            ))
        }),
    }
}

/// Add a collection directly to the global RDM cache, as a cache's
/// `add_collection` takes it (a `RustRdmCollection` or its dict).
///
/// This modifies the global cache in-place. If no global cache exists,
/// creates one first.
#[gen_stub_pyfunction]
#[pyfunction]
#[pyo3(name = "add_collection_to_global_rdm_cache")]
pub fn add_collection_to_global_cache(py: Python, collection: Py<PyAny>) -> PyResult<()> {
    alizarin_core::add_collection_to_global_rdm_cache(collection_arg(py, collection)?);
    Ok(())
}

/// Compose one or more source collections into a target collection in the
/// global RDM cache, removing the antecedent sources.
///
/// This is an RDM-cache operation (no CLM dependency). Distinct source
/// collections (e.g. a Historic England base thesaurus and a separately-authored
/// NIHED extension) are folded into a single target collection, and the
/// antecedents are removed so that — when `export_collections` later emits SKOS
/// XML into `reference_data/controlled_lists/` — each concept lives in exactly
/// one list (single `inScheme`) and the `arches_controlled_lists` importer
/// assigns it to exactly one List.
///
/// Args:
///     target_id: ID of the composed list (created if it does not exist).
///     target_name: Optional display name for the composed list.
///     source_ids: IDs of the lists to fold in. A source equal to target_id is
///         kept in place; all others are removed after merging.
///
/// Returns:
///     Number of antecedent source lists removed.
#[gen_stub_pyfunction]
#[pyfunction]
#[pyo3(
    name = "compose_collections_in_global_rdm_cache",
    signature = (target_id, source_ids, target_name=None)
)]
pub fn compose_collections_in_global_cache(
    target_id: String,
    source_ids: Vec<String>,
    target_name: Option<String>,
) -> PyResult<usize> {
    Ok(alizarin_core::compose_collections_in_global_rdm_cache(
        &target_id,
        target_name,
        &source_ids,
    ))
}

/// Apply controlled-list compositions declared in a CSV to the global RDM cache.
///
/// The CSV-driven form of `compose_collections_in_global_rdm_cache`, so
/// compositions can live in a reference-data mutation CSV. Columns (order
/// independent; unknown columns such as a downstream `repoint` are ignored):
/// `target` (required), `sources` (required, `;`-separated), `name` (optional;
/// auto-derived if blank).
///
/// Returns the composed target id of each processed row.
#[gen_stub_pyfunction]
#[pyfunction]
#[pyo3(name = "compose_collections_from_csv_in_global_rdm_cache")]
pub fn compose_collections_from_csv_in_global_cache(csv_text: &str) -> PyResult<Vec<String>> {
    alizarin_core::compose_collections_from_csv_in_global_rdm_cache(csv_text).map_err(value_error)
}

/// Add collections from SKOS XML directly to the global RDM cache.
///
/// This parses the SKOS XML and adds all collections to the global cache.
/// If no global cache exists, creates one first.
///
/// Args:
///     xml_content: SKOS XML string
///     base_uri: Base URI for resolving relative URIs
///
/// Returns:
///     List of collection IDs that were added
#[gen_stub_pyfunction]
#[pyfunction]
#[pyo3(name = "add_to_global_rdm_cache_from_skos_xml")]
pub fn add_from_skos_xml_to_global_cache(
    xml_content: &str,
    base_uri: &str,
) -> PyResult<Vec<String>> {
    alizarin_core::add_to_global_rdm_cache_from_skos_xml(xml_content, base_uri).map_err(|e| {
        PyErr::new::<pyo3::exceptions::PyValueError, _>(format!("Failed to parse SKOS XML: {}", e))
    })
}

/// Add collections from SKOS JSON directly to the global RDM cache.
///
/// Accepts a JSON string containing either a single SkosCollection or an
/// array of SkosCollections (as produced by `concept_hierarchy.json` or
/// Arches `reference_data/collections/*.json`).
///
/// Args:
///     json_content: JSON string (single SkosCollection or array)
///
/// Returns:
///     List of collection IDs that were added
#[gen_stub_pyfunction]
#[pyfunction]
#[pyo3(name = "add_to_global_rdm_cache_from_skos_json")]
pub fn add_from_skos_json_to_global_cache(json_content: &str) -> PyResult<Vec<String>> {
    alizarin_core::add_to_global_rdm_cache_from_skos_json(json_content).map_err(value_error)
}

/// Merge additional flat labels into a collection in the global RDM cache.
///
/// Retrieves the collection, adds new labels (skipping duplicates by
/// deterministic concept ID), and stores it back in the global cache.
///
/// Args:
///     collection_id: ID of the collection to update
///     labels: List of labels (strings or {lang: label} dicts) to add
///
/// Returns:
///     Number of new concepts added
///
/// Raises:
///     ValueError: If collection_id is not in the global cache
#[gen_stub_pyfunction]
#[pyfunction]
#[pyo3(name = "update_collection_in_global_rdm_cache")]
pub fn update_collection_in_global_cache(
    py: Python,
    collection_id: String,
    labels: Vec<Py<PyAny>>,
) -> PyResult<usize> {
    alizarin_core::update_collection_in_global_rdm_cache(&collection_id, &rdm_labels(py, &labels)?)
        .map_err(value_error)
}

/// Merge additional hierarchical entries into a collection in the global RDM cache.
///
/// Retrieves the collection, adds new entries from a nested dict (skipping
/// duplicates, recursing into children of existing parents), and stores it back.
///
/// Args:
///     collection_id: ID of the collection to update
///     structure: Nested dict where keys are labels, values are None (leaf) or dict (children)
///
/// Returns:
///     Number of new concepts added
///
/// Raises:
///     ValueError: If collection_id is not in the global cache
#[gen_stub_pyfunction]
#[pyfunction]
#[pyo3(name = "update_collection_nested_in_global_rdm_cache")]
pub fn update_collection_nested_in_global_cache(
    collection_id: String,
    structure: &Bound<'_, PyDict>,
) -> PyResult<usize> {
    alizarin_core::update_collection_nested_in_global_rdm_cache(
        &collection_id,
        &nested_labels(structure)?,
    )
    .map_err(value_error)
}

// =============================================================================
// Global RDM Namespace for UUID Generation
// =============================================================================

/// Set the global RDM namespace for deterministic UUID generation.
///
/// This namespace is used when creating collections and concepts from labels
/// without explicit IDs. Must be set before using from_labels, from_nested_labels,
/// add_from_label, or add_child_from_label with auto-generated IDs.
///
/// Args:
///     namespace: Either a valid UUID string or a URL to use as the namespace.
///                If a URL is provided (starts with http:// or https://), it will
///                be converted to a deterministic UUID using UUID5 with the standard
///                URL namespace. This allows using the same URL as both the RDF
///                namespace and the UUID generation namespace.
///
/// Example:
///     # Using a UUID directly
///     set_rdm_namespace("550e8400-e29b-41d4-a716-446655440000")
///
///     # Using a URL (same URL can be used as RDF namespace)
///     set_rdm_namespace("http://example.org/rdm/")
///     collection = RustRdmCollection.from_labels("MyCollection", ["A", "B"])
#[gen_stub_pyfunction]
#[pyfunction]
pub fn set_rdm_namespace(namespace: &str) -> PyResult<()> {
    alizarin_core::set_rdm_namespace(namespace)
        .map_err(PyErr::new::<pyo3::exceptions::PyValueError, _>)
}

/// Get the current global RDM namespace, if set.
///
/// Returns:
///     The namespace UUID as a string, or None if not set
#[gen_stub_pyfunction]
#[pyfunction]
pub fn get_rdm_namespace() -> Option<String> {
    alizarin_core::get_rdm_namespace().map(|u| u.to_string())
}

/// Get the string the global RDM namespace was set from (URL or UUID), for
/// use as an RDF base URI.
///
/// Returns:
///     The original namespace string, or None if not set
#[gen_stub_pyfunction]
#[pyfunction]
pub fn get_rdm_namespace_raw() -> Option<String> {
    alizarin_core::get_rdm_namespace_raw()
}

/// The namespace UUID a namespace string (UUID or URL) stands for: core's.
#[gen_stub_pyfunction]
#[pyfunction]
pub fn parse_rdm_namespace(namespace: &str) -> PyResult<String> {
    alizarin_core::rdm_namespace::parse_rdm_namespace(namespace)
        .map(|u| u.to_string())
        .map_err(PyErr::new::<pyo3::exceptions::PyValueError, _>)
}

/// A collection's deterministic id in the global RDM namespace: core's, as
/// WASM's and NAPI's. Raises if no namespace is set.
#[gen_stub_pyfunction]
#[pyfunction]
pub fn generate_collection_uuid(name: &str) -> PyResult<String> {
    alizarin_core::rdm_namespace::generate_collection_uuid_in_namespace(name)
        .map(|u| u.to_string())
        .map_err(PyErr::new::<pyo3::exceptions::PyValueError, _>)
}

/// A concept's deterministic id within its collection: core's.
#[gen_stub_pyfunction]
#[pyfunction]
pub fn generate_concept_uuid(collection_id: &str, label: &str) -> PyResult<String> {
    alizarin_core::rdm_namespace::generate_concept_uuid_from_str(collection_id, label)
        .map(|u| u.to_string())
        .map_err(PyErr::new::<pyo3::exceptions::PyValueError, _>)
}

/// A label value's deterministic id: core's.
#[gen_stub_pyfunction]
#[pyfunction]
pub fn generate_value_uuid(concept_id: &str, value: &str, language: &str) -> String {
    alizarin_core::rdm_namespace::generate_value_uuid(concept_id, value, language).to_string()
}

/// Labels (language to text) as the deterministic string ids are made from: core's.
#[gen_stub_pyfunction]
#[pyfunction]
pub fn labels_to_deterministic_string(labels: std::collections::HashMap<String, String>) -> String {
    alizarin_core::rdm_namespace::labels_to_deterministic_string(&labels)
}

/// Check if a global RDM namespace is set.
#[gen_stub_pyfunction]
#[pyfunction]
pub fn has_rdm_namespace() -> bool {
    alizarin_core::has_rdm_namespace()
}

/// Clear the global RDM namespace.
#[gen_stub_pyfunction]
#[pyfunction]
pub fn clear_rdm_namespace() {
    alizarin_core::clear_rdm_namespace();
}

/// Get the global namespace or return an error if not set.
fn get_required_namespace() -> PyResult<Uuid> {
    alizarin_core::get_rdm_namespace().ok_or_else(|| {
        PyErr::new::<pyo3::exceptions::PyRuntimeError, _>(
            "RDM namespace not set. Call set_rdm_namespace() before creating \
             collections or concepts from labels without explicit IDs.",
        )
    })
}

/// A label (a string or `{language: label}` dict) as core's `RdmLabel`.
fn rdm_label(py: Python, label: &Py<PyAny>) -> PyResult<RdmLabel> {
    pythonize::depythonize(label.bind(py)).map_err(|_| {
        PyErr::new::<pyo3::exceptions::PyTypeError, _>(
            "label must be a string or dict of {language: label}",
        )
    })
}

fn rdm_labels(py: Python, labels: &[Py<PyAny>]) -> PyResult<Vec<RdmLabel>> {
    labels.iter().map(|label| rdm_label(py, label)).collect()
}

/// A nested `{label: None | {child: ...}}` dict as core's `NestedLabels`, in
/// the dict's order.
fn nested_labels(structure: &Bound<'_, PyDict>) -> PyResult<NestedLabels> {
    pythonize::depythonize(structure.as_any())
        .map_err(|e| PyErr::new::<pyo3::exceptions::PyTypeError, _>(e.to_string()))
}

fn value_error(message: String) -> PyErr {
    PyErr::new::<pyo3::exceptions::PyValueError, _>(message)
}

/// Generate a deterministic UUID for a collection from its name.
///
/// Uses: uuid5(global_namespace, "collection/" + name)
fn generate_collection_id(name: &str) -> PyResult<String> {
    let namespace = get_required_namespace()?;
    Ok(core_generate_collection(&namespace, name).to_string())
}

// =============================================================================
// Concept Types
// =============================================================================

/// A concept value from an RDM collection.
///
/// Wraps core::RdmConcept with Python bindings.
#[derive(Clone, Debug)]
#[gen_stub_pyclass]
#[pyclass(name = "RustRdmConcept", from_py_object)]
pub struct RdmConcept {
    inner: CoreRdmConcept,
}

impl RdmConcept {
    /// Create from core concept
    pub fn from_core(inner: CoreRdmConcept) -> Self {
        Self { inner }
    }

    /// Get the inner core concept
    pub fn inner(&self) -> &CoreRdmConcept {
        &self.inner
    }

    /// Convert to core concept (consuming)
    pub fn into_inner(self) -> CoreRdmConcept {
        self.inner
    }
}

#[gen_stub_pymethods]
#[pymethods]
impl RdmConcept {
    #[new]
    fn new(id: String, pref_label: HashMap<String, String>) -> Self {
        // Convert string labels to RdmValue (IDs will be generated when added to collection)
        let pref_label_values: BTreeMap<String, CoreRdmValue> = pref_label
            .into_iter()
            .map(|(lang, value)| (lang, CoreRdmValue::new("__pending__".to_string(), value)))
            .collect();

        Self {
            inner: CoreRdmConcept {
                id,
                pref_label: pref_label_values,
                ..Default::default()
            },
        }
    }

    /// Create a concept from an ID and a label.
    ///
    /// The label can be either:
    /// - A string: will be stored under the current language (from get_current_language)
    /// - A dict {lang: label}: will be stored as pref_labels for each language
    ///
    /// For auto-generating IDs, use `RustRdmCollection.add_from_label()` instead.
    ///
    /// Example:
    ///     concept = RustRdmConcept.from_label("uuid-1", "Category A")
    ///     concept = RustRdmConcept.from_label("uuid-1", {"en": "Category A", "de": "Kategorie A"})
    #[staticmethod]
    fn from_label(py: Python, id: String, label: Py<PyAny>) -> PyResult<Self> {
        let pref_label: BTreeMap<String, CoreRdmValue> = if let Ok(s) = label.extract::<String>(py)
        {
            let lang = get_current_language();
            let mut map = BTreeMap::new();
            map.insert(lang, CoreRdmValue::new("__pending__".to_string(), s));
            map
        } else if let Ok(dict) = label.bind(py).cast::<PyDict>() {
            let mut map = BTreeMap::new();
            for (key, value) in dict.iter() {
                let lang: String = key.extract()?;
                let label_str: String = value.extract()?;
                map.insert(
                    lang,
                    CoreRdmValue::new("__pending__".to_string(), label_str),
                );
            }
            map
        } else {
            return Err(PyErr::new::<pyo3::exceptions::PyTypeError, _>(
                "label must be a string or dict of {language: label}",
            ));
        };

        Ok(Self {
            inner: CoreRdmConcept {
                id,
                pref_label,
                ..Default::default()
            },
        })
    }

    #[getter]
    fn id(&self) -> &str {
        &self.inner.id
    }

    #[getter]
    fn pref_label(&self) -> HashMap<String, String> {
        // Extract just the value strings for backward compatibility
        self.inner
            .pref_label
            .iter()
            .map(|(lang, v)| (lang.clone(), v.value.clone()))
            .collect()
    }

    #[getter]
    fn alt_labels(&self) -> HashMap<String, Vec<String>> {
        self.inner.alt_labels.clone()
    }

    /// Hidden labels by language (`skos:hiddenLabel`): found by, never shown.
    #[getter]
    fn hidden_labels(&self) -> HashMap<String, Vec<String>> {
        self.inner.hidden_labels.clone()
    }

    /// Every scope note by language (`skos:scopeNote`), in order.
    #[getter]
    fn scope_notes(&self) -> HashMap<String, Vec<String>> {
        self.inner.scope_notes.clone()
    }

    /// Definitions by language (`skos:definition`), in order: kept apart
    /// from scope notes, as SKOS keeps them.
    #[getter]
    fn definitions(&self) -> HashMap<String, Vec<String>> {
        self.inner.definitions.clone()
    }

    #[getter]
    fn broader(&self) -> Vec<String> {
        self.inner.broader.clone()
    }

    #[getter]
    fn narrower(&self) -> Vec<String> {
        self.inner.narrower.clone()
    }

    /// The concept's own URI (e.g. a SKOS `rdf:about` or external vocabulary
    /// URI). `None` when the source had no URI, in which case reference values
    /// synthesize one from the CLM base URI.
    #[getter]
    fn uri(&self) -> Option<String> {
        self.inner.uri.clone()
    }

    #[setter]
    fn set_uri(&mut self, uri: Option<String>) {
        self.inner.uri = uri;
    }

    /// Get preferred label for a language
    fn get_label(&self, language: &str) -> Option<String> {
        self.inner.get_label(language)
    }

    fn __str__(&self) -> String {
        self.inner.get_label("en").unwrap_or_default()
    }

    fn __repr__(&self) -> String {
        format!(
            "RustRdmConcept(id={}, labels={:?})",
            self.inner.id, self.inner.pref_label
        )
    }

    /// Convert to Python dict
    fn to_dict(&self, py: Python) -> PyResult<Py<PyAny>> {
        let json_str = serde_json::to_string(&self.inner)
            .map_err(|e| PyErr::new::<pyo3::exceptions::PyValueError, _>(e.to_string()))?;
        let json_module = py.import("json")?;
        let py_dict = json_module.call_method1("loads", (json_str,))?;
        Ok(py_dict.unbind())
    }
}

// =============================================================================
// Collection Types
// =============================================================================

/// A collection of concepts from RDM.
///
/// Wraps core::RdmCollection with Python-specific features like
/// UUID generation from labels.
///
/// Both node types support hierarchical concepts (narrower/broader relationships):
/// - "ConceptScheme" (default): Uses skos:inScheme for membership
/// - "Collection": Uses skos:member for membership (Arches-compatible), lists all concepts including children
#[derive(Clone, Debug, Default)]
#[gen_stub_pyclass]
#[pyclass(name = "RustRdmCollection", from_py_object)]
pub struct RdmCollection {
    inner: CoreRdmCollection,
    /// Node type: "ConceptScheme" or "Collection"
    node_type: String,
}

impl RdmCollection {
    /// Create from core collection (defaults to ConceptScheme)
    pub fn from_core(inner: CoreRdmCollection) -> Self {
        Self {
            inner,
            node_type: "ConceptScheme".to_string(),
        }
    }

    /// Create from core collection with specified node type
    pub fn from_core_with_type(inner: CoreRdmCollection, node_type: &str) -> Self {
        Self {
            inner,
            node_type: node_type.to_string(),
        }
    }

    /// Get the inner core collection
    pub fn inner(&self) -> &CoreRdmCollection {
        &self.inner
    }

    /// Get mutable inner core collection
    pub fn inner_mut(&mut self) -> &mut CoreRdmCollection {
        &mut self.inner
    }

    /// Convert to core collection (consuming)
    pub fn into_inner(self) -> CoreRdmCollection {
        self.inner
    }

    /// Get the node type
    pub fn get_node_type(&self) -> &str {
        &self.node_type
    }
}

#[gen_stub_pymethods]
#[pymethods]
impl RdmCollection {
    #[new]
    #[pyo3(signature = (id, node_type=None))]
    fn new(id: String, node_type: Option<String>) -> Self {
        Self {
            inner: CoreRdmCollection::new(id),
            node_type: node_type.unwrap_or_else(|| "ConceptScheme".to_string()),
        }
    }

    /// Create a collection from a name and list of labels.
    ///
    /// Creates top-level concepts only. Use add_child_from_label() to create
    /// hierarchical relationships (narrower/broader) between concepts.
    ///
    /// Both ConceptScheme and Collection types support hierarchical concepts.
    /// The difference is how membership is expressed in SKOS RDF:
    /// - ConceptScheme: uses skos:inScheme on concepts
    /// - Collection: uses skos:member to list all concepts (including children)
    ///
    /// Args:
    ///     name: The collection name (also used to generate ID if not provided)
    ///     labels: List of concept labels (strings only - IDs are auto-generated)
    ///     id: Optional explicit collection ID. If not provided, generates uuid5 from name.
    ///     node_type: "ConceptScheme" (default) or "Collection" (Arches-compatible)
    ///
    /// Example:
    ///     # Auto-generate collection ID from name, concept IDs from labels
    ///     collection = RustRdmCollection.from_labels("Categories", ["Animals"])
    ///
    ///     # Add a child concept with hierarchy
    ///     parent = collection.find_by_label("Animals")
    ///     collection.add_child_from_label(parent.id, "Mammals")
    ///
    ///     # Create an Arches-compatible Collection (with hierarchy support)
    ///     collection = RustRdmCollection.from_labels(
    ///         "Categories",
    ///         ["Animals"],
    ///         node_type="Collection"
    ///     )
    ///
    ///     # Explicit collection ID
    ///     collection = RustRdmCollection.from_labels("Categories", ["Cat A", "Cat B"], id="my-uuid")
    #[staticmethod]
    #[pyo3(signature = (name, labels, id=None, node_type=None))]
    fn from_labels(
        py: Python,
        name: String,
        labels: Vec<Py<PyAny>>,
        id: Option<String>,
        node_type: Option<String>,
    ) -> PyResult<Self> {
        // Generate or use provided collection ID
        let collection_id = match id {
            Some(explicit_id) => explicit_id,
            None => generate_collection_id(&name)?,
        };

        let mut collection = Self {
            inner: CoreRdmCollection::with_name(collection_id, name),
            node_type: node_type.unwrap_or_else(|| "ConceptScheme".to_string()),
        };

        // Add each label as a concept
        for label in labels {
            collection
                .inner
                .add_from_label(&rdm_label(py, &label)?, None)
                .map_err(value_error)?;
        }

        Ok(collection)
    }

    /// Create a hierarchical collection from a nested dictionary structure.
    ///
    /// The structure uses labels as keys and either None (leaf) or dict (children) as values:
    ///
    /// Args:
    ///     name: The collection name
    ///     structure: Nested dict where keys are labels, values are None (leaf) or dict (children)
    ///     id: Optional explicit collection ID
    ///     node_type: "ConceptScheme" (default) or "Collection" (Arches-compatible)
    ///
    /// Example:
    ///     # Create a hierarchical taxonomy
    ///     collection = RustRdmCollection.from_nested_labels(
    ///         "Animals",
    ///         {
    ///             "Mammals": {
    ///                 "Dogs": None,
    ///                 "Cats": None
    ///             },
    ///             "Birds": {
    ///                 "Eagles": None,
    ///                 "Sparrows": None
    ///             }
    ///         }
    ///     )
    ///
    ///     # Result: 6 concepts with hierarchy:
    ///     # - Mammals (top-level)
    ///     #   - Dogs (child of Mammals)
    ///     #   - Cats (child of Mammals)
    ///     # - Birds (top-level)
    ///     #   - Eagles (child of Birds)
    ///     #   - Sparrows (child of Birds)
    ///
    ///     # For flat collections, values can all be None:
    ///     flat = RustRdmCollection.from_nested_labels(
    ///         "Colors",
    ///         {"Red": None, "Green": None, "Blue": None}
    ///     )
    #[staticmethod]
    #[pyo3(signature = (name, structure, id=None, node_type=None))]
    fn from_nested_labels(
        name: String,
        structure: &Bound<'_, PyDict>,
        id: Option<String>,
        node_type: Option<String>,
    ) -> PyResult<Self> {
        // Generate or use provided collection ID
        let collection_id = match id {
            Some(explicit_id) => explicit_id,
            None => generate_collection_id(&name)?,
        };

        let mut collection = Self {
            inner: CoreRdmCollection::with_name(collection_id, name),
            node_type: node_type.unwrap_or_else(|| "ConceptScheme".to_string()),
        };
        // Core's nested merge into the empty collection: each label once.
        collection
            .inner
            .update_from_nested_labels(&nested_labels(structure)?)
            .map_err(value_error)?;
        Ok(collection)
    }

    #[getter]
    fn id(&self) -> &str {
        &self.inner.id
    }

    #[getter]
    fn name(&self) -> Option<&str> {
        self.inner.name.as_deref()
    }

    /// The collection's name in each language (`skos:prefLabel`), when its
    /// source gave them; empty otherwise.
    #[getter]
    fn pref_labels(&self) -> BTreeMap<String, String> {
        self.inner.pref_labels.clone()
    }

    /// Get the node type ("ConceptScheme" or "Collection")
    #[getter]
    fn node_type(&self) -> &str {
        &self.node_type
    }

    /// Add a concept to the collection
    fn add_concept(&mut self, concept: RdmConcept) {
        self.inner.add_concept(concept.into_inner());
    }

    /// Add a concept from a label, optionally auto-generating the ID.
    ///
    /// The label can be either:
    /// - A string: stored under the current language, ID generated from uuid5(collection_id, label)
    /// - A dict {lang: label}: stored as pref_labels for each language (requires explicit id)
    ///
    /// Returns the generated/provided concept ID.
    ///
    /// Example:
    ///     collection = RustRdmCollection("550e8400-e29b-41d4-a716-446655440000")
    ///
    ///     # Auto-generate ID from label
    ///     id1 = collection.add_from_label("Category A")
    ///
    ///     # Explicit ID
    ///     id2 = collection.add_from_label("Category B", id="my-uuid")
    ///
    ///     # Multi-language requires explicit ID
    ///     id3 = collection.add_from_label({"en": "Category C", "de": "Kategorie C"}, id="my-uuid-2")
    #[pyo3(signature = (label, id=None))]
    fn add_from_label(
        &mut self,
        py: Python,
        label: Py<PyAny>,
        id: Option<String>,
    ) -> PyResult<String> {
        self.inner
            .add_from_label(&rdm_label(py, &label)?, id)
            .map_err(value_error)
    }

    /// Add a child concept under an existing parent concept.
    ///
    /// This creates a narrower/broader relationship between the parent and child.
    /// Both ConceptScheme and Collection types support hierarchical concepts.
    ///
    /// Args:
    ///     parent_id: The ID of the parent concept
    ///     label: Label as string or {lang: label} dict
    ///     id: Optional explicit ID for the child concept
    ///
    /// Returns:
    ///     The ID of the newly created child concept
    ///
    /// Raises:
    ///     ValueError: If parent_id doesn't exist in the collection
    ///
    /// Example:
    ///     collection = RustRdmCollection.from_labels("Categories", ["Animals"])
    ///     parent_id = collection.find_by_label("Animals").id
    ///     child_id = collection.add_child_from_label(parent_id, "Mammals")
    #[pyo3(signature = (parent_id, label, id=None))]
    fn add_child_from_label(
        &mut self,
        py: Python,
        parent_id: String,
        label: Py<PyAny>,
        id: Option<String>,
    ) -> PyResult<String> {
        self.inner
            .add_child_from_label(&parent_id, &rdm_label(py, &label)?, id)
            .map_err(value_error)
    }

    /// Merge additional flat labels into this collection, skipping duplicates.
    ///
    /// A label is considered a duplicate if its deterministic concept ID
    /// (uuid5 of collection_id + label) already exists in the collection.
    ///
    /// Returns the number of new concepts added.
    ///
    /// Args:
    ///     labels: List of labels (strings or {lang: label} dicts)
    ///
    /// Example:
    ///     collection = RustRdmCollection.from_labels("Colors", ["Red", "Green"])
    ///     added = collection.update_from_labels(["Green", "Blue"])
    ///     # added == 1 (Green skipped, Blue added)
    #[pyo3(signature = (labels,))]
    fn update_from_labels(&mut self, py: Python, labels: Vec<Py<PyAny>>) -> PyResult<usize> {
        self.inner
            .update_from_labels(&rdm_labels(py, &labels)?)
            .map_err(value_error)
    }

    /// Merge additional hierarchical entries into this collection, skipping duplicates.
    ///
    /// Walks the nested dict structure. For each label:
    /// - If its deterministic concept ID already exists, skips creation but still
    ///   recurses into children (so new children of existing parents get added).
    /// - If it doesn't exist, creates it as top-level or as child of its parent.
    ///
    /// Returns the number of new concepts added.
    ///
    /// Args:
    ///     structure: Nested dict where keys are labels, values are None (leaf) or dict (children)
    ///
    /// Example:
    ///     col = RustRdmCollection.from_nested_labels("Animals", {"Mammals": {"Dogs": None}})
    ///     added = col.update_from_nested_labels({"Mammals": {"Cats": None}, "Birds": None})
    ///     # added == 2 (Mammals skipped, Cats and Birds added)
    #[pyo3(signature = (structure,))]
    fn update_from_nested_labels(&mut self, structure: &Bound<'_, PyDict>) -> PyResult<usize> {
        self.inner
            .update_from_nested_labels(&nested_labels(structure)?)
            .map_err(value_error)
    }

    /// Look up a concept by ID
    fn get_concept(&self, concept_id: &str) -> Option<RdmConcept> {
        self.inner
            .get_concept(concept_id)
            .cloned()
            .map(RdmConcept::from_core)
    }

    /// Get the first parent ID for a concept (from broader field)
    ///
    /// Returns None if the concept doesn't exist or has no parent (top-level concept).
    fn get_parent_id(&self, concept_id: &str) -> Option<String> {
        self.inner.get_parent_id(concept_id)
    }

    // =========================================================================
    // Value ID Lookups (for StaticValue compatibility)
    // =========================================================================

    /// Look up a value by its VALUE ID
    ///
    /// This is the primary lookup method used by ViewModels.
    /// Returns a dict with {id, value, conceptId, language} or None if not found.
    fn get_value_by_id(&self, py: Python, value_id: &str) -> PyResult<Option<Py<PyAny>>> {
        match self.inner.get_value_by_id(value_id) {
            Some(value) => {
                let dict = pyo3::types::PyDict::new(py);
                dict.set_item("id", &value.id)?;
                dict.set_item("value", &value.value)?;
                dict.set_item("conceptId", &value.concept_id)?;
                dict.set_item("language", &value.language)?;
                Ok(Some(dict.into()))
            }
            None => Ok(None),
        }
    }

    /// Get concept ID from value ID
    ///
    /// Returns the concept ID that contains the given value ID.
    fn get_concept_id_for_value(&self, value_id: &str) -> Option<String> {
        self.inner
            .get_concept_id_for_value(value_id)
            .map(|s| s.to_string())
    }

    /// Check if a value ID exists in this collection
    fn has_value(&self, value_id: &str) -> bool {
        self.inner.has_value(value_id)
    }

    /// Get all value IDs in this collection
    fn get_value_ids(&self) -> Vec<String> {
        self.inner.get_value_ids().into_iter().cloned().collect()
    }

    /// Check if concept exists in collection
    fn has_concept(&self, concept_id: &str) -> bool {
        self.inner.has_concept(concept_id)
    }

    /// Get all concept IDs
    fn get_concept_ids(&self) -> Vec<String> {
        self.inner.get_concept_ids().into_iter().cloned().collect()
    }

    /// Get top-level concepts
    fn get_top_concepts(&self) -> Vec<RdmConcept> {
        self.inner
            .get_top_concepts()
            .into_iter()
            .cloned()
            .map(RdmConcept::from_core)
            .collect()
    }

    /// Get number of concepts
    fn __len__(&self) -> usize {
        self.inner.len()
    }

    /// Search concepts by label (case-insensitive prefix match)
    #[pyo3(signature = (query, language=None))]
    fn search(&self, query: &str, language: Option<&str>) -> Vec<RdmConcept> {
        self.inner
            .search(query, language)
            .into_iter()
            .cloned()
            .map(RdmConcept::from_core)
            .collect()
    }

    /// Find a concept by exact label match (case-insensitive)
    ///
    /// Searches pref_label and alt_labels across all languages.
    /// Returns None if no match or multiple matches (ambiguous).
    fn find_by_label(&self, label: &str) -> Option<RdmConcept> {
        self.inner
            .find_by_label(label)
            .cloned()
            .map(RdmConcept::from_core)
    }

    /// Find a concept by exact label match, returning all matches
    fn find_all_by_label(&self, label: &str) -> Vec<RdmConcept> {
        self.inner
            .find_all_by_label(label)
            .into_iter()
            .cloned()
            .map(RdmConcept::from_core)
            .collect()
    }

    /// Serialize this collection to SKOS RDF/XML format.
    ///
    /// This calls the core serialization function and returns the XML string
    /// for Python to write to a file or send over the network.
    ///
    /// The output format depends on node_type:
    /// - "ConceptScheme": Uses skos:ConceptScheme with narrower/broader relations
    /// - "Collection": Uses skos:Collection with member relations (Arches-compatible)
    ///
    /// Args:
    ///     base_uri: Base URI for the SKOS resources (e.g., "http://example.org/")
    ///
    /// Returns:
    ///     SKOS RDF/XML as a string
    ///
    /// Example:
    ///     # Create a ConceptScheme (default)
    ///     collection = RustRdmCollection.from_labels("Test", ["A", "B", "C"])
    ///     xml = collection.to_skos_xml("http://example.org/")
    ///
    ///     # Create an Arches-compatible Collection
    ///     collection = RustRdmCollection.from_labels("Test", ["A", "B"], node_type="Collection")
    ///     xml = collection.to_skos_xml("http://example.org/")  # Uses skos:Collection
    fn to_skos_xml(&self, base_uri: &str) -> PyResult<String> {
        // Convert RdmCollection to SkosCollection with appropriate node_type
        let skos_collection = rdm_to_skos_collection(&self.inner, &self.node_type);

        // Serialize to XML using core function
        Ok(collection_to_skos_xml(&skos_collection, base_uri))
    }

    /// The collection as core serialises it, `{id, name, concepts}`: what
    /// WASM's and NAPI's `getCollection` give (as `RustRdmConcept.to_dict`).
    fn to_dict(&self, py: Python) -> PyResult<Py<PyAny>> {
        to_py(py, &self.inner)
    }

    /// Export collection to simplified JSON format (Arches prebuild compatible).
    ///
    /// This produces a JSON structure matching the format used by arches-orm's
    /// `export_simplified_collection()` method, suitable for prebuild reference data.
    ///
    /// Format:
    /// {
    ///     "id": "collection-id",
    ///     "prefLabels": {"": {"value": "collection-name"}},
    ///     "concepts": {
    ///         "concept-id": {
    ///             "id": "concept-id",
    ///             "prefLabels": {"en": {"id": "value-id", "value": "Label"}},
    ///             "source": null,
    ///             "sortOrder": null,
    ///             "children": [...]  // if any
    ///         }
    ///     }
    /// }
    ///
    /// Example:
    ///     collection = RustRdmCollection.from_nested_labels("Animals", {"Mammals": {"Dogs": None}})
    ///     json_str = collection.to_simplified_json()
    ///     with open(f"{collection.id}.json", "w") as f:
    ///         f.write(json_str)
    fn to_simplified_json(&self) -> PyResult<String> {
        // Core's format.
        serde_json::to_string_pretty(&self.inner.to_simplified_json()).map_err(|e| {
            PyErr::new::<pyo3::exceptions::PyValueError, _>(format!(
                "Failed to serialize to JSON: {}",
                e
            ))
        })
    }
}

// =============================================================================
// RDM ↔ SKOS Conversion
// =============================================================================

// rdm_to_skos_collection is provided by alizarin_core::rdm_to_skos_collection
use alizarin_core::rdm_to_skos_collection;

// =============================================================================
// RDM Cache
// =============================================================================

/// Cache for RDM concept collections.
///
/// Wraps core::RdmCache with Python-specific features:
/// - Async loader callback for lazy loading
/// - SKOS RDF/XML parsing
///
/// Python fetches collections asynchronously and adds them to the cache.
/// Rust looks up concepts synchronously during coercion.
///
/// Supports lazy loading via an async loader callback:
///     async def my_loader(collection_id: str) -> RustRdmCollection | None:
///         return await fetch_from_api(collection_id)
///
///     cache = RustRdmCache(loader=my_loader)
///     await cache.ensure_collection("collection-id")  # Loads if not cached
#[derive(Default)]
#[gen_stub_pyclass]
#[pyclass(name = "RustRdmCache")]
pub struct RdmCache {
    inner: CoreRdmCache,
    /// Optional async loader for lazy loading (stored as Python object)
    #[pyo3(get, set)]
    loader: Option<Py<PyAny>>,
}

impl RdmCache {
    /// Get the inner core cache
    pub fn inner(&self) -> &CoreRdmCache {
        &self.inner
    }

    /// Get mutable inner core cache
    pub fn inner_mut(&mut self) -> &mut CoreRdmCache {
        &mut self.inner
    }
}

#[gen_stub_pymethods]
#[pymethods]
impl RdmCache {
    #[new]
    #[pyo3(signature = (loader=None))]
    fn new(loader: Option<Py<PyAny>>) -> Self {
        Self {
            inner: CoreRdmCache::new(),
            loader,
        }
    }

    /// Check if collection needs loading and return it for async loading if so.
    ///
    /// This is designed to be used with Python async/await:
    ///
    ///     if coro := cache.fetch_if_missing(collection_id):
    ///         collection = await coro
    ///         if collection:
    ///             cache.add_collection(collection)
    ///
    /// Returns None if already cached or no loader set.
    /// Returns the loader coroutine if loading is needed.
    fn fetch_if_missing(&self, py: Python, collection_id: &str) -> PyResult<Option<Py<PyAny>>> {
        // Already cached?
        if self.inner.has_collection(collection_id) {
            return Ok(None);
        }

        // No loader?
        let loader = match &self.loader {
            Some(l) => l,
            None => return Ok(None),
        };

        // Call loader with collection_id - returns a coroutine
        let coro = loader.call1(py, (collection_id,))?;
        Ok(Some(coro))
    }

    /// Add a collection from JSON
    ///
    /// Args:
    ///     collection_id: The collection identifier
    ///     concepts_json: JSON array of concepts
    fn add_collection_from_json(
        &mut self,
        collection_id: &str,
        concepts_json: &str,
    ) -> PyResult<()> {
        self.inner
            .add_collection_from_json(collection_id, concepts_json)
            .map_err(PyErr::new::<pyo3::exceptions::PyValueError, _>)
    }

    /// Add (merging into any of the same id) a collection: a RustRdmCollection,
    /// or a dict as core serialises one, `{id, name, concepts}` (what
    /// `RustRdmCollection.to_dict` gives, and WASM's and NAPI's `addCollection`
    /// take).
    fn add_collection(&mut self, py: Python, collection: Py<PyAny>) -> PyResult<()> {
        self.inner.add_collection(collection_arg(py, collection)?);
        Ok(())
    }

    /// Merge additional flat labels into an existing collection in the cache.
    ///
    /// Retrieves the collection, adds new labels (skipping duplicates), and
    /// stores it back. No clone-and-replace needed from Python.
    ///
    /// Args:
    ///     collection_id: ID of the collection to update
    ///     labels: List of labels (strings or {lang: label} dicts) to add
    ///
    /// Returns:
    ///     Number of new concepts added
    ///
    /// Raises:
    ///     ValueError: If collection_id is not in the cache
    #[pyo3(signature = (collection_id, labels))]
    fn update_collection(
        &mut self,
        py: Python,
        collection_id: String,
        labels: Vec<Py<PyAny>>,
    ) -> PyResult<usize> {
        self.inner
            .update_collection(&collection_id, &rdm_labels(py, &labels)?)
            .map_err(value_error)
    }

    /// Merge additional hierarchical entries into an existing collection in the cache.
    ///
    /// Retrieves the collection, adds new entries (skipping duplicates, recursing
    /// into children of existing parents), and stores it back.
    ///
    /// Args:
    ///     collection_id: ID of the collection to update
    ///     structure: Nested dict where keys are labels, values are None (leaf) or dict (children)
    ///
    /// Returns:
    ///     Number of new concepts added
    ///
    /// Raises:
    ///     ValueError: If collection_id is not in the cache
    #[pyo3(signature = (collection_id, structure))]
    fn update_collection_nested(
        &mut self,
        collection_id: String,
        structure: &Bound<'_, PyDict>,
    ) -> PyResult<usize> {
        self.inner
            .update_collection_nested(&collection_id, &nested_labels(structure)?)
            .map_err(value_error)
    }

    /// The free `tree_to_tiles` (same arguments), its concept values resolving
    /// against this cache first, as WASM's and NAPI's.
    #[allow(clippy::too_many_arguments)]
    #[pyo3(signature = (
        tree_json, graph_id, resource_id=None, id_key=None,
        from_camel=alizarin_core::conversion_defaults::FROM_CAMEL,
        strict=alizarin_core::conversion_defaults::STRICT,
        random_ids=alizarin_core::conversion_defaults::RANDOM_IDS,
        scopes=None, tile_namespace=None,
    ))]
    fn tree_to_tiles(
        &self,
        py: Python,
        tree_json: &str,
        graph_id: &str,
        resource_id: Option<String>,
        id_key: Option<String>,
        from_camel: bool,
        strict: bool,
        random_ids: bool,
        scopes: Option<String>,
        tile_namespace: Option<String>,
    ) -> PyResult<Py<PyAny>> {
        crate::tree_to_tiles_against(
            py,
            Some(&self.inner),
            tree_json,
            graph_id,
            resource_id,
            id_key,
            from_camel,
            strict,
            random_ids,
            scopes,
            tile_namespace,
        )
    }

    /// The free `batch_trees_to_tiles` (same arguments), its concept values
    /// resolving against this cache first, as WASM's and NAPI's.
    #[allow(clippy::too_many_arguments)]
    #[pyo3(signature = (
        trees_json, graph_id, id_keys=None,
        from_camel=alizarin_core::conversion_defaults::FROM_CAMEL,
        strict=alizarin_core::conversion_defaults::STRICT,
        random_ids=alizarin_core::conversion_defaults::RANDOM_IDS,
        resolve_markers=alizarin_core::conversion_defaults::RESOLVE_MARKERS,
        scopes=None,
        skip_extensions=alizarin_core::conversion_defaults::SKIP_EXTENSIONS,
        tile_namespace=None,
    ))]
    fn batch_trees_to_tiles(
        &self,
        py: Python,
        trees_json: &str,
        graph_id: &str,
        id_keys: Option<Vec<String>>,
        from_camel: bool,
        strict: bool,
        random_ids: bool,
        resolve_markers: bool,
        scopes: Option<String>,
        skip_extensions: bool,
        tile_namespace: Option<String>,
    ) -> PyResult<Py<PyAny>> {
        crate::batch_trees_to_tiles_against(
            py,
            Some(&self.inner),
            trees_json,
            graph_id,
            id_keys,
            from_camel,
            strict,
            random_ids,
            resolve_markers,
            scopes,
            skip_extensions,
            tile_namespace,
        )
    }

    /// Business data's concept values (JSON: resources, or a business data
    /// file) checked against this cache, else the global one, each in its
    /// node's collection on registered graph `graph_id`:
    /// `{diagnostics, unchecked_collections}`. The free
    /// `validate_concept_values` with this cache, as WASM's and NAPI's.
    fn validate_concept_values(
        &self,
        py: Python,
        resources_json: &str,
        graph_id: &str,
    ) -> PyResult<Py<PyAny>> {
        let validation = alizarin_core::validate_concept_values_from_json(
            resources_json,
            graph_id,
            Some(&self.inner),
        )
        .map_err(value_error)?;
        pythonize::pythonize(py, &validation)
            .map(Bound::unbind)
            .map_err(|e| value_error(e.to_string()))
    }

    /// Add the SKOS collection in `json_str` (one, or an array), as NAPI's
    /// and WASM's `loadCollectionJson`: the fields it could not read, as
    /// `concept <id>: <field>`.
    fn load_collection_json(&mut self, json_str: &str) -> PyResult<Vec<String>> {
        self.inner.load_skos_json(json_str).map_err(value_error)
    }

    /// Add the SKOS collections in `json_str` (an array, or one), as NAPI's
    /// and WASM's `loadFromSkosJson`: the fields they could not read.
    fn load_from_skos_json(&mut self, json_str: &str) -> PyResult<Vec<String>> {
        self.load_collection_json(json_str)
    }

    /// Add collection(s) from SKOS RDF/XML
    ///
    /// Parses SKOS XML and adds the concept schemes as collections.
    ///
    /// Args:
    ///     xml_content: SKOS RDF/XML as string
    ///     base_uri: Base URI for resolving relative URIs
    ///
    /// Returns:
    ///     List of collection IDs that were added
    fn add_from_skos_xml(&mut self, xml_content: &str, base_uri: &str) -> PyResult<Vec<String>> {
        let skos_collections = parse_skos_to_collections(xml_content, base_uri).map_err(|e| {
            PyErr::new::<pyo3::exceptions::PyValueError, _>(format!(
                "Failed to parse SKOS XML: {}",
                e
            ))
        })?;

        Ok(self.inner.add_from_skos_collections(&skos_collections))
    }

    /// Get a collection by ID
    fn get_collection(&self, collection_id: &str) -> Option<RdmCollection> {
        self.inner
            .get_collection(collection_id)
            .cloned()
            .map(RdmCollection::from_core)
    }

    /// Check if collection is cached
    fn has_collection(&self, collection_id: &str) -> bool {
        self.inner.has_collection(collection_id)
    }

    /// Look up a concept directly
    ///
    /// This is the main lookup method for coercion:
    /// given a collection ID and concept ID, return the concept.
    fn lookup_concept(&self, collection_id: &str, concept_id: &str) -> Option<RdmConcept> {
        self.inner
            .lookup_concept(collection_id, concept_id)
            .cloned()
            .map(RdmConcept::from_core)
    }

    /// Get the first parent ID for a concept
    ///
    /// Returns None if the collection doesn't exist, concept doesn't exist,
    /// or concept has no parent (top-level concept).
    fn get_parent_id(&self, collection_id: &str, concept_id: &str) -> Option<String> {
        self.inner.get_parent_id(collection_id, concept_id)
    }

    // =========================================================================
    // Value ID Lookups (for StaticValue compatibility)
    // =========================================================================

    /// Look up a value by its VALUE ID
    ///
    /// This is the primary lookup method used by ViewModels.
    /// Returns a dict with {id, value, conceptId, language} or None if not found.
    fn lookup_value(
        &self,
        py: Python,
        collection_id: &str,
        value_id: &str,
    ) -> PyResult<Option<Py<PyAny>>> {
        // Core's RdmValueInfo, as WASM's and NAPI's lookupValue.
        self.inner
            .lookup_value(collection_id, value_id)
            .map(|value| value_dict(py, value))
            .transpose()
    }

    /// Get concept ID from value ID
    ///
    /// Returns the concept ID that contains the given value ID.
    fn get_concept_id_for_value(&self, collection_id: &str, value_id: &str) -> Option<String> {
        self.inner
            .get_concept_id_for_value(collection_id, value_id)
            .map(|s| s.to_string())
    }

    /// Validate that a value exists in a collection
    fn validate_value(&self, collection_id: &str, value_id: &str) -> bool {
        self.inner.validate_value(collection_id, value_id)
    }

    /// Validate that a concept exists in a collection
    fn validate_concept(&self, collection_id: &str, concept_id: &str) -> bool {
        self.inner.validate_concept(collection_id, concept_id)
    }

    /// Look up a concept by label in a specific collection
    ///
    /// Returns the concept if exactly one match is found.
    /// Returns None if no match or ambiguous (multiple matches).
    fn lookup_by_label(&self, collection_id: &str, label: &str) -> Option<RdmConcept> {
        self.inner
            .lookup_by_label(collection_id, label)
            .cloned()
            .map(RdmConcept::from_core)
    }

    /// Look up a concept by label, returning all matches
    fn lookup_all_by_label(&self, collection_id: &str, label: &str) -> Vec<RdmConcept> {
        self.inner
            .lookup_all_by_label(collection_id, label)
            .into_iter()
            .cloned()
            .map(RdmConcept::from_core)
            .collect()
    }

    /// Get all cached collection IDs
    fn get_collection_ids(&self) -> Vec<String> {
        self.inner.get_collection_ids()
    }

    /// Clear all cached collections
    fn clear(&mut self) {
        self.inner.clear();
    }

    /// Clear a specific collection
    fn clear_collection(&mut self, collection_id: &str) {
        self.inner.remove_collection(collection_id);
    }

    /// Remove a collection: whether it was there (WASM's and NAPI's removeCollection).
    fn remove_collection(&mut self, collection_id: &str) -> bool {
        self.inner.remove_collection(collection_id)
    }

    /// A concept's label in a language, if any (WASM's and NAPI's lookupLabel).
    fn lookup_label(
        &self,
        collection_id: &str,
        concept_id: &str,
        language: &str,
    ) -> Option<String> {
        self.inner.lookup_label(collection_id, concept_id, language)
    }

    /// Get number of cached collections
    fn __len__(&self) -> usize {
        self.inner.len()
    }

    /// Search across all collections (for autocomplete)
    #[pyo3(signature = (query, language=None))]
    fn search_all(&self, query: &str, language: Option<&str>) -> Vec<(String, RdmConcept)> {
        self.inner
            .search_all(query, language)
            .into_iter()
            .map(|(coll_id, concept)| (coll_id.to_string(), RdmConcept::from_core(concept.clone())))
            .collect()
    }
}

// =============================================================================
// ConceptLookup Implementation
// =============================================================================

/// Implement the ConceptLookup trait for RdmCache
impl ConceptLookup for RdmCache {
    fn lookup_by_label(&self, collection_id: &str, label: &str) -> Option<String> {
        self.inner
            .lookup_by_label(collection_id, label)
            .map(|c| c.id.clone())
    }
}

// =============================================================================
// Label Resolution Functions
// =============================================================================

/// Build a mapping from node alias to the collection its labels resolve in.
///
/// Args:
///     graph_json: JSON string of the graph definition
///     resolvable_datatypes: Datatypes to resolve (default: concept, concept-list)
///     config_keys: Config keys naming a node's collection (default: rdmCollection).
///         An extension datatype with a registered handler names its own collection.
///
/// Returns:
///     Dict of alias -> collection id
#[gen_stub_pyfunction]
#[pyfunction]
#[pyo3(signature = (graph_json, resolvable_datatypes=None, config_keys=None))]
pub fn build_alias_to_collection_map(
    graph_json: &str,
    resolvable_datatypes: Option<Vec<String>>,
    config_keys: Option<Vec<String>>,
) -> PyResult<std::collections::BTreeMap<String, String>> {
    alizarin_core::alias_to_collection_map_from_json(
        graph_json,
        resolvable_datatypes,
        config_keys,
        Some(&crate::build_extension_registry()),
    )
    .map_err(PyErr::new::<pyo3::exceptions::PyValueError, _>)
}

/// The datatypes label resolution resolves by default: concept, concept-list.
#[gen_stub_pyfunction]
#[pyfunction]
pub fn get_default_resolvable_datatypes() -> Vec<String> {
    label_resolution::LabelResolutionConfig::default().resolvable_datatypes
}

/// The config keys that name a node's collection by default: rdmCollection.
#[gen_stub_pyfunction]
#[pyfunction]
pub fn get_default_config_keys() -> Vec<String> {
    label_resolution::LabelResolutionConfig::default().config_keys
}

/// Get the list of collection IDs needed for a tree (without resolving).
///
/// This is useful for pre-fetching collections before resolution.
///
/// Args:
///     tree_json: JSON string of the tree to scan
///     alias_to_collection: Dict of alias -> collection id, from
///         `build_alias_to_collection_map`
///
/// Returns:
///     List of collection IDs that need to be loaded
#[gen_stub_pyfunction]
#[pyfunction]
#[pyo3(name = "find_needed_collections")]
pub fn get_needed_collections(
    tree_json: &str,
    alias_to_collection: HashMap<String, String>,
) -> PyResult<Vec<String>> {
    let tree: serde_json::Value = serde_json::from_str(tree_json).map_err(|e| {
        PyErr::new::<pyo3::exceptions::PyValueError, _>(format!("Invalid tree JSON: {}", e))
    })?;
    let needed = find_needed_collections(&tree, &alias_to_collection);

    Ok(needed.into_iter().collect())
}

/// The collections a tree's values are looked up in, against the registered
/// graph `graph_id` (extension datatypes included), sorted: core's
/// `collections_for_tree_json`, as WASM's and NAPI's `collectionsForTree`.
/// `RDM.load_collections_for_tree` uses it.
#[gen_stub_pyfunction]
#[pyfunction]
pub fn collections_for_tree(tree_json: &str, graph_id: &str) -> PyResult<Vec<String>> {
    alizarin_core::collections_for_tree_json(tree_json, graph_id)
        .map_err(PyErr::new::<pyo3::exceptions::PyValueError, _>)
}

/// Check if a string is a valid UUID.
#[gen_stub_pyfunction]
#[pyfunction]
pub fn is_valid_uuid(s: &str) -> bool {
    label_resolution::is_valid_uuid(s)
}

// =============================================================================
// Module Registration
// =============================================================================

/// Register RDM cache types with the Python module
pub fn register_module(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<RdmConcept>()?;
    m.add_class::<RdmCollection>()?;
    m.add_class::<RdmCache>()?;

    // Global RDM cache singleton functions
    m.add_function(wrap_pyfunction!(set_global_rdm_cache, m)?)?;
    m.add_function(wrap_pyfunction!(get_global_rdm_cache, m)?)?;
    m.add_function(wrap_pyfunction!(clear_global_rdm_cache, m)?)?;
    m.add_function(wrap_pyfunction!(cached_concept_value, m)?)?;
    m.add_function(wrap_pyfunction!(extension_cache_entry, m)?)?;
    m.add_function(wrap_pyfunction!(clear_loaded_value_caches, m)?)?;
    m.add_function(wrap_pyfunction!(has_global_rdm_cache, m)?)?;
    m.add_function(wrap_pyfunction!(global_rdm_has_collection, m)?)?;
    m.add_function(wrap_pyfunction!(global_rdm_lookup_label, m)?)?;
    m.add_function(wrap_pyfunction!(global_rdm_get_collection_ids, m)?)?;
    m.add_function(wrap_pyfunction!(remove_from_global_rdm_cache, m)?)?;
    m.add_function(wrap_pyfunction!(global_rdm_lookup_value, m)?)?;
    m.add_function(wrap_pyfunction!(global_rdm_get_parent_id, m)?)?;
    m.add_function(wrap_pyfunction!(global_rdm_concept_pref_label, m)?)?;
    m.add_function(wrap_pyfunction!(add_collection_to_global_cache, m)?)?;
    m.add_function(wrap_pyfunction!(add_from_skos_xml_to_global_cache, m)?)?;
    m.add_function(wrap_pyfunction!(add_from_skos_json_to_global_cache, m)?)?;
    m.add_function(wrap_pyfunction!(update_collection_in_global_cache, m)?)?;
    m.add_function(wrap_pyfunction!(
        update_collection_nested_in_global_cache,
        m
    )?)?;
    m.add_function(wrap_pyfunction!(compose_collections_in_global_cache, m)?)?;
    m.add_function(wrap_pyfunction!(
        compose_collections_from_csv_in_global_cache,
        m
    )?)?;

    // Global RDM namespace functions for deterministic UUID generation
    m.add_function(wrap_pyfunction!(set_rdm_namespace, m)?)?;
    m.add_function(wrap_pyfunction!(get_rdm_namespace, m)?)?;
    m.add_function(wrap_pyfunction!(get_rdm_namespace_raw, m)?)?;
    m.add_function(wrap_pyfunction!(parse_rdm_namespace, m)?)?;
    m.add_function(wrap_pyfunction!(generate_collection_uuid, m)?)?;
    m.add_function(wrap_pyfunction!(generate_concept_uuid, m)?)?;
    m.add_function(wrap_pyfunction!(generate_value_uuid, m)?)?;
    m.add_function(wrap_pyfunction!(labels_to_deterministic_string, m)?)?;
    m.add_function(wrap_pyfunction!(has_rdm_namespace, m)?)?;
    m.add_function(wrap_pyfunction!(clear_rdm_namespace, m)?)?;

    // Label resolution functions
    m.add_function(wrap_pyfunction!(build_alias_to_collection_map, m)?)?;
    m.add_function(wrap_pyfunction!(get_default_resolvable_datatypes, m)?)?;
    m.add_function(wrap_pyfunction!(get_default_config_keys, m)?)?;
    m.add_function(wrap_pyfunction!(get_needed_collections, m)?)?;
    m.add_function(wrap_pyfunction!(collections_for_tree, m)?)?;
    m.add_function(wrap_pyfunction!(is_valid_uuid, m)?)?;

    Ok(())
}
