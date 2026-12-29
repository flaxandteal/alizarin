/// PyO3 bindings for ResourceInstanceWrapperCore from alizarin-core
///
/// Provides Python bindings for the platform-agnostic instance wrapper logic,
/// enabling Python to use the same tile processing and pseudo cache population
/// as the WASM implementation.
use pyo3::prelude::*;
use pyo3::types::PyDict;
use pyo3::IntoPyObjectExt;
use pyo3_stub_gen::derive::*;
use std::collections::HashMap;
use std::sync::Arc;

use alizarin_core::renderers::{render_resource, RenderFormat, RenderRequest};
use alizarin_core::GraphLookup;
use alizarin_core::{
    GraphModelAccess, PermissionRule, PopulateResult as CorePopulateResult, PseudoListCore,
    ResourceInstanceWrapperCore, SemanticChildError, SemanticChildResult, StaticTile,
};

use crate::node_config_py::PyNodeConfigManager;
use crate::pseudo_value_py::{PyPseudoList, PyPseudoValue};

// =============================================================================
// Permission parsing (shared logic)
// =============================================================================

/// Parse a Python dict of permissions into `HashMap<String, PermissionRule>`.
///
/// Each value may be a `bool` or a `{path: str, allowed: [str]}` dict for
/// conditional rules, matching the format accepted by `PyResourceModelWrapper`.
pub(crate) fn parse_permissions_dict(
    py: Python,
    permissions: &Py<PyAny>,
) -> PyResult<HashMap<String, PermissionRule>> {
    let dict = permissions.cast_bound::<PyDict>(py).map_err(|_| {
        PyErr::new::<pyo3::exceptions::PyTypeError, _>("permissions must be a dict")
    })?;
    // To JSON, then core's one strict parser, as on WASM and NAPI.
    let json = crate::python_json::python_to_json(py, dict.as_any())?;
    PermissionRule::rules_from_json(&json).map_err(PyErr::new::<pyo3::exceptions::PyValueError, _>)
}

// =============================================================================
// ModelAccess — uses GraphModelAccess from alizarin-core
// =============================================================================

// GraphModelAccess (imported from alizarin_core) provides the ModelAccess
// implementation built from a StaticGraph. Previously this was a local
// RegistryModelAccess struct with identical logic.

// =============================================================================
// PyResourceInstanceWrapperCore - Python wrapper
// =============================================================================

/// The shared model core holds for `graph_id`, registered by its model wrapper.
pub(crate) fn model_for(graph_id: &str) -> PyResult<Arc<GraphModelAccess>> {
    alizarin_core::get_model(graph_id).ok_or_else(|| {
        PyErr::new::<pyo3::exceptions::PyKeyError, _>(format!(
            "No model registered for graph '{graph_id}'. Create its model wrapper first."
        ))
    })
}

/// The resolvers and language a display-mode card serialization uses.
struct CardDisplay<'a> {
    ncm: Option<&'a alizarin_core::node_config::NodeConfigManager>,
    registry: Option<&'a alizarin_core::StaticResourceRegistry>,
    language: String,
}

/// A semantic-child error as a Python exception, keeping core's text
/// (`TILES_NOT_LOADED:<nodegroups>` for the lazy loader), as on NAPI/WASM.
fn sc_err(e: SemanticChildError) -> PyErr {
    match e {
        e @ SemanticChildError::TilesNotLoaded { .. } => {
            PyErr::new::<pyo3::exceptions::PyRuntimeError, _>(e.to_string())
        }
        SemanticChildError::ChildNotFound { alias } => {
            PyErr::new::<pyo3::exceptions::PyKeyError, _>(format!(
                "Child node not found: {}",
                alias
            ))
        }
        SemanticChildError::TilesNotInitialized => {
            PyErr::new::<pyo3::exceptions::PyRuntimeError, _>("Tiles not initialized")
        }
        SemanticChildError::ModelNotInitialized(msg) => {
            PyErr::new::<pyo3::exceptions::PyRuntimeError, _>(format!(
                "Model not initialized: {}",
                msg
            ))
        }
        SemanticChildError::Other(msg) => PyErr::new::<pyo3::exceptions::PyRuntimeError, _>(msg),
    }
}

/// Python wrapper for ResourceInstanceWrapperCore.
///
/// It holds no model of its own: it looks up its graph's shared model on each
/// use, so it sees permission changes and prunes made after it was created.
///
/// Provides Rust-backed instance wrapper with the same capabilities as WASM,
/// enabling cross-model traversal and proper tile processing in Python.
#[gen_stub_pyclass]
#[pyclass(name = "RustResourceInstanceWrapperCore")]
pub struct PyResourceInstanceWrapperCore {
    inner: ResourceInstanceWrapperCore,
    graph_id: String,
}

impl PyResourceInstanceWrapperCore {
    /// This instance's model, as it is now.
    fn model(&self) -> PyResult<Arc<GraphModelAccess>> {
        model_for(&self.inner.model_id)
    }

    /// Set a compiled-in tile source, tried before the host's loader
    /// (`fetch_from_tile_source`). Rust-only, as on NAPI and WASM: for a
    /// binary that compiles alizarin and a tile backend together.
    pub fn set_tile_source(&mut self, source: Arc<dyn alizarin_core::TileSource>) {
        self.inner.tile_source = Some(source);
    }

    /// Remove the compiled-in tile source.
    pub fn clear_tile_source(&mut self) {
        self.inner.tile_source = None;
    }

    /// Core's `serialize_cards`, in display mode with `display`'s resolvers
    /// (concept labels through the global RDM cache): what the
    /// card-serialization methods share, as on NAPI and WASM.
    fn serialize_cards_with(
        &self,
        py: Python,
        card_id: Option<&str>,
        parent_tile_id: Option<&str>,
        parent_nodegroup_id: Option<&str>,
        max_depth: Option<usize>,
        display: Option<CardDisplay>,
    ) -> PyResult<Py<PyAny>> {
        let model = self.model()?;
        let result = match display {
            None => self.inner.serialize_cards(
                card_id,
                parent_tile_id,
                parent_nodegroup_id,
                max_depth,
                &model,
                None,
            ),
            Some(display) => {
                let opts = alizarin_core::SerializationOptions::display(&display.language);
                // Shared, not copied (get_global_rdm_cache copies it).
                let global_rdm = alizarin_core::get_global_rdm_cache_arc();
                let ext_registry = crate::build_extension_registry();
                let ser_ctx = alizarin_core::type_serialization::SerializationContext {
                    node_config: None,
                    external_resolver: global_rdm
                        .as_deref()
                        .map(|c| c as &dyn alizarin_core::type_serialization::ExternalResolver),
                    concept_lookup: None,
                    resource_resolver: display.registry.map(|r| {
                        r as &dyn alizarin_core::type_serialization::ResourceDisplayResolver
                    }),
                    extension_registry: Some(&ext_registry),
                };
                self.inner.serialize_cards(
                    card_id,
                    parent_tile_id,
                    parent_nodegroup_id,
                    max_depth,
                    &model,
                    Some(alizarin_core::card_traversal::CardSerializationParams {
                        opts: &opts,
                        ser_ctx: &ser_ctx,
                        node_config_manager: display.ncm,
                    }),
                )
            }
        }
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

    /// Core's `render_resource` as `format`, after the on-render derives:
    /// the one call every render method makes.
    fn render_as(
        &mut self,
        py: Python,
        format: RenderFormat,
        (node_config_manager, resource_registry): (
            Option<&crate::node_config_py::PyNodeConfigManager>,
            Option<&crate::ResourceRegistry>,
        ),
        options: Option<Bound<'_, PyAny>>,
    ) -> PyResult<Py<PyAny>> {
        let value_error = |e: String| PyErr::new::<pyo3::exceptions::PyValueError, _>(e);
        let model = self.model()?;
        self.inner.derive_on_render(&model);
        let options: serde_json::Value = match &options {
            Some(options) if !options.is_none() => pythonize::depythonize(options)
                .map_err(|e| value_error(format!("Invalid render options: {e}")))?,
            _ => serde_json::Value::Null,
        };
        let request = RenderRequest::from_json(options).map_err(value_error)?;
        let global_rdm = alizarin_core::get_global_rdm_cache_arc();
        let ext_registry = crate::build_extension_registry();
        let ser_ctx = alizarin_core::type_serialization::SerializationContext {
            node_config: None,
            external_resolver: global_rdm
                .as_deref()
                .map(|c| c as &dyn alizarin_core::type_serialization::ExternalResolver),
            concept_lookup: None,
            resource_resolver: resource_registry.map(|r| {
                r.inner() as &dyn alizarin_core::type_serialization::ResourceDisplayResolver
            }),
            extension_registry: Some(&ext_registry),
        };
        let rendered = render_resource(
            &self.inner,
            &model,
            format,
            &request,
            ser_ctx,
            node_config_manager.map(|m| m.inner()),
        )
        .map_err(value_error)?;
        pythonize::pythonize(py, &rendered)
            .map(Bound::unbind)
            .map_err(|e| value_error(format!("Failed to convert to Python: {e}")))
    }

    /// Serialise the resource as a node-hierarchy tree with `options`,
    /// populating from the loaded tiles first if needed: `to_json`'s.
    /// Display goes through core's `display_tree`.
    fn serialize(
        &self,
        py: Python,
        options: alizarin_core::SerializationOptions,
        node_config_manager: Option<&alizarin_core::node_config::NodeConfigManager>,
        resource_registry: Option<&alizarin_core::StaticResourceRegistry>,
    ) -> PyResult<Py<PyAny>> {
        // The model's graph: the registered one (plain or layered), or as
        // pruned since.
        let model = self.model()?;
        let graph = model.get_graph().clone();

        // Populated from the loaded tiles first if needed, as on NAPI and WASM.
        self.inner
            .ensure_populated(&*model)
            .map_err(|e| PyErr::new::<pyo3::exceptions::PyRuntimeError, _>(e.to_string()))?;

        let nodes_by_alias = graph.nodes_by_alias_arc().ok_or_else(|| {
            PyErr::new::<pyo3::exceptions::PyValueError, _>("Graph indices not built")
        })?;
        let edges = graph.edges_map().ok_or_else(|| {
            PyErr::new::<pyo3::exceptions::PyValueError, _>("Graph indices not built")
        })?;
        let root_alias = graph.root_node().alias.clone().unwrap_or_default();

        let cache = self.inner.pseudo_cache.read().map_err(|e| {
            PyErr::new::<pyo3::exceptions::PyRuntimeError, _>(format!("Cache lock failed: {}", e))
        })?;
        let root_list = cache.get(&root_alias).ok_or_else(|| {
            PyErr::new::<pyo3::exceptions::PyValueError, _>(format!(
                "Root pseudo not found in cache for alias '{}'",
                root_alias
            ))
        })?;

        let ext_registry = crate::build_extension_registry();
        let ser_ctx = alizarin_core::type_serialization::SerializationContext {
            node_config: None,
            external_resolver: None,
            concept_lookup: None,
            resource_resolver: resource_registry
                .map(|r| r as &dyn alizarin_core::type_serialization::ResourceDisplayResolver),
            extension_registry: Some(&ext_registry),
        };
        let ctx = alizarin_core::pseudo_value_core::VisitorContext {
            pseudo_cache: &*cache,
            nodes_by_alias,
            edges,
            depth: 0,
            max_depth: 50,
            serialization_options: options,
            serialization_context: ser_ctx,
            node_config_manager,
            matches: Default::default(),
            nodes_by_id: Default::default(),
            render_leaves: None,
        };

        let json = root_list.to_json(&ctx);
        pythonize::pythonize(py, &json)
            .map(Bound::unbind)
            .map_err(|e| {
                PyErr::new::<pyo3::exceptions::PyValueError, _>(format!(
                    "Failed to convert to Python: {}",
                    e
                ))
            })
    }
}

#[gen_stub_pymethods]
#[pymethods]
impl PyResourceInstanceWrapperCore {
    /// Create a new PyResourceInstanceWrapperCore
    ///
    /// Args:
    ///     graph_id: The graph ID (its model wrapper must exist), or a model
    ///         wrapper's `model_id`, to use that model rather than the
    ///         graph's latest
    #[new]
    fn new(graph_id: String) -> PyResult<Self> {
        // Its model must be registered; the instance builds nothing.
        model_for(&graph_id)?;

        let inner = ResourceInstanceWrapperCore::for_model(&graph_id);
        Ok(PyResourceInstanceWrapperCore {
            graph_id: inner.graph_id.clone(),
            inner,
        })
    }

    /// Load tiles into the wrapper
    ///
    /// Args:
    ///     tiles: JSON string of tiles array
    ///     assume_tiles_comprehensive_for_nodegroup: the resource's complete
    ///         set, so every nodegroup counts as loaded (as on NAPI/WASM)
    #[pyo3(signature = (tiles, assume_tiles_comprehensive_for_nodegroup=true))]
    fn load_tiles(
        &mut self,
        tiles: &str,
        assume_tiles_comprehensive_for_nodegroup: bool,
    ) -> PyResult<()> {
        let tiles: Vec<StaticTile> = serde_json::from_str(tiles).map_err(|e| {
            PyErr::new::<pyo3::exceptions::PyValueError, _>(format!(
                "Failed to parse tiles JSON: {}",
                e
            ))
        })?;

        let model = self.model()?;
        self.inner.load_permitted_tiles(tiles, &model);
        if assume_tiles_comprehensive_for_nodegroup {
            self.inner.mark_loaded_comprehensively(&model);
        }
        Ok(())
    }

    /// Append the tiles a lazy fetch returned for `nodegroup_id` (None: the
    /// whole resource), marking just that nodegroup loaded, even if it had no
    /// tiles (as on NAPI/WASM).
    #[pyo3(signature = (tiles, nodegroup_id=None))]
    fn append_fetched_tiles(&mut self, tiles: &str, nodegroup_id: Option<&str>) -> PyResult<()> {
        let tiles: Vec<StaticTile> = serde_json::from_str(tiles).map_err(|e| {
            PyErr::new::<pyo3::exceptions::PyValueError, _>(format!(
                "Failed to parse tiles JSON: {}",
                e
            ))
        })?;
        let model = self.model()?;
        self.inner.merge_fetched_tiles(tiles, nodegroup_id, &model);
        Ok(())
    }

    /// Append tiles, keeping those already loaded: the incremental counterpart
    /// to `load_tiles` (which replaces). Idempotent per `tileid`. Unless
    /// `assume_tiles_comprehensive_for_nodegroup` is false, they complete the
    /// resource, so every nodegroup counts as loaded. As NAPI's and WASM's
    /// `appendTiles`.
    ///
    /// Args:
    ///     tiles: JSON string of tiles array
    #[pyo3(signature = (tiles, assume_tiles_comprehensive_for_nodegroup=true))]
    fn append_tiles(
        &mut self,
        tiles: &str,
        assume_tiles_comprehensive_for_nodegroup: bool,
    ) -> PyResult<()> {
        let tiles: Vec<StaticTile> = serde_json::from_str(tiles).map_err(|e| {
            PyErr::new::<pyo3::exceptions::PyValueError, _>(format!(
                "Failed to parse tiles JSON: {}",
                e
            ))
        })?;

        let model = self.model()?;
        self.inner.merge_permitted_tiles(tiles, &model);
        if assume_tiles_comprehensive_for_nodegroup {
            self.inner.mark_loaded_comprehensively(&model);
        }
        Ok(())
    }

    /// Populate the pseudo cache
    ///
    /// Args:
    ///     lazy: If True, only populate on-demand
    ///     nodegroup_ids: List of nodegroup IDs to process
    ///     root_node_alias: Alias of the root node
    ///
    /// Returns:
    ///     Dict with 'values' (dict of alias -> RustPseudoList)
    fn populate(
        &mut self,
        lazy: bool,
        nodegroup_ids: Vec<String>,
        root_node_alias: String,
    ) -> PyResult<PyPopulateResult> {
        let model = self.model()?;
        let model = &*model;

        let result = self
            .inner
            .populate(lazy, &nodegroup_ids, &root_node_alias, model)
            .map_err(|e| {
                PyErr::new::<pyo3::exceptions::PyRuntimeError, _>(format!("Populate failed: {}", e))
            })?;

        Ok(PyPopulateResult::from_core(result))
    }

    /// Get a cached pseudo list by alias
    ///
    /// Args:
    ///     alias: The node alias
    ///
    /// Returns:
    ///     RustPseudoList if found, None otherwise
    fn get_cached_pseudo(&self, alias: &str) -> Option<PyPseudoList> {
        self.inner
            .get_cached_pseudo(alias)
            .map(PyPseudoList::from_core)
    }

    /// Check if a nodegroup is loaded
    fn is_nodegroup_loaded(&self, nodegroup_id: &str) -> bool {
        self.inner.is_nodegroup_loaded(nodegroup_id)
    }

    /// Switch lazy tile mode, as on NAPI/WASM: a nodegroup not yet loaded is
    /// then unknown, so semantic child lookups on it raise
    /// `TILES_NOT_LOADED:<nodegroup>` until its tiles are fetched
    /// (`append_fetched_tiles`). The Python wrapper's `populate(lazy=...)` sets it, and
    /// fetches what lookups list (`fetch_nodegroups`), as TypeScript does.
    fn set_lazy(&mut self, lazy: bool) {
        self.inner.set_lazy(lazy);
    }

    /// Whether lazy tile mode is on.
    fn is_lazy(&self) -> bool {
        self.inner.is_lazy()
    }

    /// The nodegroups to fetch before the children of `parent_node_id` can be
    /// read (in lazy mode; none otherwise), each once. Core's, as on NAPI and
    /// WASM.
    fn get_missing_nodegroups_for_children(&self, parent_node_id: &str) -> PyResult<Vec<String>> {
        let model = self.model()?;
        Ok(self.inner.missing_nodegroups_for_children(
            parent_node_id,
            &*model,
            self.inner.is_lazy(),
        ))
    }

    /// The nodegroups to fetch before `nodegroup_id` can be read (in lazy
    /// mode; none otherwise): itself and, for an on-load Derive target, its
    /// unloaded sources. Core's, as on NAPI and WASM.
    fn nodegroups_to_fetch(&self, nodegroup_id: &str) -> PyResult<Vec<String>> {
        let model = self.model()?;
        Ok(self.inner.nodegroups_to_fetch(nodegroup_id, &*model))
    }

    /// Raises ValueError if node `alias` can't be given a value here (unknown,
    /// semantic, derived, or a lazy nodegroup not loaded): what the ORM checks
    /// on assignment. Core's, as on NAPI and WASM.
    fn check_editable(&self, alias: &str) -> PyResult<()> {
        let model = self.model()?;
        self.inner
            .check_editable(alias, &model)
            .map_err(PyErr::new::<pyo3::exceptions::PyValueError, _>)
    }

    /// Apply and commit a batch of edits as the ORM recorded them (a JSON
    /// list of `{"op": "set" | "add" | "remove", ...}`), all or nothing,
    /// returning `{"upserted", "removed"}` as JSON. Core's, as on NAPI and
    /// WASM.
    fn apply_edits(&mut self, ops: &str) -> PyResult<String> {
        let ops: Vec<alizarin_core::EditOp> = serde_json::from_str(ops).map_err(|e| {
            PyErr::new::<pyo3::exceptions::PyValueError, _>(format!("invalid edits: {e}"))
        })?;
        let model = self.model()?;
        let delta = self
            .inner
            .apply_edits(&ops, &model)
            .map_err(PyErr::new::<pyo3::exceptions::PyValueError, _>)?;
        serde_json::to_string(&delta)
            .map_err(|e| PyErr::new::<pyo3::exceptions::PyValueError, _>(e.to_string()))
    }

    /// Fetch `nodegroup_ids` from the compiled-in tile source, if there is
    /// one, returning those still for the host's loader. Core's, as on NAPI
    /// and WASM.
    fn fetch_from_tile_source(&mut self, nodegroup_ids: Vec<String>) -> PyResult<Vec<String>> {
        let model = self.model()?;
        self.inner
            .fetch_from_tile_source(&nodegroup_ids, &model)
            .map_err(|e| {
                PyErr::new::<pyo3::exceptions::PyRuntimeError, _>(format!("TileSource error: {e}"))
            })
    }

    /// Get semantic child value
    ///
    /// Args:
    ///     parent_tile_id: Tile ID of the parent (or None for root)
    ///     parent_node_id: Node ID of the parent
    ///     parent_nodegroup_id: Nodegroup ID of the parent (or None)
    ///     child_alias: Alias of the child node
    ///
    /// Returns:
    ///     A RustPseudoList, a RustPseudoValue, or None, as WASM and NAPI
    ///     return the child
    #[pyo3(signature = (parent_tile_id, parent_node_id, parent_nodegroup_id, child_alias))]
    fn get_semantic_child_value(
        &self,
        py: Python,
        parent_tile_id: Option<String>,
        parent_node_id: String,
        parent_nodegroup_id: Option<String>,
        child_alias: String,
    ) -> PyResult<Py<PyAny>> {
        let model = self.model()?;
        let model = &*model;

        let result = self
            .inner
            .get_semantic_child_value(
                parent_tile_id.as_ref(),
                &parent_node_id,
                parent_nodegroup_id.as_ref(),
                &child_alias,
                model,
            )
            .map_err(sc_err)?;

        semantic_child_to_py(py, result)
    }

    /// Resolve a dot-separated path and return a PseudoList for the target node.
    /// Resolve a dot-separated path and return matching tile values.
    ///
    /// Walks the graph edges matching node aliases at each path segment (e.g. "building.name"),
    /// then retrieves matching tiles for the target node's nodegroup. Avoids full tree
    /// materialization.
    ///
    /// Args:
    ///     path: Dot-separated path of node aliases (e.g. "building.name")
    ///     filter_tile_id: Optional parent tile ID to filter results by parent-child relationship
    ///
    /// Returns:
    ///     RustPseudoList for the target node
    #[pyo3(signature = (path, filter_tile_id=None))]
    fn get_values_at_path(
        &self,
        path: &str,
        filter_tile_id: Option<&str>,
    ) -> PyResult<PyPseudoList> {
        let model = self.model()?;
        let model = &*model;

        let result = self
            .inner
            .get_values_at_path(path, model, filter_tile_id)
            .map_err(|e| PyErr::new::<pyo3::exceptions::PyRuntimeError, _>(e.to_string()))?;

        Ok(PyPseudoList::from_core(result))
    }

    /// Resolve a dot-separated path to its target node metadata without needing tiles.
    ///
    /// Returns a dict with { nodegroupId, isSingle, targetNodeId }, as on WASM
    /// and NAPI — enough for the caller to lazy-load just that nodegroup's tiles.
    fn resolve_path(&self, py: Python, path: &str) -> PyResult<Py<PyAny>> {
        let model = self.model()?;
        let info = self
            .inner
            .resolve_path(path, &*model)
            .map_err(|e| PyErr::new::<pyo3::exceptions::PyRuntimeError, _>(e.to_string()))?;
        pythonize::pythonize(py, &alizarin_core::ResolvedPath::from(&info))
            .map(Bound::unbind)
            .map_err(|e| PyErr::new::<pyo3::exceptions::PyValueError, _>(e.to_string()))
    }

    /// Drop everything loaded for this resource: its tiles, the pseudo cache
    /// and the nodegroup load states. Core's, as on NAPI and WASM.
    fn release(&mut self) {
        self.inner.release();
    }

    /// Load a whole StaticResource (`{resourceinstance, tiles}`) as a JSON
    /// string: its metadata and permitted tiles, comprehensive unless told
    /// otherwise. As NAPI's and WASM's `loadTilesFromResource`.
    #[pyo3(signature = (resource, assume_tiles_comprehensive_for_nodegroup=true))]
    fn load_tiles_from_resource(
        &mut self,
        resource: &str,
        assume_tiles_comprehensive_for_nodegroup: bool,
    ) -> PyResult<()> {
        let resource: alizarin_core::StaticResource =
            serde_json::from_str(resource).map_err(|e| {
                PyErr::new::<pyo3::exceptions::PyValueError, _>(format!(
                    "Invalid resource JSON: {e}"
                ))
            })?;
        let model = self.model()?;
        self.inner
            .load_resource(resource, &model, assume_tiles_comprehensive_for_nodegroup);
        Ok(())
    }

    /// Load a resource straight from `registry` by id, as
    /// `load_tiles_from_resource` loads one from JSON, without copying it out
    /// to Python and back. False, loading nothing, if the registry hasn't it.
    /// As NAPI's `loadFromRegistry`.
    #[pyo3(signature = (resource_id, registry, assume_tiles_comprehensive_for_nodegroup=true))]
    fn load_from_registry(
        &mut self,
        resource_id: &str,
        registry: &crate::ResourceRegistry,
        assume_tiles_comprehensive_for_nodegroup: bool,
    ) -> PyResult<bool> {
        let Some(resource) = registry.inner.get_full(resource_id) else {
            return Ok(false);
        };
        let model = self.model()?;
        self.inner.load_resource(
            resource.clone(),
            &model,
            assume_tiles_comprehensive_for_nodegroup,
        );
        Ok(true)
    }

    /// The stored tiles as they now stand (committed edits included, on-load
    /// derived tiles left out), as a JSON string. As NAPI's and WASM's
    /// `exportTilesJson`.
    fn export_tiles_json(&self) -> PyResult<String> {
        serde_json::to_string(&self.inner.stored_tiles())
            .map_err(|e| PyErr::new::<pyo3::exceptions::PyValueError, _>(e.to_string()))
    }

    /// Drop the tiles (and their index entries) the model no longer permits.
    /// Core's, as NAPI's and WASM's `pruneResourceTiles`.
    fn prune_resource_tiles(&mut self) -> PyResult<()> {
        let model = self.model()?;
        self.inner
            .prune_to_permitted(&model)
            .map_err(PyErr::new::<pyo3::exceptions::PyRuntimeError, _>)
    }

    /// Whether tiles have been loaded. Core's, as on NAPI and WASM.
    fn tiles_loaded(&self) -> bool {
        self.inner.tiles_loaded()
    }

    /// The tile `tile_id`, as a dict; KeyError if not loaded.
    fn get_tile(&self, py: Python, tile_id: &str) -> PyResult<Py<PyAny>> {
        let tile = self.inner.get_tile(tile_id).ok_or_else(|| {
            PyErr::new::<pyo3::exceptions::PyKeyError, _>(format!("Tile '{}' not found", tile_id))
        })?;
        pythonize::pythonize(py, tile)
            .map(Bound::unbind)
            .map_err(|e| PyErr::new::<pyo3::exceptions::PyValueError, _>(e.to_string()))
    }

    /// The resource instance ID, if metadata is loaded.
    fn get_resource_id(&self) -> Option<String> {
        self.inner
            .resource_instance
            .as_ref()
            .map(|ri| ri.resourceinstanceid.clone())
    }

    /// The resource's name: its metadata's, else its descriptors', else
    /// `<Unnamed>`. Core's, as on NAPI and WASM.
    fn get_name(&self) -> String {
        self.inner.display_name()
    }

    /// The cached descriptors, built from the tiles (and cached) if
    /// `recompute` or none are cached. Core's, as on NAPI and WASM.
    #[pyo3(signature = (recompute=false))]
    fn get_descriptors(&mut self, py: Python, recompute: bool) -> PyResult<Py<PyAny>> {
        let model_id = self.inner.model_id.clone();
        let descriptors = self
            .inner
            .descriptors(recompute, || {
                // A layered model's descriptors are its base's.
                let model = model_for(&model_id).map_err(|e| e.to_string())?;
                Ok((
                    model.get_graph().base_arc().clone(),
                    crate::build_extension_registry(),
                ))
            })
            .map_err(PyErr::new::<pyo3::exceptions::PyRuntimeError, _>)?;
        pythonize::pythonize(py, &descriptors)
            .map(Bound::unbind)
            .map_err(|e| PyErr::new::<pyo3::exceptions::PyValueError, _>(e.to_string()))
    }

    /// This resource's reference in `language` (default: the current
    /// language): core's StaticResourceReference from its metadata and
    /// descriptors, `root` None; None without metadata. for_json's and
    /// for_display_json's once loaded. As WASM and NAPI give it.
    #[pyo3(signature = (language=None))]
    fn get_reference(&mut self, py: Python, language: Option<String>) -> PyResult<Py<PyAny>> {
        let model_id = self.inner.model_id.clone();
        let reference = self
            .inner
            .reference(language.as_deref(), || {
                let model = model_for(&model_id).map_err(|e| e.to_string())?;
                Ok((
                    model.get_graph().base_arc().clone(),
                    crate::build_extension_registry(),
                ))
            })
            .map_err(PyErr::new::<pyo3::exceptions::PyRuntimeError, _>)?;
        pythonize::pythonize(py, &reference)
            .map(Bound::unbind)
            .map_err(|e| PyErr::new::<pyo3::exceptions::PyValueError, _>(e.to_string()))
    }

    /// Every semantic child of a parent node, by alias. Errors propagate: in
    /// lazy mode, `TILES_NOT_LOADED:<nodegroups>`. As NAPI's and WASM's
    /// `getAllSemanticChildValues`.
    #[pyo3(signature = (parent_tile_id, parent_node_id, parent_nodegroup_id=None))]
    fn get_all_semantic_child_values(
        &self,
        py: Python,
        parent_tile_id: Option<String>,
        parent_node_id: String,
        parent_nodegroup_id: Option<String>,
    ) -> PyResult<HashMap<String, Py<PyAny>>> {
        let model = self.model()?;
        let values = self
            .inner
            .get_all_semantic_child_values(
                parent_tile_id.as_ref(),
                &parent_node_id,
                parent_nodegroup_id.as_ref(),
                &*model,
            )
            .map_err(sc_err)?;
        values
            .into_iter()
            .map(|(alias, value)| Ok((alias, semantic_child_to_py(py, value)?)))
            .collect()
    }

    /// The root pseudo value from the cache, if populated.
    fn get_root_pseudo(&self) -> Option<PyPseudoValue> {
        let model = self.model().ok()?;
        let root =
            alizarin_core::instance_wrapper_core::ModelAccess::get_root_node(&*model).ok()?;
        let cached = self.inner.get_cached_pseudo(root.alias.as_deref()?)?;
        cached
            .values
            .first()
            .map(|v| PyPseudoValue::from_core(v.clone()))
    }

    /// Construct the pseudo for `alias`: a list, a value, or None when not
    /// permitted. Core's, as NAPI's and WASM's `makePseudoValue`.
    #[pyo3(signature = (alias, tile_id, is_permitted, is_single))]
    fn make_pseudo_value(
        &self,
        py: Python,
        alias: &str,
        tile_id: Option<&str>,
        is_permitted: bool,
        is_single: bool,
    ) -> PyResult<Py<PyAny>> {
        let model = self.model()?;
        let result = self
            .inner
            .make_pseudo_value(alias, tile_id, is_permitted, is_single, &*model)
            .map_err(PyErr::new::<pyo3::exceptions::PyRuntimeError, _>)?;
        semantic_child_to_py(py, result)
    }

    /// Serialize a single card from the populated pseudo_cache.
    ///
    /// Prerequisites: populate() must have been called for the relevant nodegroups.
    /// Use nodegroup_ids_for_card() to discover which nodegroups are needed.
    ///
    /// Args:
    ///     card_id: The card UUID to serialize
    ///     parent_tile_id: Parent tile ID for nested cards (None for root cards)
    ///     parent_nodegroup_id: Parent nodegroup ID for nested cards (None for root cards)
    ///     max_depth: Max recursion depth (None = unlimited, 0 = this card only)
    #[pyo3(signature = (card_id, parent_tile_id=None, parent_nodegroup_id=None, max_depth=None))]
    fn serialize_card(
        &self,
        py: Python,
        card_id: String,
        parent_tile_id: Option<String>,
        parent_nodegroup_id: Option<String>,
        max_depth: Option<usize>,
    ) -> PyResult<Py<PyAny>> {
        self.serialize_cards_with(
            py,
            Some(&card_id),
            parent_tile_id.as_deref(),
            parent_nodegroup_id.as_deref(),
            max_depth,
            None,
        )
    }

    /// Serialize all root cards from the populated pseudo_cache.
    ///
    /// Args:
    ///     max_depth: Max recursion depth (None = unlimited, 0 = root cards only)
    #[pyo3(signature = (max_depth=None))]
    fn serialize_root_cards(&self, py: Python, max_depth: Option<usize>) -> PyResult<Py<PyAny>> {
        self.serialize_cards_with(py, None, None, None, max_depth, None)
    }

    /// Serialize a single card in display mode (resolves UUIDs to labels
    /// using the global RDM cache and optional node config manager).
    ///
    /// Args:
    ///     card_id: The card UUID to serialize
    ///     node_config_manager: PyNodeConfigManager for domain value / boolean label lookups
    ///     parent_tile_id: Parent tile ID for nested cards (None for root cards)
    ///     parent_nodegroup_id: Parent nodegroup ID for nested cards (None for root cards)
    ///     max_depth: Max recursion depth (None = unlimited, 0 = this card only)
    ///     language: Language code for display labels (defaults to "en")
    #[allow(clippy::too_many_arguments)]
    #[pyo3(signature = (card_id, node_config_manager=None, parent_tile_id=None, parent_nodegroup_id=None, max_depth=None, language=None, resource_registry=None))]
    fn serialize_card_display(
        &self,
        py: Python,
        card_id: String,
        node_config_manager: Option<&PyNodeConfigManager>,
        parent_tile_id: Option<String>,
        parent_nodegroup_id: Option<String>,
        max_depth: Option<usize>,
        language: Option<String>,
        resource_registry: Option<&crate::ResourceRegistry>,
    ) -> PyResult<Py<PyAny>> {
        self.serialize_cards_with(
            py,
            Some(&card_id),
            parent_tile_id.as_deref(),
            parent_nodegroup_id.as_deref(),
            max_depth,
            Some(CardDisplay {
                ncm: node_config_manager.map(|m| m.inner()),
                registry: resource_registry.map(|r| r.inner()),
                language: language.unwrap_or_else(|| "en".to_string()),
            }),
        )
    }

    /// This resource's value cache from its loaded tiles, as core builds it
    /// for every route, over `existing` (its `__cache` as it was, or None):
    /// `{cache, unknownReferences, warnings}`. Related resources come from
    /// `resource_registry`, concepts from the global RDM cache, an extension
    /// datatype's entries from its handler.
    #[pyo3(signature = (resource_registry, existing=None))]
    fn value_cache(
        &self,
        py: Python,
        resource_registry: &crate::ResourceRegistry,
        existing: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<Py<PyAny>> {
        let existing = existing
            .map(|e| crate::python_json::python_to_json(py, e))
            .transpose()?
            .filter(|v| !v.is_null());
        let build = self
            .inner
            .value_cache(resource_registry.inner(), existing.as_ref())
            .map_err(PyErr::new::<pyo3::exceptions::PyRuntimeError, _>)?;
        pythonize::pythonize(py, &build)
            .map(Bound::unbind)
            .map_err(|e| PyErr::new::<pyo3::exceptions::PyValueError, _>(e.to_string()))
    }

    /// Serialize all root cards in display mode.
    ///
    /// Args:
    ///     node_config_manager: PyNodeConfigManager for domain value / boolean label lookups
    ///     max_depth: Max recursion depth (None = unlimited, 0 = root cards only)
    ///     language: Language code for display labels (defaults to "en")
    #[pyo3(signature = (node_config_manager=None, max_depth=None, language=None, resource_registry=None))]
    fn serialize_root_cards_display(
        &self,
        py: Python,
        node_config_manager: Option<&PyNodeConfigManager>,
        max_depth: Option<usize>,
        language: Option<String>,
        resource_registry: Option<&crate::ResourceRegistry>,
    ) -> PyResult<Py<PyAny>> {
        self.serialize_cards_with(
            py,
            None,
            None,
            None,
            max_depth,
            Some(CardDisplay {
                ncm: node_config_manager.map(|m| m.inner()),
                registry: resource_registry.map(|r| r.inner()),
                language: language.unwrap_or_else(|| "en".to_string()),
            }),
        )
    }

    /// The resource as a node-hierarchy tree in display mode: UUIDs resolved
    /// to labels for concepts, domain values, booleans, etc. Populates from
    /// the loaded tiles first if needed. As NAPI's and WASM's `toDisplayJson`.
    ///
    /// Args:
    ///     node_config_manager: Optional PyNodeConfigManager for domain/boolean lookups
    ///     language: Language code for display labels (defaults to "en")
    #[pyo3(signature = (node_config_manager=None, language=None, resource_registry=None))]
    #[allow(
        clippy::wrong_self_convention,
        reason = "rendering runs the on-render Derive functions, which add tiles"
    )]
    fn to_display_json(
        &mut self,
        py: Python,
        node_config_manager: Option<&crate::node_config_py::PyNodeConfigManager>,
        language: Option<String>,
        resource_registry: Option<&crate::ResourceRegistry>,
    ) -> PyResult<Py<PyAny>> {
        let model = self.model()?;
        self.inner.derive_on_render(&model);
        let lang = language.unwrap_or_else(|| "en".to_string());
        let ext_registry = crate::build_extension_registry();
        let json = self
            .inner
            .display_tree(
                &model,
                &lang,
                node_config_manager.map(|m| m.inner()),
                resource_registry.map(|r| r.inner()),
                Some(&ext_registry),
            )
            .map_err(PyErr::new::<pyo3::exceptions::PyValueError, _>)?;
        pythonize::pythonize(py, &json)
            .map(Bound::unbind)
            .map_err(|e| {
                PyErr::new::<pyo3::exceptions::PyValueError, _>(format!(
                    "Failed to convert to Python: {e}"
                ))
            })
    }

    /// The render tree (core's `serialize_tree` in Render mode): each value
    /// a leaf `{"@kind", ...}`. `options` is core's `RenderRequest` (`node`,
    /// `tile`, `max_depth`, `language`, ...; None for the whole tree).
    /// Concepts resolve through the global RDM cache. As NAPI's and WASM's
    /// `toRenderJson`.
    #[pyo3(signature = (node_config_manager=None, options=None, resource_registry=None))]
    #[allow(
        clippy::wrong_self_convention,
        reason = "rendering runs the on-render Derive functions, which add tiles"
    )]
    fn to_render_json(
        &mut self,
        py: Python,
        node_config_manager: Option<&crate::node_config_py::PyNodeConfigManager>,
        options: Option<Bound<'_, PyAny>>,
        resource_registry: Option<&crate::ResourceRegistry>,
    ) -> PyResult<Py<PyAny>> {
        let render = (node_config_manager, resource_registry);
        self.render_as(py, RenderFormat::Tree, render, options)
    }

    /// Core's `render_markdown`: the tree (or `options["node"]`'s subtree)
    /// as markdown in its shape, links from `options["templates"]`. To change
    /// a value's link or markup, edit `to_render_json`'s tree and render it
    /// with `render_markdown_tree`. As NAPI's and WASM's `renderMarkdown`.
    #[pyo3(signature = (node_config_manager=None, options=None, resource_registry=None))]
    fn render_markdown(
        &mut self,
        py: Python,
        node_config_manager: Option<&crate::node_config_py::PyNodeConfigManager>,
        options: Option<Bound<'_, PyAny>>,
        resource_registry: Option<&crate::ResourceRegistry>,
    ) -> PyResult<Py<PyAny>> {
        let render = (node_config_manager, resource_registry);
        self.render_as(py, RenderFormat::Markdown, render, options)
    }

    /// Core's `render_flat_markdown`: `FlatMarkdownRenderer`'s block, as a
    /// string. As `render_markdown`.
    #[pyo3(signature = (node_config_manager=None, options=None, resource_registry=None))]
    fn render_flat_markdown(
        &mut self,
        py: Python,
        node_config_manager: Option<&crate::node_config_py::PyNodeConfigManager>,
        options: Option<Bound<'_, PyAny>>,
        resource_registry: Option<&crate::ResourceRegistry>,
    ) -> PyResult<Py<PyAny>> {
        let render = (node_config_manager, resource_registry);
        self.render_as(py, RenderFormat::FlatMarkdown, render, options)
    }

    /// Core's `render_elements`: custom elements (`<az-node>`, ...), well-
    /// formed XML and HTML both, as a str; `options["element_prefix"]` for
    /// another prefix. As `render_markdown`.
    #[pyo3(signature = (node_config_manager=None, options=None, resource_registry=None))]
    fn render_elements(
        &mut self,
        py: Python,
        node_config_manager: Option<&crate::node_config_py::PyNodeConfigManager>,
        options: Option<Bound<'_, PyAny>>,
        resource_registry: Option<&crate::ResourceRegistry>,
    ) -> PyResult<Py<PyAny>> {
        let render = (node_config_manager, resource_registry);
        self.render_as(py, RenderFormat::Elements, render, options)
    }

    /// `options["node"]`'s own value as one `{text, clean}` fragment, or
    /// None. As `render_markdown`.
    #[pyo3(signature = (node_config_manager=None, options=None, resource_registry=None))]
    fn render_value(
        &mut self,
        py: Python,
        node_config_manager: Option<&crate::node_config_py::PyNodeConfigManager>,
        options: Option<Bound<'_, PyAny>>,
        resource_registry: Option<&crate::ResourceRegistry>,
    ) -> PyResult<Py<PyAny>> {
        let render = (node_config_manager, resource_registry);
        self.render_as(py, RenderFormat::Value, render, options)
    }

    /// The resource as a node-hierarchy tree of raw tile values. Populates
    /// from the loaded tiles first if needed. As NAPI's and WASM's `toJson`.
    fn to_json(&self, py: Python) -> PyResult<Py<PyAny>> {
        self.serialize(
            py,
            alizarin_core::SerializationOptions::tile_data(),
            None,
            None,
        )
    }

    /// Get nodegroup IDs needed to serialize a card (and its descendants).
    ///
    /// Use this to know which nodegroups to pass to populate() before calling
    /// serialize_card().
    ///
    /// Args:
    ///     card_id: The card UUID
    ///     max_depth: Max depth (None = all descendants, 0 = this card only)
    #[pyo3(signature = (card_id, max_depth=None))]
    fn nodegroup_ids_for_card(
        &self,
        card_id: String,
        max_depth: Option<usize>,
    ) -> PyResult<Vec<String>> {
        let model = self.model()?;
        ResourceInstanceWrapperCore::nodegroup_ids_for_card(&card_id, max_depth, &model)
            .map_err(PyErr::new::<pyo3::exceptions::PyValueError, _>)
    }

    fn __repr__(&self) -> String {
        format!(
            "RustResourceInstanceWrapperCore(graph_id={}, tiles={}, cached={})",
            self.graph_id,
            self.inner.tiles().map_or(0, |t| t.len()),
            self.inner.pseudo_cache.read().map_or(0, |c| c.len())
        )
    }
}

// =============================================================================
// Result types
// =============================================================================

/// Python wrapper for PopulateResult
#[gen_stub_pyclass]
#[pyclass(name = "RustPopulateResult")]
pub struct PyPopulateResult {
    values: HashMap<String, PseudoListCore>,
    all_values_map: HashMap<String, Option<bool>>,
    all_nodegroups_map: HashMap<String, bool>,
}

#[gen_stub_pymethods]
#[pymethods]
impl PyPopulateResult {
    /// Get the values dict (alias -> RustPseudoList)
    fn get_values(&self) -> HashMap<String, PyPseudoList> {
        self.values
            .iter()
            .map(|(k, v)| (k.clone(), PyPseudoList::from_core(v.clone())))
            .collect()
    }

    /// Get a specific value by alias
    fn get_value(&self, alias: &str) -> Option<PyPseudoList> {
        self.values
            .get(alias)
            .map(|v| PyPseudoList::from_core(v.clone()))
    }

    /// Get all aliases
    fn aliases(&self) -> Vec<String> {
        alizarin_core::sorted_serde::sorted_keys(self.values.keys())
    }

    /// Get all nodegroups map
    fn get_nodegroups_map(&self) -> HashMap<String, bool> {
        self.all_nodegroups_map.clone()
    }

    /// Each alias's value state, as WASM's and NAPI's `allValuesMap`.
    #[getter]
    fn all_values_map(&self) -> HashMap<String, Option<bool>> {
        self.all_values_map.clone()
    }

    fn __repr__(&self) -> String {
        format!(
            "RustPopulateResult(aliases={}, nodegroups={})",
            self.values.len(),
            self.all_nodegroups_map.len()
        )
    }
}

impl PyPopulateResult {
    fn from_core(result: CorePopulateResult) -> Self {
        PyPopulateResult {
            values: result.values,
            all_values_map: result.all_values_map,
            all_nodegroups_map: result.all_nodegroups_map,
        }
    }
}

/// A semantic child as WASM and NAPI return it: a list, a value, or None.
fn semantic_child_to_py(py: Python, result: SemanticChildResult) -> PyResult<Py<PyAny>> {
    match result {
        SemanticChildResult::List(list) => PyPseudoList::from_core(list).into_py_any(py),
        SemanticChildResult::Single(value) => PyPseudoValue::from_core(value).into_py_any(py),
        SemanticChildResult::Empty => Ok(py.None()),
    }
}

// =============================================================================
// Module Registration
// =============================================================================

/// Register instance wrapper types with the Python module
pub fn register_module(m: &Bound<'_, pyo3::types::PyModule>) -> PyResult<()> {
    m.add_class::<PyResourceInstanceWrapperCore>()?;
    m.add_class::<PyPopulateResult>()?;
    Ok(())
}
