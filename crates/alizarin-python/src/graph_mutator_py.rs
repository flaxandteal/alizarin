//! Python bindings for the JSON-based Graph Mutation API.
//!
//! This module exposes a simple JSON-based API for mutating graphs.

use pyo3::prelude::*;
use pyo3::types::PyCapsule;
use pyo3_stub_gen::derive::*;
use std::sync::Arc;

use alizarin_core::graph_mutator::{
    apply_mutations_create_from_json as core_apply_mutations_create,
    apply_mutations_from_json as core_apply_mutations,
    build_graph_from_instructions_json as core_build_from_instructions,
    generate_uuid_v5 as core_generate_uuid, get_mutation_schema as core_get_schema,
    ExtensionMutationHandler, MutationConformance, MutationError, MutatorOptions,
};
use alizarin_core::mutation_abi;
use alizarin_core::ontology::OntologyValidator;
use alizarin_core::StaticGraph as CoreStaticGraph;

/// A core error as a Python `RuntimeError`.
fn runtime_error(e: String) -> PyErr {
    PyErr::new::<pyo3::exceptions::PyRuntimeError, _>(e)
}

/// Handler that calls a Python function for extension mutations
struct PyExtensionHandler {
    #[allow(dead_code)]
    name: String,
    apply_fn: Py<PyAny>,
    conformance: MutationConformance,
}

impl ExtensionMutationHandler for PyExtensionHandler {
    fn apply(
        &self,
        graph: &mut CoreStaticGraph,
        params: &serde_json::Value,
        _options: &MutatorOptions,
    ) -> Result<(), MutationError> {
        Python::attach(|py| {
            // Serialize graph and params to JSON for Python
            let graph_json = serde_json::to_string(graph)
                .map_err(|e| MutationError::Other(format!("Failed to serialize graph: {}", e)))?;
            let params_json = serde_json::to_string(params)
                .map_err(|e| MutationError::Other(format!("Failed to serialize params: {}", e)))?;

            // Call Python function
            let result = self
                .apply_fn
                .call1(py, (graph_json, params_json))
                .map_err(|e| MutationError::Other(format!("Python handler error: {}", e)))?;

            // Parse result back as mutated graph JSON
            let result_json: String = result.extract(py).map_err(|e| {
                MutationError::Other(format!("Handler must return JSON string: {}", e))
            })?;

            let mutated: CoreStaticGraph = serde_json::from_str(&result_json)
                .map_err(|e| MutationError::Other(format!("Invalid graph JSON returned: {}", e)))?;

            // Replace graph contents
            *graph = mutated;
            Ok(())
        })
    }

    fn conformance(&self) -> MutationConformance {
        self.conformance
    }

    fn description(&self) -> &str {
        "Python extension mutation handler"
    }
}

// Make PyExtensionHandler safe to use across threads (Python GIL handles sync)
unsafe impl Send for PyExtensionHandler {}
unsafe impl Sync for PyExtensionHandler {}

/// Apply mutations to a graph from a JSON string.
///
/// Args:
///     graph_json: The source graph as JSON string
///     mutations_json: JSON string containing a MutationRequest
///
/// Returns:
///     The mutated graph as JSON string
///
/// Example mutations_json:
/// ```json
/// {
///   "mutations": [
///     {
///       "AddNode": {
///         "parent_alias": "root",
///         "alias": "child",
///         "name": "Child Node",
///         "cardinality": "N",
///         "datatype": "string",
///         "ontology_class": "E41_Appellation",
///         "parent_property": "P1_is_identified_by",
///         "options": {}
///       }
///     }
///   ],
///   "options": {
///     "autocreate_card": true,
///     "autocreate_widget": true
///   }
/// }
/// ```
#[gen_stub_pyfunction]
#[pyfunction]
fn apply_mutations_from_json(graph: &str, mutations_json: &str) -> PyResult<String> {
    // Parse graph from JSON
    let graph = CoreStaticGraph::from_json_string(graph)
        .map_err(PyErr::new::<pyo3::exceptions::PyValueError, _>)?;

    // Apply mutations
    let mutated = core_apply_mutations(&graph, mutations_json)
        .map_err(PyErr::new::<pyo3::exceptions::PyValueError, _>)?;

    // Serialize result
    serde_json::to_string(&mutated).map_err(|e| {
        PyErr::new::<pyo3::exceptions::PyValueError, _>(format!(
            "Failed to serialize mutated graph: {}",
            e
        ))
    })
}

/// Generate a deterministic UUID v5 from group and key.
///
/// This matches the behavior of the Rust UUID generation for cross-platform
/// consistency.
///
/// Args:
///     group_type: The type of group (e.g., "graph", "node")
///     group_id: ID for the group, or None
///     key: The key to generate a UUID for
///
/// Returns:
///     A UUID string
#[gen_stub_pyfunction]
#[pyfunction]
#[pyo3(signature = (group_type, group_id, key))]
fn generate_uuid_v5(group_type: &str, group_id: Option<&str>, key: &str) -> String {
    core_generate_uuid((group_type, group_id), key)
}

/// Get the JSON schema for mutation types.
///
/// Returns a documentation dict describing the structure of each mutation type.
/// Useful for building UI forms or validating mutation payloads.
#[gen_stub_pyfunction]
#[pyfunction]
fn get_mutation_schema(py: Python) -> PyResult<Py<PyAny>> {
    let schema = core_get_schema();
    let schema_str = serde_json::to_string(&schema).map_err(|e| {
        PyErr::new::<pyo3::exceptions::PyValueError, _>(format!(
            "Failed to serialize schema: {}",
            e
        ))
    })?;

    let json_module = py.import("json")?;
    let py_dict = json_module.call_method1("loads", (schema_str,))?;
    Ok(py_dict.unbind())
}

/// Plan a realignment of a graph, with the registered extension mutations.
///
/// Args:
///     graph: The source graph as JSON string
///     request_json: JSON string containing a RealignRequest (`{steps, options}`)
///     collections_json: Optional JSON array of the term lists its collection
///         steps change, each `{id, name, concepts}`
///     ontology_validator: Optional OntologyValidator to check classes and
///         properties against (WASM's and NAPI's `planRealignmentWithOntology`)
///
/// Returns:
///     `{graph, collections, transform}`: the realigned graph, the term lists
///     after the steps (None without collections_json) and the transform for
///     its resources (core's, as on WASM and NAPI)
#[gen_stub_pyfunction]
#[pyfunction]
#[pyo3(signature = (graph, request_json, collections_json=None, ontology_validator=None))]
fn plan_realignment(
    py: Python,
    graph: &str,
    request_json: &str,
    collections_json: Option<&str>,
    ontology_validator: Option<PyOntologyValidator>,
) -> PyResult<Py<PyAny>> {
    let value_error = |e: String| PyErr::new::<pyo3::exceptions::PyValueError, _>(e);
    let graph = CoreStaticGraph::from_json_string(graph).map_err(value_error)?;
    let validator = ontology_validator.map(|v| v.inner);
    let planned = mutation_abi::with_extension_mutations(|registry| {
        alizarin_core::realign::plan_realignment_json(
            &graph,
            request_json,
            collections_json,
            validator,
            Some(registry),
        )
    })
    .and_then(|planned| planned)
    .map_err(value_error)?;
    pythonize::pythonize(py, &planned)
        .map(Bound::unbind)
        .map_err(|e| value_error(e.to_string()))
}

/// Apply a realignment's transform to one resource. Decides nothing: a value
/// the transform doesn't settle is an error.
///
/// Args:
///     resource_json: The resource (or one layer of it) as JSON string
///     transform_json: The transform, from `plan_realignment`, as JSON string
///     context_json: The resource's other tiles, read only, as a JSON array
///         string, when applying to one layer
///
/// Returns:
///     `{resource, report}` (core's, as on WASM and NAPI)
#[gen_stub_pyfunction]
#[pyfunction]
#[pyo3(signature = (resource_json, transform_json, context_json=None))]
fn apply_tile_transform(
    py: Python,
    resource_json: &str,
    transform_json: &str,
    context_json: Option<&str>,
) -> PyResult<Py<PyAny>> {
    let value_error = |e: String| PyErr::new::<pyo3::exceptions::PyValueError, _>(e);
    let done = alizarin_core::realign::apply_tile_transform_from_json(
        resource_json,
        transform_json,
        context_json,
    )
    .map_err(value_error)?;
    pythonize::pythonize(py, &done)
        .map(Bound::unbind)
        .map_err(|e| value_error(e.to_string()))
}

/// The distinct values a realignment's transform doesn't settle for one
/// resource: what to decide before applying it.
///
/// Args:
///     resource_json: The resource as JSON string
///     transform_json: The transform, from `plan_realignment`, as JSON string
///
/// Returns:
///     The values by node id (core's, as on WASM and NAPI)
#[gen_stub_pyfunction]
#[pyfunction]
fn undecided_values(py: Python, resource_json: &str, transform_json: &str) -> PyResult<Py<PyAny>> {
    let value_error = |e: String| PyErr::new::<pyo3::exceptions::PyValueError, _>(e);
    let values = alizarin_core::realign::undecided_values_from_json(resource_json, transform_json)
        .map_err(value_error)?;
    pythonize::pythonize(py, &values)
        .map(Bound::unbind)
        .map_err(|e| value_error(e.to_string()))
}

/// The tiles of a resource whose `parenttile_id` names no tile of it: what
/// every read leaves out (reads don't warn).
///
/// Args:
///     resource_json: The resource as JSON string
///
/// Returns:
///     The orphaned tiles (core's, as on WASM and NAPI)
#[gen_stub_pyfunction]
#[pyfunction]
fn orphaned_tiles(py: Python, resource_json: &str) -> PyResult<Py<PyAny>> {
    let value_error = |e: String| PyErr::new::<pyo3::exceptions::PyValueError, _>(e);
    let tiles = alizarin_core::json_conversion::orphaned_tiles_from_json(resource_json)
        .map_err(value_error)?;
    pythonize::pythonize(py, &tiles)
        .map(Bound::unbind)
        .map_err(|e| value_error(e.to_string()))
}

/// A proposed `Map` table taking values to concepts of a collection, by
/// label. Only a proposal: the caller decides what goes into the rule.
///
/// Args:
///     values_json: The values as a JSON array, as `undecided_values` lists them
///     to_json: The target collection as JSON (`{id, name, concepts}`)
///     language: The language of plain text and of the labels chosen for it
///     from_json: Optional source collection as JSON, whose value ids match
///         by their labels
///
/// Returns:
///     `{table, unmatched, ambiguous}` (core's, as on WASM and NAPI)
#[gen_stub_pyfunction]
#[pyfunction]
#[pyo3(signature = (values_json, to_json, language, from_json=None))]
fn propose_concept_map(
    py: Python,
    values_json: &str,
    to_json: &str,
    language: &str,
    from_json: Option<&str>,
) -> PyResult<Py<PyAny>> {
    let value_error = |e: String| PyErr::new::<pyo3::exceptions::PyValueError, _>(e);
    let proposal = alizarin_core::realign::propose_concept_map_from_json(
        values_json,
        to_json,
        from_json,
        language,
    )
    .map_err(value_error)?;
    pythonize::pythonize(py, &proposal)
        .map(Bound::unbind)
        .map_err(|e| value_error(e.to_string()))
}

/// The id `AddNode` gives a node aliased `alias` in the graph `graph_id`
/// (core's, as on WASM and NAPI).
#[gen_stub_pyfunction]
#[pyfunction]
fn added_node_id(graph_id: &str, alias: &str) -> String {
    alizarin_core::added_node_id(graph_id, alias)
}

/// The id a branch's item gets when the branch is grafted into a graph.
///
/// Args:
///     host_graph_id: The graph grafted into
///     item: `node`, `nodegroup`, `edge`, `card`, `card_x_node_x_widget`,
///         `constraint` or `connecting_edge`
///     branch_item_id: The item's id in the branch
///     attach_node_id: The node the branch is grafted at
///     alias_suffix: The graft's alias suffix, if one was given
///
/// Returns:
///     The id (core's, as on WASM and NAPI)
#[gen_stub_pyfunction]
#[pyfunction]
#[pyo3(signature = (host_graph_id, item, branch_item_id, attach_node_id, alias_suffix=None))]
fn grafted_id(
    host_graph_id: &str,
    item: &str,
    branch_item_id: &str,
    attach_node_id: &str,
    alias_suffix: Option<&str>,
) -> PyResult<String> {
    let item = alizarin_core::GraftedItem::from_name(item)
        .map_err(PyErr::new::<pyo3::exceptions::PyValueError, _>)?;
    Ok(alizarin_core::grafted_id(
        host_graph_id,
        item,
        branch_item_id,
        attach_node_id,
        alias_suffix,
    ))
}

/// What a node is, apart from its name.
///
/// Args:
///     graph: The graph as JSON string
///     node: The node's alias or id
///
/// Returns:
///     Core's `NodeDefinition` as a dict, or None if there is no such node
///     (as on WASM and NAPI)
#[gen_stub_pyfunction]
#[pyfunction]
fn node_definition(py: Python, graph: &str, node: &str) -> PyResult<Py<PyAny>> {
    let value_error = |e: String| PyErr::new::<pyo3::exceptions::PyValueError, _>(e);
    let graph = CoreStaticGraph::from_json_string(graph).map_err(value_error)?;
    let definition = alizarin_core::NodeDefinition::of(&graph, node);
    pythonize::pythonize(py, &definition)
        .map(Bound::unbind)
        .map_err(|e| value_error(e.to_string()))
}

/// The stable fingerprint of a node definition (JSON string, as
/// `node_definition` gives it, serialised). As on WASM and NAPI.
#[gen_stub_pyfunction]
#[pyfunction]
fn node_definition_fingerprint(definition_json: &str) -> PyResult<String> {
    alizarin_core::NodeDefinition::fingerprint_from_json(definition_json)
        .map_err(PyErr::new::<pyo3::exceptions::PyValueError, _>)
}

/// Apply mutations with extension support.
///
/// This version uses the global extension mutation registry to handle
/// Extension mutations. Register handlers with `register_extension_mutation`.
///
/// Args:
///     graph: The source graph as JSON string
///     mutations_json: JSON string containing a MutationRequest
///     ontology_validator: Optional OntologyValidator to check classes and
///         properties against
///
/// Returns:
///     The mutated graph as JSON string
#[gen_stub_pyfunction]
#[pyfunction]
#[pyo3(signature = (graph, mutations_json, ontology_validator=None))]
fn apply_mutations_with_extensions(
    graph: &str,
    mutations_json: &str,
    ontology_validator: Option<PyOntologyValidator>,
) -> PyResult<String> {
    // Parse graph from JSON
    let graph = CoreStaticGraph::from_json_string(graph)
        .map_err(PyErr::new::<pyo3::exceptions::PyValueError, _>)?;

    // Apply mutations with the registered extensions (core's registry, as
    // NAPI's), checked against the validator if one is given (WASM's and
    // NAPI's `applyMutationsWithOntology`)
    let mutated = mutation_abi::apply_mutations_validated_with_registered_extensions(
        &graph,
        mutations_json,
        ontology_validator.map(|v| v.inner),
    )
    .map_err(PyErr::new::<pyo3::exceptions::PyValueError, _>)?;

    // Serialize result
    serde_json::to_string(&mutated).map_err(|e| {
        PyErr::new::<pyo3::exceptions::PyValueError, _>(format!(
            "Failed to serialize mutated graph: {}",
            e
        ))
    })
}

/// Register an extension mutation handler: a Python function, or an
/// extension's native handler as a capsule over its `MutationHandlerInfo`
/// (as NAPI's `registerExtensionMutation` takes its pointer).
///
/// The handler function should have the signature:
///     def handler(graph_json: str, params_json: str) -> str:
///         # Modify graph based on params
///         # Return mutated graph as JSON string
///
/// Args:
///     name: The mutation name (e.g., "clm.reference_change_collection"); a
///         capsule's must be the name it carries
///     handler: Python function to handle the mutation, or a capsule
///     conformance: Conformance level ("AlwaysConformant", "BranchConformant",
///         "ModelConformant"); a capsule carries its own
///
/// Example:
///     def my_handler(graph_json: str, params_json: str) -> str:
///         import json
///         graph = json.loads(graph_json)
///         params = json.loads(params_json)
///         # Modify graph...
///         return json.dumps(graph)
///
///     register_extension_mutation("my.custom_mutation", my_handler, "AlwaysConformant")
#[gen_stub_pyfunction]
#[pyfunction]
#[pyo3(signature = (name, handler, conformance="AlwaysConformant"))]
fn register_extension_mutation(
    py: Python,
    name: &str,
    handler: Py<PyAny>,
    conformance: &str,
) -> PyResult<()> {
    if let Ok(capsule) = handler.cast_bound::<PyCapsule>(py) {
        let ptr =
            crate::capsule_pointer(capsule)? as *const alizarin_extension_api::MutationHandlerInfo;
        // SAFETY: ptr comes from the capsule, set by the extension
        // over its static MutationHandlerInfo; core checks the ABI
        // fingerprint before reading anything else.
        let registered = unsafe { mutation_abi::register_mutation_handler_from_ptr(ptr) }
            .map_err(runtime_error)?;
        if registered != name {
            mutation_abi::unregister_extension_mutation(&registered);
            return Err(PyErr::new::<pyo3::exceptions::PyValueError, _>(format!(
                "the capsule's mutation is {registered}, not {name}"
            )));
        }
        return Ok(());
    }

    // Parse conformance level
    let conformance_level = match conformance {
        "AlwaysConformant" => MutationConformance::AlwaysConformant,
        "BranchConformant" => MutationConformance::BranchConformant,
        "ModelConformant" => MutationConformance::ModelConformant,
        "NonConformant" => MutationConformance::NonConformant,
        _ => {
            return Err(PyErr::new::<pyo3::exceptions::PyValueError, _>(format!(
                "Invalid conformance level: {}",
                conformance
            )))
        }
    };

    // Verify handler is callable
    if !handler.bind(py).is_callable() {
        return Err(PyErr::new::<pyo3::exceptions::PyTypeError, _>(
            "Handler must be callable",
        ));
    }

    // Create handler
    let py_handler = PyExtensionHandler {
        name: name.to_string(),
        apply_fn: handler,
        conformance: conformance_level,
    };

    mutation_abi::register_extension_mutation(name, Arc::new(py_handler));
    Ok(())
}

/// Unregister an extension mutation handler; whether there was one.
#[gen_stub_pyfunction]
#[pyfunction]
fn unregister_extension_mutation(name: &str) -> bool {
    mutation_abi::unregister_extension_mutation(name)
}

/// Check if an extension mutation handler is registered.
///
/// Args:
///     name: The mutation name to check
///
/// Returns:
///     True if the handler is registered
#[gen_stub_pyfunction]
#[pyfunction]
fn has_extension_mutation(name: &str) -> PyResult<bool> {
    Ok(mutation_abi::has_extension_mutation(name))
}

/// List all registered extension mutation names.
///
/// Returns:
///     List of registered mutation names, sorted
#[gen_stub_pyfunction]
#[pyfunction]
fn get_registered_extension_mutations() -> PyResult<Vec<String>> {
    Ok(mutation_abi::registered_extension_mutations())
}

/// Apply mutations that may create a new graph.
///
/// If graph is None, the first mutation must be CreateGraph which creates
/// a new graph from scratch. Remaining mutations are applied to the new graph.
///
/// If graph is provided, the first mutation must NOT be CreateGraph,
/// and all mutations are applied to the existing graph.
///
/// Args:
///     mutations_json: JSON string containing a MutationRequest
///     graph: Optional existing graph as JSON string
///
/// Returns:
///     The resulting graph as JSON string
#[gen_stub_pyfunction]
#[pyfunction]
#[pyo3(signature = (mutations_json, graph=None))]
fn apply_mutations_create(mutations_json: &str, graph: Option<&str>) -> PyResult<String> {
    // Parse existing graph if provided
    let existing_graph = match graph {
        Some(json) => {
            let graph = CoreStaticGraph::from_json_string(json)
                .map_err(PyErr::new::<pyo3::exceptions::PyValueError, _>)?;
            Some(graph)
        }
        None => None,
    };

    // Apply mutations
    let result = core_apply_mutations_create(mutations_json, existing_graph.as_ref())
        .map_err(PyErr::new::<pyo3::exceptions::PyValueError, _>)?;

    // Serialize result
    serde_json::to_string(&result).map_err(|e| {
        PyErr::new::<pyo3::exceptions::PyValueError, _>(format!(
            "Failed to serialize result graph: {}",
            e
        ))
    })
}

/// Build a graph from scratch using instruction-based format.
///
/// Instructions use a CSV-friendly triple format (action, subject, object)
/// with additional params. The first instruction must be `create_model` or
/// `create_branch`.
///
/// Branches referenced by graph ID in `add_subgraph` instructions are looked
/// up from the global registry (see `register_graph`).
///
/// Args:
///     instructions_json: JSON string containing instructions and options
///
/// Example:
/// ```json
/// {
///   "instructions": [
///     {"action": "create_model", "subject": "person", "object": "", "params": {"name": "Person", "ontology_class": "E21_Person"}},
///     {"action": "add_node", "subject": "person", "object": "name", "params": {"datatype": "string", "name": "Name"}}
///   ],
///   "options": {"autocreate_card": true, "autocreate_widget": true}
/// }
/// ```
///
/// Returns:
///     The built graph as JSON string
#[gen_stub_pyfunction]
#[pyfunction]
fn build_graph_from_instructions(instructions_json: &str) -> PyResult<String> {
    let graph = core_build_from_instructions(instructions_json)
        .map_err(PyErr::new::<pyo3::exceptions::PyValueError, _>)?;

    serde_json::to_string(&graph).map_err(|e| {
        PyErr::new::<pyo3::exceptions::PyValueError, _>(format!(
            "Failed to serialize built graph: {}",
            e
        ))
    })
}

/// Build or mutate a graph from CSV instructions.
///
/// Parses CSV text with columns `action`, `subject`, `object`, and `params.*`.
/// The first row must be `create_model`, `create_branch`, or `load_graph`.
///
/// Use `load_graph` with the graph ID as `subject` to load a registered graph
/// and apply subsequent instructions to it. Branches referenced by graph ID
/// in `add_subgraph` instructions are also looked up from the registry.
///
/// Unrecognized actions are treated as extension mutations and dispatched to
/// handlers registered via `register_extension_mutation`.
///
/// Args:
///     csv_text: CSV string with header row and instruction rows
///     autocreate_card: Whether to auto-create cards for nodegroups (default True)
///     autocreate_widget: Whether to auto-create widgets for nodes (default True)
///     ontology_validator: Optional OntologyValidator for class/property validation
///     skip_publication: Leave the graph without a publication stamp (default False)
///     strict_ontology: With a validator, refuse a link with no property or an
///         end with no class, rather than skip it (default False; the
///         `strict_ontology` option on WASM and NAPI)
///     alias_clash: What a graft does when an alias is taken: "rename" (to
///         the next free `_n1`, the default) or "refuse" (the
///         `alias_clash` option on WASM and NAPI)
///
/// Returns:
///     The built graph as JSON string
#[gen_stub_pyfunction]
#[pyfunction]
#[pyo3(signature = (csv_text, autocreate_card=true, autocreate_widget=true, ontology_validator=None, skip_publication=false, strict_ontology=false, alias_clash="rename"))]
#[allow(clippy::too_many_arguments)]
fn build_graph_from_csv(
    csv_text: &str,
    autocreate_card: bool,
    autocreate_widget: bool,
    ontology_validator: Option<PyOntologyValidator>,
    skip_publication: bool,
    strict_ontology: bool,
    alias_clash: &str,
) -> PyResult<String> {
    let alias_clash =
        serde_json::from_value(serde_json::Value::from(alias_clash)).map_err(|e| {
            PyErr::new::<pyo3::exceptions::PyValueError, _>(format!("alias_clash: {e}"))
        })?;
    let options = MutatorOptions {
        autocreate_card,
        autocreate_widget,
        ontology_validator: ontology_validator.map(|v| v.inner),
        strict_ontology,
        alias_clash,
        skip_publication,
        ..MutatorOptions::default()
    };

    // Core's, with the registered extension mutations, as on WASM and NAPI.
    let graph = mutation_abi::build_graph_from_csv_with_registered_extensions(csv_text, options)
        .map_err(PyErr::new::<pyo3::exceptions::PyValueError, _>)?;

    serde_json::to_string(&graph).map_err(|e| {
        PyErr::new::<pyo3::exceptions::PyValueError, _>(format!(
            "Failed to serialize built graph: {}",
            e
        ))
    })
}

/// Python wrapper for OntologyValidator
#[gen_stub_pyclass]
#[pyclass(name = "OntologyValidator", from_py_object)]
#[derive(Clone)]
pub struct PyOntologyValidator {
    /// Shared with each build it's given to (and each clone of this): a
    /// clone copies the pointer, not the ontology
    inner: std::sync::Arc<OntologyValidator>,
}

impl PyOntologyValidator {
    pub fn from_inner(validator: OntologyValidator) -> Self {
        Self {
            inner: std::sync::Arc::new(validator),
        }
    }
}

#[gen_stub_pymethods]
#[pymethods]
impl PyOntologyValidator {
    /// Load an ontology validator from one or more RDFS/XML file paths.
    ///
    /// Args:
    ///     file_paths: List of paths to RDFS/XML ontology files.
    ///                 The base ontology should be first, extensions after.
    ///
    /// Returns:
    ///     An OntologyValidator instance
    #[new]
    fn new(file_paths: Vec<String>) -> PyResult<Self> {
        let contents: Vec<String> = file_paths
            .iter()
            .map(|p| {
                std::fs::read_to_string(p).map_err(|e| {
                    PyErr::new::<pyo3::exceptions::PyIOError, _>(format!("{}: {}", p, e))
                })
            })
            .collect::<PyResult<Vec<String>>>()?;

        let refs: Vec<&str> = contents.iter().map(|s| s.as_str()).collect();
        let validator = OntologyValidator::from_rdfs_xml(&refs)
            .map_err(|e| PyErr::new::<pyo3::exceptions::PyValueError, _>(format!("{}", e)))?;

        Ok(Self::from_inner(validator))
    }

    /// Check if a class URI is known in the loaded ontology.
    fn is_valid_class(&self, class_uri: &str) -> bool {
        self.inner.is_valid_class(class_uri)
    }

    /// Validate that a property is valid between domain and range classes.
    ///
    /// Raises ValueError if the edge is invalid.
    fn validate_edge(&self, domain_class: &str, property: &str, range_class: &str) -> PyResult<()> {
        self.inner
            .validate_edge(domain_class, property, range_class)
            .map_err(|e| PyErr::new::<pyo3::exceptions::PyValueError, _>(format!("{}", e)))
    }

    /// Number of known classes
    #[getter]
    fn class_count(&self) -> usize {
        self.inner.class_count()
    }
}

/// Build a graph and collections from the 3-CSV model format.
///
/// Parses graph.csv, nodes.csv, and collections.csv, validates them,
/// and builds the graph via the standard mutation pipeline.
///
/// Args:
///     graph_csv: Contents of graph.csv
///     nodes_csv: Contents of nodes.csv
///     collections_csv: Contents of collections.csv, or None
///     rdm_namespace: RDM namespace string (UUID or URL) for deterministic ID generation
///     autocreate_card: Whether to auto-create cards for nodegroups (default True)
///     autocreate_widget: Whether to auto-create widgets for nodes (default True)
///
/// Returns:
///     JSON string containing { "graph": <graph>, "collections": [<collection>, ...] }
#[gen_stub_pyfunction]
#[pyfunction]
#[pyo3(signature = (graph_csv, nodes_csv, collections_csv, rdm_namespace, autocreate_card=true, autocreate_widget=true))]
fn build_graph_from_model_csvs(
    graph_csv: &str,
    nodes_csv: &str,
    collections_csv: Option<&str>,
    rdm_namespace: &str,
    autocreate_card: bool,
    autocreate_widget: bool,
) -> PyResult<String> {
    use alizarin_core::csv_model_loader;

    let options = MutatorOptions {
        autocreate_card,
        autocreate_widget,
        ..MutatorOptions::default()
    };

    let result: alizarin_core::GraphFromCsvs = csv_model_loader::build_graph_from_model_csvs(
        graph_csv,
        nodes_csv,
        collections_csv,
        rdm_namespace,
        options,
    )
    .map_err(|e| PyErr::new::<pyo3::exceptions::PyValueError, _>(format!("{}", e)))?
    .into();

    // Through a Value, so keys are sorted, as the other bindings give them
    // (the collections' maps would otherwise come out in hash order).
    serde_json::to_value(&result)
        .and_then(|value| serde_json::to_string(&value))
        .map_err(|e| {
            PyErr::new::<pyo3::exceptions::PyValueError, _>(format!(
                "Failed to serialize result: {}",
                e
            ))
        })
}

/// Validate 3-CSV model files without building.
///
/// Args:
///     graph_csv: Contents of graph.csv
///     nodes_csv: Contents of nodes.csv
///     collections_csv: Contents of collections.csv (optional)
///
/// Returns:
///     JSON string containing array of { level, file, line, message } diagnostics
#[gen_stub_pyfunction]
#[pyfunction]
#[pyo3(signature = (graph_csv, nodes_csv, collections_csv=None))]
fn validate_model_csvs(
    graph_csv: &str,
    nodes_csv: &str,
    collections_csv: Option<&str>,
) -> PyResult<String> {
    use alizarin_core::csv_model_loader;

    let diagnostics =
        csv_model_loader::validate_model_csvs_from_strings(graph_csv, nodes_csv, collections_csv);

    serde_json::to_string(&diagnostics).map_err(|e| {
        PyErr::new::<pyo3::exceptions::PyValueError, _>(format!(
            "Failed to serialize diagnostics: {}",
            e
        ))
    })
}

/// Build resource instances from a business data CSV.
///
/// Resolves node aliases to UUIDs from the graph, concept labels to UUIDs
/// from the collections. Resource ids are deterministic; so are tile ids for
/// single-valued nodegroups, and for multi-valued ones when uuid_namespace is given.
///
/// Args:
///     csv_data: The CSV string with ResourceID as first column, node aliases as remaining columns
///     graph_json: JSON string of the built StaticGraph
///     collections_json: JSON string of the built collections array
///     default_language: Default language code (default "en")
///     strict_concepts: Whether to error on unresolved concept labels (default true)
///     uuid_namespace: Layer namespace (a UUID). Given, multi-valued tile ids are
///         derived and reproducible, and each layer must use its own; omitted,
///         they are random.
///
/// Returns:
///     JSON string: { "business_data": { "resources": [...] }, "warnings": [...] }
///     (the load's warnings; an error raises ValueError with every diagnostic)
#[gen_stub_pyfunction]
#[pyfunction]
#[pyo3(signature = (csv_data, graph_json, collections_json, default_language="en", strict_concepts=true, uuid_namespace=None))]
fn build_resources_from_business_csv(
    csv_data: &str,
    graph_json: &str,
    collections_json: &str,
    default_language: &str,
    strict_concepts: bool,
    uuid_namespace: Option<String>,
) -> PyResult<String> {
    use alizarin_core::csv_business_data_loader;

    let options = csv_business_data_loader::BusinessDataCsvOptions {
        default_language: default_language.to_string(),
        strict_concepts,
        uuid_namespace,
    };
    // Core's, as WASM and NAPI: extension types through the registry.
    let registry = crate::build_extension_registry();
    let wrapped = csv_business_data_loader::business_data_from_csv_json(
        csv_data,
        graph_json,
        collections_json,
        options,
        Some(&registry),
    )
    .map_err(PyErr::new::<pyo3::exceptions::PyValueError, _>)?;
    // Through a Value, so keys are sorted, as the other bindings give them.
    serde_json::to_value(&wrapped)
        .and_then(|value| serde_json::to_string(&value))
        .map_err(|e| {
            PyErr::new::<pyo3::exceptions::PyValueError, _>(format!(
                "Failed to serialize result: {}",
                e
            ))
        })
}

/// Register graph mutator functions with the Python module
pub fn register_module(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(apply_mutations_from_json, m)?)?;
    m.add_function(wrap_pyfunction!(apply_mutations_create, m)?)?;
    m.add_function(wrap_pyfunction!(apply_mutations_with_extensions, m)?)?;
    m.add_function(wrap_pyfunction!(plan_realignment, m)?)?;
    m.add_function(wrap_pyfunction!(apply_tile_transform, m)?)?;
    m.add_function(wrap_pyfunction!(undecided_values, m)?)?;
    m.add_function(wrap_pyfunction!(propose_concept_map, m)?)?;
    m.add_function(wrap_pyfunction!(orphaned_tiles, m)?)?;
    m.add_function(wrap_pyfunction!(added_node_id, m)?)?;
    m.add_function(wrap_pyfunction!(grafted_id, m)?)?;
    m.add_function(wrap_pyfunction!(node_definition, m)?)?;
    m.add_function(wrap_pyfunction!(node_definition_fingerprint, m)?)?;
    m.add_function(wrap_pyfunction!(register_extension_mutation, m)?)?;
    m.add_function(wrap_pyfunction!(unregister_extension_mutation, m)?)?;
    m.add_function(wrap_pyfunction!(has_extension_mutation, m)?)?;
    m.add_function(wrap_pyfunction!(get_registered_extension_mutations, m)?)?;
    m.add_function(wrap_pyfunction!(generate_uuid_v5, m)?)?;
    m.add_function(wrap_pyfunction!(get_mutation_schema, m)?)?;
    m.add_function(wrap_pyfunction!(build_graph_from_instructions, m)?)?;
    m.add_function(wrap_pyfunction!(build_graph_from_csv, m)?)?;
    m.add_function(wrap_pyfunction!(build_graph_from_model_csvs, m)?)?;
    m.add_function(wrap_pyfunction!(validate_model_csvs, m)?)?;
    m.add_function(wrap_pyfunction!(build_resources_from_business_csv, m)?)?;
    m.add_class::<PyOntologyValidator>()?;
    Ok(())
}
