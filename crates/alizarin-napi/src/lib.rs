// A `#[napi]` function's caller is the Node module, which a test build
// doesn't link, so there rustc sees it as dead. Normal builds still check it.
#![cfg_attr(test, allow(dead_code))]

mod graph_ids_napi;
mod instance_wrapper_napi;
mod json_arg;
mod node_config_napi;
mod static_resource_napi;

use instance_wrapper_napi::NapiRdmCache;
pub(crate) use json_arg::{js, JsonArg, JsonOut, JsonText};
use static_resource_napi::ResourceHandle;

use std::collections::HashMap;

use napi::bindgen_prelude::*;
use napi_derive::napi;

use alizarin_core::extension_type_registry::ExtensionTypeRegistry;
use alizarin_core::graph_mutator::MutatorOptions;
use alizarin_core::skos::SkosCollection;
use alizarin_core::type_serialization::SerializationContext;
use alizarin_core::{
    build_graph_from_model_csvs, StaticGraph, StaticResource, StaticResourceRegistry,
    StaticResourceSummary,
};

// ============================================================================
// Extension registry (shared across all calls)
// ============================================================================

/// Build a fresh extension registry from the C-ABI handlers registered in core.
///
/// Extensions register over the ABI at load (see [`register_extension_handler`]),
/// not as compile-time deps — so this crate carries no `ext/*` dependency. Rebuilt
/// per call (cheap: wraps registered handler names in `Arc`), mirroring Python.
fn extension_registry() -> ExtensionTypeRegistry {
    alizarin_core::build_extension_registry_from_registered()
}

/// Register an extension type handler from a raw `TypeHandlerInfo` pointer, passed
/// from the extension's native module through JS as a `BigInt`.
///
/// The pointer-passing (Python-capsule-style) approach avoids per-value
/// serialization: the fn-pointers are called directly Rust→Rust. Returns the
/// datatype name on success.
#[napi(js_name = "registerExtensionHandler")]
pub fn register_extension_handler(handler_ptr: BigInt) -> Result<String> {
    let ptr = handler_ptr.get_u64().1 as *const alizarin_extension_api::TypeHandlerInfo;
    // SAFETY: `ptr` is a `TypeHandlerInfo` produced by an extension's native module
    // and handed across as a BigInt; core verifies the ABI fingerprint before
    // reading any field or calling any fn. The extension must keep it alive.
    unsafe { alizarin_core::register_handler_from_ptr(ptr) }.map_err(napi::Error::from_reason)
}

/// Register an extension's derive provider from its raw `DeriveProviderInfo`
/// pointer (as a `BigInt`), under the provider id it carries, which is
/// returned. As WASM's `registerDeriveProvider` (JS callbacks) and Python's
/// (a capsule).
#[napi(js_name = "registerDeriveProvider")]
pub fn register_derive_provider(info_ptr: BigInt) -> Result<String> {
    let ptr = info_ptr.get_u64().1 as *const alizarin_extension_api::DeriveProviderInfo;
    // SAFETY: `ptr` is a `DeriveProviderInfo` from an extension's native
    // module; core checks its ABI fingerprint before reading anything else.
    unsafe { alizarin_core::derive_abi::register_derive_provider_from_ptr(ptr) }
        .map_err(napi::Error::from_reason)
}

/// Register an extension's graph mutation from its raw `MutationHandlerInfo`
/// pointer (as a `BigInt`), under the name it carries, which is returned. As
/// WASM's `registerExtensionMutation` (a JS function) and Python's (a
/// capsule, or a Python function).
#[napi(js_name = "registerExtensionMutation")]
pub fn register_extension_mutation(info_ptr: BigInt) -> Result<String> {
    let ptr = info_ptr.get_u64().1 as *const alizarin_extension_api::MutationHandlerInfo;
    // SAFETY: `ptr` is a `MutationHandlerInfo` from an extension's native
    // module; core checks its ABI fingerprint before reading anything else.
    unsafe { alizarin_core::mutation_abi::register_mutation_handler_from_ptr(ptr) }
        .map_err(napi::Error::from_reason)
}

/// Unregister the extension mutation `name`; whether there was one. As on
/// WASM and Python.
#[napi(js_name = "unregisterExtensionMutation")]
pub fn unregister_extension_mutation(name: String) -> bool {
    alizarin_core::mutation_abi::unregister_extension_mutation(&name)
}

/// Whether an extension mutation is registered under `name`. As on WASM and
/// Python.
#[napi(js_name = "hasExtensionMutation")]
pub fn has_extension_mutation(name: String) -> bool {
    alizarin_core::mutation_abi::has_extension_mutation(&name)
}

/// The registered extension mutations' names, sorted. As WASM's, and
/// Python's `list_extension_mutations`.
#[napi(js_name = "getRegisteredExtensionMutations")]
pub fn get_registered_extension_mutations() -> Vec<String> {
    alizarin_core::mutation_abi::registered_extension_mutations()
}

/// Apply a mutation request to `graph` with the registered extension
/// mutations, giving a new graph: core's, as on WASM and Python.
#[napi(js_name = "applyMutationsWithExtensions")]
pub fn apply_mutations_with_extensions(
    graph: &GraphHandle,
    mutations_json: String,
) -> Result<GraphHandle> {
    alizarin_core::mutation_abi::apply_mutations_with_registered_extensions(
        &graph.inner,
        &mutations_json,
    )
    .map(|inner| GraphHandle { inner })
    .map_err(napi::Error::from_reason)
}

/// Plan a realignment of `graph` (`requestJson`: `{steps, options}`), with the
/// registered extension mutations, and the term lists its collection steps
/// change (`collectionsJson`: an array of `{id, name, concepts}`): `{graph,
/// collections, transform}`, core's, as on WASM and Python.
#[napi(js_name = "planRealignment")]
pub fn plan_realignment(
    graph: &GraphHandle,
    request_json: String,
    collections_json: Option<String>,
) -> Result<crate::js::Value> {
    alizarin_core::mutation_abi::with_extension_mutations(|registry| {
        alizarin_core::realign::plan_realignment_json(
            &graph.inner,
            &request_json,
            collections_json.as_deref(),
            None,
            Some(registry),
        )
    })
    .and_then(|planned| planned)
    .and_then(|planned| serde_json::to_value(planned).map_err(|e| e.to_string()))
    .map_err(napi::Error::from_reason)
    .map(crate::js::Value)
}

/// Apply a realignment's transform to one resource (JSON), or one layer of
/// it with `contextJson` (a JSON array of the resource's other tiles, read
/// only): `{resource, report}`. Decides nothing. As on WASM and Python.
#[napi(js_name = "applyTileTransform")]
pub fn apply_tile_transform(
    resource_json: String,
    transform_json: String,
    context_json: Option<String>,
) -> Result<crate::js::Value> {
    alizarin_core::realign::apply_tile_transform_from_json(
        &resource_json,
        &transform_json,
        context_json.as_deref(),
    )
    .and_then(|done| serde_json::to_value(done).map_err(|e| e.to_string()))
    .map_err(napi::Error::from_reason)
    .map(crate::js::Value)
}

/// The distinct values, by node, a realignment's transform doesn't settle for
/// one resource (JSON): what to decide before applying it. As on WASM and
/// Python.
#[napi(js_name = "undecidedValues")]
pub fn undecided_values(resource_json: String, transform_json: String) -> Result<crate::js::Value> {
    alizarin_core::realign::undecided_values_from_json(&resource_json, &transform_json)
        .and_then(|values| serde_json::to_value(values).map_err(|e| e.to_string()))
        .map_err(napi::Error::from_reason)
        .map(crate::js::Value)
}

/// The tiles of a resource (JSON) whose `parenttile_id` names no tile of it:
/// what every read leaves out (reads don't warn). As on WASM and Python.
#[napi(js_name = "orphanedTiles")]
pub fn orphaned_tiles(resource_json: String) -> Result<crate::js::Value> {
    alizarin_core::json_conversion::orphaned_tiles_from_json(&resource_json)
        .and_then(|tiles| serde_json::to_value(tiles).map_err(|e| e.to_string()))
        .map_err(napi::Error::from_reason)
        .map(crate::js::Value)
}

/// A proposed `Map` table taking `values` (JSON array, as `undecidedValues`
/// lists them) to concepts of the collection `to` (JSON, `{id, name,
/// concepts}`), by label, in `language`; value ids of `from` by their
/// labels: `{table, unmatched, ambiguous}`. Only a proposal. As on WASM and
/// Python.
#[napi(js_name = "proposeConceptMap")]
pub fn propose_concept_map(
    values_json: String,
    to_json: String,
    language: String,
    from_json: Option<String>,
) -> Result<crate::js::Value> {
    alizarin_core::realign::propose_concept_map_from_json(
        &values_json,
        &to_json,
        from_json.as_deref(),
        &language,
    )
    .and_then(|proposal| serde_json::to_value(proposal).map_err(|e| e.to_string()))
    .map_err(napi::Error::from_reason)
    .map(crate::js::Value)
}

/// Whether a derive provider is registered under `providerId`. As on WASM
/// and Python.
#[napi(js_name = "hasDeriveProvider")]
pub fn has_derive_provider(provider_id: String) -> bool {
    alizarin_core::get_global_functions_registry()
        .derive(&provider_id)
        .is_some()
}

/// Whether any value folded into `summary` (a `datatype` fold summary, e.g. an
/// Aggregate node value) could match `predicate`. Conservative: `false` only
/// when certain, so whatever the summary covers can be skipped. Predicates:
/// `{range: {min, max}}` for number/date/edtf, or a handler's own (geo:
/// `{bbox: [minx, miny, maxx, maxy]}`); anything undecidable gives `true`. A
/// null summary folded nothing. Equivalent to WASM's and Python's.
#[napi(js_name = "foldMayMatch")]
pub fn fold_may_match(
    datatype: String,
    #[napi(ts_arg_type = "any")] summary: Option<JsonArg>,
    #[napi(ts_arg_type = "any")] predicate: JsonArg,
    #[napi(ts_arg_type = "any")] config: Option<JsonArg>,
) -> bool {
    alizarin_core::datatype_fold::fold_may_match(
        &datatype,
        &summary.map_or(serde_json::Value::Null, |s| s.0),
        &predicate.0,
        config.map(|c| c.0).as_ref(),
        Some(&extension_registry()),
    )
}

// ============================================================================
// Error conversion
// ============================================================================

fn loader_err(e: alizarin_core::LoaderError) -> napi::Error {
    napi::Error::from_reason(e.to_string())
}

// ============================================================================
// Prebuild export
// ============================================================================

fn exporter_err(e: alizarin_core::ExportError) -> napi::Error {
    napi::Error::from_reason(e.to_string())
}

/// The language a plain string is taken as (coercion, edits), as on WASM and
/// Python: core's, process-wide.
#[napi]
pub fn get_current_language() -> String {
    alizarin_core::type_coercion::get_current_language()
}

/// Set the language a plain string is taken as, as on WASM and Python.
#[napi]
pub fn set_current_language(language: String) {
    alizarin_core::type_coercion::set_current_language(&language);
}

/// The languages descriptors are computed in, as on WASM and Python: core's,
/// process-wide, `["en"]` unless set.
#[napi]
pub fn get_descriptor_languages() -> Vec<String> {
    alizarin_core::type_coercion::get_descriptor_languages()
}

/// Set the languages descriptors are computed in (Arches' `LANGUAGES`); a
/// resource's own others are computed too.
#[napi]
pub fn set_descriptor_languages(languages: Vec<String>) -> napi::Result<()> {
    alizarin_core::type_coercion::set_descriptor_languages(languages)
        .map_err(napi::Error::from_reason)
}

// The exports as free functions over core, as on WASM and Python.

/// Prebuild export data, in memory (graphs only): core's
/// `{graphFiles, referenceDataFiles, businessDataFiles}`, as WASM's
/// `buildPrebuildExport`. `graphIds` limits it (all registered without).
#[napi]
pub fn build_prebuild_export(
    base_uri: String,
    graph_ids: Option<Vec<String>>,
) -> Result<crate::js::Value> {
    let data = alizarin_core::build_prebuild_export(graph_ids.as_deref(), None, &base_uri)
        .map_err(exporter_err)?;
    serde_json::to_value(data)
        .map_err(|e| napi::Error::from_reason(e.to_string()))
        .map(crate::js::Value)
}

/// Write the registered graphs `graphIds` to `outDir`, as Python's.
#[napi]
pub fn export_graphs_to_dir(graph_ids: Vec<String>, out_dir: String) -> Result<Vec<String>> {
    alizarin_core::export_prebuild_to_directory(
        Some(&graph_ids),
        None,
        "",
        std::path::Path::new(&out_dir),
    )
    .map_err(exporter_err)
}

/// Write every registered graph to `outDir`, as Python's.
#[napi]
pub fn export_all_graphs_to_dir(out_dir: String) -> Result<Vec<String>> {
    alizarin_core::export_prebuild_to_directory(None, None, "", std::path::Path::new(&out_dir))
        .map_err(exporter_err)
}

/// Write the global RDM cache's collections to `outDir` as SKOS XML, as
/// Python's. An error if no global RDM cache is set.
#[napi]
pub fn export_collections_to_dir(out_dir: String, base_uri: String) -> Result<Vec<String>> {
    let cache = alizarin_core::get_global_rdm_cache_arc().ok_or_else(|| {
        napi::Error::from_reason("Global RDM cache not set. Call setGlobalRdmCache() first.")
    })?;
    alizarin_core::export_collections_to_directory(
        &cache,
        &base_uri,
        std::path::Path::new(&out_dir),
    )
    .map_err(exporter_err)
}

/// Write a prebuild package (graphs, and the global RDM cache's collections)
/// to `outDir`, as Python's.
#[napi]
pub fn export_prebuild(
    out_dir: String,
    base_uri: String,
    graph_ids: Option<Vec<String>>,
) -> Result<Vec<String>> {
    let cache = alizarin_core::get_global_rdm_cache_arc();
    alizarin_core::export_prebuild_to_directory(
        graph_ids.as_deref(),
        cache.as_deref(),
        &base_uri,
        std::path::Path::new(&out_dir),
    )
    .map_err(exporter_err)
}

// ============================================================================
// GraphHandle
// ============================================================================
//
// The handles (GraphHandle, ResourceHandle, TileHandle, RegistryHandle) carry
// their JS names as Rust names, not through `#[napi(js_name)]`: napi-derive
// (backend 1.0.75) validates a class argument by the Rust name while it
// registers the class under the JS one, so an `Either<&T, _>` or a typed
// `&T` argument of a renamed class never matches.

#[napi]
pub struct GraphHandle {
    inner: StaticGraph,
}

impl GraphHandle {
    pub(crate) fn inner_ref(&self) -> &StaticGraph {
        &self.inner
    }

    pub(crate) fn from_inner(inner: StaticGraph) -> Self {
        GraphHandle { inner }
    }
}

#[napi]
impl GraphHandle {
    /// Parse a graph from a JSON string (the file content, not a file path).
    #[napi(factory)]
    pub fn from_json_string(json_str: String) -> Result<Self> {
        let graph = StaticGraph::from_json_string(&json_str).map_err(napi::Error::from_reason)?;
        Ok(GraphHandle { inner: graph })
    }

    #[napi(getter)]
    pub fn graph_id(&self) -> String {
        self.inner.graphid.clone()
    }

    /// Alias matching the WASM `graphid` property for backend consistency.
    #[napi(getter, js_name = "graphid")]
    pub fn graphid(&self) -> String {
        self.inner.graphid.clone()
    }

    // WASM StaticGraph's read API. Changes go through `applyMutationsFromJson`
    // (TS: GraphMutator), as on every backend. Collections are converted
    // straight to JS (no serde_json::Value step) on each read; callers that
    // read them often cache them (the TS ResourceModelWrapper does).

    /// The graph's nodes, as on WASM.
    #[napi(getter, ts_return_type = "any[]")]
    pub fn nodes(&self, env: Env) -> Result<napi::JsUnknown> {
        json_arg::to_js(&env, &self.inner.nodes_slice())
    }

    #[napi(getter, ts_return_type = "any")]
    pub fn root(&self, env: Env) -> Result<napi::JsUnknown> {
        json_arg::to_js(&env, &self.inner.root)
    }

    #[napi(getter, ts_return_type = "any[]")]
    pub fn edges(&self, env: Env) -> Result<napi::JsUnknown> {
        json_arg::to_js(&env, &self.inner.edges_slice())
    }

    #[napi(getter, ts_return_type = "any[]")]
    pub fn nodegroups(&self, env: Env) -> Result<napi::JsUnknown> {
        json_arg::to_js(&env, &self.inner.nodegroups_slice())
    }

    #[napi(getter, ts_return_type = "any[] | null")]
    pub fn cards(&self, env: Env) -> Result<napi::JsUnknown> {
        json_arg::to_js(&env, &self.inner.cards)
    }

    #[napi(
        getter,
        js_name = "cards_x_nodes_x_widgets",
        ts_return_type = "any[] | null"
    )]
    pub fn cards_x_nodes_x_widgets(&self, env: Env) -> Result<napi::JsUnknown> {
        json_arg::to_js(&env, &self.inner.cards_x_nodes_x_widgets)
    }

    #[napi(
        getter,
        js_name = "functions_x_graphs",
        ts_return_type = "any[] | null"
    )]
    pub fn functions_x_graphs(&self, env: Env) -> Result<napi::JsUnknown> {
        json_arg::to_js(&env, &self.inner.functions_x_graphs)
    }

    #[napi(getter, ts_return_type = "any")]
    pub fn description(&self, env: Env) -> Result<napi::JsUnknown> {
        json_arg::to_js(&env, &self.inner.description)
    }

    #[napi(getter, ts_return_type = "any")]
    pub fn subtitle(&self, env: Env) -> Result<napi::JsUnknown> {
        json_arg::to_js(&env, &self.inner.subtitle)
    }

    #[napi(getter)]
    pub fn isresource(&self) -> Option<bool> {
        self.inner.isresource
    }

    #[napi(getter)]
    pub fn author(&self) -> Option<String> {
        self.inner.author.clone()
    }

    #[napi(getter)]
    pub fn iconclass(&self) -> Option<String> {
        self.inner.iconclass.clone()
    }

    #[napi(getter)]
    pub fn slug(&self) -> Option<String> {
        self.inner.slug.clone()
    }

    #[napi(getter, js_name = "template_id")]
    pub fn template_id(&self) -> Option<String> {
        self.inner.template_id.clone()
    }

    #[napi(getter)]
    pub fn version(&self) -> Option<String> {
        self.inner.version.clone()
    }

    #[napi(getter)]
    pub fn color(&self) -> Option<String> {
        self.inner.color.clone()
    }

    #[napi(getter)]
    pub fn deploymentdate(&self) -> Option<String> {
        self.inner.deploymentdate.clone()
    }

    #[napi(getter)]
    pub fn deploymentfile(&self) -> Option<String> {
        self.inner.deploymentfile.clone()
    }

    #[napi(getter)]
    pub fn jsonldcontext(&self) -> Option<String> {
        self.inner.jsonldcontext.clone()
    }

    #[napi(getter, js_name = "is_editable")]
    pub fn is_editable(&self) -> Option<bool> {
        self.inner.is_editable
    }

    /// Core's JSON for the field, as WASM's getter gives it: one id as a
    /// string, several as a list.
    #[napi(
        getter,
        js_name = "ontology_id",
        ts_return_type = "string | string[] | null"
    )]
    pub fn ontology_id(&self) -> crate::js::Value {
        crate::js::Value(
            alizarin_extension_api::serde_helpers::optional_string_or_vec::serialize(
                &self.inner.ontology_id,
                serde_json::value::Serializer,
            )
            .unwrap_or(serde_json::Value::Null),
        )
    }

    #[napi(getter, js_name = "relatable_resource_model_ids")]
    pub fn relatable_resource_model_ids(&self) -> Vec<String> {
        self.inner.relatable_resource_model_ids.clone()
    }

    #[napi(
        getter,
        js_name = "resource_2_resource_constraints",
        ts_return_type = "any[] | null"
    )]
    pub fn resource_2_resource_constraints(&self, env: Env) -> Result<napi::JsUnknown> {
        json_arg::to_js(&env, &self.inner.resource_2_resource_constraints)
    }

    /// The node with this id, or null, as on WASM.
    #[napi(js_name = "getNodeById", ts_return_type = "any")]
    pub fn get_node_by_id(&self, env: Env, id: String) -> Result<napi::JsUnknown> {
        json_arg::to_js(&env, &self.inner.get_node_by_id(&id))
    }

    /// The node with this alias, or null, as on WASM.
    #[napi(js_name = "getNodeByAlias", ts_return_type = "any")]
    pub fn get_node_by_alias(&self, env: Env, alias: String) -> Result<napi::JsUnknown> {
        json_arg::to_js(&env, &self.inner.get_node_by_alias(&alias))
    }

    /// The graph's tree of aliases (core's `get_schema`), as on WASM.
    #[napi(js_name = "getSchema")]
    pub fn get_schema(&self) -> crate::js::Value {
        crate::js::Value(self.inner.get_schema())
    }

    /// The whole graph as plain data, so `JSON.stringify` works on it.
    #[napi(js_name = "toJSON")]
    pub fn to_json(&self) -> crate::js::Value {
        crate::js::Value(json_or_null(&self.inner))
    }

    #[napi]
    pub fn copy(&self) -> GraphHandle {
        GraphHandle {
            inner: self.inner.clone(),
        }
    }

    #[napi(getter)]
    pub fn name(&self) -> crate::js::Value {
        crate::js::Value(serde_json::to_value(&self.inner.name).unwrap_or(serde_json::Value::Null))
    }

    /// Graph-level config as a plain JS object, preserving arbitrary host keys —
    /// parity with the WASM `config` getter (C11).
    #[napi(getter)]
    pub fn config(&self) -> crate::js::Value {
        crate::js::Value(self.inner.config.clone())
    }

    /// Register this graph in the global registry so NapiResourceInstanceWrapper
    /// can use it: an error if a node but the root has no alias.
    #[napi]
    pub fn register(&self) -> napi::Result<()> {
        alizarin_core::register_graph_owned(self.inner.clone()).map_err(napi::Error::from_reason)
    }

    /// Override this graph's descriptor template for computing resource
    /// name/description/slug, in place, for this copy only: a migration's
    /// change is the `SetDescriptorTemplate` mutation.
    ///
    /// Template placeholders use `<Node Name>` syntax, e.g. `"<Headword>"`.
    /// Descriptor types: "name", "description", "slug".
    #[napi(js_name = "overrideDescriptorTemplate")]
    pub fn override_descriptor_template(
        &mut self,
        descriptor_type: String,
        string_template: String,
    ) -> Result<()> {
        self.inner
            .set_descriptor_template(&descriptor_type, &string_template)
            .map_err(napi::Error::from_reason)
    }
}

// ============================================================================
// RegistryHandle
// ============================================================================

#[napi]
pub struct RegistryHandle {
    pub(crate) inner: StaticResourceRegistry,
}

impl Default for RegistryHandle {
    fn default() -> Self {
        Self::new()
    }
}

#[napi]
impl RegistryHandle {
    #[napi(constructor)]
    pub fn new() -> Self {
        RegistryHandle {
            inner: StaticResourceRegistry::new(),
        }
    }

    /// Merge resources from a JSON array of StaticResource, as
    /// `mergeFromResources` merges JS objects (same defaults, as WASM's and
    /// Python's).
    #[napi]
    pub fn merge_from_resources_json(
        &mut self,
        resources_json: String,
        store_full: Option<bool>,
        include_caches: Option<bool>,
    ) -> Result<()> {
        let resources: Vec<StaticResource> = serde_json::from_str(&resources_json)
            .map_err(|e| napi::Error::from_reason(e.to_string()))?;
        self.inner.merge_from_resources(
            &resources,
            store_full.unwrap_or(false),
            include_caches.unwrap_or(true),
        );
        Ok(())
    }

    /// Merge full resources, as `ResourceHandle` handles (read in Rust) or
    /// plain objects. Same semantics and defaults as the WASM
    /// `mergeFromResources`: summaries only unless `storeFull`, and related
    /// resources in `__cache` merged as summaries unless `includeCaches` is false.
    #[napi]
    pub fn merge_from_resources(
        &mut self,
        #[napi(ts_arg_type = "Array<ResourceHandle | any>")] resources: Vec<
            static_resource_napi::ResourceArg,
        >,
        store_full: Option<bool>,
        include_caches: Option<bool>,
    ) -> Result<()> {
        let resources = resources
            .into_iter()
            .map(static_resource_napi::resource_from_arg)
            .collect::<Result<Vec<StaticResource>>>()?;
        self.inner.merge_from_resources(
            &resources,
            store_full.unwrap_or(false),
            include_caches.unwrap_or(true),
        );
        Ok(())
    }

    /// Add a single resource summary given as a JS object.
    #[napi]
    pub fn insert(&mut self, #[napi(ts_arg_type = "any")] summary: JsonArg) -> Result<()> {
        let summary: StaticResourceSummary = serde_json::from_value(summary.0)
            .map_err(|e| napi::Error::from_reason(format!("Invalid summary: {}", e)))?;
        self.inner.insert(summary);
        Ok(())
    }

    /// Load every business data file under a prebuild's `business_data/`
    /// (recursively, in path order), as `loadFromBusinessDataBytes` loads one,
    /// and return all their refs in that order. As Python's
    /// `load_prebuild_business_data`; WASM has no filesystem.
    #[napi]
    pub fn load_prebuild_business_data(
        &mut self,
        prebuild_dir: String,
        store_full: Option<bool>,
        include_caches: Option<bool>,
    ) -> Result<Vec<crate::js::Value>> {
        let refs = self
            .inner
            .load_prebuild_business_data(
                &prebuild_dir,
                store_full.unwrap_or(true),
                include_caches.unwrap_or(true),
            )
            .map_err(loader_err)?;
        refs.iter()
            .map(|r| serde_json::to_value(r).map(crate::js::Value))
            .collect::<std::result::Result<_, _>>()
            .map_err(|e| napi::Error::from_reason(e.to_string()))
    }

    /// Load a business_data file from raw bytes (Buffer), parse entirely in Rust,
    /// merge into this registry, and return lightweight refs.
    ///
    /// Equivalent to the WASM `loadFromBusinessDataBytes` but runs natively —
    /// no WASM linear memory limit, and panics produce real stack traces.
    #[napi]
    pub fn load_from_business_data_bytes(
        &mut self,
        bytes: Buffer,
        store_full: Option<bool>,
        include_caches: Option<bool>,
    ) -> Result<Vec<crate::js::Value>> {
        let refs = self
            .inner
            .load_from_business_data_bytes(
                &bytes,
                store_full.unwrap_or(true),
                include_caches.unwrap_or(true),
            )
            .map_err(|e| {
                napi::Error::from_reason(format!("Failed to parse business data: {}", e))
            })?;
        refs.iter()
            .map(|r| serde_json::to_value(r).map(crate::js::Value))
            .collect::<std::result::Result<_, _>>()
            .map_err(|e| napi::Error::from_reason(e.to_string()))
    }

    /// Build an inverted index: visibility value -> [resource IDs].
    #[napi]
    pub fn get_value_to_resources_index(
        &self,
        graph_id: String,
        node_identifier: String,
        flatten_localized: Option<bool>,
        rdm_cache: Option<&NapiRdmCache>,
    ) -> Result<HashMap<String, Vec<String>>> {
        let graph = alizarin_core::registered_static_graph(&graph_id, "indexing its resources")
            .map_err(napi::Error::from_reason)?;
        let ext_registry = extension_registry();
        let ctx = SerializationContext {
            extension_registry: Some(&ext_registry),
            external_resolver: rdm_cache
                .map(|r| r.inner() as &dyn alizarin_core::type_serialization::ExternalResolver),
            ..SerializationContext::empty()
        };
        self.inner
            .get_value_to_resources_index_with_context(
                &graph,
                &node_identifier,
                flatten_localized.unwrap_or(true),
                Some(&ctx),
            )
            .map_err(napi::Error::from_reason)
    }

    /// Extract values from one node in tiles where another node matches a filter.
    ///
    /// Both nodes must be in the same nodegroup. Returns raw JSON values from
    /// the extract node for each tile where the filter node's display value
    /// contains any of the filter values.
    #[napi]
    pub fn get_filtered_tile_values(
        &self,
        graph_id: String,
        filter_node: String,
        filter_values: Vec<String>,
        extract_node: String,
        flatten_localized: Option<bool>,
        required_scope: Option<String>,
    ) -> Result<crate::js::Value> {
        let graph = alizarin_core::registered_static_graph(&graph_id, "filtering its resources")
            .map_err(napi::Error::from_reason)?;
        let filter_refs: Vec<&str> = filter_values.iter().map(|s| s.as_str()).collect();
        let ext_registry = extension_registry();
        let ctx = SerializationContext {
            extension_registry: Some(&ext_registry),
            ..SerializationContext::empty()
        };
        let results = self
            .inner
            .get_filtered_tile_values(
                &graph,
                &filter_node,
                &filter_refs,
                &extract_node,
                flatten_localized.unwrap_or(true),
                Some(&ctx),
                required_scope.as_deref(),
            )
            .map_err(napi::Error::from_reason)?;
        serde_json::to_value(&results)
            .map_err(|e| napi::Error::from_reason(e.to_string()))
            .map(crate::js::Value)
    }

    /// Build a forward index: resource ID -> [node values].
    #[napi]
    pub fn get_node_values_index(
        &self,
        graph_id: String,
        node_identifier: String,
    ) -> Result<crate::js::Value> {
        let graph = alizarin_core::registered_static_graph(&graph_id, "indexing its resources")
            .map_err(napi::Error::from_reason)?;
        let index = self
            .inner
            .get_node_values_index(&graph, &node_identifier)
            .map_err(napi::Error::from_reason)?;
        serde_json::to_value(&index)
            .map_err(|e| napi::Error::from_reason(e.to_string()))
            .map(crate::js::Value)
    }

    #[napi(getter)]
    pub fn length(&self) -> u32 {
        self.inner.len() as u32
    }

    #[napi]
    pub fn contains(&self, resource_id: String) -> bool {
        self.inner.contains(&resource_id)
    }

    #[napi]
    pub fn has_full(&self, resource_id: String) -> bool {
        self.inner.has_full(&resource_id)
    }

    /// Run a resource's Aggregate functions, with this registry as the slice.
    ///
    /// The resource must be loaded in full here, and its graph and its members'
    /// graphs registered. Its Aggregate functions (e.g. the built-in fold) write
    /// node values into its tiles, which are updated in place; the resource itself
    /// is not part of the slice. Returns the node values that changed,
    /// `[{tileid, nodeid, value}]` (`[]` if nothing did), for a consumer caching
    /// them. Equivalent to Python's `ResourceRegistry.apply_aggregate_functions`.
    #[napi]
    pub fn apply_aggregate_functions(&mut self, target_id: String) -> Result<crate::js::Value> {
        let changed = alizarin_core::apply_aggregate_functions_in_registry(
            &mut self.inner,
            &target_id,
            &extension_registry(),
        )
        .map_err(napi::Error::from_reason)?;
        serde_json::to_value(changed)
            .map_err(|e| napi::Error::from_reason(e.to_string()))
            .map(crate::js::Value)
    }

    /// Expand a resource's Aggregate node values with members added since the
    /// last call, without revisiting earlier ones (`addedIds` must already be
    /// loaded in full here). Call it when the node values are about to be
    /// consumed: additions compose, so the ids since the last call go in one
    /// batch. Add each member once; re-adding one counts it again. Errors if a
    /// provider can't add incrementally. Returns the node values that changed,
    /// as `applyAggregateFunctions` does. Equivalent to WASM's and Python's.
    #[napi]
    pub fn apply_aggregate_additions(
        &mut self,
        target_id: String,
        added_ids: Vec<String>,
    ) -> Result<crate::js::Value> {
        let changed = alizarin_core::apply_aggregate_additions_in_registry(
            &mut self.inner,
            &target_id,
            &added_ids,
            &extension_registry(),
        )
        .map_err(napi::Error::from_reason)?;
        serde_json::to_value(changed)
            .map_err(|e| napi::Error::from_reason(e.to_string()))
            .map(crate::js::Value)
    }

    /// Add `count` to the pending count each of a resource's Aggregate functions
    /// declares (`pending` in its entry): members added but not yet applied, so
    /// a consumer can tell its node values are stale, and by how much. Runs and
    /// additions reset it to 0. Returns the node values that changed.
    /// Equivalent to WASM's and Python's.
    #[napi]
    pub fn mark_aggregate_pending(
        &mut self,
        target_id: String,
        count: u32,
    ) -> Result<crate::js::Value> {
        let changed = alizarin_core::mark_aggregate_pending_in_registry(
            &mut self.inner,
            &target_id,
            count.into(),
        )
        .map_err(napi::Error::from_reason)?;
        serde_json::to_value(changed)
            .map_err(|e| napi::Error::from_reason(e.to_string()))
            .map(crate::js::Value)
    }

    /// A copy of the full resource (with tiles), or null if only its summary
    /// is stored.
    #[napi]
    pub fn get_full(&self, resource_id: String) -> Option<ResourceHandle> {
        self.inner
            .get_full(&resource_id)
            .map(|r| ResourceHandle::from_core(r.clone()))
    }

    /// Copies of a graph's full resources. Summary-only entries are skipped;
    /// an unknown graph id gives an empty array.
    #[napi]
    pub fn get_all_full_for_graph(&self, graph_id: String) -> Vec<ResourceHandle> {
        self.inner
            .iter_full_for_graph(&graph_id)
            .map(|(_, r)| ResourceHandle::from_core(r.clone()))
            .collect()
    }

    /// The ids of a graph's full resources, in registration order, for a
    /// caller to load each with `loadFromRegistry` rather than copy them all
    /// out. As WASM's and Python's.
    #[napi]
    pub fn get_full_ids_for_graph(&self, graph_id: String) -> Vec<String> {
        self.inner
            .iter_full_for_graph(&graph_id)
            .map(|(id, _)| id.clone())
            .collect()
    }

    /// Copies of every full resource (summary-only entries skipped), as
    /// WASM's and Python's getAllFull.
    #[napi]
    pub fn get_all_full(&self) -> Vec<ResourceHandle> {
        self.inner
            .iter_full()
            .map(|(_, r)| ResourceHandle::from_core(r.clone()))
            .collect()
    }

    /// Whether the registry holds no resources.
    #[napi(getter)]
    pub fn is_empty(&self) -> bool {
        self.inner.is_empty()
    }

    /// A known resource's graph id, if any.
    #[napi]
    pub fn get_graph_id(&self, resource_id: String) -> Option<String> {
        self.inner.get_graph_id(&resource_id).map(|s| s.to_string())
    }

    /// Get a summary for a resource (works for both summary and full entries), or null if unknown.
    #[napi]
    pub fn get_summary(&self, resource_id: String) -> Result<Option<crate::js::Value>> {
        match self.inner.get_summary(&resource_id) {
            Some(s) => serde_json::to_value(&s)
                .map(|v| Some(crate::js::Value(v)))
                .map_err(|e| napi::Error::from_reason(format!("Serialization failed: {}", e))),
            None => Ok(None),
        }
    }

    /// Related resource `resource_id` as a value cache holds one, `{datatype,
    /// id, type, graphId, title, descriptors, meta}`, or null if not known.
    #[napi]
    pub fn related_entry(&self, resource_id: String) -> Result<crate::js::Value> {
        serde_json::to_value(self.inner.related_entry(&resource_id))
            .map(crate::js::Value)
            .map_err(|e| napi::Error::from_reason(format!("Serialization failed: {}", e)))
    }

    /// Get diagnostic stats about registry contents (entry counts, tile counts, etc.)
    #[napi]
    pub fn memory_stats(&self) -> Result<crate::js::Value> {
        let stats = self.inner.memory_stats();
        serde_json::to_value(&stats)
            .map_err(|e| napi::Error::from_reason(format!("Serialization failed: {}", e)))
            .map(crate::js::Value)
    }

    /// Get detailed stats including estimated byte sizes (expensive — re-serializes all data)
    #[napi]
    pub fn memory_stats_detailed(&self) -> Result<crate::js::Value> {
        let stats = self.inner.memory_stats_detailed();
        serde_json::to_value(&stats)
            .map_err(|e| napi::Error::from_reason(format!("Serialization failed: {}", e)))
            .map(crate::js::Value)
    }

    /// Populate __cache on resources with summaries for referenced resources.
    ///
    /// Uses the graph to identify resource-instance nodes, then populates
    /// cache entries for each referenced resource found in this registry.
    ///
    /// If `enrich_relationships` is true, also adds ontologyProperty to tile data.
    /// If `recompute_descriptors` is true, recomputes resource name/description from
    /// descriptor templates set on the graph.
    ///
    /// Returns `{ resources, unknownReferences, hasUnknown }`.
    #[napi(js_name = "populateCachesFromJson")]
    pub fn populate_caches_from_json(
        &self,
        resources_json: String,
        graph_id: String,
        enrich_relationships: Option<bool>,
        strict: Option<bool>,
        recompute_descriptors: Option<bool>,
    ) -> Result<crate::js::Value> {
        let graph = alizarin_core::registered_static_graph(&graph_id, "populating its caches")
            .map_err(napi::Error::from_reason)?;
        let output = self
            .inner
            .populate_caches_from_json(
                &resources_json,
                &graph,
                enrich_relationships.unwrap_or(true),
                strict.unwrap_or(false),
                recompute_descriptors.unwrap_or(false),
            )
            .map_err(napi::Error::from_reason)?;
        serde_json::to_value(output)
            .map_err(|e| napi::Error::from_reason(e.to_string()))
            .map(crate::js::Value)
    }
}

// ============================================================================
// CSV model and business data loading
// ============================================================================

fn csv_err(e: alizarin_core::CsvModelError) -> napi::Error {
    let msgs: Vec<String> = e
        .diagnostics
        .iter()
        .map(|d| {
            if let Some(line) = d.line {
                format!("{:?}: {}:{}: {}", d.level, d.file, line, d.message)
            } else {
                format!("{:?}: {}: {}", d.level, d.file, d.message)
            }
        })
        .collect();
    napi::Error::from_reason(msgs.join("\n"))
}

/// Apply a mutation request (core's `MutationRequest` JSON) to `graph`, giving
/// a new graph: core's, as WASM's `applyMutationsFromJson` and Python's
/// `apply_mutations_from_json`.
#[napi(js_name = "applyMutationsFromJson")]
pub fn apply_mutations_from_json(
    graph: &GraphHandle,
    mutations_json: String,
) -> Result<GraphHandle> {
    alizarin_core::graph_mutator::apply_mutations_from_json(&graph.inner, &mutations_json)
        .map(|inner| GraphHandle { inner })
        .map_err(napi::Error::from_reason)
}

/// `value` as JSON, or null if it can't be (it always can for graph types).
fn json_or_null<T: serde::Serialize>(value: &T) -> serde_json::Value {
    serde_json::to_value(value).unwrap_or(serde_json::Value::Null)
}

/// Apply a mutation request that may start with `CreateGraph` (then `graph`
/// is omitted): core's, as WASM's and Python's `applyMutationsCreate`.
#[napi(js_name = "applyMutationsCreate")]
pub fn apply_mutations_create(
    mutations_json: String,
    graph: Option<&GraphHandle>,
) -> Result<GraphHandle> {
    alizarin_core::graph_mutator::apply_mutations_create_from_json(
        &mutations_json,
        graph.map(|g| &g.inner),
    )
    .map(|inner| GraphHandle { inner })
    .map_err(napi::Error::from_reason)
}

/// The documented shape of each mutation type: core's, as on WASM and Python.
#[napi(js_name = "getMutationSchema")]
pub fn get_mutation_schema() -> crate::js::Value {
    crate::js::Value(alizarin_core::graph_mutator::get_mutation_schema())
}

/// Build a StaticGraph from model CSVs (graph.csv, nodes.csv, optional collections.csv).
///
/// Returns the graph as a JSON string. The `rdm_namespace` is used for
/// deterministic ID generation (typically a UUID or URL); `autocreateCard`
/// and `autocreateWidget` default to true. As WASM's and Python's
/// `buildGraphFromModelCsvs`.
#[napi(js_name = "buildGraphFromModelCsvs")]
pub fn build_graph_from_csvs(
    graph_csv: String,
    nodes_csv: String,
    collections_csv: Option<String>,
    rdm_namespace: String,
    autocreate_card: Option<bool>,
    autocreate_widget: Option<bool>,
) -> Result<crate::js::Value> {
    let built = build_graph_from_model_csvs(
        &graph_csv,
        &nodes_csv,
        collections_csv.as_deref(),
        &rdm_namespace,
        MutatorOptions {
            autocreate_card: autocreate_card.unwrap_or(true),
            autocreate_widget: autocreate_widget.unwrap_or(true),
            ..MutatorOptions::default()
        },
    )
    .map_err(csv_err)?;
    serde_json::to_value(alizarin_core::GraphFromCsvs::from(built))
        .map_err(|e| napi::Error::from_reason(e.to_string()))
        .map(crate::js::Value)
}

/// The diagnostics (`[{level, file, line, message}]`) for model CSVs: core's,
/// as WASM's and Python's `validateModelCsvs`.
#[napi]
pub fn validate_model_csvs(
    graph_csv: String,
    nodes_csv: String,
    collections_csv: Option<String>,
) -> Result<crate::js::Value> {
    let diagnostics = alizarin_core::csv_model_loader::validate_model_csvs_from_strings(
        &graph_csv,
        &nodes_csv,
        collections_csv.as_deref(),
    );
    serde_json::to_value(diagnostics)
        .map_err(|e| napi::Error::from_reason(e.to_string()))
        .map(crate::js::Value)
}

/// Build or mutate a graph from CSV instructions (`action`, `subject`,
/// `object`, `params.*`; the first row `create_model`, `create_branch` or
/// `load_graph`), unknown actions going to the registered extension
/// mutations: core's, as WASM's and Python's `buildGraphFromCsv`. `options`
/// is `{autocreate_card, autocreate_widget, skip_publication,
/// published_time}`, each optional.
#[napi]
pub fn build_graph_from_csv(
    csv_text: String,
    #[napi(ts_arg_type = "any")] options: Option<JsonArg>,
) -> Result<GraphHandle> {
    let options = options
        .map(|o| o.0)
        .filter(|o| !o.is_null())
        .unwrap_or_else(|| serde_json::json!({}));
    let options: alizarin_core::graph_mutator::MutationRequestOptions =
        serde_json::from_value(options)
            .map_err(|e| napi::Error::from_reason(format!("Invalid build options: {e}")))?;
    alizarin_core::mutation_abi::build_graph_from_csv_with_registered_extensions(
        &csv_text,
        options.into(),
    )
    .map(|inner| GraphHandle { inner })
    .map_err(napi::Error::from_reason)
}

/// `buildGraphFromCsv`, validating the graph's classes and properties against
/// `ontologyValidator`, as WASM's, and Python's `build_graph_from_csv(...,
/// ontology_validator=...)`.
#[napi]
pub fn build_graph_from_csv_with_ontology(
    csv_text: String,
    #[napi(ts_arg_type = "any")] options: Option<JsonArg>,
    ontology_validator: &OntologyValidator,
) -> Result<GraphHandle> {
    let options = options
        .map(|o| o.0)
        .filter(|o| !o.is_null())
        .unwrap_or_else(|| serde_json::json!({}));
    let options: alizarin_core::graph_mutator::MutationRequestOptions =
        serde_json::from_value(options)
            .map_err(|e| napi::Error::from_reason(format!("Invalid build options: {e}")))?;
    alizarin_core::mutation_abi::build_graph_from_csv_with_registered_extensions(
        &csv_text,
        MutatorOptions {
            ontology_validator: Some(ontology_validator.inner.clone()),
            ..options.into()
        },
    )
    .map(|inner| GraphHandle { inner })
    .map_err(napi::Error::from_reason)
}

/// Core's ontology validator, from RDFS/XML texts (the base ontology first,
/// extensions after), as WASM's and Python's `OntologyValidator`.
#[napi]
pub struct OntologyValidator {
    /// Shared with each build it's given to, not copied
    inner: std::sync::Arc<alizarin_core::OntologyValidator>,
}

#[napi]
impl OntologyValidator {
    #[napi(constructor)]
    pub fn new(rdfs_xml: Vec<String>) -> Result<Self> {
        let texts: Vec<&str> = rdfs_xml.iter().map(String::as_str).collect();
        alizarin_core::OntologyValidator::from_rdfs_xml(&texts)
            .map(|inner| OntologyValidator {
                inner: std::sync::Arc::new(inner),
            })
            .map_err(|e| napi::Error::from_reason(e.to_string()))
    }

    /// Whether a class URI is in the ontology.
    #[napi]
    pub fn is_valid_class(&self, class_uri: String) -> bool {
        self.inner.is_valid_class(&class_uri)
    }

    /// Throws if `property` isn't valid from `domainClass` to `rangeClass`.
    #[napi]
    pub fn validate_edge(
        &self,
        domain_class: String,
        property: String,
        range_class: String,
    ) -> Result<()> {
        self.inner
            .validate_edge(&domain_class, &property, &range_class)
            .map_err(|e| napi::Error::from_reason(e.to_string()))
    }

    /// The number of known classes.
    #[napi(getter)]
    pub fn class_count(&self) -> u32 {
        self.inner.class_count() as u32
    }
}

/// Build a graph from JSON instructions, `{instructions, options}`: core's,
/// as WASM's and Python's `buildGraphFromInstructions`.
#[napi]
pub fn build_graph_from_instructions(instructions_json: String) -> Result<GraphHandle> {
    alizarin_core::graph_mutator::build_graph_from_instructions_json(&instructions_json)
        .map(|inner| GraphHandle { inner })
        .map_err(napi::Error::from_reason)
}

// The graph registry: core's, as WASM's and Python's.

/// Parse a graph (the graph, or `{graph: [graph]}`) and register it: its id.
#[napi]
pub fn register_graph(graph_json: String) -> Result<String> {
    alizarin_core::register_graph_from_json(&graph_json).map_err(napi::Error::from_reason)
}

/// Parse a base graph and a JSON array of overlay graphs (lowest first) and
/// register them as one layered graph under the base's id, replacing what was
/// registered there: the base's id. Strict unless `strict` is false: then a
/// node its layers configure differently, whose datatype has no merge, keeps
/// the topmost layer's config, as `layeredGraphWarnings` reports.
#[napi]
pub fn register_layered_graph(
    base_json: String,
    overlays_json: String,
    strict: Option<bool>,
) -> Result<String> {
    alizarin_core::register_layered_graph_from_json(
        &base_json,
        &overlays_json,
        strict.unwrap_or(true),
    )
    .map_err(napi::Error::from_reason)
}

/// What composing a registered graph's layers set aside (an overlay's
/// lifecycle, a node's config kept from the topmost layer): none for a plain
/// graph.
#[napi]
pub fn layered_graph_warnings(graph_id: String) -> Result<Vec<String>> {
    alizarin_core::layered_graph_warnings(&graph_id).map_err(napi::Error::from_reason)
}

/// A registered graph's metadata (a layered graph's base's, with the merged
/// counts), for a model's WKRM.
#[napi]
pub fn get_graph_meta(env: Env, graph_id: String) -> Result<napi::JsUnknown> {
    let meta = alizarin_core::registered_graph_meta(&graph_id).map_err(napi::Error::from_reason)?;
    crate::json_arg::to_js(&env, &meta)
}

/// Every registered graph's id.
#[napi]
pub fn get_registered_graph_ids() -> Vec<String> {
    alizarin_core::get_registered_graph_ids()
}

/// A registered graph as pretty JSON, its keys sorted.
#[napi]
pub fn get_graph_json(graph_id: String) -> Result<String> {
    alizarin_core::registered_graph_json(&graph_id).map_err(napi::Error::from_reason)
}

/// A registered graph's schema: its node aliases and structure.
#[napi]
pub fn get_graph_schema(graph_id: String) -> Result<crate::js::Value> {
    alizarin_core::registered_graph_schema(&graph_id)
        .map_err(napi::Error::from_reason)
        .map(crate::js::Value)
}

/// Override a registered graph's descriptor template (`slug`, `name`,
/// `description`, `map_popup`), `<Node Name>` placeholders and all, in place:
/// a migration's change is the `SetDescriptorTemplate` mutation.
#[napi]
pub fn override_descriptor_template(
    graph_id: String,
    descriptor_type: String,
    string_template: String,
) -> Result<()> {
    alizarin_core::override_registered_graph_descriptor_template(
        &graph_id,
        &descriptor_type,
        &string_template,
    )
    .map_err(napi::Error::from_reason)
}

/// The registered graphs `graphIds` as prebuild files, `[{relativePath,
/// content}]`, in memory: core's, as WASM's and Python's.
#[napi]
pub fn export_graphs(graph_ids: Vec<String>) -> Result<crate::js::Value> {
    let files = alizarin_core::export_graphs(&graph_ids).map_err(exporter_err)?;
    serde_json::to_value(files)
        .map_err(|e| napi::Error::from_reason(e.to_string()))
        .map(crate::js::Value)
}

/// Every registered graph as prebuild files, in memory: core's, as WASM's and
/// Python's.
#[napi]
pub fn export_all_graphs() -> Result<crate::js::Value> {
    let files = alizarin_core::export_all_graphs().map_err(exporter_err)?;
    serde_json::to_value(files)
        .map_err(|e| napi::Error::from_reason(e.to_string()))
        .map(crate::js::Value)
}

/// Build StaticResources from a business data CSV, given a graph JSON string
/// and collections JSON string (as returned by `buildGraphFromModelCsvs`). As
/// WASM's and Python's `buildResourcesFromBusinessCsv`.
///
/// Returns the resources wrapped in the `{ business_data: { resources: [...] } }`
/// format expected by PrebuildLoader, with the load's `warnings` beside it.
///
/// `uuid_namespace` is a layer namespace (a UUID): given, multi-valued tile ids
/// are derived and reproducible, and each layer must use its own; omitted, they
/// are random.
#[napi(js_name = "buildResourcesFromBusinessCsv")]
pub fn build_business_data_from_csv(
    csv_data: String,
    graph_json: String,
    collections_json: String,
    default_language: Option<String>,
    strict_concepts: Option<bool>,
    uuid_namespace: Option<String>,
) -> Result<JsonOut> {
    let options = alizarin_core::csv_business_data_loader::BusinessDataCsvOptions {
        default_language: default_language.unwrap_or_else(|| "en".to_string()),
        strict_concepts: strict_concepts.unwrap_or(true),
        uuid_namespace,
    };
    // Core's, as WASM and Python: extension types always, concept values in
    // their node's collection (the collections, else the global RDM cache).
    let registry = extension_registry();
    let wrapped = alizarin_core::csv_business_data_loader::business_data_from_csv_json(
        &csv_data,
        &graph_json,
        &collections_json,
        options,
        Some(&registry),
    )
    .map_err(napi::Error::from_reason)?;
    serde_json::to_value(wrapped)
        .map(JsonOut)
        .map_err(|e| napi::Error::from_reason(e.to_string()))
}

/// Compose one resource across an ordered layer stack, in memory — the binding
/// form of the substrate's `hydrate_layers` (no DuckDB). The same resource as it
/// exists in each layer is supplied **topmost-first** in `resources_json`; tiles
/// are merged (identical tiles deduped, topmost wins) and cardinality-1 nodegroups
/// unified with PerNodegroup (topmost overrides a single-valued group whole;
/// multi-valued groups accumulate).
///
/// `overlay_graphs_json` is a JSON array of overlay `StaticGraph`s bottom-to-top
/// (may be `[]`); composition runs against the merged model via `LayeredGraph`.
/// `strict` makes a cross-layer conflict on a single-valued group an error.
/// Returns `{ resource, warnings }`.
#[napi]
pub fn compose_resource_layers(
    resources_json: String,
    base_graph_json: String,
    overlay_graphs_json: String,
    strict: Option<bool>,
) -> Result<crate::js::Value> {
    let composed = alizarin_core::graph::compose_resource_layers_from_json(
        &resources_json,
        &base_graph_json,
        &overlay_graphs_json,
        strict.unwrap_or(false),
    )
    .map_err(napi::Error::from_reason)?;

    serde_json::to_value(&composed)
        .map_err(|e| napi::Error::from_reason(format!("Failed to serialize result: {e}")))
        .map(crate::js::Value)
}

/// A resource's lifecycle state resolved against its graph's lifecycle
/// (`lifecycle_json` is the graph's `resource_instance_lifecycle`, `"null"` for
/// none). Returns `{ status, state_id, is_initial, conflict }`.
#[napi]
pub fn resource_lifecycle_state(
    resource_json: String,
    lifecycle_json: String,
) -> Result<crate::js::Value> {
    let report = alizarin_core::graph::lifecycle_state_from_json(&resource_json, &lifecycle_json)
        .map_err(napi::Error::from_reason)?;
    serde_json::to_value(&report)
        .map_err(|e| napi::Error::from_reason(format!("Failed to serialize result: {e}")))
        .map(crate::js::Value)
}

/// Move a resource to lifecycle state `target`, returning `{ resource, event }`.
/// `strict` defaults to `true` (permitted edges only); pass `false` explicitly
/// for Arches' membership-only check.
#[napi]
pub fn transition_resource_lifecycle(
    resource_json: String,
    lifecycle_json: String,
    target: String,
    strict: Option<bool>,
) -> Result<crate::js::Value> {
    let result = alizarin_core::graph::transition_from_json(
        &resource_json,
        &lifecycle_json,
        &target,
        strict.unwrap_or(true),
    )
    .map_err(napi::Error::from_reason)?;
    serde_json::to_value(&result)
        .map_err(|e| napi::Error::from_reason(format!("Failed to serialize result: {e}")))
        .map(crate::js::Value)
}

// ============================================================================
// Extension handler direct access
// ============================================================================

/// Coerce a value using the registered extension handler for the given datatype.
///
/// Returns `{ tileData, displayValue, warnings }` (core's `ExtensionCoercion`,
/// as Python's `coerce_with_extension`), or null if no handler can coerce.
#[napi(js_name = "extensionCoerce")]
pub fn extension_coerce(
    datatype: String,
    #[napi(ts_arg_type = "any")] value: JsonArg,
    #[napi(ts_arg_type = "any")] config: Option<JsonArg>,
) -> Result<Option<crate::js::Value>> {
    extension_registry()
        .coerce_output(&datatype, &value.0, config.map(|c| c.0).as_ref())
        .map_err(|e| napi::Error::from_reason(e.message))?
        .map(|c| serde_json::to_value(c).map(crate::js::Value))
        .transpose()
        .map_err(|e| napi::Error::from_reason(e.to_string()))
}

/// Render a display string for tile data using the extension handler, given
/// the node's `config` if its display depends on it.
///
/// Returns the display string, or null if no handler or no display.
#[napi(js_name = "extensionRenderDisplay")]
pub fn extension_render_display(
    datatype: String,
    #[napi(ts_arg_type = "any")] tile_data: JsonArg,
    language: String,
    #[napi(ts_arg_type = "any")] config: Option<JsonArg>,
) -> Result<Option<String>> {
    let registry = extension_registry();
    let config = config.map(|c| c.0);
    registry
        .render_display_with_config(&datatype, &tile_data.0, &language, config.as_ref())
        .map_err(|e| napi::Error::from_reason(e.message))
}

/// Resolve markers in tile data using the extension handler, given the node's
/// `config` (where a bare id's collection is), if any.
///
/// Returns the resolved tile data value (unchanged if nothing resolves).
#[napi(js_name = "extensionResolveMarkers")]
pub fn extension_resolve_markers(
    datatype: String,
    #[napi(ts_arg_type = "any")] tile_data: JsonArg,
    language: String,
    #[napi(ts_arg_type = "any")] config: Option<JsonArg>,
) -> Result<crate::js::Value> {
    let concepts = alizarin_core::ConceptSources::new(None, None);
    let config = config.map(|c| c.0);
    let resolved = extension_registry()
        .resolve_markers(
            &datatype,
            &tile_data.0,
            &language,
            config.as_ref(),
            &concepts,
        )
        .map_err(|e| napi::Error::from_reason(e.message))?;
    Ok(crate::js::Value(resolved.unwrap_or(tile_data.0)))
}

/// Check if an extension handler is registered for the given datatype.
#[napi(js_name = "hasExtensionHandler")]
pub fn has_extension_handler(datatype: String) -> bool {
    extension_registry().has(&datatype)
}

/// Whether the extension handler for the given datatype renders display strings.
#[napi(js_name = "hasDisplayRenderer")]
pub fn has_display_renderer(datatype: String) -> bool {
    extension_registry().has_display_renderer(&datatype)
}

/// Unregister the extension handler for the given datatype, as WASM's and
/// Python's. Whether there was one to remove.
#[napi(js_name = "unregisterExtensionHandler")]
pub fn unregister_extension_handler(datatype: String) -> bool {
    alizarin_core::unregister_handler(&datatype)
}

// Core's datatype and widget registries, as WASM's and Python's. An extension
// handler's declarations fill them as it registers; these read them, and set
// them directly.

/// Mark `datatype`'s tile value as a list: an array is its one value.
#[napi]
pub fn register_list_datatype(datatype: String) {
    alizarin_core::register_list_datatype(&datatype);
}

/// Whether `datatype`'s tile value is a list.
#[napi]
pub fn is_list_datatype(datatype: String) -> bool {
    alizarin_core::is_list_datatype(&datatype)
}

/// Every list datatype, sorted.
#[napi]
pub fn list_datatypes() -> Vec<String> {
    alizarin_core::list_datatypes()
}

/// Register a widget (`defaultConfigJson`, its default config as JSON).
#[napi]
pub fn register_widget(
    widget_id: String,
    widget_name: String,
    datatype: String,
    default_config_json: String,
) {
    alizarin_core::register_widget(alizarin_core::RegisteredWidget::new(
        &widget_id,
        &widget_name,
        &datatype,
        &default_config_json,
    ));
}

/// Every registered widget's name, sorted.
#[napi]
pub fn registered_widgets() -> Vec<String> {
    alizarin_core::registered_widgets()
}

/// Map `datatype` to the widget `widgetName` for new nodes' cards.
#[napi]
pub fn register_widget_for_datatype(datatype: String, widget_name: String) {
    alizarin_core::register_widget_for_datatype(&datatype, &widget_name);
}

/// The widget mapped to `datatype`, or null.
#[napi]
pub fn get_widget_for_datatype(datatype: String) -> Option<String> {
    alizarin_core::get_widget_for_datatype(&datatype)
}

/// Every `[datatype, widgetName]` mapping, by datatype.
#[napi]
pub fn widget_mappings() -> Vec<Vec<String>> {
    alizarin_core::widget_mappings()
        .into_iter()
        .map(|(datatype, widget)| vec![datatype, widget])
        .collect()
}

/// List all registered extension handler datatypes.
#[napi(js_name = "getRegisteredExtensionHandlers")]
pub fn get_registered_extension_handlers() -> Vec<String> {
    extension_registry()
        .list()
        .into_iter()
        .map(|s| s.to_string())
        .collect()
}

// ============================================================================
// SKOS parsing
// ============================================================================

/// Parse SKOS RDF/XML and return all collections as a JSON array.
#[napi(js_name = "parseSkosXml")]
pub fn parse_skos_xml(xml_content: String, base_uri: String) -> Result<crate::js::Value> {
    let collections = alizarin_core::skos::parse_skos_to_collections(&xml_content, &base_uri)
        .map_err(napi::Error::from_reason)?;
    serde_json::to_value(&collections)
        .map_err(|e| napi::Error::from_reason(e.to_string()))
        .map(crate::js::Value)
}

/// Read the SKOS collection JSON in `json` (one, or an array): core's
/// `{collections, dropped}`, each label and note in core's shape whatever
/// shape it was written in, and each field it could not read as
/// `concept <id>: <field>`. As WASM's and Python's.
#[napi(js_name = "readSkosCollectionJson")]
pub fn read_skos_collection_json(json: String) -> Result<crate::js::Value> {
    let read =
        alizarin_core::read_skos_collections_json(&json).map_err(napi::Error::from_reason)?;
    serde_json::to_value(&read)
        .map_err(|e| napi::Error::from_reason(e.to_string()))
        .map(crate::js::Value)
}

/// Parse SKOS RDF/XML and return a single collection (the first one found).
#[napi(js_name = "parseSkosXmlToCollection")]
pub fn parse_skos_xml_to_collection(
    xml_content: String,
    base_uri: String,
) -> Result<crate::js::Value> {
    let mut collections = alizarin_core::skos::parse_skos_to_collections(&xml_content, &base_uri)
        .map_err(napi::Error::from_reason)?;
    if collections.is_empty() {
        return Err(napi::Error::from_reason(
            "No SKOS ConceptScheme found in XML".to_string(),
        ));
    }
    let collection = collections.remove(0);
    serde_json::to_value(&collection)
        .map_err(|e| napi::Error::from_reason(e.to_string()))
        .map(crate::js::Value)
}

/// Serialize a single SkosCollection to SKOS RDF/XML.
#[napi(js_name = "collectionToSkosXml")]
pub fn collection_to_skos_xml_napi(
    #[napi(ts_arg_type = "any")] collection_json: JsonArg,
    base_uri: String,
) -> Result<String> {
    let collection: SkosCollection = serde_json::from_value(collection_json.0).map_err(|e| {
        napi::Error::from_reason(format!("Failed to deserialize collection: {}", e))
    })?;
    Ok(alizarin_core::skos::collection_to_skos_xml(
        &collection,
        &base_uri,
    ))
}

/// Serialize multiple SkosCollections to SKOS RDF/XML.
#[napi(js_name = "collectionsToSkosXml")]
pub fn collections_to_skos_xml_napi(
    #[napi(ts_arg_type = "any")] collections_json: JsonArg,
    base_uri: String,
) -> Result<String> {
    let collections: Vec<SkosCollection> =
        serde_json::from_value(collections_json.0).map_err(|e| {
            napi::Error::from_reason(format!("Failed to deserialize collections: {}", e))
        })?;
    Ok(alizarin_core::skos::collections_to_skos_xml(
        &collections,
        &base_uri,
    ))
}

// ============================================================================
// Aggregate functions
// ============================================================================

/// Run a resource's Aggregate functions over a business-data file, streamed one
/// resource at a time (so a large layer is never held in memory).
///
/// The resource's graph and its members' graphs must be registered. The resource
/// itself is left out of the slice if the file contains it. Returns the resource
/// with its Aggregate node values written. Equivalent to Python's
/// `apply_aggregate_functions_from_file`.
#[napi(js_name = "applyAggregateFunctionsFromFile")]
pub fn apply_aggregate_functions_from_file(
    resource_json: String,
    business_data_path: String,
) -> Result<crate::js::Value> {
    let mut resource: StaticResource = serde_json::from_str(&resource_json)
        .map_err(|e| napi::Error::from_reason(format!("invalid resource: {e}")))?;
    alizarin_core::apply_aggregate_functions_to_resource(
        &mut resource,
        &alizarin_core::BusinessDataFileSlice::new(business_data_path),
        &extension_registry(),
    )
    .map_err(napi::Error::from_reason)?;
    serde_json::to_value(&resource)
        .map_err(|e| napi::Error::from_reason(e.to_string()))
        .map(crate::js::Value)
}

// ============================================================================
// Label resolution utilities
// ============================================================================

/// Build a mapping from node alias to collection ID based on graph definition.
///
/// Equivalent to WASM's `buildAliasToCollectionMap`.
#[napi(
    js_name = "buildAliasToCollectionMap",
    ts_return_type = "Record<string, string>"
)]
pub fn build_alias_to_collection_map(
    graph_json: String,
    resolvable_datatypes: Option<Vec<String>>,
    config_keys: Option<Vec<String>>,
) -> Result<crate::js::Value> {
    let registry = alizarin_core::build_extension_registry_from_registered();
    let alias_map = alizarin_core::alias_to_collection_map_from_json(
        &graph_json,
        resolvable_datatypes,
        config_keys,
        Some(&registry),
    )
    .map_err(napi::Error::from_reason)?;
    serde_json::to_value(alias_map)
        .map_err(|e| napi::Error::from_reason(e.to_string()))
        .map(crate::js::Value)
}

/// Scan a JSON tree to find which collections are needed for resolution.
///
/// Equivalent to WASM's `findNeededCollections`.
#[napi(js_name = "findNeededCollections")]
pub fn find_needed_collections(
    tree_json: String,
    alias_to_collection: HashMap<String, String>,
) -> Result<Vec<String>> {
    let tree: serde_json::Value = serde_json::from_str(&tree_json)
        .map_err(|e| napi::Error::from_reason(format!("Invalid tree JSON: {e}")))?;

    let needed = alizarin_core::find_needed_collections(&tree, &alias_to_collection);
    Ok(needed.into_iter().collect())
}

/// The collections a tree's values are looked up in, against the registered
/// graph `graphId` (extension datatypes included), sorted: core's
/// `collections_for_tree_json`, as WASM's and Python's. js/rdm.ts's
/// `RDM.loadCollectionsForTree` uses it.
#[napi(js_name = "collectionsForTree")]
pub fn collections_for_tree(tree_json: String, graph_id: String) -> Result<Vec<String>> {
    alizarin_core::collections_for_tree_json(&tree_json, &graph_id)
        .map_err(napi::Error::from_reason)
}

/// Metadata header for a resource summary given as a JS object. The native
/// registry hands back plain objects, so this stands in for the WASM
/// `StaticResourceSummary.toMetadata()`.
#[napi]
pub fn summary_to_metadata(
    #[napi(ts_arg_type = "any")] summary: JsonArg,
) -> Result<crate::js::Value> {
    let summary: StaticResourceSummary = serde_json::from_value(summary.0)
        .map_err(|e| napi::Error::from_reason(format!("Invalid summary: {}", e)))?;
    serde_json::to_value(summary.to_metadata())
        .map_err(|e| napi::Error::from_reason(format!("Serialization failed: {}", e)))
        .map(crate::js::Value)
}

/// A static type (`"node"`, `"resource"`, ...) built from a JS object, as
/// core builds it: what the WASM classes' constructors hold.
#[napi]
pub fn construct_static(
    kind: String,
    #[napi(ts_arg_type = "any")] value: JsonArg,
) -> Result<JsonOut> {
    alizarin_core::construct_static(&kind, value.0)
        .map(JsonOut)
        .map_err(napi::Error::from_reason)
}

/// Parse an optional JSON argument (`what` names it in the error).
fn parse_json_arg(json: Option<String>, what: &str) -> Result<Option<serde_json::Value>> {
    json.map(|s| serde_json::from_str(&s))
        .transpose()
        .map_err(|e| napi::Error::from_reason(format!("Failed to parse {what}: {e}")))
}

/// One alias-keyed tree to a resource, as `{business_data: {resources: [...]}}`,
/// against registered graph `graphId`: core's `tree_to_tiles_registered`, as
/// WASM's and Python's `treeToTiles` (same arguments and defaults). Concept
/// values resolve against the global RDM cache; a cache's own `treeToTiles`
/// uses that cache first.
#[napi]
#[allow(clippy::too_many_arguments)]
pub fn tree_to_tiles(
    tree_json: String,
    graph_id: String,
    resource_id: Option<String>,
    id_key: Option<String>,
    from_camel: Option<bool>,
    strict: Option<bool>,
    random_ids: Option<bool>,
    scopes: Option<String>,
    tile_namespace: Option<String>,
) -> Result<JsonOut> {
    tree_to_tiles_against(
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

/// [`tree_to_tiles`] against `cache` first (None: the global cache).
#[allow(clippy::too_many_arguments)]
pub(crate) fn tree_to_tiles_against(
    cache: Option<&alizarin_core::rdm_cache::RdmCache>,
    tree_json: &str,
    graph_id: &str,
    resource_id: Option<String>,
    id_key: Option<String>,
    from_camel: Option<bool>,
    strict: Option<bool>,
    random_ids: Option<bool>,
    scopes: Option<String>,
    tile_namespace: Option<String>,
) -> Result<JsonOut> {
    use alizarin_core::conversion_defaults as defaults;
    let scopes = parse_json_arg(scopes, "scopes")?;
    let opts = alizarin_core::TreeToTilesOptions {
        resource_id: resource_id.as_deref(),
        id_key: id_key.as_deref(),
        from_camel: from_camel.unwrap_or(defaults::FROM_CAMEL),
        strict: strict.unwrap_or(defaults::STRICT),
        random_ids: random_ids.unwrap_or(defaults::RANDOM_IDS),
        scopes: scopes.as_ref(),
        tile_namespace: tile_namespace.as_deref(),
    };
    let ext = extension_registry();
    let wrapper =
        alizarin_core::tree_to_tiles_registered(tree_json, graph_id, &opts, Some(&ext), cache)
            .map_err(napi::Error::from_reason)?;
    serde_json::to_value(wrapper)
        .map(JsonOut)
        .map_err(|e| napi::Error::from_reason(e.to_string()))
}

/// Many alias-keyed trees to resources, against registered graph `graphId`:
/// core's `batch_trees_to_tiles_registered`, as WASM's and Python's
/// `batchTreesToTiles` (same arguments and defaults). Returns
/// `{business_data, errors, error_count, warnings, warning_count}`. A cache's
/// own `batchTreesToTiles` resolves concept values against that cache first.
#[napi]
#[allow(clippy::too_many_arguments)]
pub fn batch_trees_to_tiles(
    trees_json: String,
    graph_id: String,
    id_keys: Option<Vec<String>>,
    from_camel: Option<bool>,
    strict: Option<bool>,
    random_ids: Option<bool>,
    resolve_markers: Option<bool>,
    scopes: Option<String>,
    skip_extensions: Option<bool>,
    tile_namespace: Option<String>,
) -> Result<JsonOut> {
    batch_trees_to_tiles_against(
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
    cache: Option<&alizarin_core::rdm_cache::RdmCache>,
    trees_json: &str,
    graph_id: &str,
    id_keys: Option<Vec<String>>,
    from_camel: Option<bool>,
    strict: Option<bool>,
    random_ids: Option<bool>,
    resolve_markers: Option<bool>,
    scopes: Option<String>,
    skip_extensions: Option<bool>,
    tile_namespace: Option<String>,
) -> Result<JsonOut> {
    use alizarin_core::conversion_defaults as defaults;
    let scopes = parse_json_arg(scopes, "scopes")?;
    let opts = alizarin_core::BatchOptions {
        graph_id,
        from_camel: from_camel.unwrap_or(defaults::FROM_CAMEL),
        strict: strict.unwrap_or(defaults::STRICT),
        random_ids: random_ids.unwrap_or(defaults::RANDOM_IDS),
        resolve_markers: resolve_markers.unwrap_or(defaults::RESOLVE_MARKERS),
        id_keys: id_keys.as_deref(),
        scopes: scopes.as_ref(),
        tile_namespace: tile_namespace.as_deref(),
    };
    let ext = (!skip_extensions.unwrap_or(defaults::SKIP_EXTENSIONS)).then(extension_registry);
    let output =
        alizarin_core::batch_trees_to_tiles_registered(trees_json, &opts, ext.as_ref(), cache)
            .map_err(napi::Error::from_reason)?;
    serde_json::to_value(output)
        .map(JsonOut)
        .map_err(|e| napi::Error::from_reason(e.to_string()))
}

/// Resources with one resourceinstanceid merged into one, as `{resource,
/// warnings}`: core's `merge_resources_from_json`, as WASM's `mergeResources`.
#[napi]
pub fn merge_resources(resources_json: String) -> Result<JsonOut> {
    let result = alizarin_core::merge_resources_from_json(&resources_json)
        .map_err(napi::Error::from_reason)?;
    serde_json::to_value(result)
        .map(JsonOut)
        .map_err(|e| napi::Error::from_reason(e.to_string()))
}

/// Batches of resources (each an array, one resource, or a business data
/// file, as JSON strings, in a JSON array) merged per resourceinstanceid, as
/// `{resources, warnings}`: core's `batch_merge_resources_from_json`, as WASM's
/// `batchMergeResources` (same arguments).
#[napi]
pub fn batch_merge_resources(
    batches_json: String,
    recompute_descriptors: Option<bool>,
    strict: Option<bool>,
) -> Result<JsonOut> {
    let batches: Vec<String> = serde_json::from_str(&batches_json)
        .map_err(|e| napi::Error::from_reason(format!("Failed to parse batches array: {e}")))?;
    let result = alizarin_core::batch_merge_resources_from_json(
        &batches,
        recompute_descriptors.unwrap_or(false),
        strict.unwrap_or(true),
    )
    .map_err(napi::Error::from_reason)?;
    serde_json::to_value(result)
        .map(JsonOut)
        .map_err(|e| napi::Error::from_reason(e.to_string()))
}

/// The resources in JSON files merged per resourceinstanceid, reading one
/// file at a time: `{resources, warnings}`, or, with `outputPath`, the result
/// written there as `{business_data: {resources}}` and `{warnings,
/// output_path}` returned. Core's `streamed_merge_from_files`, as Python's
/// (same arguments and defaults).
#[napi]
pub fn streamed_merge_from_files(
    file_paths: Vec<String>,
    chunk_size: Option<u32>,
    recompute_descriptors: Option<bool>,
    strict: Option<bool>,
    output_path: Option<String>,
) -> Result<JsonOut> {
    let merged = alizarin_core::streamed_merge_from_files(
        &file_paths,
        chunk_size.unwrap_or(1) as usize,
        recompute_descriptors.unwrap_or(true),
        strict.unwrap_or(true),
        output_path.as_deref(),
    )
    .map_err(|e| napi::Error::from_reason(e.message))?;
    serde_json::to_value(merged)
        .map(JsonOut)
        .map_err(|e| napi::Error::from_reason(e.to_string()))
}

/// A graph element's deterministic id (`groupType`, optional `groupId`,
/// `key`): core's, as WASM's `generateUuidV5` and Python's `generate_uuid_v5`.
#[napi(js_name = "generateUuidV5")]
pub fn generate_uuid_v5(group_type: String, group_id: Option<String>, key: String) -> String {
    alizarin_core::graph_mutator::generate_uuid_v5((&group_type, group_id.as_deref()), &key)
}

/// The namespace UUID a namespace string (UUID or URL) stands for: core's.
#[napi]
pub fn parse_rdm_namespace(namespace: String) -> Result<String> {
    alizarin_core::rdm_namespace::parse_rdm_namespace(&namespace)
        .map(|u| u.to_string())
        .map_err(napi::Error::from_reason)
}

/// A collection's deterministic id in the global RDM namespace: core's, as
/// WASM's and Python's. An error if no namespace is set.
#[napi]
pub fn generate_collection_uuid(name: String) -> Result<String> {
    alizarin_core::rdm_namespace::generate_collection_uuid_in_namespace(&name)
        .map(|u| u.to_string())
        .map_err(napi::Error::from_reason)
}

/// A concept's deterministic id within its collection: core's.
#[napi]
pub fn generate_concept_uuid(collection_id: String, label: String) -> Result<String> {
    alizarin_core::rdm_namespace::generate_concept_uuid_from_str(&collection_id, &label)
        .map(|u| u.to_string())
        .map_err(napi::Error::from_reason)
}

/// A label value's deterministic id: core's.
#[napi]
pub fn generate_value_uuid(concept_id: String, value: String, language: String) -> String {
    alizarin_core::rdm_namespace::generate_value_uuid(&concept_id, &value, &language).to_string()
}

/// Labels (language to text) as the deterministic string ids are made from: core's.
#[napi]
pub fn labels_to_deterministic_string(labels: HashMap<String, String>) -> String {
    alizarin_core::rdm_namespace::labels_to_deterministic_string(&labels)
}

/// The markdown renderers' markup for one value (`{kind, ...}`): core's
/// `{text, clean}`, as WASM and Python give it.
#[napi]
pub fn render_markdown_fragment(input_json: String) -> Result<crate::js::Value> {
    let fragment = alizarin_core::markdown::render_fragment_from_json(&input_json)
        .map_err(napi::Error::from_reason)?;
    serde_json::to_value(fragment)
        .map_err(|e| napi::Error::from_reason(e.to_string()))
        .map(crate::js::Value)
}

/// A render tree (as `toRenderJson` gives it, edited or not) of a resource
/// of registered graph `graphId` as markdown in its shape: core's
/// `render_tree`, as WASM and Python give it. `options` is a render request
/// (`node`: the tree's top node; templates, ...); a leaf's own `url` wins
/// over its template.
#[napi]
pub fn render_markdown_tree(
    tree_json: String,
    graph_id: String,
    options: crate::json_arg::JsonArg,
) -> Result<crate::js::Value> {
    render_tree_as(
        alizarin_core::renderers::RenderFormat::Markdown,
        (&tree_json, &graph_id),
        options,
    )
}

/// [`render_markdown_tree`] as `FlatMarkdownRenderer`'s one block (a
/// string), as WASM and Python give it.
#[napi]
pub fn render_flat_markdown_tree(
    tree_json: String,
    graph_id: String,
    options: crate::json_arg::JsonArg,
) -> Result<crate::js::Value> {
    render_tree_as(
        alizarin_core::renderers::RenderFormat::FlatMarkdown,
        (&tree_json, &graph_id),
        options,
    )
}

/// [`render_markdown_tree`] as custom elements (a string, well-formed XML
/// and HTML both), as WASM and Python give it.
#[napi]
pub fn render_elements_tree(
    tree_json: String,
    graph_id: String,
    options: crate::json_arg::JsonArg,
) -> Result<crate::js::Value> {
    render_tree_as(
        alizarin_core::renderers::RenderFormat::Elements,
        (&tree_json, &graph_id),
        options,
    )
}

fn render_tree_as(
    format: alizarin_core::renderers::RenderFormat,
    (tree_json, graph_id): (&str, &str),
    options: crate::json_arg::JsonArg,
) -> Result<crate::js::Value> {
    alizarin_core::renderers::render_tree_from_json(tree_json, graph_id, format, options.0)
        .map(crate::js::Value)
        .map_err(napi::Error::from_reason)
}

/// A resource's JSON (`{resourceinstance, tiles}`) of registered graph
/// `graphId` (plain or layered) rendered with no model wrapper: core's
/// `render_resource_json`, as WASM and Python give it. `options` is a render
/// request plus `format` (`tree`, the default, `markdown`, `flat_markdown`,
/// `value`). Concepts resolve through core's global RDM cache, related
/// resources' titles through `resourceRegistry` if given.
#[napi]
pub fn render_resource(
    resource_json: String,
    graph_id: String,
    options: crate::json_arg::JsonArg,
    resource_registry: Option<&RegistryHandle>,
) -> Result<crate::js::Value> {
    let ext_registry = extension_registry();
    let global_rdm = alizarin_core::get_global_rdm_cache_arc();
    let context = alizarin_core::type_serialization::SerializationContext {
        node_config: None,
        external_resolver: global_rdm
            .as_deref()
            .map(|c| c as &dyn alizarin_core::type_serialization::ExternalResolver),
        concept_lookup: None,
        resource_resolver: resource_registry
            .map(|r| &r.inner as &dyn alizarin_core::type_serialization::ResourceDisplayResolver),
        extension_registry: Some(&ext_registry),
    };
    alizarin_core::renderers::render_resource_json(&resource_json, &graph_id, options.0, context)
        .map(crate::js::Value)
        .map_err(napi::Error::from_reason)
}

/// The id a resource of `graphId` gets from its key (an `id_key`, a slug):
/// core's `resource_id_for_key`, the uuid5 conversion uses. As WASM and
/// Python give it.
#[napi]
pub fn resource_id_for_key(graph_id: String, key: String) -> String {
    alizarin_core::resource_id_for_key(&graph_id, &key)
}

/// A model's class name: its slug, else its name (else `Unnamed`), in
/// studly case. Core's `model_class_name`, which the WKRM uses. As WASM and
/// Python give it.
#[napi]
pub fn model_class_name(slug: Option<String>, name: String) -> String {
    alizarin_core::model_class_name(slug.as_deref(), &name)
}

/// The reference in `language` (default: the current language) of the
/// resource a cache entry (`{datatype, id, type, graphId, title,
/// descriptors, meta}`) is of: core's `StaticResourceReference`, from
/// `registry`'s summary of it if that holds it, else from the entry; `root`
/// null. `forJson`'s and `forDisplayJson`'s until loaded. As WASM and Python
/// give it.
#[napi]
pub fn resource_reference(
    #[napi(ts_arg_type = "any")] entry: JsonArg,
    language: Option<String>,
    registry: &RegistryHandle,
) -> Result<crate::js::Value> {
    alizarin_core::resource_reference_from_json(entry.0, language.as_deref(), Some(&registry.inner))
        .map(crate::js::Value)
        .map_err(napi::Error::from_reason)
}

/// Release the core model `modelId` names (a model wrapper's `modelId`), as
/// a graph manager does with the model it replaces: its indices and, if
/// nothing else holds it, its graph go. Whether there was one. As WASM and
/// Python give it.
#[napi]
pub fn release_model(model_id: String) -> bool {
    alizarin_core::release_model(&model_id)
}

/// How many core models are registered.
#[napi]
pub fn registered_model_count() -> u32 {
    alizarin_core::registered_model_count() as u32
}

/// A resource's JSON (`{resourceinstance, tiles}`) of registered graph
/// `graphId`: core's `resource_links`, each link to another resource
/// `{from, to, toGraph, node, alias, tile, property, inverseProperty}`.
/// Targets' graphs come from `resourceRegistry` if given, then the
/// resource's own `__cache`. As WASM and Python give it.
#[napi]
pub fn resource_links(
    resource_json: String,
    graph_id: String,
    resource_registry: Option<&RegistryHandle>,
) -> Result<crate::js::Value> {
    let ext_registry = extension_registry();
    alizarin_core::resource_links::resource_links_from_json(
        &resource_json,
        &graph_id,
        resource_registry.map(|r| &r.inner as &dyn alizarin_core::ResourceLookup),
        Some(&ext_registry),
    )
    .map(crate::js::Value)
    .map_err(napi::Error::from_reason)
}

/// An EDTF value's days and qualifiers: core's `{lower, upper, approximate,
/// uncertain}` (days since 1970-01-01, `upper` inclusive, `null` for an open
/// end), or `null` if it can't be read, as WASM and Python give it.
#[napi]
pub fn quantize_edtf(value: String) -> crate::js::Value {
    crate::js::Value(alizarin_core::quantize::quantize_edtf_json(&value))
}

/// How the ORM names a field: core's `describe_field` (`"<model> - <node
/// name>"`, a list's in brackets), as WASM and Python give it.
#[napi]
pub fn describe_field(model_name: Option<String>, node_name: String, list: Option<bool>) -> String {
    alizarin_core::describe_field(model_name.as_deref(), &node_name, list.unwrap_or(false))
}

/// How the ORM names a field's group: core's `describe_field_group`.
#[napi]
pub fn describe_field_group(
    model_name: Option<String>,
    node_name: String,
    nodegroup_name: Option<String>,
    list: Option<bool>,
) -> String {
    alizarin_core::describe_field_group(
        model_name.as_deref(),
        &node_name,
        nodegroup_name.as_deref(),
        list.unwrap_or(false),
    )
}

/// Whether two nodes (whole or partial objects) are the same apart from their
/// ids: core's `compare_nodes`, as WASM's `StaticNode.compare`. One of
/// `"same"`, `"same_ids_partial"`, `"nodeid_conflict"`,
/// `"nodegroup_id_conflict"`, `"graph_id_conflict"`, `"different"`.
#[napi]
pub fn compare_nodes(
    #[napi(ts_arg_type = "any")] a: JsonArg,
    #[napi(ts_arg_type = "any")] b: JsonArg,
) -> String {
    alizarin_core::compare_nodes(&a.0, &b.0)
        .as_str()
        .to_string()
}

/// The resources of a business data JSON string, as core builds them, held in
/// Rust: the WASM `StaticResource.fromBusinessDataJsonString`.
#[napi]
pub fn resources_from_business_data_json(json: String) -> Result<Vec<ResourceHandle>> {
    let resources = alizarin_core::resources_from_business_data_json(&json)
        .map_err(napi::Error::from_reason)?;
    Ok(resources
        .into_iter()
        .map(ResourceHandle::from_core)
        .collect())
}

/// The summaries of a business data JSON string's resources, without their
/// tiles: core's `summaries_from_business_data_json`, the WASM
/// `StaticResourceSummary.summariesFromBusinessDataJsonString`.
#[napi]
pub fn summaries_from_business_data_json(json: String) -> Result<JsonOut> {
    let summaries = alizarin_core::summaries_from_business_data_json(&json)
        .map_err(napi::Error::from_reason)?;
    serde_json::to_value(&summaries)
        .map(JsonOut)
        .map_err(|e| napi::Error::from_reason(e.to_string()))
}

/// A lightweight resource (no tiles, `tiles_loaded: false`) from a registry
/// summary, as core builds it: the WASM `StaticResource.fromSummary`.
#[napi]
pub fn static_resource_from_summary(
    #[napi(ts_arg_type = "any")] summary: JsonArg,
) -> Result<ResourceHandle> {
    let summary: StaticResourceSummary = serde_json::from_value(summary.0)
        .map_err(|e| napi::Error::from_reason(format!("Invalid summary: {}", e)))?;
    Ok(ResourceHandle::from_core(
        alizarin_core::StaticResource::from_summary(&summary),
    ))
}

/// One resource as a node tree, against the registered graph it names.
///
/// `resourceJson` is a StaticResource, or flat `{resourceinstanceid,
/// graph_id, tiles}` (see core's `resource_for_tree`).
#[napi(js_name = "tilesToTree")]
pub fn tiles_to_tree(resource_json: String) -> Result<crate::js::Value> {
    alizarin_core::tiles_to_tree_from_json_registered(&resource_json)
        .map_err(napi::Error::from_reason)
        .map(crate::js::Value)
}

/// Bare tiles (`tilesJson`, a JSON array) of resource `resourceId` as a tree,
/// against registered graph `graphId`: core's, as WASM's and Python's.
#[napi]
pub fn build_tree_from_tiles(
    tiles_json: String,
    resource_id: String,
    graph_id: String,
) -> Result<crate::js::Value> {
    alizarin_core::build_tree_from_tiles(&tiles_json, &resource_id, &graph_id)
        .map_err(napi::Error::from_reason)
        .map(crate::js::Value)
}

/// Business data's concept values (JSON: resources, or a business data file)
/// checked as a CSV build checks them, each in its node's collection on
/// registered graph `graphId`, against the global RDM cache:
/// `{diagnostics, unchecked_collections}`. Core's, as WASM's and Python's; a
/// cache's own `validateConceptValues` uses that cache first.
#[napi]
pub fn validate_concept_values(
    resources_json: String,
    graph_id: String,
) -> Result<crate::js::Value> {
    validate_concept_values_against(&resources_json, &graph_id, None).map(crate::js::Value)
}

/// [`validate_concept_values`] against `cache` first (None: the global cache).
pub(crate) fn validate_concept_values_against(
    resources_json: &str,
    graph_id: &str,
    cache: Option<&alizarin_core::rdm_cache::RdmCache>,
) -> Result<serde_json::Value> {
    let validation =
        alizarin_core::validate_concept_values_from_json(resources_json, graph_id, cache)
            .map_err(napi::Error::from_reason)?;
    serde_json::to_value(validation).map_err(|e| napi::Error::from_reason(e.to_string()))
}

/// One resource as a card tree (`{resourceinstance, cards}`), against the
/// registered graph it names.
#[napi(js_name = "cardsToTree")]
pub fn cards_to_tree(resource_json: String) -> Result<crate::js::Value> {
    alizarin_core::cards_to_tree_from_json_registered(&resource_json)
        .map_err(napi::Error::from_reason)
        .map(crate::js::Value)
}

/// Each resource of a JSON array as a node tree, against the registered graph
/// each names: `{success, results, count, errors, error_count}`. Strict (the
/// default), the first failure throws.
#[napi(js_name = "batchTilesToTrees")]
pub fn batch_tiles_to_trees(
    resources_json: String,
    strict: Option<bool>,
) -> Result<crate::js::Value> {
    let strict = strict.unwrap_or(alizarin_core::conversion_defaults::STRICT);
    let outcome = alizarin_core::batch_tiles_to_trees_from_json(&resources_json, None, strict)
        .map_err(napi::Error::from_reason)?;
    serde_json::to_value(outcome)
        .map_err(|e| napi::Error::from_reason(format!("Serialization failed: {}", e)))
        .map(crate::js::Value)
}

/// Set the global RDM namespace (UUID or http(s) URL) for deterministic UUID
/// generation; the string itself is kept as the RDF base URI.
#[napi(js_name = "setRdmNamespace")]
pub fn set_rdm_namespace(namespace: String) -> napi::Result<()> {
    alizarin_core::set_rdm_namespace(&namespace).map_err(napi::Error::from_reason)
}

/// The global RDM namespace's UUID, or null if not set.
#[napi(js_name = "getRdmNamespace")]
pub fn get_rdm_namespace() -> Option<String> {
    alizarin_core::get_rdm_namespace().map(|u| u.to_string())
}

/// The string the global RDM namespace was set from, or null if not set.
#[napi(js_name = "getRdmNamespaceRaw")]
pub fn get_rdm_namespace_raw() -> Option<String> {
    alizarin_core::get_rdm_namespace_raw()
}

/// Whether a global RDM namespace is set.
#[napi(js_name = "hasRdmNamespace")]
pub fn has_rdm_namespace() -> bool {
    alizarin_core::has_rdm_namespace()
}

/// Clear the global RDM namespace.
#[napi(js_name = "clearRdmNamespace")]
pub fn clear_rdm_namespace() {
    alizarin_core::clear_rdm_namespace();
}

/// Check if a string is a valid UUID.
#[napi(js_name = "isValidUuid")]
pub fn is_valid_uuid(s: String) -> bool {
    alizarin_core::is_valid_uuid(&s)
}

/// Get the default resolvable datatypes (concept, concept-list).
#[napi(js_name = "getDefaultResolvableDatatypes")]
pub fn get_default_resolvable_datatypes() -> Vec<String> {
    alizarin_core::DEFAULT_RESOLVABLE_DATATYPES
        .iter()
        .map(|s| s.to_string())
        .collect()
}

/// Get the default config keys for collection IDs.
#[napi(js_name = "getDefaultConfigKeys")]
pub fn get_default_config_keys() -> Vec<String> {
    alizarin_core::DEFAULT_CONFIG_KEYS
        .iter()
        .map(|s| s.to_string())
        .collect()
}

// ============================================================================
// Prebuild import (high-level convenience)
// ============================================================================

/// Import a prebuild/pkg directory: register graphs, load SKOS collections,
/// and load ontology configs.
///
/// 1. Loads and registers all graphs from graphs/resource_models/ and graphs/branches/
/// 2. Parses SKOS XML from reference_data/collections/ into the global RDM cache
/// 3. Loads ontology configs from ontologies/ (if present)
///
/// Returns `{ graphIds, collectionIds, collections, ontologyConfigs }` (core's
/// `ImportPrebuildSummary`, as Python's `import_prebuild`). Resources are not
/// loaded: use a registry's `loadPrebuildBusinessData`.
#[napi(js_name = "importPrebuild")]
pub fn import_prebuild(
    prebuild_dir: String,
    base_uri: Option<String>,
    extra_reference_data_dirs: Option<Vec<String>>,
    extra_ontology_dirs: Option<Vec<String>>,
) -> Result<crate::js::Value> {
    fn strs(dirs: &Option<Vec<String>>) -> Option<Vec<&str>> {
        dirs.as_ref()
            .map(|v| v.iter().map(String::as_str).collect())
    }
    let (reference, ontology) = (strs(&extra_reference_data_dirs), strs(&extra_ontology_dirs));
    let result = alizarin_core::import_prebuild(
        &prebuild_dir,
        base_uri
            .as_deref()
            .unwrap_or(alizarin_core::DEFAULT_PREBUILD_BASE_URI),
        reference.as_deref(),
        ontology.as_deref(),
    )
    .map_err(loader_err)?;
    serde_json::to_value(result.summary())
        .map_err(|e| napi::Error::from_reason(e.to_string()))
        .map(crate::js::Value)
}
