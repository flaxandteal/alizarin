/// Python bindings for Alizarin
///
/// This provides Python bindings for:
/// - Tree conversion (tiles ↔ JSON)
/// - Resource instance wrapper with three-layer caching
/// - Resource model wrapper with pruning
/// - Graph management utilities
/// - Extension type handler registration
/// - Node configuration management for type coercion
use pyo3::prelude::*;
use pyo3_stub_gen::derive::*;

mod graph_mutator_py;
mod instance_wrapper_py;
mod node_config_py;
mod pseudo_value_py;
mod python_json;
mod rdm_cache_py;
mod skos_py;
mod type_coercion_py;
use pyo3::types::PyCapsule;
use pyo3::IntoPyObjectExt;
use std::collections::BTreeMap;
use std::ffi::c_void;
use std::sync::Arc;

/// The pointer an extension's capsule carries. Each extension names its own
/// capsules, so the name is read from the capsule and checked against itself,
/// as pyo3 0.21's `pointer()` did; a null or invalid capsule is an error.
pub(crate) fn capsule_pointer(capsule: &Bound<'_, PyCapsule>) -> PyResult<*mut c_void> {
    // SAFETY: the name is read and used at once, with no Python code run in
    // between to change it; the extensions' names are 'static.
    let name = capsule.name()?.map(|name| unsafe { name.as_cstr() });
    Ok(capsule.pointer_checked(name)?.as_ptr())
}

use alizarin_extension_api::TypeHandlerInfo;

// Shared extension-handler machinery lives in alizarin-core (extension_abi);
// Python is a thin PyCapsule front-end over it.
use alizarin_core::ExtensionTypeRegistry;

/// Build a fresh extension registry from the C-ABI handlers registered in core.
fn build_extension_registry() -> ExtensionTypeRegistry {
    alizarin_core::build_extension_registry_from_registered()
}

/// Get the list of registered extension handler datatypes.
#[gen_stub_pyfunction]
#[pyfunction]
fn get_registered_extension_handlers() -> Vec<String> {
    alizarin_core::registered_handler_types()
}

/// Register a type handler from a PyCapsule wrapping a `*const TypeHandlerInfo`.
///
/// Delegates to core's shared C-ABI registration (ABI handshake, store, and
/// global-registry install). Called once at import time by an extension.
#[gen_stub_pyfunction]
#[pyfunction]
fn register_extension_handler(
    #[gen_stub(override_type(type_repr = "typing.Any", imports = ("typing")))] capsule: &Bound<
        '_,
        PyCapsule,
    >,
) -> PyResult<()> {
    let ptr = capsule_pointer(capsule)? as *const TypeHandlerInfo;
    // SAFETY: ptr comes from the capsule, set by the extension when it
    // created the capsule; the TypeHandlerInfo and its buffers/fn-pointers are
    // owned by the capsule and valid for its lifetime. core verifies the ABI
    // fingerprint before reading any field or calling any function.
    let type_name = unsafe { alizarin_core::register_handler_from_ptr(ptr) }
        .map_err(PyErr::new::<pyo3::exceptions::PyRuntimeError, _>)?;
    println!("Registered type handler for: {}", type_name);
    Ok(())
}

/// Register an extension's derive provider from a PyCapsule wrapping a
/// `*const DeriveProviderInfo`, under the provider id it carries, which is
/// returned. As NAPI's `registerDeriveProvider` (a pointer) and WASM's (JS
/// callbacks).
#[gen_stub_pyfunction]
#[pyfunction]
fn register_derive_provider(
    #[gen_stub(override_type(type_repr = "typing.Any", imports = ("typing")))] capsule: &Bound<
        '_,
        PyCapsule,
    >,
) -> PyResult<String> {
    let ptr = capsule_pointer(capsule)? as *const alizarin_extension_api::DeriveProviderInfo;
    // SAFETY: ptr comes from the capsule, set by the extension when
    // it created the capsule over its static DeriveProviderInfo; core checks
    // the ABI fingerprint before reading anything else.
    unsafe { alizarin_core::derive_abi::register_derive_provider_from_ptr(ptr) }
        .map_err(PyErr::new::<pyo3::exceptions::PyRuntimeError, _>)
}

/// Whether a derive provider is registered under `provider_id`. As on NAPI
/// and WASM.
#[gen_stub_pyfunction]
#[pyfunction]
fn has_derive_provider(provider_id: &str) -> bool {
    alizarin_core::get_global_functions_registry()
        .derive(provider_id)
        .is_some()
}

/// Check if a type handler is registered
#[gen_stub_pyfunction]
#[pyfunction]
fn has_extension_handler(datatype: &str) -> bool {
    alizarin_core::has_registered_handler(datatype)
}

/// Coerce a value (JSON) using a registered extension handler, `config` its
/// node's config (JSON) or None
///
/// Returns {"tileData", "displayValue", "warnings"} (core's, as NAPI's
/// extensionCoerce), or None if no handler can coerce; raises if it fails.
#[gen_stub_pyfunction]
#[pyfunction]
#[pyo3(name = "extension_coerce", signature = (datatype, value, config=None))]
fn coerce_with_extension(
    py: Python,
    datatype: &str,
    value: &str,
    config: Option<&str>,
) -> PyResult<Py<PyAny>> {
    let registry = build_extension_registry();

    let value: serde_json::Value = serde_json::from_str(value).map_err(|e| {
        PyErr::new::<pyo3::exceptions::PyValueError, _>(format!("Invalid JSON: {}", e))
    })?;

    let config: Option<serde_json::Value> = config
        .filter(|s| *s != "null")
        .map(serde_json::from_str)
        .transpose()
        .map_err(|e| {
            PyErr::new::<pyo3::exceptions::PyValueError, _>(format!("Invalid config JSON: {}", e))
        })?;

    let result = registry
        .coerce_output(datatype, &value, config.as_ref())
        .map_err(|e| PyErr::new::<pyo3::exceptions::PyValueError, _>(e.to_string()))?;
    pythonize::pythonize(py, &result)
        .map(Bound::unbind)
        .map_err(|e| PyErr::new::<pyo3::exceptions::PyValueError, _>(e.to_string()))
}

/// Check if a type handler has display rendering support
#[gen_stub_pyfunction]
#[pyfunction]
fn has_display_renderer(datatype: &str) -> bool {
    build_extension_registry().has_display_renderer(datatype)
}

/// Unregister the extension handler for `datatype`, as on WASM and NAPI.
/// Whether there was one to remove.
#[gen_stub_pyfunction]
#[pyfunction]
fn unregister_extension_handler(datatype: &str) -> bool {
    alizarin_core::unregister_handler(datatype)
}

/// Render tile data (JSON) to a display string using a registered extension
/// handler, given the node's `config` (JSON) if its display depends on it
///
/// Returns the display string, or None if no handler renders it (as WASM's
/// and NAPI's extensionRenderDisplay); raises if the handler fails.
#[gen_stub_pyfunction]
#[pyfunction]
#[pyo3(name = "extension_render_display", signature = (datatype, tile_data, language, config=None))]
fn render_display_with_extension(
    datatype: &str,
    tile_data: &str,
    language: &str,
    config: Option<&str>,
) -> PyResult<Option<String>> {
    let parse = |json: &str| {
        serde_json::from_str::<serde_json::Value>(json).map_err(|e| {
            PyErr::new::<pyo3::exceptions::PyValueError, _>(format!("Invalid JSON: {}", e))
        })
    };
    let tile_data = parse(tile_data)?;
    let config = config.map(parse).transpose()?;
    build_extension_registry()
        .render_display_with_config(datatype, &tile_data, language, config.as_ref())
        .map_err(|e| PyErr::new::<pyo3::exceptions::PyValueError, _>(e.to_string()))
}

/// Resolve the RDM markers in tile data (JSON) using a registered extension
/// handler, given the node's `config` (JSON; where a bare id's collection is),
/// if any
///
/// Returns the tile data with its markers resolved, or unchanged if no
/// handler resolves them (as WASM's and NAPI's extensionResolveMarkers).
#[gen_stub_pyfunction]
#[pyfunction]
#[pyo3(signature = (datatype, tile_data, language, config=None))]
fn extension_resolve_markers(
    py: Python,
    datatype: &str,
    tile_data: &str,
    language: &str,
    config: Option<&str>,
) -> PyResult<Py<PyAny>> {
    let parse = |json: &str| {
        serde_json::from_str::<serde_json::Value>(json).map_err(|e| {
            PyErr::new::<pyo3::exceptions::PyValueError, _>(format!("Invalid JSON: {}", e))
        })
    };
    let tile_data = parse(tile_data)?;
    let config = config.map(parse).transpose()?;
    let concepts = alizarin_core::ConceptSources::new(None, None);
    let resolved = build_extension_registry()
        .resolve_markers(datatype, &tile_data, language, config.as_ref(), &concepts)
        .map_err(|e| PyErr::new::<pyo3::exceptions::PyValueError, _>(e.to_string()))?;
    pythonize::pythonize(py, resolved.as_ref().unwrap_or(&tile_data))
        .map(Bound::unbind)
        .map_err(|e| PyErr::new::<pyo3::exceptions::PyValueError, _>(e.to_string()))
}

// Import core types and functions directly (no WASM dependency needed)
use alizarin_core::{
    // Graph model access
    GraphModelAccess,
    StaticGraph as AlizarinCoreStaticGraph,
    StaticNode,
    StaticNodegroup,
    StaticResource as AlizarinStaticResource,
    // Resource registry for relationship resolution
    StaticResourceRegistry as CoreStaticResourceRegistry,
    StaticResourceSummary as CoreStaticResourceSummary,
};

/// Helper to get a graph, plain or layered, from the registry
fn get_registered_graph(graph_id: &str) -> PyResult<alizarin_core::RegisteredGraph> {
    alizarin_core::get_graph(graph_id).ok_or_else(|| {
        PyErr::new::<pyo3::exceptions::PyKeyError, _>(format!(
            "Graph '{}' not registered. Call register_graph() first.",
            graph_id
        ))
    })
}

/// A registered plain graph, for `what` only one concrete graph can do: a
/// KeyError if none is registered, a ValueError if it is layered.
fn get_registered_static_graph(
    graph_id: &str,
    what: &str,
) -> PyResult<std::sync::Arc<AlizarinCoreStaticGraph>> {
    get_registered_graph(graph_id)?
        .require_static(what)
        .cloned()
        .map_err(PyErr::new::<pyo3::exceptions::PyValueError, _>)
}

/// Convert tiled resource to nested JSON tree
///
/// Args:
///     resource_json: Resource as JSON string: StaticResource, or flat
///         `{resourceinstanceid, graph_id, tiles}` (see core's `resource_for_tree`).
///         Its graph must be registered.
///
/// Returns:
///     Nested dict structure representing the resource tree with resourceinstanceid and graph_id
#[gen_stub_pyfunction]
#[pyfunction]
#[pyo3(name = "tiles_to_tree", signature = (resource_json))]
fn tiles_to_json_tree(py: Python, resource_json: String) -> PyResult<Py<PyAny>> {
    let result = alizarin_core::tiles_to_tree_from_json_registered(&resource_json)
        .map_err(PyErr::new::<pyo3::exceptions::PyValueError, _>)?;
    pythonize::pythonize(py, &result)
        .map(Bound::unbind)
        .map_err(|e| {
            PyErr::new::<pyo3::exceptions::PyValueError, _>(format!(
                "Failed to convert result to Python: {}",
                e
            ))
        })
}

/// Build a tree from pre-extracted tiles (no resource wrapper needed).
///
/// Thin shim around `alizarin_core::build_tree_from_tiles` — all logic
/// lives in core so NAPI/WASM consumers get the same function for free.
///
/// Args:
///     tiles_json: JSON array of tile objects
///     resource_id: Resource instance ID
///     graph_id: Must be registered via register_graph()
///
/// Returns:
///     Nested dict structure representing the resource tree
#[gen_stub_pyfunction]
#[pyfunction]
#[pyo3(signature = (tiles_json, resource_id, graph_id))]
fn build_tree_from_tiles(
    py: Python,
    tiles_json: String,
    resource_id: String,
    graph_id: String,
) -> PyResult<Py<PyAny>> {
    let result = alizarin_core::build_tree_from_tiles(&tiles_json, &resource_id, &graph_id)
        .map_err(PyErr::new::<pyo3::exceptions::PyValueError, _>)?;

    pythonize::pythonize(py, &result)
        .map(Bound::unbind)
        .map_err(|e| {
            PyErr::new::<pyo3::exceptions::PyValueError, _>(format!(
                "Failed to convert result to Python: {}",
                e
            ))
        })
}

/// Convert tiles to a card-structured tree.
///
/// Groups data by the card/widget hierarchy (UI structure) rather than by
/// node edges (data structure). Each card contains its widgets' values and
/// nested child cards.
///
/// Args:
///     resource_json: Resource JSON string (same format as tiles_to_json_tree)
///
/// Returns:
///     Card-structured dict with widgets and nested cards
#[gen_stub_pyfunction]
#[pyfunction]
#[pyo3(name = "cards_to_tree", signature = (resource_json))]
fn cards_to_json_tree(py: Python, resource_json: String) -> PyResult<Py<PyAny>> {
    let result = alizarin_core::cards_to_tree_from_json_registered(&resource_json)
        .map_err(PyErr::new::<pyo3::exceptions::PyValueError, _>)?;
    pythonize::pythonize(py, &result)
        .map(Bound::unbind)
        .map_err(|e| {
            PyErr::new::<pyo3::exceptions::PyValueError, _>(format!(
                "Failed to convert result to Python: {}",
                e
            ))
        })
}

/// Parse an optional JSON string argument (`what` names it in the error).
fn parse_json_arg(json: Option<String>, what: &str) -> PyResult<Option<serde_json::Value>> {
    json.map(|s| serde_json::from_str(&s))
        .transpose()
        .map_err(|e| {
            PyErr::new::<pyo3::exceptions::PyValueError, _>(format!("Failed to parse {what}: {e}"))
        })
}

/// Convert nested JSON tree to tiled resource, against registered graph
/// `graph_id`, as WASM's and NAPI's `treeToTiles` (same arguments and
/// defaults)
///
/// Args:
///     tree_json: Nested JSON tree as string
///     graph_id: Graph ID (must be registered via register_graph first)
///     resource_id: The resource's id, when the tree has none
///     id_key: Key for a deterministic UUID v5 resourceinstanceid, when the
///         tree has none
///     from_camel: If True, convert keys from camelCase to snake_case
///     strict: If True, raise an error for any validation failures or unparseable data
///     random_ids: If True, random ids rather than deterministic ones
///     scopes: JSON string set as the resource's scopes
///     tile_namespace: A UUID: cardinality-n tile ids are derived so the same
///         tree yields the same ids; each layer must use its own. Without it
///         they stay random.
///
/// Returns:
///     {"business_data": {"resources": [...]}}
///
/// Concept values resolve in their node's collection against the global RDM
/// cache; an RDM cache's own `tree_to_tiles` uses that cache first.
#[gen_stub_pyfunction]
#[pyfunction]
#[allow(clippy::too_many_arguments)]
#[pyo3(name = "tree_to_tiles", signature = (
    tree_json, graph_id, resource_id=None, id_key=None,
    from_camel=alizarin_core::conversion_defaults::FROM_CAMEL,
    strict=alizarin_core::conversion_defaults::STRICT,
    random_ids=alizarin_core::conversion_defaults::RANDOM_IDS,
    scopes=None, tile_namespace=None,
))]
fn json_tree_to_tiles(
    py: Python,
    tree_json: String,
    graph_id: String,
    resource_id: Option<String>,
    id_key: Option<String>,
    from_camel: bool,
    strict: bool,
    random_ids: bool,
    scopes: Option<String>,
    tile_namespace: Option<String>,
) -> PyResult<Py<PyAny>> {
    tree_to_tiles_against(
        py,
        None,
        &tree_json,
        &graph_id,
        resource_id,
        id_key,
        from_camel,
        strict,
        random_ids,
        scopes,
        tile_namespace,
    )
}

/// [`json_tree_to_tiles`] against `cache` first (None: the global cache).
#[allow(clippy::too_many_arguments)]
pub(crate) fn tree_to_tiles_against(
    py: Python,
    cache: Option<&alizarin_core::rdm_cache::RdmCache>,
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
    let scopes = parse_json_arg(scopes, "scopes")?;
    let opts = alizarin_core::TreeToTilesOptions {
        resource_id: resource_id.as_deref(),
        id_key: id_key.as_deref(),
        from_camel,
        strict,
        random_ids,
        scopes: scopes.as_ref(),
        tile_namespace: tile_namespace.as_deref(),
    };
    let ext_registry = build_extension_registry();
    let output = alizarin_core::tree_to_tiles_registered(
        tree_json,
        graph_id,
        &opts,
        Some(&ext_registry),
        cache,
    )
    .map_err(PyErr::new::<pyo3::exceptions::PyValueError, _>)?;
    pythonize::pythonize(py, &output)
        .map(Bound::unbind)
        .map_err(|e| {
            PyErr::new::<pyo3::exceptions::PyValueError, _>(format!(
                "Failed to convert result to Python: {}",
                e
            ))
        })
}

/// Batch convert multiple JSON trees to tiles in parallel.
///
/// Applies registered extension handlers (e.g. CLM "reference" type) by default.
/// Set `skip_extensions=True` to bypass extension coercion for a minor performance gain
/// when your graph has no extension-type nodes.
///
/// Args:
///     trees_json: Array of trees as JSON string
///     graph_id: Graph ID (must be registered via register_graph first)
///     id_keys: Optional list of keys for deterministic UUID generation
///     from_camel: If True, convert keys from camelCase to snake_case
///     strict: If True, fail on first error (including extension coercion errors)
///     random_ids: If True, generate random UUIDs instead of slug-based IDs
///     resolve_markers: If True, resolve extension markers (e.g. label→UUID) via RDM cache
///     scopes: Optional JSON string to set as scopes on all resources
///     skip_extensions: If True, skip extension coercion (unknown datatypes will error in strict mode)
///     tile_namespace: Optional layer namespace (a UUID) for derived cardinality-n
///         tile ids; each layer must use its own. Without it they stay random.
///
/// The order and defaults are WASM's and NAPI's `batchTreesToTiles`'; an RDM
/// cache's own `batch_trees_to_tiles` resolves concept values against that
/// cache first.
///
/// Returns:
///     BusinessDataWrapper format: {business_data: {resources: [...]}, errors: [...], error_count: int}
#[gen_stub_pyfunction]
#[pyfunction]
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
    py: Python,
    trees_json: String,
    graph_id: String,
    id_keys: Option<Vec<String>>,
    from_camel: bool,
    strict: bool,
    random_ids: bool,
    resolve_markers: bool,
    scopes: Option<String>,
    skip_extensions: bool,
    tile_namespace: Option<String>,
) -> PyResult<Py<PyAny>> {
    batch_trees_to_tiles_against(
        py,
        None,
        &trees_json,
        &graph_id,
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

/// [`batch_trees_to_tiles`] against `cache` first (None: the global cache).
#[allow(clippy::too_many_arguments)]
pub(crate) fn batch_trees_to_tiles_against(
    py: Python,
    cache: Option<&alizarin_core::rdm_cache::RdmCache>,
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
    let scopes = parse_json_arg(scopes, "scopes")?;
    let opts = alizarin_core::BatchOptions {
        graph_id,
        from_camel,
        strict,
        random_ids,
        resolve_markers,
        id_keys: id_keys.as_deref(),
        scopes: scopes.as_ref(),
        tile_namespace: tile_namespace.as_deref(),
    };
    let ext_registry = (!skip_extensions).then(build_extension_registry);
    let output = alizarin_core::batch_trees_to_tiles_registered(
        trees_json,
        &opts,
        ext_registry.as_ref(),
        cache,
    )
    .map_err(PyErr::new::<pyo3::exceptions::PyValueError, _>)?;

    pythonize::pythonize(py, &output)
        .map(Bound::unbind)
        .map_err(|e| {
            PyErr::new::<pyo3::exceptions::PyValueError, _>(format!(
                "Failed to convert to Python: {}",
                e
            ))
        })
}

/// Convert trees as `batch_trees_to_tiles` does, handing each tile and
/// resource to an extension's row sink instead of returning them: how
/// alizarin-pg writes COPY text from alizarin's own graph, extension handlers
/// and RDM cache, with nothing copied at the boundary.
///
/// Args:
///     trees_json: JSON array of alias-keyed trees
///     graph_id: a registered graph
///     sink: PyCapsule wrapping a `*const RowSinkInfo`, valid for the call
///     (the rest as for `batch_trees_to_tiles`)
///
/// Returns:
///     {resource_count, tile_count, errors, error_count, warnings, warning_count}
#[gen_stub_pyfunction]
#[pyfunction]
#[allow(clippy::too_many_arguments)]
#[pyo3(signature = (trees_json, graph_id, sink, from_camel=false, strict=true, id_keys=None, resolve_markers=true, random_ids=false, skip_extensions=false, tile_namespace=None))]
fn batch_trees_to_row_sink(
    py: Python,
    trees_json: String,
    graph_id: String,
    #[gen_stub(override_type(type_repr = "typing.Any", imports = ("typing")))] sink: &Bound<
        '_,
        PyCapsule,
    >,
    from_camel: bool,
    strict: bool,
    id_keys: Option<Vec<String>>,
    resolve_markers: bool,
    random_ids: bool,
    skip_extensions: bool,
    tile_namespace: Option<String>,
) -> PyResult<Py<PyAny>> {
    let graph = get_registered_static_graph(&graph_id, "converting trees into it")?;
    let opts = alizarin_core::BatchOptions {
        graph_id: &graph_id,
        from_camel,
        strict,
        random_ids,
        resolve_markers,
        id_keys: id_keys.as_deref(),
        scopes: None,
        tile_namespace: tile_namespace.as_deref(),
    };
    let ext_registry = (!skip_extensions).then(build_extension_registry);
    let ptr = capsule_pointer(sink)? as *const alizarin_extension_api::RowSinkInfo;
    // SAFETY: ptr comes from the capsule, set by the extension over a
    // RowSinkInfo that it keeps alive for this call; core checks its ABI
    // fingerprint before reading anything else.
    let output = unsafe {
        alizarin_core::row_sink_abi::batch_trees_to_row_sink_from_json(
            &trees_json,
            &graph,
            &opts,
            ext_registry.as_ref(),
            None,
            &alizarin_core::get_current_language(),
            ptr,
        )
    }
    .map_err(PyErr::new::<pyo3::exceptions::PyValueError, _>)?;

    pythonize::pythonize(py, &output)
        .map(Bound::unbind)
        .map_err(|e| {
            PyErr::new::<pyo3::exceptions::PyValueError, _>(format!(
                "Failed to convert to Python: {}",
                e
            ))
        })
}

/// A static type's dict as core serialises it: the one definition of
/// alizarin's output, which WASM and NAPI give too (pinned by
/// tests/data/output-parity/expected.json). The dataclasses' `to_dict`s return
/// this, so Python can't drift from it: empty fields core leaves out are left
/// out, and keys come in core's order.
///
/// Args:
///     kind: the core type: "node", "nodegroup", "edge", "card", "constraint",
///         "cards_x_nodes_x_widgets", "functions_x_graphs", "publication",
///         "graph_meta", "tile", "resource", "resource_descriptors" or "graph".
///     value: the dict to normalise.
#[gen_stub_pyfunction]
#[pyfunction]
fn canonical_static(py: Python, kind: &str, value: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
    let canonical = alizarin_core::canonical_static(kind, python_json::python_to_json(py, value)?)
        .map_err(PyErr::new::<pyo3::exceptions::PyValueError, _>)?;
    pythonize::pythonize(py, &canonical)
        .map(Bound::unbind)
        .map_err(|e| PyErr::new::<pyo3::exceptions::PyValueError, _>(e.to_string()))
}

/// A static type built from a dict, as every binding's constructor builds it:
/// `canonical_static`, except that a resource's `tiles_loaded` is settled (as
/// given, else whether it has tiles).
///
/// Args:
///     kind: as for `canonical_static`.
///     value: the dict to build from.
#[gen_stub_pyfunction]
#[pyfunction]
fn construct_static(py: Python, kind: &str, value: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
    let built = alizarin_core::construct_static(kind, python_json::python_to_json(py, value)?)
        .map_err(PyErr::new::<pyo3::exceptions::PyValueError, _>)?;
    pythonize::pythonize(py, &built)
        .map(Bound::unbind)
        .map_err(|e| PyErr::new::<pyo3::exceptions::PyValueError, _>(e.to_string()))
}

/// The markdown renderers' markup for one value (`{kind, ...}`): core's
/// `{text, clean}`, as WASM and NAPI give it.
#[gen_stub_pyfunction]
#[pyfunction]
fn render_markdown_fragment(py: Python, input_json: &str) -> PyResult<Py<PyAny>> {
    let fragment = alizarin_core::markdown::render_fragment_from_json(input_json)
        .map_err(PyErr::new::<pyo3::exceptions::PyValueError, _>)?;
    pythonize::pythonize(py, &fragment)
        .map(Bound::unbind)
        .map_err(|e| PyErr::new::<pyo3::exceptions::PyValueError, _>(e.to_string()))
}

/// A render tree (as to_render_json gives it, edited or not) of a resource
/// of registered graph `graph_id` as markdown in its shape: core's
/// render_tree, as WASM and NAPI give it. `options` is a render request
/// (`node`: the tree's top node; templates, ...); a leaf's own `url` wins
/// over its template.
#[gen_stub_pyfunction]
#[pyfunction]
#[pyo3(signature = (tree_json, graph_id, options))]
fn render_markdown_tree(
    py: Python,
    tree_json: &str,
    graph_id: &str,
    options: Option<Bound<'_, PyAny>>,
) -> PyResult<Py<PyAny>> {
    render_tree_as(
        py,
        alizarin_core::renderers::RenderFormat::Markdown,
        (tree_json, graph_id),
        options,
    )
}

/// render_markdown_tree as FlatMarkdownRenderer's one block (a str), as
/// WASM and NAPI give it.
#[gen_stub_pyfunction]
#[pyfunction]
#[pyo3(signature = (tree_json, graph_id, options))]
fn render_flat_markdown_tree(
    py: Python,
    tree_json: &str,
    graph_id: &str,
    options: Option<Bound<'_, PyAny>>,
) -> PyResult<Py<PyAny>> {
    render_tree_as(
        py,
        alizarin_core::renderers::RenderFormat::FlatMarkdown,
        (tree_json, graph_id),
        options,
    )
}

/// render_markdown_tree as custom elements (a str, well-formed XML and HTML
/// both), as WASM and NAPI give it.
#[gen_stub_pyfunction]
#[pyfunction]
#[pyo3(signature = (tree_json, graph_id, options))]
fn render_elements_tree(
    py: Python,
    tree_json: &str,
    graph_id: &str,
    options: Option<Bound<'_, PyAny>>,
) -> PyResult<Py<PyAny>> {
    render_tree_as(
        py,
        alizarin_core::renderers::RenderFormat::Elements,
        (tree_json, graph_id),
        options,
    )
}

/// Render options from Python (None for the defaults).
fn render_options(options: Option<&Bound<'_, PyAny>>) -> PyResult<serde_json::Value> {
    match options {
        Some(options) if !options.is_none() => pythonize::depythonize(options).map_err(|e| {
            PyErr::new::<pyo3::exceptions::PyValueError, _>(format!("Invalid render options: {e}"))
        }),
        _ => Ok(serde_json::Value::Null),
    }
}

fn render_tree_as(
    py: Python,
    format: alizarin_core::renderers::RenderFormat,
    (tree_json, graph_id): (&str, &str),
    options: Option<Bound<'_, PyAny>>,
) -> PyResult<Py<PyAny>> {
    let value_error = |e: String| PyErr::new::<pyo3::exceptions::PyValueError, _>(e);
    let rendered = alizarin_core::renderers::render_tree_from_json(
        tree_json,
        graph_id,
        format,
        render_options(options.as_ref())?,
    )
    .map_err(value_error)?;
    pythonize::pythonize(py, &rendered)
        .map(Bound::unbind)
        .map_err(|e| value_error(e.to_string()))
}

/// A resource's JSON (`{resourceinstance, tiles}`) of registered graph
/// `graph_id` (plain or layered) rendered with no model wrapper: core's
/// render_resource_json, as WASM and NAPI give it. `options` is a render
/// request plus `format` (`tree`, the default, `markdown`, `flat_markdown`,
/// `value`). Concepts resolve through the global RDM cache, related
/// resources' titles through `resource_registry` if given.
#[gen_stub_pyfunction]
#[pyfunction]
#[pyo3(signature = (resource_json, graph_id, options=None, resource_registry=None))]
fn render_resource(
    py: Python,
    resource_json: &str,
    graph_id: &str,
    options: Option<Bound<'_, PyAny>>,
    resource_registry: Option<&ResourceRegistry>,
) -> PyResult<Py<PyAny>> {
    let value_error = |e: String| PyErr::new::<pyo3::exceptions::PyValueError, _>(e);
    let global_rdm = alizarin_core::get_global_rdm_cache_arc();
    let ext_registry = build_extension_registry();
    let context = alizarin_core::type_serialization::SerializationContext {
        node_config: None,
        external_resolver: global_rdm
            .as_deref()
            .map(|c| c as &dyn alizarin_core::type_serialization::ExternalResolver),
        concept_lookup: None,
        resource_resolver: resource_registry
            .map(|r| r.inner() as &dyn alizarin_core::type_serialization::ResourceDisplayResolver),
        extension_registry: Some(&ext_registry),
    };
    let rendered = alizarin_core::renderers::render_resource_json(
        resource_json,
        graph_id,
        render_options(options.as_ref())?,
        context,
    )
    .map_err(value_error)?;
    pythonize::pythonize(py, &rendered)
        .map(Bound::unbind)
        .map_err(|e| value_error(e.to_string()))
}

/// The id a resource of `graph_id` gets from its key (an `id_key`, a slug):
/// core's resource_id_for_key, the uuid5 conversion uses. As WASM and NAPI
/// give it.
#[gen_stub_pyfunction]
#[pyfunction]
fn resource_id_for_key(graph_id: &str, key: &str) -> String {
    alizarin_core::resource_id_for_key(graph_id, key)
}

/// A model's class name: its slug, else its name (else `Unnamed`), in
/// studly case. Core's model_class_name, which the WKRM uses. As WASM and
/// NAPI give it.
#[gen_stub_pyfunction]
#[pyfunction]
#[pyo3(signature = (slug, name))]
fn model_class_name(slug: Option<&str>, name: &str) -> String {
    alizarin_core::model_class_name(slug, name)
}

/// The reference in `language` (default: the current language) of the
/// resource a cache entry ({datatype, id, type, graphId, title, descriptors,
/// meta}) is of: core's StaticResourceReference, from `registry`'s summary of
/// it if that holds it, else from the entry; `root` None. for_json's and
/// for_display_json's until loaded. As WASM and NAPI give it.
#[gen_stub_pyfunction]
#[pyfunction]
#[pyo3(signature = (entry, language, registry))]
fn resource_reference(
    py: Python,
    entry: Bound<'_, PyAny>,
    language: Option<&str>,
    registry: &ResourceRegistry,
) -> PyResult<Py<PyAny>> {
    let value_error = |e: String| PyErr::new::<pyo3::exceptions::PyValueError, _>(e);
    let entry: serde_json::Value = pythonize::depythonize(&entry)
        .map_err(|e| value_error(format!("Invalid cache entry: {e}")))?;
    let reference =
        alizarin_core::resource_reference_from_json(entry, language, Some(registry.inner()))
            .map_err(value_error)?;
    pythonize::pythonize(py, &reference)
        .map(Bound::unbind)
        .map_err(|e| value_error(e.to_string()))
}

/// Release the core model model_id names (a model wrapper's model_id), as a
/// graph manager does with the model it replaces: its indices and, if
/// nothing else holds it, its graph go. Whether there was one. As WASM and
/// NAPI give it.
#[gen_stub_pyfunction]
#[pyfunction]
fn release_model(model_id: &str) -> bool {
    alizarin_core::release_model(model_id)
}

/// How many core models are registered.
#[gen_stub_pyfunction]
#[pyfunction]
fn registered_model_count() -> usize {
    alizarin_core::registered_model_count()
}

/// A resource's JSON ({resourceinstance, tiles}) of registered graph
/// `graph_id`: core's resource_links, each link to another resource
/// {from, to, toGraph, node, alias, tile, property, inverseProperty}.
/// Targets' graphs come from `resource_registry` if given, then the
/// resource's own __cache. As WASM and NAPI give it.
#[gen_stub_pyfunction]
#[pyfunction]
#[pyo3(signature = (resource_json, graph_id, resource_registry=None))]
fn resource_links(
    py: Python,
    resource_json: &str,
    graph_id: &str,
    resource_registry: Option<&ResourceRegistry>,
) -> PyResult<Py<PyAny>> {
    let value_error = |e: String| PyErr::new::<pyo3::exceptions::PyValueError, _>(e);
    let ext_registry = build_extension_registry();
    let links = alizarin_core::resource_links::resource_links_from_json(
        resource_json,
        graph_id,
        resource_registry.map(|r| r.inner() as &dyn alizarin_core::ResourceLookup),
        Some(&ext_registry),
    )
    .map_err(value_error)?;
    pythonize::pythonize(py, &links)
        .map(Bound::unbind)
        .map_err(|e| value_error(e.to_string()))
}

/// An EDTF value's days and qualifiers: core's {lower, upper, approximate,
/// uncertain} (days since 1970-01-01, upper inclusive, None for an open end),
/// or None if it can't be read, as WASM and NAPI give it.
#[gen_stub_pyfunction]
#[pyfunction]
fn quantize_edtf(py: Python, value: &str) -> PyResult<Py<PyAny>> {
    pythonize::pythonize(py, &alizarin_core::quantize::quantize_edtf(value))
        .map(Bound::unbind)
        .map_err(|e| PyErr::new::<pyo3::exceptions::PyValueError, _>(e.to_string()))
}

/// How the ORM names a field: core's `describe_field` ("<model> - <node
/// name>", a list's in brackets), as WASM and NAPI give it.
#[gen_stub_pyfunction]
#[pyfunction]
#[pyo3(signature = (model_name, node_name, list=false))]
fn describe_field(model_name: Option<&str>, node_name: &str, list: bool) -> String {
    alizarin_core::describe_field(model_name, node_name, list)
}

/// How the ORM names a field's group: core's `describe_field_group`.
#[gen_stub_pyfunction]
#[pyfunction]
#[pyo3(signature = (model_name, node_name, nodegroup_name=None, list=false))]
fn describe_field_group(
    model_name: Option<&str>,
    node_name: &str,
    nodegroup_name: Option<&str>,
    list: bool,
) -> String {
    alizarin_core::describe_field_group(model_name, node_name, nodegroup_name, list)
}

/// A number as JavaScript's `String(n)` shows it (`7`, not `7.0`; `1e+21`):
/// core's, so number view models display alike on every backend.
#[gen_stub_pyfunction]
#[pyfunction]
fn number_display(n: f64) -> String {
    alizarin_core::string_utils::number_display(n)
}

/// Whether two nodes (whole or partial dicts) are the same apart from their
/// ids: core's `compare_nodes`, as WASM's `StaticNode.compare` and NAPI's
/// `compareNodes`. One of "same", "same_ids_partial", "nodeid_conflict",
/// "nodegroup_id_conflict", "graph_id_conflict", "different".
#[gen_stub_pyfunction]
#[pyfunction]
fn compare_nodes(py: Python, a: &Bound<'_, PyAny>, b: &Bound<'_, PyAny>) -> PyResult<String> {
    let a = python_json::python_to_json(py, a)?;
    let b = python_json::python_to_json(py, b)?;
    Ok(alizarin_core::compare_nodes(&a, &b).as_str().to_string())
}

/// The resources of a business data file (`{"business_data": {"resources":
/// [...]}}`), each as `construct_static("resource", ...)` builds it.
#[gen_stub_pyfunction]
#[pyfunction]
fn resources_from_business_data_json(py: Python, json: &str) -> PyResult<Py<PyAny>> {
    let resources = alizarin_core::resources_from_business_data_json(json)
        .map_err(PyErr::new::<pyo3::exceptions::PyValueError, _>)?;
    pythonize::pythonize(py, &resources)
        .map(Bound::unbind)
        .map_err(|e| PyErr::new::<pyo3::exceptions::PyValueError, _>(e.to_string()))
}

/// The summaries of a business data file's resources, without their tiles:
/// core's `summaries_from_business_data_json`, as WASM's and NAPI's.
#[gen_stub_pyfunction]
#[pyfunction]
fn summaries_from_business_data_json(py: Python, json: &str) -> PyResult<Py<PyAny>> {
    let summaries = alizarin_core::summaries_from_business_data_json(json)
        .map_err(PyErr::new::<pyo3::exceptions::PyValueError, _>)?;
    pythonize::pythonize(py, &summaries)
        .map(Bound::unbind)
        .map_err(|e| PyErr::new::<pyo3::exceptions::PyValueError, _>(e.to_string()))
}

fn summary_arg(py: Python, summary: &Bound<'_, PyAny>) -> PyResult<CoreStaticResourceSummary> {
    serde_json::from_value(python_json::python_to_json(py, summary)?).map_err(|e| {
        PyErr::new::<pyo3::exceptions::PyValueError, _>(format!("Invalid summary: {e}"))
    })
}

/// A registry summary's resource metadata, as core builds it.
///
/// Args:
///     summary: a summary dict, as `ResourceRegistry.get_summary` gives.
#[gen_stub_pyfunction]
#[pyfunction]
fn summary_to_metadata(py: Python, summary: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
    pythonize::pythonize(py, &summary_arg(py, summary)?.to_metadata())
        .map(Bound::unbind)
        .map_err(|e| PyErr::new::<pyo3::exceptions::PyValueError, _>(e.to_string()))
}

/// A lightweight resource (no tiles, `tiles_loaded: False`) from a registry
/// summary, as core builds it.
///
/// Args:
///     summary: a summary dict, as `ResourceRegistry.get_summary` gives.
#[gen_stub_pyfunction]
#[pyfunction]
fn static_resource_from_summary(py: Python, summary: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
    let resource = alizarin_core::StaticResource::from_summary(&summary_arg(py, summary)?);
    pythonize::pythonize(py, &resource)
        .map(Bound::unbind)
        .map_err(|e| PyErr::new::<pyo3::exceptions::PyValueError, _>(e.to_string()))
}

/// Compose one resource across an ordered layer stack, in memory — the binding
/// form of the substrate's `hydrate_layers` (no DuckDB).
///
/// Args:
///     resources_json: JSON array of the same resource as it exists in each
///         layer, TOPMOST-FIRST (highest-priority layer first). Tiles are merged
///         (identical tiles deduped, topmost wins), then cardinality-1 nodegroups
///         unified PerNodegroup (topmost overrides a single-valued group whole;
///         multi-valued groups accumulate).
///     base_graph_json: The base model StaticGraph JSON.
///     overlay_graphs_json: JSON array of overlay StaticGraphs bottom-to-top (may
///         be "[]"); composition runs against the merged model via LayeredGraph.
///     strict: Make a cross-layer conflict on a single-valued group an error.
///
/// Returns:
///     {resource: ..., warnings: [...]}
#[gen_stub_pyfunction]
#[pyfunction]
#[pyo3(signature = (resources_json, base_graph_json, overlay_graphs_json, strict=false))]
fn compose_resource_layers(
    py: Python,
    resources_json: String,
    base_graph_json: String,
    overlay_graphs_json: String,
    strict: bool,
) -> PyResult<Py<PyAny>> {
    let composed = alizarin_core::graph::compose_resource_layers_from_json(
        &resources_json,
        &base_graph_json,
        &overlay_graphs_json,
        strict,
    )
    .map_err(PyErr::new::<pyo3::exceptions::PyValueError, _>)?;

    pythonize::pythonize(py, &composed)
        .map(Bound::unbind)
        .map_err(|e| {
            PyErr::new::<pyo3::exceptions::PyValueError, _>(format!(
                "Failed to convert result: {}",
                e
            ))
        })
}

/// A resource's lifecycle state resolved against its graph's lifecycle.
///
/// Args:
///     resource_json: A StaticResource as JSON.
///     lifecycle_json: The graph's resource_instance_lifecycle as JSON ("null" for none).
///
/// Returns:
///     {status: "state" | "unknown" | "conflict", state_id, is_initial, conflict}
#[gen_stub_pyfunction]
#[pyfunction]
fn resource_lifecycle_state(
    py: Python,
    resource_json: String,
    lifecycle_json: String,
) -> PyResult<Py<PyAny>> {
    let report = alizarin_core::graph::lifecycle_state_from_json(&resource_json, &lifecycle_json)
        .map_err(PyErr::new::<pyo3::exceptions::PyValueError, _>)?;
    pythonize::pythonize(py, &report)
        .map(Bound::unbind)
        .map_err(|e| {
            PyErr::new::<pyo3::exceptions::PyValueError, _>(format!(
                "Failed to convert result: {}",
                e
            ))
        })
}

/// Move a resource to lifecycle state `target`.
///
/// Args:
///     resource_json: A StaticResource as JSON.
///     lifecycle_json: The graph's resource_instance_lifecycle as JSON ("null" for none).
///     target: The state id to move to.
///     strict: Require a permitted edge (next or previous) and refuse to leave a
///         conflict or unknown state. Pass False explicitly for Arches'
///         membership-only check.
///
/// Returns:
///     {resource: <tiles-free overlay record>, event: {resourceinstanceid, from, to, ...}}
#[gen_stub_pyfunction]
#[pyfunction]
#[pyo3(signature = (resource_json, lifecycle_json, target, strict=true))]
fn transition_resource_lifecycle(
    py: Python,
    resource_json: String,
    lifecycle_json: String,
    target: String,
    strict: bool,
) -> PyResult<Py<PyAny>> {
    let result = alizarin_core::graph::transition_from_json(
        &resource_json,
        &lifecycle_json,
        &target,
        strict,
    )
    .map_err(PyErr::new::<pyo3::exceptions::PyValueError, _>)?;
    pythonize::pythonize(py, &result)
        .map(Bound::unbind)
        .map_err(|e| {
            PyErr::new::<pyo3::exceptions::PyValueError, _>(format!(
                "Failed to convert result: {}",
                e
            ))
        })
}

// =============================================================================
// ResourceRegistry - For relationship resolution and cache population
// =============================================================================

/// Registry of known resources for relationship resolution
///
/// Used to:
/// - Look up graph_id for referenced resources
/// - Populate __cache on resources with related resource summaries
/// - Enrich resource-instance tile data with ontologyProperty from node config
/// - Validate that referenced resources exist (in strict mode)
///
/// The registry handle, as WASM's and NAPI's `RegistryHandle`
/// (notes/static-wrapper-design.md); the package exports it as
/// `alizarin.ResourceRegistry`, the counterpart of JS's wrapper.
///
/// Usage:
///     registry = ResourceRegistry()
///     registry.merge_from_resources(resources_json)  # Load known resources
///     result = batch_trees_to_tiles(..., registry=registry)
#[gen_stub_pyclass]
#[pyclass(name = "RegistryHandle")]
pub struct ResourceRegistry {
    inner: CoreStaticResourceRegistry,
}

impl ResourceRegistry {
    /// Get the inner core registry (for internal Rust use)
    pub(crate) fn inner(&self) -> &CoreStaticResourceRegistry {
        &self.inner
    }
}

#[gen_stub_pymethods]
#[pymethods]
impl ResourceRegistry {
    #[new]
    fn new() -> Self {
        ResourceRegistry {
            inner: CoreStaticResourceRegistry::new(),
        }
    }

    /// Number of resources in the registry
    fn __len__(&self) -> usize {
        self.inner.len()
    }

    /// Check if a resource ID is known
    fn __contains__(&self, resource_id: &str) -> bool {
        self.inner.contains(resource_id)
    }

    /// Check if registry is empty
    #[getter]
    fn is_empty(&self) -> bool {
        self.inner.is_empty()
    }

    /// Get the graph_id for a resource (or None if not known)
    fn get_graph_id(&self, resource_id: &str) -> Option<String> {
        self.inner.get_graph_id(resource_id).map(|s| s.to_string())
    }

    /// Get the summary for a resource (or None if not known)
    ///
    /// Returns a JSON string with {resourceinstanceid, graph_id, name, ...}
    fn get_summary(&self, py: Python, resource_id: &str) -> PyResult<Option<Py<PyAny>>> {
        match self.inner.get_summary(resource_id) {
            Some(summary) => {
                let json = serde_json::to_value(&summary).map_err(|e| {
                    PyErr::new::<pyo3::exceptions::PyValueError, _>(format!(
                        "Failed to serialize summary: {}",
                        e
                    ))
                })?;
                Ok(Some(pythonize::pythonize(py, &json).map(Bound::unbind)?))
            }
            None => Ok(None),
        }
    }

    /// Get the full resource if stored (or None if only summary or not known)
    ///
    /// Returns a JSON dict with full resource data including tiles
    fn get_full(&self, py: Python, resource_id: &str) -> PyResult<Option<Py<PyAny>>> {
        match self.inner.get_full(resource_id) {
            Some(resource) => {
                let json = serde_json::to_value(resource).map_err(|e| {
                    PyErr::new::<pyo3::exceptions::PyValueError, _>(format!(
                        "Failed to serialize resource: {}",
                        e
                    ))
                })?;
                Ok(Some(pythonize::pythonize(py, &json).map(Bound::unbind)?))
            }
            None => Ok(None),
        }
    }

    /// Related resource `resource_id` as a value cache holds one, `{datatype,
    /// id, type, graphId, title, descriptors, meta}`, or None if not known.
    fn related_entry(&self, py: Python, resource_id: &str) -> PyResult<Py<PyAny>> {
        pythonize::pythonize(py, &self.inner.related_entry(resource_id))
            .map(Bound::unbind)
            .map_err(|e| e.into())
    }

    /// Check if a resource has full data stored (not just summary)
    fn has_full(&self, resource_id: &str) -> bool {
        self.inner.has_full(resource_id)
    }

    /// Get all full resources as a list of JSON dicts
    fn get_all_full(&self, py: Python) -> PyResult<Py<PyAny>> {
        let resources: Vec<&AlizarinStaticResource> =
            self.inner.iter_full().map(|(_, r)| r).collect();
        let json = serde_json::to_value(&resources).map_err(|e| {
            PyErr::new::<pyo3::exceptions::PyValueError, _>(format!(
                "Failed to serialize resources: {}",
                e
            ))
        })?;
        pythonize::pythonize(py, &json)
            .map(Bound::unbind)
            .map_err(|e| e.into())
    }

    /// Run a resource's Aggregate functions, with this registry as the slice.
    ///
    /// The resource must be loaded in full here, and its graph and its members'
    /// graphs registered (`register_graph`). Its Aggregate functions (e.g. the
    /// built-in fold) write node values into its tiles, which are updated in
    /// place; the resource itself is not part of the slice.
    ///
    /// Args:
    ///     target_id: The resource whose Aggregate functions to run (e.g. a Layer resource)
    ///
    /// Returns:
    ///     The node values that changed, as `[{"tileid", "nodeid", "value"}]`
    ///     (empty if nothing did), for a consumer caching them
    fn apply_aggregate_functions(&mut self, py: Python, target_id: &str) -> PyResult<Py<PyAny>> {
        let changed = alizarin_core::apply_aggregate_functions_in_registry(
            &mut self.inner,
            target_id,
            &build_extension_registry(),
        )
        .map_err(PyErr::new::<pyo3::exceptions::PyValueError, _>)?;
        Ok(pythonize::pythonize(py, &changed).map(Bound::unbind)?)
    }

    /// Expand a resource's Aggregate node values with members added since the
    /// last call, without revisiting earlier ones.
    ///
    /// Call it when the node values are about to be consumed: additions compose,
    /// so the ids added since the last call go in one batch. Add each member
    /// once; re-adding one counts it again. Raises if a provider can't add
    /// incrementally (run `apply_aggregate_functions` then).
    ///
    /// Args:
    ///     target_id: The resource whose Aggregate node values to expand
    ///     added_ids: Members added since the last call, already loaded in full here
    ///
    /// Returns:
    ///     The node values that changed, as `apply_aggregate_functions` does
    fn apply_aggregate_additions(
        &mut self,
        py: Python,
        target_id: &str,
        added_ids: Vec<String>,
    ) -> PyResult<Py<PyAny>> {
        let changed = alizarin_core::apply_aggregate_additions_in_registry(
            &mut self.inner,
            target_id,
            &added_ids,
            &build_extension_registry(),
        )
        .map_err(PyErr::new::<pyo3::exceptions::PyValueError, _>)?;
        Ok(pythonize::pythonize(py, &changed).map(Bound::unbind)?)
    }

    /// Add `count` to the pending count each of a resource's Aggregate functions
    /// declares (`pending` in its entry): members added but not yet applied.
    ///
    /// A consumer can then tell the node values are stale, and by how much.
    /// Runs and additions reset it to 0.
    ///
    /// Args:
    ///     target_id: The resource (e.g. a Layer resource) whose count to add to
    ///     count: How many members were added
    ///
    /// Returns:
    ///     The node values that changed, as `apply_aggregate_functions` does
    fn mark_aggregate_pending(
        &mut self,
        py: Python,
        target_id: &str,
        count: u64,
    ) -> PyResult<Py<PyAny>> {
        let changed =
            alizarin_core::mark_aggregate_pending_in_registry(&mut self.inner, target_id, count)
                .map_err(PyErr::new::<pyo3::exceptions::PyValueError, _>)?;
        Ok(pythonize::pythonize(py, &changed).map(Bound::unbind)?)
    }

    /// Get all full resources for a specific graph
    fn get_all_full_for_graph(&self, py: Python, graph_id: &str) -> PyResult<Py<PyAny>> {
        let resources: Vec<&AlizarinStaticResource> = self
            .inner
            .iter_full_for_graph(graph_id)
            .map(|(_, r)| r)
            .collect();
        let json = serde_json::to_value(&resources).map_err(|e| {
            PyErr::new::<pyo3::exceptions::PyValueError, _>(format!(
                "Failed to serialize resources: {}",
                e
            ))
        })?;
        pythonize::pythonize(py, &json)
            .map(Bound::unbind)
            .map_err(|e| e.into())
    }

    /// The ids of a graph's full resources, in registration order, for a
    /// caller to load each with `load_from_registry` rather than copy them all
    /// out. As WASM's and NAPI's `getFullIdsForGraph`.
    fn get_full_ids_for_graph(&self, graph_id: &str) -> Vec<String> {
        self.inner
            .iter_full_for_graph(graph_id)
            .map(|(id, _)| id.clone())
            .collect()
    }

    /// Add a single resource summary to the registry
    ///
    /// Args:
    ///     summary: JSON string with {resourceinstanceid, graph_id, name, ...}
    fn insert(&mut self, summary: &str) -> PyResult<()> {
        let summary: CoreStaticResourceSummary = serde_json::from_str(summary).map_err(|e| {
            PyErr::new::<pyo3::exceptions::PyValueError, _>(format!(
                "Failed to parse summary: {}",
                e
            ))
        })?;
        self.inner.insert(summary);
        Ok(())
    }

    /// Merge resources into the registry
    ///
    /// Registers each resource's ID → summary mapping or full resources.
    /// If store_full is True, stores full resources (for traversal).
    /// If store_full is False (default), stores only summaries (memory efficient).
    /// If include_caches is True (default), also merges any __cache.relatedResources as summaries.
    ///
    /// Args:
    ///     resources_json: JSON string containing array of StaticResource objects
    ///     store_full: If True, store full resources; if False, store only summaries
    ///     include_caches: If True, also merge related resources from __cache
    #[pyo3(signature = (resources_json, store_full=false, include_caches=true))]
    fn merge_from_resources(
        &mut self,
        resources_json: &str,
        store_full: bool,
        include_caches: bool,
    ) -> PyResult<()> {
        let resources: Vec<AlizarinStaticResource> =
            serde_json::from_str(resources_json).map_err(|e| {
                PyErr::new::<pyo3::exceptions::PyValueError, _>(format!(
                    "Failed to parse resources: {}",
                    e
                ))
            })?;
        self.inner
            .merge_from_resources(&resources, store_full, include_caches);
        Ok(())
    }

    /// Load a business data file from raw bytes, merge its resources, and
    /// return a ref for each, in file order.
    ///
    /// Args:
    ///     bytes: The file's bytes (a `{"business_data": {"resources": [...]}}`
    ///         wrapper, or one bare resource)
    ///     store_full: If True (default), store full resources; else summaries
    ///     include_caches: If True (default), also merge related resources from __cache
    ///
    /// Returns:
    ///     List of `{"resourceinstanceid", "graph_id", "isPublic"}` dicts, where
    ///     `isPublic` is whether the resource's `__scopes` include "public"
    /// Load every business data file under a prebuild's `business_data/`
    /// (recursively, in path order), as `load_from_business_data_bytes`
    /// loads one, and return all their refs in that order.
    #[pyo3(signature = (prebuild_dir, store_full=true, include_caches=true))]
    fn load_prebuild_business_data(
        &mut self,
        py: Python,
        prebuild_dir: &str,
        store_full: bool,
        include_caches: bool,
    ) -> PyResult<Py<PyAny>> {
        let refs = self
            .inner
            .load_prebuild_business_data(prebuild_dir, store_full, include_caches)
            .map_err(|e| PyErr::new::<pyo3::exceptions::PyValueError, _>(e.to_string()))?;
        pythonize::pythonize(py, &refs)
            .map(Bound::unbind)
            .map_err(|e| PyErr::new::<pyo3::exceptions::PyValueError, _>(e.to_string()))
    }

    #[pyo3(signature = (bytes, store_full=true, include_caches=true))]
    fn load_from_business_data_bytes(
        &mut self,
        py: Python,
        #[gen_stub(override_type(type_repr = "bytes"))] bytes: &[u8],
        store_full: bool,
        include_caches: bool,
    ) -> PyResult<Py<PyAny>> {
        let refs = self
            .inner
            .load_from_business_data_bytes(bytes, store_full, include_caches)
            .map_err(|e| {
                PyErr::new::<pyo3::exceptions::PyValueError, _>(format!(
                    "Failed to parse business data: {}",
                    e
                ))
            })?;
        pythonize::pythonize(py, &refs)
            .map(Bound::unbind)
            .map_err(|e| {
                PyErr::new::<pyo3::exceptions::PyValueError, _>(format!(
                    "Failed to convert result to Python: {}",
                    e
                ))
            })
    }

    /// Populate __cache on resources with summaries for referenced resources
    ///
    /// Uses the graph to identify resource-instance nodes, then populates
    /// cache entries for each referenced resource found in this registry.
    ///
    /// If enrich_relationships is True, also adds ontologyProperty/inverseOntologyProperty
    /// to tile data based on node config and the target resource's graph.
    ///
    /// Args:
    ///     resources_json: JSON string containing array of StaticResource objects
    ///     graph_id: ID of the graph to use for node lookup
    ///     enrich_relationships: If True, add ontologyProperty to tile data
    ///
    /// Returns:
    ///     Dict with, as on WASM and NAPI:
    ///     - resources: Updated resources with __cache populated
    ///     - unknownReferences: List of {source_resource_id, node_id, node_alias, referenced_id}
    ///     - hasUnknown: whether there are any
    #[pyo3(signature = (resources_json, graph_id, enrich_relationships=true, strict=false, recompute_descriptors=false))]
    fn populate_caches(
        &self,
        py: Python,
        resources_json: &str,
        graph_id: &str,
        enrich_relationships: bool,
        strict: bool,
        recompute_descriptors: bool,
    ) -> PyResult<Py<PyAny>> {
        let graph = get_registered_static_graph(graph_id, "populating its caches")?;
        let output = self
            .inner
            .populate_caches_from_json(
                resources_json,
                &graph,
                enrich_relationships,
                strict,
                recompute_descriptors,
            )
            .map_err(PyErr::new::<pyo3::exceptions::PyValueError, _>)?;

        pythonize::pythonize(py, &output)
            .map(Bound::unbind)
            .map_err(|e| {
                PyErr::new::<pyo3::exceptions::PyValueError, _>(format!(
                    "Failed to convert to Python: {}",
                    e
                ))
            })
    }

    /// Extract node values from all resources, returning a map from resource ID to values.
    ///
    /// Efficiently iterates through tiles in Rust, filtering by nodegroup and extracting
    /// values for the specified node.
    ///
    /// Args:
    ///     graph_id: ID of the graph (must be registered via register_graph)
    ///     node_identifier: Node alias or node ID to extract values for
    ///
    /// Returns:
    ///     Dict mapping resource_id -> list of values found for that node.
    ///     Values are returned as-is (may be strings, dicts for localized strings, etc.)
    ///
    /// Example:
    ///     >>> index = registry.get_node_values_index(graph_id, "resource_id")
    ///     >>> # Returns: {"uuid-1": ["REF-001"], "uuid-2": ["REF-002", "REF-003"]}
    fn get_node_values_index(
        &self,
        py: Python,
        graph_id: &str,
        node_identifier: &str,
    ) -> PyResult<Py<PyAny>> {
        let graph = get_registered_static_graph(graph_id, "indexing its resources")?;

        let index = self
            .inner
            .get_node_values_index(&graph, node_identifier)
            .map_err(PyErr::new::<pyo3::exceptions::PyValueError, _>)?;

        pythonize::pythonize(py, &index)
            .map(Bound::unbind)
            .map_err(|e| {
                PyErr::new::<pyo3::exceptions::PyValueError, _>(format!(
                    "Failed to convert to Python: {}",
                    e
                ))
            })
    }

    /// Extract node values and return an inverted index: value -> list of resource IDs.
    ///
    /// Useful for looking up resources by a field value (e.g., find resource by external ID).
    ///
    /// Args:
    ///     graph_id: ID of the graph (must be registered via register_graph)
    ///     node_identifier: Node alias or node ID to extract values for
    ///     flatten_localized: If True, extract string from localized values {"en": "value"}
    ///
    /// Returns:
    ///     Dict mapping value -> list of resource_ids that have that value.
    ///
    /// Example:
    ///     >>> index = registry.get_value_to_resources_index(graph_id, "resource_id", True)
    ///     >>> # Returns: {"REF-001": ["uuid-1"], "REF-002": ["uuid-2", "uuid-3"]}
    #[pyo3(signature = (graph_id, node_identifier, flatten_localized=true))]
    fn get_value_to_resources_index(
        &self,
        py: Python,
        graph_id: &str,
        node_identifier: &str,
        flatten_localized: bool,
    ) -> PyResult<Py<PyAny>> {
        let graph = get_registered_static_graph(graph_id, "indexing its resources")?;

        // Extension datatypes render through the registered handlers, as on
        // WASM and NAPI.
        let ext_registry = build_extension_registry();
        let ctx = alizarin_core::type_serialization::SerializationContext {
            extension_registry: Some(&ext_registry),
            ..alizarin_core::type_serialization::SerializationContext::empty()
        };
        let index = self
            .inner
            .get_value_to_resources_index_with_context(
                &graph,
                node_identifier,
                flatten_localized,
                Some(&ctx),
            )
            .map_err(PyErr::new::<pyo3::exceptions::PyValueError, _>)?;

        pythonize::pythonize(py, &index)
            .map(Bound::unbind)
            .map_err(|e| {
                PyErr::new::<pyo3::exceptions::PyValueError, _>(format!(
                    "Failed to convert to Python: {}",
                    e
                ))
            })
    }

    /// Values of `extract_node` in the tiles whose `filter_node` display
    /// value contains any of `filter_values` (both nodes in one nodegroup),
    /// as WASM's and NAPI's getFilteredTileValues. `required_scope` keeps only
    /// resources with that `__scopes` entry.
    #[pyo3(signature = (graph_id, filter_node, filter_values, extract_node, flatten_localized=true, required_scope=None))]
    #[allow(clippy::too_many_arguments)]
    fn get_filtered_tile_values(
        &self,
        py: Python,
        graph_id: &str,
        filter_node: &str,
        filter_values: Vec<String>,
        extract_node: &str,
        flatten_localized: bool,
        required_scope: Option<&str>,
    ) -> PyResult<Py<PyAny>> {
        let graph = get_registered_static_graph(graph_id, "filtering its resources")?;
        let filter_refs: Vec<&str> = filter_values.iter().map(|s| s.as_str()).collect();
        let ext_registry = build_extension_registry();
        let ctx = alizarin_core::type_serialization::SerializationContext {
            extension_registry: Some(&ext_registry),
            ..alizarin_core::type_serialization::SerializationContext::empty()
        };
        let values = self
            .inner
            .get_filtered_tile_values(
                &graph,
                filter_node,
                &filter_refs,
                extract_node,
                flatten_localized,
                Some(&ctx),
                required_scope,
            )
            .map_err(PyErr::new::<pyo3::exceptions::PyValueError, _>)?;
        pythonize::pythonize(py, &values)
            .map(Bound::unbind)
            .map_err(|e| PyErr::new::<pyo3::exceptions::PyValueError, _>(e.to_string()))
    }

    /// Entry and tile counts, as WASM's and NAPI's memoryStats.
    fn memory_stats(&self, py: Python) -> PyResult<Py<PyAny>> {
        pythonize::pythonize(py, &self.inner.memory_stats())
            .map(Bound::unbind)
            .map_err(|e| PyErr::new::<pyo3::exceptions::PyValueError, _>(e.to_string()))
    }

    /// memory_stats with estimated byte sizes (expensive: re-serialises
    /// everything), as WASM's and NAPI's memoryStatsDetailed.
    fn memory_stats_detailed(&self, py: Python) -> PyResult<Py<PyAny>> {
        pythonize::pythonize(py, &self.inner.memory_stats_detailed())
            .map(Bound::unbind)
            .map_err(|e| PyErr::new::<pyo3::exceptions::PyValueError, _>(e.to_string()))
    }
}

/// Iterator that processes trees to tiles one at a time (low memory)
///
/// Usage:
///     iter = TreeToTilesIterator(tree_strings, graph_id, from_camel=True, scopes='{"read": true}')
///     for result in iter:
///         # result is {"resource": {...}, "error": None} or {"resource": None, "error": "..."}
///         if result["resource"]:
///             process(result["resource"])
#[gen_stub_pyclass]
#[pyclass]
struct TreeToTilesIterator {
    trees: Vec<String>,
    graph: std::sync::Arc<AlizarinCoreStaticGraph>,
    from_camel: bool,
    strict: bool,
    id_keys: Option<Vec<String>>,
    scopes: Option<serde_json::Value>,
    random_ids: bool,
    tile_namespace: Option<String>,
    index: usize,
    ext_registry: Option<ExtensionTypeRegistry>,
}

#[gen_stub_pymethods]
#[pymethods]
impl TreeToTilesIterator {
    #[new]
    #[pyo3(signature = (tree_strings, graph_id, from_camel=false, strict=true, id_keys=None, scopes=None, random_ids=false, tile_namespace=None))]
    #[allow(clippy::too_many_arguments)]
    fn new(
        tree_strings: Vec<String>,
        graph_id: String,
        from_camel: bool,
        strict: bool,
        id_keys: Option<Vec<String>>,
        scopes: Option<String>,
        random_ids: bool,
        tile_namespace: Option<String>,
    ) -> PyResult<Self> {
        // Get graph from registry
        let graph = get_registered_static_graph(&graph_id, "converting trees into it")?;

        // Parse scopes if provided
        let scopes_value: Option<serde_json::Value> = scopes
            .map(|s| serde_json::from_str(&s))
            .transpose()
            .map_err(|e| {
                PyErr::new::<pyo3::exceptions::PyValueError, _>(format!(
                    "Failed to parse scopes: {}",
                    e
                ))
            })?;

        // Validate id_keys length if provided
        if let Some(ref keys) = id_keys {
            if keys.len() != tree_strings.len() {
                return Err(PyErr::new::<pyo3::exceptions::PyValueError, _>(format!(
                    "id_keys length ({}) must match trees length ({})",
                    keys.len(),
                    tree_strings.len()
                )));
            }
        }

        let ext_registry = build_extension_registry();
        let ext_registry = if ext_registry.is_empty() {
            None
        } else {
            Some(ext_registry)
        };

        Ok(TreeToTilesIterator {
            trees: tree_strings,
            graph,
            from_camel,
            strict,
            id_keys,
            scopes: scopes_value,
            random_ids,
            tile_namespace,
            index: 0,
            ext_registry,
        })
    }

    fn __iter__(slf: PyRef<'_, Self>) -> PyRef<'_, Self> {
        slf
    }

    fn __next__(&mut self, py: Python<'_>) -> PyResult<Option<Py<PyAny>>> {
        if self.index >= self.trees.len() {
            return Ok(None);
        }

        let tree_str = &self.trees[self.index];
        let id_key = self.id_keys.as_ref().map(|keys| keys[self.index].as_str());
        let i = self.index;
        self.index += 1;

        // Core's single-tree conversion, as batch_trees_to_tiles: concept
        // labels resolved against the global RDM cache, scopes applied.
        let opts = alizarin_core::TreeToTilesOptions {
            id_key,
            from_camel: self.from_camel,
            strict: self.strict,
            random_ids: self.random_ids,
            scopes: self.scopes.as_ref(),
            tile_namespace: self.tile_namespace.as_deref(),
            ..Default::default()
        };
        let converted = alizarin_core::tree_to_tiles_from_json(
            tree_str,
            &self.graph,
            &opts,
            self.ext_registry.as_ref(),
            None,
        );
        let output = match converted.map(|mut file| file.business_data.resources.pop()) {
            Ok(resource) => {
                serde_json::json!({
                    "resource": resource,
                    "error": null,
                    "index": i
                })
            }
            Err(e) => {
                serde_json::json!({
                    "resource": null,
                    "error": format!("Tree {}: {}", i, e),
                    "index": i
                })
            }
        };

        pythonize::pythonize(py, &output)
            .map(Bound::unbind)
            .map(Some)
            .map_err(|e| PyErr::new::<pyo3::exceptions::PyValueError, _>(e.to_string()))
    }

    /// Get remaining count
    fn __len__(&self) -> usize {
        self.trees.len() - self.index
    }

    /// Total number of trees
    #[getter]
    fn total(&self) -> usize {
        self.trees.len()
    }

    /// Current index
    #[getter]
    fn current_index(&self) -> usize {
        self.index
    }
}

/// Batch convert multiple tiled resources to JSON trees in parallel
///
/// Resources must contain graph_id in resourceinstance.graph_id or graph_id field.
/// Graphs must be registered via register_graph first.
#[gen_stub_pyfunction]
#[pyfunction]
#[pyo3(signature = (resources_json, strict=alizarin_core::conversion_defaults::STRICT))]
fn batch_tiles_to_trees(py: Python, resources_json: String, strict: bool) -> PyResult<Py<PyAny>> {
    let output = alizarin_core::batch_tiles_to_trees_from_json(&resources_json, None, strict)
        .map_err(PyErr::new::<pyo3::exceptions::PyValueError, _>)?;
    pythonize::pythonize(py, &output)
        .map(Bound::unbind)
        .map_err(|e| {
            PyErr::new::<pyo3::exceptions::PyValueError, _>(format!(
                "Failed to convert to Python: {}",
                e
            ))
        })
}

// camel_to_snake and transform_keys_to_snake are now in alizarin-core/src/string_utils.rs

/// A graph node for navigating a model's structure (`NodeViewModel`): core's
/// `PseudoNodeCore`, as WASM's `PseudoNode` and NAPI's `NapiPseudoNode` are.
#[gen_stub_pyclass]
#[pyclass(name = "PseudoNode")]
struct PyPseudoNode {
    core: alizarin_core::PseudoNodeCore,
}

#[gen_stub_pymethods]
#[pymethods]
impl PyPseudoNode {
    fn is_iterable(&self) -> bool {
        self.core.is_iterable()
    }

    /// The path from where navigation started (`.group.basic_info`), with
    /// `[*]` after a list node.
    fn get_node_placeholder(&self) -> String {
        self.core.placeholder()
    }

    /// The node, as a dict.
    #[getter]
    fn node(&self, py: Python) -> PyResult<Py<PyAny>> {
        pythonize::pythonize(py, &*self.core.node)
            .map(Bound::unbind)
            .map_err(|e| {
                PyErr::new::<pyo3::exceptions::PyValueError, _>(format!(
                    "Failed to convert node: {e}"
                ))
            })
    }

    #[getter]
    fn size(&self) -> usize {
        self.core.child_nodes.len()
    }

    #[getter]
    fn child_node_aliases(&self) -> Vec<String> {
        alizarin_core::sorted_serde::sorted_keys(self.core.child_nodes.keys())
    }

    /// Children by alias, each as a dict.
    #[getter]
    fn child_nodes(&self, py: Python) -> PyResult<Py<PyAny>> {
        let children: std::collections::BTreeMap<&str, &alizarin_core::StaticNode> = self
            .core
            .child_nodes
            .iter()
            .map(|(alias, node)| (alias.as_str(), &**node))
            .collect();
        pythonize::pythonize(py, &children)
            .map(Bound::unbind)
            .map_err(|e| {
                PyErr::new::<pyo3::exceptions::PyValueError, _>(format!(
                    "Failed to convert child nodes: {e}"
                ))
            })
    }

    #[getter]
    fn nodeid(&self) -> String {
        self.core.node.nodeid.clone()
    }

    #[getter]
    fn alias(&self) -> String {
        self.core.node.alias.clone().unwrap_or_default()
    }

    #[getter]
    fn name(&self) -> String {
        self.core.node.name.clone()
    }

    #[getter]
    fn nodegroup_id(&self) -> Option<String> {
        self.core.node.nodegroup_id.clone()
    }

    // The node's other fields, as WASM's and NAPI's PseudoNode give them.

    #[getter]
    fn description(&self, py: Python) -> PyResult<Option<Py<PyAny>>> {
        self.core
            .node
            .description
            .as_ref()
            .map(|description| pythonize::pythonize(py, &description.to_json()).map(Bound::unbind))
            .transpose()
            .map_err(|e| PyErr::new::<pyo3::exceptions::PyValueError, _>(e.to_string()))
    }

    #[getter]
    fn graph_id(&self) -> String {
        self.core.node.graph_id.clone()
    }

    /// One class as a string, several as a list, none as None.
    #[getter]
    fn ontologyclass(&self, py: Python) -> PyResult<Option<Py<PyAny>>> {
        Ok(match self.core.node.ontologyclass.as_deref() {
            None | Some([]) => None,
            Some([class]) => Some(class.into_py_any(py)?),
            Some(classes) => Some(classes.to_vec().into_py_any(py)?),
        })
    }

    #[getter]
    fn fieldname(&self) -> Option<String> {
        self.core.node.fieldname.clone()
    }

    #[getter]
    fn parentproperty(&self) -> Option<String> {
        self.core.node.parentproperty.clone()
    }

    #[getter]
    fn sourcebranchpublication_id(&self) -> Option<String> {
        self.core.node.sourcebranchpublication_id.clone()
    }

    #[getter]
    fn exportable(&self) -> bool {
        self.core.node.exportable
    }

    #[getter]
    fn hascustomalias(&self) -> bool {
        self.core.node.hascustomalias
    }

    #[getter]
    fn isrequired(&self) -> bool {
        self.core.node.isrequired
    }

    #[getter]
    fn issearchable(&self) -> bool {
        self.core.node.issearchable
    }

    #[getter]
    fn istopnode(&self) -> bool {
        self.core.node.istopnode
    }

    #[getter]
    fn sortorder(&self) -> Option<i64> {
        self.core.node.sortorder.map(Into::into)
    }

    #[getter]
    fn config(&self, py: Python) -> PyResult<Py<PyAny>> {
        pythonize::pythonize(py, &self.core.node.config)
            .map(Bound::unbind)
            .map_err(|e| PyErr::new::<pyo3::exceptions::PyValueError, _>(e.to_string()))
    }

    /// The datatype, read as `semantic` on an inner node.
    #[getter]
    fn datatype(&self) -> String {
        self.core.datatype().to_string()
    }

    #[getter]
    fn is_collector(&self) -> bool {
        self.core.node.is_collector
    }

    #[getter]
    fn is_outer(&self) -> bool {
        self.core.is_outer()
    }

    #[getter]
    fn inner(&self) -> PyResult<PyPseudoNode> {
        self.core
            .inner
            .as_ref()
            .map(|inner| PyPseudoNode {
                core: (**inner).clone(),
            })
            .ok_or_else(|| PyErr::new::<pyo3::exceptions::PyValueError, _>("No inner node"))
    }

    #[getter]
    fn is_inner(&self) -> bool {
        self.core.is_inner
    }

    fn to_json(&self, py: Python) -> PyResult<Py<PyAny>> {
        pythonize::pythonize(py, &self.core.node.to_json())
            .map(Bound::unbind)
            .map_err(|e| {
                PyErr::new::<pyo3::exceptions::PyValueError, _>(format!(
                    "Failed to convert node: {e}"
                ))
            })
    }
}

/// Python wrapper for ResourceModelWrapperCore
///
/// Provides graph pruning and permission checking.
/// Graph must be registered via register_graph first.
///
/// A handle on its graph's model in core's registry, which instance wrappers
/// share: it reads that model and changes it only through core.
#[gen_stub_pyclass]
#[pyclass]
struct PyResourceModelWrapper {
    graph_id: String,
}

impl PyResourceModelWrapper {
    /// The graph's shared model, as it is now.
    fn model(&self) -> PyResult<Arc<GraphModelAccess>> {
        instance_wrapper_py::model_for(&self.graph_id)
    }

    /// Core's serialisation of `value`, as a Python object.
    fn to_py<T: serde::Serialize + ?Sized>(py: Python, value: &T) -> PyResult<Py<PyAny>> {
        pythonize::pythonize(py, value)
            .map(Bound::unbind)
            .map_err(|e| {
                PyErr::new::<pyo3::exceptions::PyValueError, _>(format!(
                    "Failed to convert to Python: {e}"
                ))
            })
    }

    /// `what` is not in the model.
    fn not_found(what: String) -> PyErr {
        PyErr::new::<pyo3::exceptions::PyKeyError, _>(what)
    }
}

#[gen_stub_pymethods]
#[pymethods]
impl PyResourceModelWrapper {
    #[new]
    /// `default_allow` is required, as on WASM and NAPI: whether nodegroups
    /// without a permission rule are readable.
    fn new(graph_id: String, default_allow: bool) -> PyResult<Self> {
        // Get graph from registry
        let graph = get_registered_graph(&graph_id)?;

        // A model of its own (the graph id then names it, as the latest);
        // `graph_id` holds the model's id.
        let (graph_id, _) = alizarin_core::register_model_with_id(graph, default_allow)
            .map_err(PyErr::new::<pyo3::exceptions::PyRuntimeError, _>)?;

        Ok(PyResourceModelWrapper { graph_id })
    }

    /// The registered model for `graph_id` (its latest), or None. As WASM's
    /// and NAPI's `getModelByGraphId`.
    #[staticmethod]
    fn get_model_by_graph_id(graph_id: String) -> Option<PyResourceModelWrapper> {
        alizarin_core::get_model(&graph_id).map(|_| PyResourceModelWrapper { graph_id })
    }

    /// Whether a model is registered for `graph_id`. As WASM's and NAPI's
    /// `isModelRegistered`.
    #[staticmethod]
    fn is_model_registered(graph_id: &str) -> bool {
        alizarin_core::get_model(graph_id).is_some()
    }

    /// This wrapper's core model id: instance wrappers made with it use this
    /// model (its permissions and prunes), not the graph's latest.
    #[getter]
    fn model_id(&self) -> String {
        self.graph_id.clone()
    }

    /// A node's children, as {alias: node}, in alias order. As WASM's and
    /// NAPI's `getChildNodes`.
    fn get_child_nodes(&self, py: Python, node_id: &str) -> PyResult<Py<PyAny>> {
        let model = self.model()?;
        let children = model.get_child_nodes(node_id);
        let by_alias: BTreeMap<&String, &StaticNode> =
            children.iter().map(|(a, n)| (a, n.as_ref())).collect();
        Self::to_py(py, &by_alias)
    }

    /// A node's children's aliases, in order. As WASM's and NAPI's
    /// `getChildNodeAliases`.
    fn get_child_node_aliases(&self, node_id: &str) -> PyResult<Vec<String>> {
        let model = self.model()?;
        let children = model.get_child_nodes(node_id);
        Ok(alizarin_core::sorted_serde::sorted_keys(children.keys()))
    }

    /// The node with `alias`. As WASM's and NAPI's `getNodeObjectFromAlias`.
    fn get_node_object_from_alias(&self, py: Python, alias: &str) -> PyResult<Py<PyAny>> {
        let model = self.model()?;
        let node = model
            .get_nodes_by_alias()
            .and_then(|nodes| nodes.get(alias))
            .ok_or_else(|| Self::not_found(format!("Node not found in model: {alias}")))?;
        Self::to_py(py, node.as_ref())
    }

    /// The node with id `id`. As WASM's and NAPI's `getNodeObjectFromId`.
    fn get_node_object_from_id(&self, py: Python, id: &str) -> PyResult<Py<PyAny>> {
        let model = self.model()?;
        let node = alizarin_core::ModelAccess::get_nodes(&*model)
            .and_then(|nodes| nodes.get(id))
            .ok_or_else(|| Self::not_found(format!("Node not found in model: {id}")))?;
        Self::to_py(py, node.as_ref())
    }

    /// The id of the node with `alias`. As WASM's and NAPI's
    /// `getNodeIdFromAlias`.
    fn get_node_id_from_alias(&self, alias: &str) -> PyResult<String> {
        let model = self.model()?;
        model
            .get_nodes_by_alias()
            .and_then(|nodes| nodes.get(alias))
            .map(|node| node.nodeid.clone())
            .ok_or_else(|| Self::not_found(format!("Node not found for alias: {alias}")))
    }

    /// The root node. As WASM's and NAPI's `getRootNode`.
    fn get_root_node(&self, py: Python) -> PyResult<Py<PyAny>> {
        let model = self.model()?;
        let root = alizarin_core::ModelAccess::get_root_node(&*model)
            .map_err(PyErr::new::<pyo3::exceptions::PyValueError, _>)?;
        Self::to_py(py, root.as_ref())
    }

    /// The model's tree of aliases (core's `alias_tree`), as WASM's and
    /// NAPI's `asTree`.
    fn as_tree(&self, py: Python) -> PyResult<Py<PyAny>> {
        let tree = self
            .model()?
            .alias_tree()
            .map_err(PyErr::new::<pyo3::exceptions::PyValueError, _>)?;
        Self::to_py(py, &tree)
    }

    /// The nodegroups, as {id: nodegroup}. As WASM's and NAPI's
    /// `getNodegroupObjects`.
    fn get_nodegroup_objects(&self, py: Python) -> PyResult<Py<PyAny>> {
        let model = self.model()?;
        let nodegroups: BTreeMap<&String, &StaticNodegroup> =
            alizarin_core::ModelAccess::get_nodegroups(&*model)
                .into_iter()
                .flatten()
                .map(|(id, ng)| (id, ng.as_ref()))
                .collect();
        Self::to_py(py, &nodegroups)
    }

    /// The nodegroup ids, in order. As WASM's and NAPI's `getNodegroupIds`.
    fn get_nodegroup_ids(&self) -> PyResult<Vec<String>> {
        let model = self.model()?;
        Ok(alizarin_core::sorted_serde::sorted_keys(
            alizarin_core::ModelAccess::get_nodegroups(&*model)
                .into_iter()
                .flat_map(|nodegroups| nodegroups.keys()),
        ))
    }

    /// A nodegroup's name: its grouping node's (core's rule). As WASM's and
    /// NAPI's `getNodegroupName`.
    fn get_nodegroup_name(&self, nodegroup_id: &str) -> PyResult<String> {
        self.model()?
            .nodegroup_name(nodegroup_id)
            .map_err(Self::not_found)
    }

    /// `get_node_objects`, as WASM's and NAPI's `nodes` getter.
    #[getter]
    fn nodes(&self, py: Python) -> PyResult<Py<PyAny>> {
        self.get_node_objects(py)
    }

    /// `get_node_objects_by_alias`, as WASM's and NAPI's `nodesByAlias`.
    #[getter]
    fn nodes_by_alias(&self, py: Python) -> PyResult<Py<PyAny>> {
        self.get_node_objects_by_alias(py)
    }

    /// `get_nodegroup_objects`, as WASM's and NAPI's `nodegroups` getter.
    #[getter]
    fn nodegroups(&self, py: Python) -> PyResult<Py<PyAny>> {
        self.get_nodegroup_objects(py)
    }

    /// `get_edges`, as WASM's and NAPI's `edges` getter.
    #[getter(edges)]
    fn edges_prop(&self, py: Python) -> PyResult<Py<PyAny>> {
        self.get_edges(py)
    }

    /// A pseudo node to navigate from: the root, or the node with `alias`.
    /// Core's, as WASM and NAPI use.
    #[pyo3(signature = (alias=None))]
    fn create_pseudo_node(&self, alias: Option<&str>) -> PyResult<PyPseudoNode> {
        let model = self.model()?;
        match alias {
            Some(alias) => alizarin_core::PseudoNodeCore::by_alias(alias, &*model),
            None => alizarin_core::PseudoNodeCore::root(&*model),
        }
        .map(|core| PyPseudoNode { core })
        .map_err(PyErr::new::<pyo3::exceptions::PyValueError, _>)
    }

    /// `parent`'s child `child`, which records `parent` as its parent.
    fn create_pseudo_node_child(
        &self,
        child: &str,
        parent: PyRef<'_, PyPseudoNode>,
    ) -> PyResult<PyPseudoNode> {
        let model = self.model()?;
        parent
            .core
            .child(child, &*model)
            .map(|core| PyPseudoNode { core })
            .map_err(PyErr::new::<pyo3::exceptions::PyValueError, _>)
    }

    /// All nodes, as {id: node}. As WASM's and NAPI's `getNodeObjects`.
    fn get_node_objects(&self, py: Python) -> PyResult<Py<PyAny>> {
        let model = self.model()?;
        let nodes: BTreeMap<&String, &StaticNode> = alizarin_core::ModelAccess::get_nodes(&*model)
            .into_iter()
            .flatten()
            .map(|(id, node)| (id, node.as_ref()))
            .collect();
        Self::to_py(py, &nodes)
    }

    /// The edges, as {node_id: [child_node_id, ...]}. As WASM's and NAPI's
    /// `getEdges`.
    fn get_edges(&self, py: Python) -> PyResult<Py<PyAny>> {
        let model = self.model()?;
        let edges: BTreeMap<&String, &Vec<String>> = alizarin_core::ModelAccess::get_edges(&*model)
            .into_iter()
            .flatten()
            .collect();
        Self::to_py(py, &edges)
    }

    /// All nodes, as {alias: node}. As WASM's and NAPI's
    /// `getNodeObjectsByAlias`.
    fn get_node_objects_by_alias(&self, py: Python) -> PyResult<Py<PyAny>> {
        let model = self.model()?;
        let nodes: BTreeMap<&String, &StaticNode> = model
            .get_nodes_by_alias()
            .into_iter()
            .flatten()
            .map(|(alias, node)| (alias, node.as_ref()))
            .collect();
        Self::to_py(py, &nodes)
    }

    /// Set permitted nodegroups with support for both boolean and conditional rules.
    ///
    /// Accepts a dict where values can be:
    /// - bool: True/False for simple allow/deny
    /// - dict: {"path": ".data.uuid.field", "allowed": ["value1", "value2"]}
    ///   for conditional filtering based on tile data
    ///
    /// Raises ValueError if any permission rule is invalid.
    fn set_permitted_nodegroups(&mut self, py: Python, permissions: Py<PyAny>) -> PyResult<()> {
        let perms = instance_wrapper_py::parse_permissions_dict(py, &permissions)?;
        alizarin_core::set_model_permissions(&self.graph_id, perms)
            .map_err(PyErr::new::<pyo3::exceptions::PyValueError, _>)
    }

    /// Each nodegroup's effective rule (its own, else the default) and the
    /// root's: a bool, or a {path, allowed} dict. As core's
    /// `PermissionRule::rules_to_json`, NAPI's and WASM's `getPermittedNodegroups`.
    fn get_permitted_nodegroups(&self, py: Python) -> PyResult<Py<PyAny>> {
        let rules = alizarin_core::PermissionRule::rules_to_json(
            self.model()?.get_permitted_nodegroups_rules(),
        );
        Self::to_py(py, &rules)
    }

    /// Whether nodegroups without an explicit rule are permitted. As NAPI's
    /// and WASM's `setDefaultAllowAllNodegroups`.
    fn set_default_allow_all_nodegroups(&mut self, default_allow: bool) -> PyResult<()> {
        alizarin_core::set_model_default_allow(&self.graph_id, default_allow)
            .map_err(PyErr::new::<pyo3::exceptions::PyValueError, _>)
    }

    /// Check if a nodegroup is permitted (for nodegroup-level filtering)
    fn is_nodegroup_permitted(&self, nodegroup_id: &str) -> bool {
        self.model()
            .is_ok_and(|model| model.is_nodegroup_permitted(nodegroup_id))
    }

    /// Prune graph to only include permitted nodegroups.
    #[pyo3(signature = (keep_functions=None))]
    fn prune_graph(&mut self, keep_functions: Option<Vec<String>>) -> PyResult<()> {
        alizarin_core::update_model(&self.graph_id, |model| {
            model.prune_graph(keep_functions.as_deref())
        })
        .map_err(|e| {
            PyErr::new::<pyo3::exceptions::PyRuntimeError, _>(format!(
                "Failed to prune graph: {}",
                e
            ))
        })
    }

    /// The model's graph, as a dict. As WASM's and NAPI's `graph` getter, a
    /// ValueError for a layered model, which has no one graph.
    #[getter]
    fn graph(&self, py: Python) -> PyResult<Py<PyAny>> {
        let model = self.model()?;
        let graph = model
            .get_graph()
            .require_static("its graph")
            .map_err(PyErr::new::<pyo3::exceptions::PyValueError, _>)?;
        pythonize::pythonize(py, &**graph)
            .map(Bound::unbind)
            .map_err(|e| {
                PyErr::new::<pyo3::exceptions::PyValueError, _>(format!(
                    "Failed to convert graph to Python: {}",
                    e
                ))
            })
    }
}

// parse_conditional_rule removed — permission parsing is now centralised
// in instance_wrapper_py::parse_permissions_dict

/// Check loaded business data's concept values, as a CSV build checks them
///
/// Each `concept`/`concept-list` value is looked up in its node's
/// `rdmCollection` in the global RDM cache (an RDM cache's own
/// `validate_concept_values` uses that cache first).
///
/// Args:
///     resources_json: Resources as JSON (an array, or a business data file)
///     graph_id: Graph ID (must be registered via register_graph first)
///
/// Returns:
///     {"diagnostics": [{resourceinstanceid, tileid, node, value, message}],
///      "unchecked_collections": [ids no cache held]}
#[gen_stub_pyfunction]
#[pyfunction]
fn validate_concept_values(
    py: Python,
    resources_json: &str,
    graph_id: &str,
) -> PyResult<Py<PyAny>> {
    let validation =
        alizarin_core::validate_concept_values_from_json(resources_json, graph_id, None)
            .map_err(PyErr::new::<pyo3::exceptions::PyValueError, _>)?;
    pythonize::pythonize(py, &validation)
        .map(Bound::unbind)
        .map_err(|e| PyErr::new::<pyo3::exceptions::PyValueError, _>(e.to_string()))
}

/// Register a graph in the core registry for batch_merge_resources descriptor computation
///
/// Call this once per graph before using batch_merge_resources with recompute_descriptors=True.
/// The graph will be looked up by its graph_id when computing descriptors.
///
/// Args:
///     graph_json: Graph model as JSON string (can be direct object or {"graph": [...]})
///
/// Returns:
///     The graph_id that was registered
#[gen_stub_pyfunction]
#[pyfunction]
#[pyo3(signature = (graph_json,))]
fn register_graph(graph_json: String) -> PyResult<String> {
    alizarin_core::register_graph_from_json(&graph_json)
        .map_err(PyErr::new::<pyo3::exceptions::PyValueError, _>)
}

/// Register a base graph and its overlays as one layered graph under the
/// base's id, replacing what was registered there, as WASM's and NAPI's
/// registerLayeredGraph.
///
/// Args:
///     base_json: The base graph as JSON (the graph, or {"graph": [...]})
///     overlays_json: A JSON array of overlay graphs, lowest first
///     strict: When false, a node its layers configure differently, whose
///         datatype has no merge, keeps the topmost layer's config, as
///         layered_graph_warnings reports, rather than failing
///
/// Returns:
///     The base's graph_id
#[gen_stub_pyfunction]
#[pyfunction]
#[pyo3(signature = (base_json, overlays_json, strict=true))]
fn register_layered_graph(
    base_json: String,
    overlays_json: String,
    strict: bool,
) -> PyResult<String> {
    alizarin_core::register_layered_graph_from_json(&base_json, &overlays_json, strict)
        .map_err(PyErr::new::<pyo3::exceptions::PyValueError, _>)
}

/// What composing a registered graph's layers set aside (an overlay's
/// lifecycle, a node's config kept from the topmost layer): none for a plain
/// graph.
#[gen_stub_pyfunction]
#[pyfunction]
fn layered_graph_warnings(graph_id: &str) -> PyResult<Vec<String>> {
    alizarin_core::layered_graph_warnings(graph_id)
        .map_err(PyErr::new::<pyo3::exceptions::PyValueError, _>)
}

/// A registered graph's metadata, as a dict (a layered graph's base's, with
/// the merged counts), for a model's WKRM. As WASM's and NAPI's getGraphMeta.
#[gen_stub_pyfunction]
#[pyfunction]
#[pyo3(signature = (graph_id,))]
fn get_graph_meta(py: Python, graph_id: String) -> PyResult<Py<PyAny>> {
    let meta = alizarin_core::registered_graph_meta(&graph_id)
        .map_err(PyErr::new::<pyo3::exceptions::PyKeyError, _>)?;
    pythonize::pythonize(py, &meta)
        .map(Bound::unbind)
        .map_err(|e| PyErr::new::<pyo3::exceptions::PyValueError, _>(e.to_string()))
}

/// Run a resource's Aggregate functions over a business-data file, streamed one
/// resource at a time (so a large layer is never held in memory).
///
/// The resource's graph and its members' graphs must be registered
/// (`register_graph`). The resource itself is left out of the slice if the file
/// contains it.
///
/// Args:
///     resource_json: The resource (e.g. a Layer resource) as JSON
///     business_data_path: A `{"business_data": {"resources": [...]}}` file
///
/// Returns:
///     The resource as JSON, with its Aggregate node values written
#[gen_stub_pyfunction]
#[pyfunction]
fn apply_aggregate_functions_from_file(
    resource_json: &str,
    business_data_path: &str,
) -> PyResult<String> {
    let invalid = |e: String| PyErr::new::<pyo3::exceptions::PyValueError, _>(e);
    let mut resource: AlizarinStaticResource = serde_json::from_str(resource_json)
        .map_err(|e| invalid(format!("invalid resource: {e}")))?;
    alizarin_core::apply_aggregate_functions_to_resource(
        &mut resource,
        &alizarin_core::BusinessDataFileSlice::new(business_data_path),
        &build_extension_registry(),
    )
    .map_err(invalid)?;
    serde_json::to_string(&resource).map_err(|e| invalid(e.to_string()))
}

/// Whether any value folded into a summary could match a predicate.
///
/// Conservative: False only when certain, so whatever the summary covers (e.g.
/// a Layer whose Aggregate node value it is) can be skipped. Predicates:
/// `{"range": {"min", "max"}}` for number/date/edtf, or a handler's own (geo:
/// `{"bbox": [minx, miny, maxx, maxy]}`); anything undecidable gives True. A
/// null summary folded nothing. Equivalent to WASM's and NAPI's `foldMayMatch`.
///
/// Args:
///     datatype: The datatype the summary folds (e.g. "number")
///     summary: The fold summary as JSON
///     predicate: The predicate as JSON
///     config: The node's config as JSON, if any
#[gen_stub_pyfunction]
#[pyfunction]
#[pyo3(signature = (datatype, summary, predicate, config=None))]
fn fold_may_match(
    datatype: &str,
    summary: &str,
    predicate: &str,
    config: Option<&str>,
) -> PyResult<bool> {
    let parse = |what: &str, json: &str| -> PyResult<serde_json::Value> {
        serde_json::from_str(json).map_err(|e| {
            PyErr::new::<pyo3::exceptions::PyValueError, _>(format!("invalid {what}: {e}"))
        })
    };
    let config = config.map(|c| parse("config", c)).transpose()?;
    Ok(alizarin_core::datatype_fold::fold_may_match(
        datatype,
        &parse("summary", summary)?,
        &parse("predicate", predicate)?,
        config.as_ref(),
        Some(&build_extension_registry()),
    ))
}

/// Override a registered graph's descriptor template, in place: a
/// migration's change is the `SetDescriptorTemplate` mutation.
///
/// Creates or updates the descriptor function config for the given type.
/// The nodegroup_id is inferred from the <Node Name> placeholders in the template.
/// All placeholder nodes must belong to exactly one nodegroup.
///
/// Args:
///     graph_id: The graph ID to update
///     descriptor_type: Type name (e.g. "slug", "name", "description", "map_popup")
///     string_template: Template string with <Node Name> placeholders
#[gen_stub_pyfunction]
#[pyfunction]
#[pyo3(signature = (graph_id, descriptor_type, string_template))]
fn override_descriptor_template(
    graph_id: &str,
    descriptor_type: &str,
    string_template: &str,
) -> PyResult<()> {
    alizarin_core::override_registered_graph_descriptor_template(
        graph_id,
        descriptor_type,
        string_template,
    )
    .map_err(PyErr::new::<pyo3::exceptions::PyValueError, _>)
}

/// Register a datatype as a list type.
///
/// List types are datatypes where the array IS the value (not multiple items).
/// Extensions should call this at initialization for their custom list datatypes.
///
/// Example:
///     alizarin.register_list_datatype("reference")  # CLM reference type
#[gen_stub_pyfunction]
#[pyfunction]
fn register_list_datatype(datatype: &str) {
    alizarin_core::register_list_datatype(datatype);
}

/// Check if a datatype is a registered list type.
///
/// Returns True if arrays for this datatype should be treated as single values
/// rather than iterated over during tree-to-tiles conversion.
#[gen_stub_pyfunction]
#[pyfunction]
fn is_list_datatype(datatype: &str) -> bool {
    alizarin_core::is_list_datatype(datatype)
}

/// Get all registered list datatypes.
#[gen_stub_pyfunction]
#[pyfunction]
fn list_datatypes() -> Vec<String> {
    alizarin_core::list_datatypes()
}

// =============================================================================
// Widget Registry Functions
// =============================================================================

/// Register a widget mapping for a datatype.
///
/// Extensions should call this at initialization to register their custom
/// datatype-to-widget mappings. This allows `get_default_widget_for_datatype`
/// in graph mutations to find the correct widget for extension datatypes.
///
/// Example:
///     # In CLM extension initialization:
///     alizarin.register_widget_for_datatype("reference", "reference-select-widget")
///     alizarin.register_widget_for_datatype("reference-list", "reference-multiselect-widget")
#[gen_stub_pyfunction]
#[pyfunction]
fn register_widget_for_datatype(datatype: &str, widget_name: &str) {
    alizarin_core::register_widget_for_datatype(datatype, widget_name);
}

/// Get the registered widget name for a datatype.
///
/// Returns None if no widget is registered for this datatype.
#[gen_stub_pyfunction]
#[pyfunction]
fn get_widget_for_datatype(datatype: &str) -> Option<String> {
    alizarin_core::get_widget_for_datatype(datatype)
}

/// Register a widget definition.
///
/// Extensions should call this at initialization to register their custom widgets.
/// This allows the mutation system to find extension widgets when creating
/// nodes with extension datatypes.
///
/// Args:
///     widget_id: UUID of the widget (should be a valid UUID string)
///     widget_name: Name of the widget (e.g., "reference-select-widget")
///     datatype: The datatype this widget handles
///     default_config_json: JSON string of default config (or "{}" for empty)
///
/// Example:
///     # In CLM extension initialization:
///     alizarin.register_widget(
///         "10000000-0000-0000-0000-000000000017",
///         "reference-select-widget",
///         "reference",
///         '{"placeholder": "Select a reference"}'
///     )
#[gen_stub_pyfunction]
#[pyfunction]
fn register_widget(widget_id: &str, widget_name: &str, datatype: &str, default_config_json: &str) {
    let widget =
        alizarin_core::RegisteredWidget::new(widget_id, widget_name, datatype, default_config_json);
    alizarin_core::register_widget(widget);
}

/// Get all registered widget names.
#[gen_stub_pyfunction]
#[pyfunction]
fn registered_widgets() -> Vec<String> {
    alizarin_core::registered_widgets()
}

/// Get all registered widget mappings (datatype -> widget_name).
#[gen_stub_pyfunction]
#[pyfunction]
fn widget_mappings() -> Vec<(String, String)> {
    alizarin_core::widget_mappings()
}

/// Get the JSON representation of a registered graph.
///
/// The output is deterministic (sorted keys) for reliable git diffing.
///
/// Args:
///     graph_id: The UUID of the graph to retrieve
///
/// Returns:
///     The graph as a JSON string
///
/// Raises:
///     ValueError: If the graph is not registered
///
/// Example:
///     graph_json = get_graph_json("12345678-1234-1234-1234-123456789012")
///     data = json.loads(graph_json)
#[gen_stub_pyfunction]
#[pyfunction]
#[pyo3(signature = (graph_id,))]
fn get_graph_json(graph_id: String) -> PyResult<String> {
    alizarin_core::registered_graph_json(&graph_id)
        .map_err(PyErr::new::<pyo3::exceptions::PyValueError, _>)
}

/// Get a simplified schema view of a registered graph showing node aliases and structure.
///
/// Returns a nested dictionary representing the tree structure with:
/// - Keys are node aliases (or nodeid if no alias)
/// - Values are dicts with 'datatype', 'nodeid', optionally 'required', and 'children'
///
/// Useful for understanding what keys are available in batch_tiles_to_trees output.
///
/// Args:
///     graph_id: The graph UUID that was returned from register_graph()
///
/// Returns:
///     dict: Nested structure showing node hierarchy with aliases and datatypes
///
/// Example:
///     schema = get_graph_schema("12345678-1234-1234-1234-123456789012")
///     print(json.dumps(schema, indent=2))
#[gen_stub_pyfunction]
#[pyfunction]
#[pyo3(signature = (graph_id,))]
fn get_graph_schema(py: Python, graph_id: String) -> PyResult<Py<PyAny>> {
    let graph = get_registered_static_graph(&graph_id, "its schema")?;
    let schema = graph.get_schema();
    pythonize::pythonize(py, &schema)
        .map(Bound::unbind)
        .map_err(|e| {
            PyErr::new::<pyo3::exceptions::PyValueError, _>(format!(
                "Failed to convert to Python: {}",
                e
            ))
        })
}

/// Merge multiple resources with the same resourceinstanceid into one
///
/// Concatenates tiles from all resources, detecting and warning about duplicate tileids.
/// All resources must have the same resourceinstanceid.
///
/// Args:
///     resources_json: JSON string containing array of StaticResource objects
///
/// Returns:
///     Dict with 'resource' (merged StaticResource) and 'warnings' (list of duplicate warnings)
#[gen_stub_pyfunction]
#[pyfunction]
#[pyo3(signature = (resources_json,))]
fn merge_resources(py: Python, resources_json: String) -> PyResult<Py<PyAny>> {
    let result = alizarin_core::merge_resources_from_json(&resources_json)
        .map_err(PyErr::new::<pyo3::exceptions::PyValueError, _>)?;
    pythonize::pythonize(py, &result)
        .map(Bound::unbind)
        .map_err(|e| {
            PyErr::new::<pyo3::exceptions::PyValueError, _>(format!(
                "Failed to convert to Python: {}",
                e
            ))
        })
}

/// Batch merge resources from multiple JSON strings
///
/// Takes an array of JSON strings. Each string can be:
/// - An array of StaticResource objects: [{...}, {...}]
/// - A single StaticResource object: {resourceinstance: {...}, tiles: [...]}
/// - A BusinessDataWrapper: {business_data: {resources: [...]}}
///
/// Groups all resources by resourceinstanceid and merges each group.
///
/// Args:
///     batches_json: List of JSON strings containing resources in any supported format
///     recompute_descriptors: If True, recomputes descriptors from merged tiles using
///         graphs from the registry. Graphs must be registered first.
///     strict: If True (default), raises ValueError on conflicting data when unifying
///         cardinality-1 tiles.
///
/// Returns:
///     Dict with 'resources' (list of merged StaticResources) and 'warnings' (list of warnings)
#[gen_stub_pyfunction]
#[pyfunction]
#[pyo3(signature = (batches_json, recompute_descriptors=false, strict=true))]
fn batch_merge_resources(
    py: Python,
    batches_json: Vec<String>,
    recompute_descriptors: bool,
    strict: bool,
) -> PyResult<Py<PyAny>> {
    let result = alizarin_core::batch_merge_resources_from_json(
        &batches_json,
        recompute_descriptors,
        strict,
    )
    .map_err(PyErr::new::<pyo3::exceptions::PyValueError, _>)?;
    batch_merge_result_to_py(py, result)
}

/// Merge resources from multiple JSON files, reading one file at a time.
///
/// Memory-efficient alternative to loading all files and calling batch_merge_resources.
/// Each file is read from disk, parsed, and the raw JSON is freed before the next file
/// is processed. Only the accumulated StaticResource structs persist between files.
///
/// If output_path is provided, writes the result directly to a JSON file from Rust
/// (avoiding the large Python dict conversion) and returns only warnings.
///
/// Args:
///     file_paths: List of paths to JSON files containing resources
///     chunk_size: Number of files to merge per flush (default 1 = flush after every file)
///     recompute_descriptors: If True, recomputes descriptors in a final pass
///     strict: If True (default), raises ValueError on conflicting data
///     output_path: If provided, writes result JSON to this path and returns warnings only
///
/// Returns:
///     If output_path is None: Dict with 'resources' and 'warnings'
///     If output_path is set: Dict with 'warnings' and 'output_path'
#[gen_stub_pyfunction]
#[pyfunction]
#[pyo3(signature = (file_paths, chunk_size=1, recompute_descriptors=true, strict=true, output_path=None))]
fn streamed_merge_from_files(
    py: Python,
    file_paths: Vec<String>,
    chunk_size: usize,
    recompute_descriptors: bool,
    strict: bool,
    output_path: Option<String>,
) -> PyResult<Py<PyAny>> {
    let merged = alizarin_core::streamed_merge_from_files(
        &file_paths,
        chunk_size,
        recompute_descriptors,
        strict,
        output_path.as_deref(),
    )
    .map_err(|e| {
        if e.io {
            PyErr::new::<pyo3::exceptions::PyIOError, _>(e.message)
        } else {
            PyErr::new::<pyo3::exceptions::PyValueError, _>(e.message)
        }
    })?;
    pythonize::pythonize(py, &merged)
        .map(Bound::unbind)
        .map_err(|e| PyErr::new::<pyo3::exceptions::PyValueError, _>(e.to_string()))
}

/// Convert a BatchMergeResult to a Python dict.
fn batch_merge_result_to_py(
    py: Python,
    result: alizarin_core::BatchMergeResult,
) -> PyResult<Py<PyAny>> {
    if let Some(ref error) = result.error {
        return Err(PyErr::new::<pyo3::exceptions::PyValueError, _>(
            error.clone(),
        ));
    }

    // Core's serialisation: {resources, warnings} (no error, as checked above).
    pythonize::pythonize(py, &result)
        .map(Bound::unbind)
        .map_err(|e| {
            PyErr::new::<pyo3::exceptions::PyValueError, _>(format!(
                "Failed to convert to Python: {}",
                e
            ))
        })
}

// ============================================================================
// Prebuild Exporter
// ============================================================================

/// The registered graphs `graph_ids` as prebuild files, `[{relativePath,
/// content}]`, in memory: core's, as WASM's and NAPI's `exportGraphs`.
#[gen_stub_pyfunction]
#[pyfunction]
fn export_graphs(py: Python, graph_ids: Vec<String>) -> PyResult<Py<PyAny>> {
    let files = alizarin_core::export_graphs(&graph_ids)
        .map_err(|e| PyErr::new::<pyo3::exceptions::PyRuntimeError, _>(e.to_string()))?;
    pythonize::pythonize(py, &files)
        .map(Bound::unbind)
        .map_err(|e| PyErr::new::<pyo3::exceptions::PyValueError, _>(e.to_string()))
}

/// Every registered graph as prebuild files, in memory: core's, as WASM's
/// and NAPI's `exportAllGraphs`.
#[gen_stub_pyfunction]
#[pyfunction]
fn export_all_graphs(py: Python) -> PyResult<Py<PyAny>> {
    let files = alizarin_core::export_all_graphs()
        .map_err(|e| PyErr::new::<pyo3::exceptions::PyRuntimeError, _>(e.to_string()))?;
    pythonize::pythonize(py, &files)
        .map(Bound::unbind)
        .map_err(|e| PyErr::new::<pyo3::exceptions::PyValueError, _>(e.to_string()))
}

/// Export registered graphs to a directory.
///
/// Classifies graphs as resource_models or branches based on `isresource`,
/// writes as `{"graph": [graph_data]}` JSON files with deterministically sorted keys.
#[gen_stub_pyfunction]
#[pyfunction]
#[pyo3(signature = (graph_ids, out_dir))]
fn export_graphs_to_dir(graph_ids: Vec<String>, out_dir: String) -> PyResult<Vec<String>> {
    alizarin_core::export_prebuild_to_directory(
        Some(&graph_ids),
        None,
        "",
        std::path::Path::new(&out_dir),
    )
    .map_err(|e| PyErr::new::<pyo3::exceptions::PyRuntimeError, _>(e.to_string()))
}

/// Export all registered graphs to a directory.
#[gen_stub_pyfunction]
#[pyfunction]
#[pyo3(signature = (out_dir,))]
fn export_all_graphs_to_dir(out_dir: String) -> PyResult<Vec<String>> {
    alizarin_core::export_prebuild_to_directory(None, None, "", std::path::Path::new(&out_dir))
        .map_err(|e| PyErr::new::<pyo3::exceptions::PyRuntimeError, _>(e.to_string()))
}

/// Prebuild export data, in memory (graphs only): core's
/// `{graphFiles, referenceDataFiles, businessDataFiles}`, as WASM's and NAPI's
/// `buildPrebuildExport`. `graph_ids` limits it (all registered without).
#[gen_stub_pyfunction]
#[pyfunction]
#[pyo3(signature = (base_uri, graph_ids=None))]
fn build_prebuild_export(
    py: Python,
    base_uri: &str,
    graph_ids: Option<Vec<String>>,
) -> PyResult<Py<PyAny>> {
    let data = alizarin_core::build_prebuild_export(graph_ids.as_deref(), None, base_uri)
        .map_err(|e| PyErr::new::<pyo3::exceptions::PyRuntimeError, _>(e.to_string()))?;
    pythonize::pythonize(py, &data)
        .map(Bound::unbind)
        .map_err(|e| PyErr::new::<pyo3::exceptions::PyValueError, _>(e.to_string()))
}

/// Export RDM collections from the global cache as SKOS XML files.
#[gen_stub_pyfunction]
#[pyfunction]
#[pyo3(signature = (out_dir, base_uri))]
fn export_collections_to_dir(out_dir: String, base_uri: String) -> PyResult<Vec<String>> {
    let cache = alizarin_core::get_global_rdm_cache_arc().ok_or_else(|| {
        PyErr::new::<pyo3::exceptions::PyRuntimeError, _>(
            "Global RDM cache not set. Call set_global_rdm_cache() first.",
        )
    })?;
    alizarin_core::export_collections_to_directory(
        &cache,
        &base_uri,
        std::path::Path::new(&out_dir),
    )
    .map_err(|e| PyErr::new::<pyo3::exceptions::PyRuntimeError, _>(e.to_string()))
}

/// Export a complete prebuild package (graphs + collections) to a directory.
#[gen_stub_pyfunction]
#[pyfunction]
#[pyo3(signature = (out_dir, base_uri, graph_ids=None))]
fn export_prebuild(
    out_dir: String,
    base_uri: String,
    graph_ids: Option<Vec<String>>,
) -> PyResult<Vec<String>> {
    let core_cache = alizarin_core::get_global_rdm_cache_arc();

    alizarin_core::export_prebuild_to_directory(
        graph_ids.as_deref(),
        core_cache.as_deref(),
        &base_uri,
        std::path::Path::new(&out_dir),
    )
    .map_err(|e| PyErr::new::<pyo3::exceptions::PyRuntimeError, _>(e.to_string()))
}

/// Import a prebuild/pkg directory: register graphs, load SKOS collections, and load ontologies.
///
/// This is the inverse of `export_prebuild`. It reads the directory structure and:
/// 1. Loads and registers all graphs from graphs/resource_models/ and graphs/branches/
/// 2. Parses SKOS XML from reference_data/collections/ and adds to the global RDM cache
/// 3. Loads ontology RDFS files from ontologies/ (if present) and returns a validator
///
/// Args:
///     prebuild_dir: Path to the prebuild or pkg directory
///     base_uri: Base URI for SKOS XML parsing (default: "http://localhost:8000/")
///
/// Returns:
///     dict with keys, as NAPI's importPrebuild (core's):
///         graphIds (list[str]): IDs of registered graphs
///         collectionIds (list[str]): IDs of loaded collections
///         collections (list[dict]): the collections
///         ontologyConfigs (list[dict]): the ontology configs
///     and, Python's alone:
///         ontologyValidator (OntologyValidator | None): validator if ontologies were found
#[gen_stub_pyfunction]
#[pyfunction]
#[pyo3(signature = (prebuild_dir, base_uri=alizarin_core::DEFAULT_PREBUILD_BASE_URI, extra_reference_data_dirs=None, extra_ontology_dirs=None))]
fn import_prebuild(
    py: Python,
    prebuild_dir: String,
    base_uri: &str,
    extra_reference_data_dirs: Option<Vec<String>>,
    extra_ontology_dirs: Option<Vec<String>>,
) -> PyResult<Py<PyAny>> {
    let extra_ref_strs: Option<Vec<&str>> = extra_reference_data_dirs
        .as_ref()
        .map(|v| v.iter().map(|s| s.as_str()).collect());
    let extra_ont_strs: Option<Vec<&str>> = extra_ontology_dirs
        .as_ref()
        .map(|v| v.iter().map(|s| s.as_str()).collect());

    let result = alizarin_core::import_prebuild(
        &prebuild_dir,
        base_uri,
        extra_ref_strs.as_deref(),
        extra_ont_strs.as_deref(),
    )
    .map_err(|e| PyErr::new::<pyo3::exceptions::PyRuntimeError, _>(e.to_string()))?;

    // Core's summary, as NAPI's importPrebuild, with the first ontology
    // validator alongside (an object, not data).
    let summary = pythonize::pythonize(py, &result.summary())
        .map(Bound::unbind)
        .map_err(|e| PyErr::new::<pyo3::exceptions::PyValueError, _>(e.to_string()))?;
    let dict = summary.cast_bound::<pyo3::types::PyDict>(py)?.clone();
    let ontology_validator: Option<graph_mutator_py::PyOntologyValidator> = result
        .ontology_validators
        .into_iter()
        .next()
        .map(graph_mutator_py::PyOntologyValidator::from_inner);
    dict.set_item("ontologyValidator", ontology_validator)?;
    Ok(dict.into())
}

/// Get IDs of all registered graphs.
#[gen_stub_pyfunction]
#[pyfunction]
fn get_registered_graph_ids() -> Vec<String> {
    alizarin_core::get_registered_graph_ids()
}

// The stub of the module's surface, written by `cargo run --bin stub_gen`.
pyo3_stub_gen::define_stub_info_gatherer!(stub_info);

/// Python module definition
#[pymodule(gil_used = true)]
fn alizarin(m: &Bound<'_, PyModule>) -> PyResult<()> {
    // Graph registry (for batch_merge_resources descriptor computation)
    m.add_function(wrap_pyfunction!(register_graph, m)?)?;
    m.add_function(wrap_pyfunction!(register_layered_graph, m)?)?;
    m.add_function(wrap_pyfunction!(layered_graph_warnings, m)?)?;
    m.add_function(wrap_pyfunction!(get_graph_meta, m)?)?;
    m.add_function(wrap_pyfunction!(apply_aggregate_functions_from_file, m)?)?;
    m.add_function(wrap_pyfunction!(fold_may_match, m)?)?;
    m.add_function(wrap_pyfunction!(get_graph_json, m)?)?;
    m.add_function(wrap_pyfunction!(get_graph_schema, m)?)?;
    m.add_function(wrap_pyfunction!(override_descriptor_template, m)?)?;
    m.add_function(wrap_pyfunction!(get_registered_graph_ids, m)?)?;

    // Prebuild exporter / importer
    m.add_function(wrap_pyfunction!(export_graphs, m)?)?;
    m.add_function(wrap_pyfunction!(export_all_graphs, m)?)?;
    m.add_function(wrap_pyfunction!(export_graphs_to_dir, m)?)?;
    m.add_function(wrap_pyfunction!(export_all_graphs_to_dir, m)?)?;
    m.add_function(wrap_pyfunction!(export_collections_to_dir, m)?)?;
    m.add_function(wrap_pyfunction!(export_prebuild, m)?)?;
    m.add_function(wrap_pyfunction!(build_prebuild_export, m)?)?;
    m.add_function(wrap_pyfunction!(import_prebuild, m)?)?;

    // List datatype registry (for datatypes where array IS the value)
    m.add_function(wrap_pyfunction!(register_list_datatype, m)?)?;
    m.add_function(wrap_pyfunction!(is_list_datatype, m)?)?;
    m.add_function(wrap_pyfunction!(list_datatypes, m)?)?;

    // Widget registry (for extension datatype -> widget mappings)
    m.add_function(wrap_pyfunction!(register_widget_for_datatype, m)?)?;
    m.add_function(wrap_pyfunction!(get_widget_for_datatype, m)?)?;
    m.add_function(wrap_pyfunction!(register_widget, m)?)?;
    m.add_function(wrap_pyfunction!(registered_widgets, m)?)?;
    m.add_function(wrap_pyfunction!(widget_mappings, m)?)?;

    // Low-level tree conversion functions (for compatibility)
    m.add_function(wrap_pyfunction!(tiles_to_json_tree, m)?)?;
    m.add_function(wrap_pyfunction!(build_tree_from_tiles, m)?)?;
    m.add_function(wrap_pyfunction!(json_tree_to_tiles, m)?)?;

    // Batch conversion functions (parallel processing with Rayon)
    m.add_function(wrap_pyfunction!(batch_trees_to_tiles, m)?)?;
    m.add_function(wrap_pyfunction!(batch_trees_to_row_sink, m)?)?;
    m.add_function(wrap_pyfunction!(batch_tiles_to_trees, m)?)?;
    m.add_function(wrap_pyfunction!(compose_resource_layers, m)?)?;
    m.add_function(wrap_pyfunction!(resource_lifecycle_state, m)?)?;
    m.add_function(wrap_pyfunction!(transition_resource_lifecycle, m)?)?;
    m.add_function(wrap_pyfunction!(canonical_static, m)?)?;
    m.add_function(wrap_pyfunction!(construct_static, m)?)?;
    m.add_function(wrap_pyfunction!(compare_nodes, m)?)?;
    m.add_function(wrap_pyfunction!(number_display, m)?)?;
    m.add_function(wrap_pyfunction!(describe_field, m)?)?;
    m.add_function(wrap_pyfunction!(render_markdown_fragment, m)?)?;
    m.add_function(wrap_pyfunction!(render_markdown_tree, m)?)?;
    m.add_function(wrap_pyfunction!(render_flat_markdown_tree, m)?)?;
    m.add_function(wrap_pyfunction!(render_elements_tree, m)?)?;
    m.add_function(wrap_pyfunction!(render_resource, m)?)?;
    m.add_function(wrap_pyfunction!(resource_id_for_key, m)?)?;
    m.add_function(wrap_pyfunction!(model_class_name, m)?)?;
    m.add_function(wrap_pyfunction!(resource_reference, m)?)?;
    m.add_function(wrap_pyfunction!(resource_links, m)?)?;
    m.add_function(wrap_pyfunction!(release_model, m)?)?;
    m.add_function(wrap_pyfunction!(registered_model_count, m)?)?;
    m.add_function(wrap_pyfunction!(quantize_edtf, m)?)?;
    m.add_function(wrap_pyfunction!(describe_field_group, m)?)?;
    m.add_function(wrap_pyfunction!(resources_from_business_data_json, m)?)?;
    m.add_function(wrap_pyfunction!(summaries_from_business_data_json, m)?)?;
    m.add_function(wrap_pyfunction!(summary_to_metadata, m)?)?;
    m.add_function(wrap_pyfunction!(static_resource_from_summary, m)?)?;
    m.add_function(wrap_pyfunction!(cards_to_json_tree, m)?)?;

    // Streaming iterator (low memory, processes one tree at a time)
    m.add_class::<TreeToTilesIterator>()?;

    // Resource registry (for relationship resolution and cache population)
    m.add_class::<ResourceRegistry>()?;

    // Resource merging (combine tiles from multiple resources)
    m.add_function(wrap_pyfunction!(merge_resources, m)?)?;
    m.add_function(wrap_pyfunction!(batch_merge_resources, m)?)?;
    m.add_function(wrap_pyfunction!(streamed_merge_from_files, m)?)?;

    // Label resolution (resolve concept labels to UUIDs before conversion)
    m.add_function(wrap_pyfunction!(validate_concept_values, m)?)?;

    // Wrapper classes
    m.add_class::<PyResourceModelWrapper>()?;
    m.add_class::<PyPseudoNode>()?;

    // Utility functions

    // Extension type handler registration
    m.add_function(wrap_pyfunction!(register_extension_handler, m)?)?;
    m.add_function(wrap_pyfunction!(register_derive_provider, m)?)?;
    m.add_function(wrap_pyfunction!(has_derive_provider, m)?)?;
    m.add_function(wrap_pyfunction!(has_extension_handler, m)?)?;
    m.add_function(wrap_pyfunction!(coerce_with_extension, m)?)?;
    m.add_function(wrap_pyfunction!(has_display_renderer, m)?)?;
    m.add_function(wrap_pyfunction!(unregister_extension_handler, m)?)?;
    m.add_function(wrap_pyfunction!(render_display_with_extension, m)?)?;
    m.add_function(wrap_pyfunction!(extension_resolve_markers, m)?)?;
    m.add_function(wrap_pyfunction!(get_registered_extension_handlers, m)?)?;

    // Node configuration management (Phase 0 of type coercion)
    node_config_py::register_module(m)?;

    // RDM cache for concept collections (Phase 0 of type coercion)
    rdm_cache_py::register_module(m)?;

    // Type coercion functions (Phase 1: simple scalars)
    type_coercion_py::register_module(m)?;

    // Rust-backed pseudo values (single source of truth for matching_entries)
    pseudo_value_py::register_module(m)?;

    // Rust-backed instance wrapper (tile processing, pseudo cache population)
    instance_wrapper_py::register_module(m)?;

    // Graph mutation API (JSON-based)
    graph_mutator_py::register_module(m)?;

    // SKOS RDF/XML parsing and serialization
    skos_py::register_module(m)?;

    Ok(())
}

#[cfg(test)]
mod tests {
    use alizarin_core::string_utils::{camel_to_snake, transform_keys_to_snake};

    #[test]
    fn test_camel_to_snake_simple() {
        assert_eq!(camel_to_snake("camelCase"), "camel_case");
        assert_eq!(camel_to_snake("firstName"), "first_name");
        assert_eq!(camel_to_snake("lastName"), "last_name");
    }

    #[test]
    fn test_camel_to_snake_already_snake() {
        assert_eq!(camel_to_snake("snake_case"), "snake_case");
        assert_eq!(camel_to_snake("first_name"), "first_name");
    }

    #[test]
    fn test_camel_to_snake_single_word() {
        assert_eq!(camel_to_snake("name"), "name");
        assert_eq!(camel_to_snake("Name"), "name");
    }

    #[test]
    fn test_camel_to_snake_mixed() {
        // Note: The current implementation treats each uppercase letter as a word boundary
        // This is correct for standard camelCase used in JSON keys
        assert_eq!(camel_to_snake("graphId"), "graph_id");
        assert_eq!(camel_to_snake("resourceInstanceId"), "resource_instance_id");
        assert_eq!(camel_to_snake("nodeGroupId"), "node_group_id");
    }

    #[test]
    fn test_transform_keys_nested() {
        let input = serde_json::json!({
            "firstName": "John",
            "lastName": "Doe",
            "contactInfo": {
                "emailAddress": "john@example.com",
                "phoneNumber": "123-456"
            },
            "addresses": [
                {"streetName": "Main St", "zipCode": "12345"}
            ]
        });

        let result = transform_keys_to_snake(input);

        assert_eq!(result["first_name"], "John");
        assert_eq!(result["last_name"], "Doe");
        assert_eq!(result["contact_info"]["email_address"], "john@example.com");
        assert_eq!(result["contact_info"]["phone_number"], "123-456");
        assert_eq!(result["addresses"][0]["street_name"], "Main St");
        assert_eq!(result["addresses"][0]["zip_code"], "12345");
    }
}
