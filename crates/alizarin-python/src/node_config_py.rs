/// Python bindings for Node configuration types.
///
/// This module wraps the platform-agnostic types from alizarin-core
/// with PyO3 bindings for Python access.
use pyo3::prelude::*;
use pyo3_stub_gen::derive::*;
use std::collections::{BTreeMap, HashMap};

/// A label map in key order, so dicts match the WASM and NAPI objects.
fn sorted(map: &HashMap<String, String>) -> BTreeMap<String, String> {
    map.iter().map(|(k, v)| (k.clone(), v.clone())).collect()
}

// Import core types
use alizarin_core::node_config::{
    NodeConfigBoolean as CoreNodeConfigBoolean, NodeConfigConcept as CoreNodeConfigConcept,
    NodeConfigDomain as CoreNodeConfigDomain, NodeConfigManager as CoreNodeConfigManager,
    StaticDomainValue as CoreStaticDomainValue,
};

// =============================================================================
// StaticDomainValue Wrapper
// =============================================================================

/// Python wrapper for StaticDomainValue
#[derive(Clone)]
#[gen_stub_pyclass]
#[pyclass(name = "RustStaticDomainValue", from_py_object)]
pub struct PyStaticDomainValue {
    inner: CoreStaticDomainValue,
}

impl From<CoreStaticDomainValue> for PyStaticDomainValue {
    fn from(inner: CoreStaticDomainValue) -> Self {
        Self { inner }
    }
}

impl From<&CoreStaticDomainValue> for PyStaticDomainValue {
    fn from(inner: &CoreStaticDomainValue) -> Self {
        Self {
            inner: inner.clone(),
        }
    }
}

#[gen_stub_pymethods]
#[pymethods]
impl PyStaticDomainValue {
    #[new]
    fn new(id: String, selected: bool, text: HashMap<String, String>) -> Self {
        Self {
            inner: CoreStaticDomainValue::new(id, selected, text),
        }
    }

    #[getter]
    fn id(&self) -> &str {
        &self.inner.id
    }

    #[getter]
    fn selected(&self) -> bool {
        self.inner.selected
    }

    #[getter]
    fn text(&self) -> BTreeMap<String, String> {
        sorted(&self.inner.text)
    }

    /// Get text for a specific language
    fn lang(&self, language: &str) -> Option<String> {
        self.inner.lang(language).map(|s| s.to_string())
    }

    fn __str__(&self) -> String {
        self.inner.display().to_string()
    }

    fn __repr__(&self) -> String {
        format!(
            "RustStaticDomainValue(id={}, text={:?})",
            self.inner.id, self.inner.text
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
// NodeConfigBoolean Wrapper
// =============================================================================

#[derive(Clone)]
#[gen_stub_pyclass]
#[pyclass(name = "RustNodeConfigBoolean", from_py_object)]
pub struct PyNodeConfigBoolean {
    inner: CoreNodeConfigBoolean,
}

impl From<CoreNodeConfigBoolean> for PyNodeConfigBoolean {
    fn from(inner: CoreNodeConfigBoolean) -> Self {
        Self { inner }
    }
}

impl From<&CoreNodeConfigBoolean> for PyNodeConfigBoolean {
    fn from(inner: &CoreNodeConfigBoolean) -> Self {
        Self {
            inner: inner.clone(),
        }
    }
}

#[gen_stub_pymethods]
#[pymethods]
impl PyNodeConfigBoolean {
    #[new]
    fn new(true_label: HashMap<String, String>, false_label: HashMap<String, String>) -> Self {
        Self {
            inner: CoreNodeConfigBoolean::new(true_label, false_label),
        }
    }

    #[getter]
    fn true_label(&self) -> BTreeMap<String, String> {
        sorted(&self.inner.true_label)
    }

    #[getter]
    fn false_label(&self) -> BTreeMap<String, String> {
        sorted(&self.inner.false_label)
    }

    /// Get label for a boolean value in a specific language
    fn get_label(&self, value: bool, language: &str) -> Option<String> {
        self.inner.get_label(value, language).map(|s| s.to_string())
    }
}

// =============================================================================
// NodeConfigConcept Wrapper
// =============================================================================

#[derive(Clone)]
#[gen_stub_pyclass]
#[pyclass(name = "RustNodeConfigConcept", from_py_object)]
pub struct PyNodeConfigConcept {
    inner: CoreNodeConfigConcept,
}

impl From<CoreNodeConfigConcept> for PyNodeConfigConcept {
    fn from(inner: CoreNodeConfigConcept) -> Self {
        Self { inner }
    }
}

impl From<&CoreNodeConfigConcept> for PyNodeConfigConcept {
    fn from(inner: &CoreNodeConfigConcept) -> Self {
        Self {
            inner: inner.clone(),
        }
    }
}

#[gen_stub_pymethods]
#[pymethods]
impl PyNodeConfigConcept {
    #[new]
    fn new(rdm_collection: String) -> Self {
        Self {
            inner: CoreNodeConfigConcept::new(rdm_collection),
        }
    }

    #[getter]
    fn rdm_collection(&self) -> &str {
        &self.inner.rdm_collection
    }
}

// =============================================================================
// NodeConfigDomain Wrapper
// =============================================================================

#[derive(Clone)]
#[gen_stub_pyclass]
#[pyclass(name = "RustNodeConfigDomain", from_py_object)]
pub struct PyNodeConfigDomain {
    inner: CoreNodeConfigDomain,
}

impl From<CoreNodeConfigDomain> for PyNodeConfigDomain {
    fn from(inner: CoreNodeConfigDomain) -> Self {
        Self { inner }
    }
}

impl From<&CoreNodeConfigDomain> for PyNodeConfigDomain {
    fn from(inner: &CoreNodeConfigDomain) -> Self {
        Self {
            inner: inner.clone(),
        }
    }
}

#[gen_stub_pymethods]
#[pymethods]
impl PyNodeConfigDomain {
    #[new]
    fn new(options: Vec<PyStaticDomainValue>) -> Self {
        let core_options: Vec<CoreStaticDomainValue> =
            options.into_iter().map(|o| o.inner).collect();
        Self {
            inner: CoreNodeConfigDomain::new(core_options),
        }
    }

    #[getter]
    fn options(&self) -> Vec<PyStaticDomainValue> {
        self.inner
            .options
            .iter()
            .map(PyStaticDomainValue::from)
            .collect()
    }

    /// Get the selected option (if any)
    fn get_selected(&self) -> Option<PyStaticDomainValue> {
        self.inner.get_selected().map(PyStaticDomainValue::from)
    }

    /// Find option by ID
    fn value_from_id(&self, id: &str) -> Option<PyStaticDomainValue> {
        self.inner.value_from_id(id).map(PyStaticDomainValue::from)
    }

    /// Get all option IDs
    fn get_option_ids(&self) -> Vec<String> {
        self.inner
            .get_option_ids()
            .iter()
            .map(|s| s.to_string())
            .collect()
    }
}

// =============================================================================
// NodeConfigManager Wrapper
// =============================================================================

#[gen_stub_pyclass]
#[pyclass(name = "RustNodeConfigManager")]
pub struct PyNodeConfigManager {
    inner: CoreNodeConfigManager,
}

#[gen_stub_pymethods]
#[pymethods]
impl PyNodeConfigManager {
    #[new]
    fn new() -> Self {
        Self {
            inner: CoreNodeConfigManager::new(),
        }
    }

    /// Build configs from a graph JSON string
    fn load_graph_json(&mut self, graph_json: &str) -> PyResult<()> {
        self.inner
            .from_graph_json(graph_json)
            .map_err(PyErr::new::<pyo3::exceptions::PyValueError, _>)
    }

    /// Build configs from a registered graph, plain or layered (every
    /// layer's nodes), by its id. As WASM's and NAPI's loadRegisteredGraph.
    fn load_registered_graph(&mut self, graph_id: &str) -> PyResult<()> {
        self.inner
            .build_from_registered(graph_id)
            .map_err(PyErr::new::<pyo3::exceptions::PyKeyError, _>)
    }

    /// Get boolean config for a node
    fn get_boolean(&self, nodeid: &str) -> Option<PyNodeConfigBoolean> {
        self.inner
            .get_boolean(nodeid)
            .map(PyNodeConfigBoolean::from)
    }

    /// Get concept config for a node
    fn get_concept(&self, nodeid: &str) -> Option<PyNodeConfigConcept> {
        self.inner
            .get_concept(nodeid)
            .map(PyNodeConfigConcept::from)
    }

    /// An extension datatype's node config, as its registered handler supplies
    /// it (a dict; its shape is the extension's), or None if the node has none
    /// or no handler for its datatype is registered.
    fn get_extension_config(&self, py: Python, nodeid: &str) -> PyResult<Option<Py<PyAny>>> {
        let registry = crate::build_extension_registry();
        self.inner
            .get_extension_config(nodeid, Some(&registry))
            .map(|config| {
                pythonize::pythonize(py, &config)
                    .map(Bound::unbind)
                    .map_err(|e| PyErr::new::<pyo3::exceptions::PyValueError, _>(e.to_string()))
            })
            .transpose()
    }

    /// Get domain config for a node
    fn get_domain(&self, nodeid: &str) -> Option<PyNodeConfigDomain> {
        self.inner.get_domain(nodeid).map(PyNodeConfigDomain::from)
    }

    /// Look up domain value by ID
    fn lookup_domain_value(&self, nodeid: &str, value_id: &str) -> Option<PyStaticDomainValue> {
        self.inner
            .lookup_domain_value(nodeid, value_id)
            .map(PyStaticDomainValue::from)
    }

    /// Check if a node has config
    fn has_config(&self, nodeid: &str) -> bool {
        self.inner.has_config(nodeid)
    }

    /// Get the datatype for which this node has config
    fn get_config_type(&self, nodeid: &str) -> Option<String> {
        self.inner.get_config_type(nodeid).map(|s| s.to_string())
    }

    /// Clear all cached configs
    fn clear(&mut self) {
        self.inner.clear();
    }

    /// Get number of cached configs
    fn __len__(&self) -> usize {
        self.inner.len()
    }
}

impl PyNodeConfigManager {
    /// Get inner manager reference (for Rust-side access)
    pub fn inner(&self) -> &CoreNodeConfigManager {
        &self.inner
    }
}

// =============================================================================
// Module Registration
// =============================================================================

/// Register node config types with the Python module
pub fn register_module(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<PyStaticDomainValue>()?;
    m.add_class::<PyNodeConfigBoolean>()?;
    m.add_class::<PyNodeConfigConcept>()?;
    m.add_class::<PyNodeConfigDomain>()?;
    m.add_class::<PyNodeConfigManager>()?;
    Ok(())
}
