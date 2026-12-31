//! WASM bindings for the JSON-based Graph Mutation API.
//!
//! This module exposes a simple JSON-based API for mutating graphs,
//! including support for extension mutations via JS callbacks.

use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::Arc;
use wasm_bindgen::prelude::*;

use alizarin_core::graph_mutator::{
    apply_mutations_create_from_json as core_apply_mutations_create,
    apply_mutations_from_json as core_apply_mutations,
    apply_mutations_from_json_with_extensions as core_apply_mutations_with_ext,
    build_graph_from_instructions_csv_with_extensions, build_graph_from_instructions_json,
    generate_uuid_v5 as core_generate_uuid, get_mutation_schema as core_get_schema,
    ExtensionMutationHandler, ExtensionMutationRegistry, MutationConformance, MutationError,
    MutationRequestOptions, MutatorOptions,
};
use alizarin_core::StaticGraph as CoreStaticGraph;

use crate::graph::StaticGraph;

// Thread-local registry of JS mutation handler callbacks
// WASM is single-threaded, so thread_local is safe
thread_local! {
    static JS_MUTATION_HANDLERS: RefCell<HashMap<String, JsMutationCallbacks>> =
        RefCell::new(HashMap::new());
}

/// JS callbacks for a mutation handler
struct JsMutationCallbacks {
    apply_fn: js_sys::Function,
    conformance: MutationConformance,
}

/// A mutation handler that delegates to a JS callback.
struct JsMutationHandler {
    name: String,
    conformance: MutationConformance,
}

impl JsMutationHandler {
    fn new(name: String, conformance: MutationConformance) -> Self {
        Self { name, conformance }
    }
}

// WASM is single-threaded, so Send+Sync is safe
unsafe impl Send for JsMutationHandler {}
unsafe impl Sync for JsMutationHandler {}

impl ExtensionMutationHandler for JsMutationHandler {
    fn apply(
        &self,
        graph: &mut CoreStaticGraph,
        params: &serde_json::Value,
        _options: &MutatorOptions,
    ) -> Result<(), MutationError> {
        JS_MUTATION_HANDLERS.with(|handlers| {
            let handlers = handlers.borrow();

            if let Some(cbs) = handlers.get(&self.name) {
                // Serialize graph and params to JSON for JS
                let graph_json = serde_json::to_string(graph).map_err(|e| {
                    MutationError::Other(format!("Failed to serialize graph: {}", e))
                })?;
                let params_json = serde_json::to_string(params).map_err(|e| {
                    MutationError::Other(format!("Failed to serialize params: {}", e))
                })?;

                // Convert to JsValue
                let js_graph = js_sys::JSON::parse(&graph_json)
                    .map_err(|_| MutationError::Other("Failed to parse graph JSON".to_string()))?;
                let js_params = js_sys::JSON::parse(&params_json)
                    .map_err(|_| MutationError::Other("Failed to parse params JSON".to_string()))?;

                // Call JS function
                let result = cbs
                    .apply_fn
                    .call2(&JsValue::NULL, &js_graph, &js_params)
                    .map_err(|e| {
                        MutationError::Other(
                            e.as_string()
                                .unwrap_or_else(|| "JS handler error".to_string()),
                        )
                    })?;

                // Parse result back as mutated graph
                let result_json = js_sys::JSON::stringify(&result)
                    .map_err(|_| MutationError::Other("Failed to stringify result".to_string()))?
                    .as_string()
                    .ok_or_else(|| MutationError::Other("Result is not a string".to_string()))?;

                let mutated: CoreStaticGraph = serde_json::from_str(&result_json).map_err(|e| {
                    MutationError::Other(format!("Invalid graph JSON returned: {}", e))
                })?;

                // Replace graph contents
                *graph = mutated;
                Ok(())
            } else {
                Err(MutationError::Other(format!(
                    "No handler registered for: {}",
                    self.name
                )))
            }
        })
    }

    fn conformance(&self) -> MutationConformance {
        self.conformance
    }

    fn description(&self) -> &str {
        "JS extension mutation handler"
    }
}

// =============================================================================
// Basic Mutation API
// =============================================================================

/// Apply mutations to a graph from a JSON string.
///
/// # Arguments
/// * `graph` - The source graph (will be cloned, not modified)
/// * `mutations_json` - JSON string containing a MutationRequest
///
/// # Returns
/// A new StaticGraph with mutations applied
///
/// # Example JSON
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
#[wasm_bindgen(js_name = applyMutationsFromJson)]
pub fn apply_mutations_from_json(
    graph: &StaticGraph,
    mutations_json: &str,
) -> Result<StaticGraph, JsError> {
    let core_graph: &CoreStaticGraph = graph;
    core_apply_mutations(core_graph, mutations_json)
        .map(StaticGraph::from)
        .map_err(|e| JsError::new(&e))
}

/// Generate a deterministic UUID v5 from group and key.
///
/// This matches the behavior of the Rust UUID generation for cross-platform
/// consistency.
///
/// # Arguments
/// * `group_type` - The type of group (e.g., "graph", "node")
/// * `group_id` - Optional ID for the group
/// * `key` - The key to generate a UUID for
///
/// # Returns
/// A UUID string
#[wasm_bindgen(js_name = generateUuidV5)]
pub fn generate_uuid_v5(group_type: &str, group_id: Option<String>, key: &str) -> String {
    core_generate_uuid((group_type, group_id.as_deref()), key)
}

/// Get the JSON schema for mutation types.
///
/// Returns a documentation object describing the structure of each mutation type.
/// Useful for building UI forms or validating mutation payloads.
#[wasm_bindgen(js_name = getMutationSchema)]
pub fn get_mutation_schema() -> JsValue {
    let schema = core_get_schema();
    crate::js_json::to_value(&schema).unwrap_or(JsValue::NULL)
}

// =============================================================================
// Extension Mutation API
// =============================================================================

/// Register an extension mutation handler from JS.
///
/// The handler function should have the signature:
///     function handler(graph: object, params: object): object
///
/// It receives the current graph and mutation params, and should return
/// the modified graph.
///
/// # Arguments
/// * `name` - The mutation name (e.g., "clm.reference_change_collection")
/// * `handler` - JS function to handle the mutation
/// * `conformance` - Conformance level: "AlwaysConformant", "BranchConformant",
///                   "ModelConformant", or "NonConformant"
#[wasm_bindgen(js_name = registerExtensionMutation)]
pub fn register_extension_mutation(
    name: &str,
    handler: js_sys::Function,
    conformance: Option<String>,
) -> Result<(), JsError> {
    let conformance_level = match conformance.as_deref().unwrap_or("AlwaysConformant") {
        "AlwaysConformant" => MutationConformance::AlwaysConformant,
        "BranchConformant" => MutationConformance::BranchConformant,
        "ModelConformant" => MutationConformance::ModelConformant,
        "NonConformant" => MutationConformance::NonConformant,
        other => {
            return Err(JsError::new(&format!(
                "Invalid conformance level: {}",
                other
            )))
        }
    };

    JS_MUTATION_HANDLERS.with(|handlers| {
        handlers.borrow_mut().insert(
            name.to_string(),
            JsMutationCallbacks {
                apply_fn: handler,
                conformance: conformance_level,
            },
        );
    });

    Ok(())
}

/// Check if an extension mutation handler is registered.
#[wasm_bindgen(js_name = hasExtensionMutation)]
pub fn has_extension_mutation(name: &str) -> bool {
    JS_MUTATION_HANDLERS.with(|handlers| handlers.borrow().contains_key(name))
}

/// Unregister an extension mutation handler.
#[wasm_bindgen(js_name = unregisterExtensionMutation)]
pub fn unregister_extension_mutation(name: &str) {
    JS_MUTATION_HANDLERS.with(|handlers| {
        handlers.borrow_mut().remove(name);
    });
}

/// Get the list of registered extension mutation names, sorted (as on NAPI
/// and Python).
#[wasm_bindgen(js_name = getRegisteredExtensionMutations)]
pub fn get_registered_extension_mutations() -> js_sys::Array {
    JS_MUTATION_HANDLERS.with(|handlers| {
        let arr = js_sys::Array::new();
        for name in alizarin_core::sorted_serde::sorted_keys(handlers.borrow().keys()) {
            arr.push(&JsValue::from_str(&name));
        }
        arr
    })
}

/// Build an ExtensionMutationRegistry from all registered JS handlers.
fn build_mutation_registry() -> ExtensionMutationRegistry {
    let mut registry = ExtensionMutationRegistry::new();

    JS_MUTATION_HANDLERS.with(|handlers| {
        let handlers = handlers.borrow();
        for (name, cbs) in handlers.iter() {
            registry.register(
                name.clone(),
                Arc::new(JsMutationHandler::new(name.clone(), cbs.conformance)),
            );
        }
    });

    registry
}

/// Apply mutations with extension support.
///
/// This version uses the global extension mutation registry to handle
/// Extension mutations. Register handlers with `registerExtensionMutation`.
///
/// # Arguments
/// * `graph` - The source graph
/// * `mutations_json` - JSON string containing a MutationRequest
///
/// # Returns
/// A new StaticGraph with mutations applied
#[wasm_bindgen(js_name = applyMutationsWithExtensions)]
pub fn apply_mutations_with_extensions(
    graph: &StaticGraph,
    mutations_json: &str,
) -> Result<StaticGraph, JsError> {
    let core_graph: &CoreStaticGraph = graph;
    let registry = build_mutation_registry();

    core_apply_mutations_with_ext(core_graph, mutations_json, Some(&registry))
        .map(StaticGraph::from)
        .map_err(|e| JsError::new(&e))
}

/// Plan a realignment of `graph` (`requestJson`: `{steps, options}`), with the
/// registered extension mutations, and the term lists its collection steps
/// change (`collectionsJson`: an array of `{id, name, concepts}`): `{graph,
/// collections, transform}`, core's, as on NAPI and Python.
#[wasm_bindgen(js_name = planRealignment)]
pub fn plan_realignment(
    graph: &StaticGraph,
    request_json: &str,
    collections_json: Option<String>,
) -> Result<JsValue, JsError> {
    let core_graph: &CoreStaticGraph = graph;
    let registry = build_mutation_registry();
    let planned = alizarin_core::realign::plan_realignment_json(
        core_graph,
        request_json,
        collections_json.as_deref(),
        None,
        Some(&registry),
    )
    .map_err(|e| JsError::new(&e))?;
    crate::js_json::to_value(&planned).map_err(|e| JsError::new(&e.to_string()))
}

/// Apply a realignment's transform to one resource (JSON), or one layer of
/// it with `contextJson` (a JSON array of the resource's other tiles, read
/// only): `{resource, report}`. Decides nothing. As on NAPI and Python.
#[wasm_bindgen(js_name = applyTileTransform)]
pub fn apply_tile_transform(
    resource_json: &str,
    transform_json: &str,
    context_json: Option<String>,
) -> Result<JsValue, JsError> {
    let done = alizarin_core::realign::apply_tile_transform_from_json(
        resource_json,
        transform_json,
        context_json.as_deref(),
    )
    .map_err(|e| JsError::new(&e))?;
    crate::js_json::to_value(&done).map_err(|e| JsError::new(&e.to_string()))
}

/// The distinct values, by node, a realignment's transform doesn't settle for
/// one resource (JSON): what to decide before applying it. As on NAPI and
/// Python.
#[wasm_bindgen(js_name = undecidedValues)]
pub fn undecided_values(resource_json: &str, transform_json: &str) -> Result<JsValue, JsError> {
    let values = alizarin_core::realign::undecided_values_from_json(resource_json, transform_json)
        .map_err(|e| JsError::new(&e))?;
    crate::js_json::to_value(&values).map_err(|e| JsError::new(&e.to_string()))
}

/// The tiles of a resource (JSON) whose `parenttile_id` names no tile of it:
/// what every read leaves out (reads don't warn). As on NAPI and Python.
#[wasm_bindgen(js_name = orphanedTiles)]
pub fn orphaned_tiles(resource_json: &str) -> Result<JsValue, JsError> {
    let tiles = alizarin_core::json_conversion::orphaned_tiles_from_json(resource_json)
        .map_err(|e| JsError::new(&e))?;
    crate::js_json::to_value(&tiles).map_err(|e| JsError::new(&e.to_string()))
}

/// A proposed `Map` table taking `values` (JSON array, as `undecidedValues`
/// lists them) to concepts of the collection `to` (JSON, `{id, name,
/// concepts}`), by label, in `language`; value ids of `from` by their
/// labels: `{table, unmatched, ambiguous}`. Only a proposal. As on NAPI and
/// Python.
#[wasm_bindgen(js_name = proposeConceptMap)]
pub fn propose_concept_map(
    values_json: &str,
    to_json: &str,
    language: &str,
    from_json: Option<String>,
) -> Result<JsValue, JsError> {
    let proposal = alizarin_core::realign::propose_concept_map_from_json(
        values_json,
        to_json,
        from_json.as_deref(),
        language,
    )
    .map_err(|e| JsError::new(&e))?;
    crate::js_json::to_value(&proposal).map_err(|e| JsError::new(&e.to_string()))
}

/// `planRealignment`, checking classes and properties against
/// `ontologyValidator`, as NAPI's, and Python's `plan_realignment(...,
/// ontology_validator=...)`.
#[wasm_bindgen(js_name = planRealignmentWithOntology)]
pub fn plan_realignment_with_ontology(
    graph: &StaticGraph,
    request_json: &str,
    ontology_validator: &OntologyValidator,
    collections_json: Option<String>,
) -> Result<JsValue, JsError> {
    let core_graph: &CoreStaticGraph = graph;
    let registry = build_mutation_registry();
    let planned = alizarin_core::realign::plan_realignment_json(
        core_graph,
        request_json,
        collections_json.as_deref(),
        Some(ontology_validator.inner.clone()),
        Some(&registry),
    )
    .map_err(|e| JsError::new(&e))?;
    crate::js_json::to_value(&planned).map_err(|e| JsError::new(&e.to_string()))
}

/// `applyMutationsWithExtensions`, checking classes and properties against
/// `ontologyValidator`, as NAPI's, and Python's
/// `apply_mutations_with_extensions(..., ontology_validator=...)`.
#[wasm_bindgen(js_name = applyMutationsWithOntology)]
pub fn apply_mutations_with_ontology(
    graph: &StaticGraph,
    mutations_json: &str,
    ontology_validator: &OntologyValidator,
) -> Result<StaticGraph, JsError> {
    let core_graph: &CoreStaticGraph = graph;
    let registry = build_mutation_registry();
    alizarin_core::apply_mutations_from_json_validated(
        core_graph,
        mutations_json,
        Some(ontology_validator.inner.clone()),
        Some(&registry),
    )
    .map(StaticGraph::from)
    .map_err(|e| JsError::new(&e))
}

/// The id `AddNode` gives a node aliased `alias` in the graph `graphId`:
/// core's, as on NAPI and Python.
#[wasm_bindgen(js_name = addedNodeId)]
pub fn added_node_id(graph_id: &str, alias: &str) -> String {
    alizarin_core::added_node_id(graph_id, alias)
}

/// The id a branch's item gets when the branch is grafted into `hostGraphId`
/// at `attachNodeId` (with `aliasSuffix`, if one was given). `item` is
/// `node`, `nodegroup`, `edge`, `card`, `card_x_node_x_widget`, `constraint`
/// or `connecting_edge`. Core's, as on NAPI and Python.
#[wasm_bindgen(js_name = graftedId)]
pub fn grafted_id(
    host_graph_id: &str,
    item: &str,
    branch_item_id: &str,
    attach_node_id: &str,
    alias_suffix: Option<String>,
) -> Result<String, JsError> {
    let item = alizarin_core::GraftedItem::from_name(item).map_err(|e| JsError::new(&e))?;
    Ok(alizarin_core::grafted_id(
        host_graph_id,
        item,
        branch_item_id,
        attach_node_id,
        alias_suffix.as_deref(),
    ))
}

/// What the node `node` (an alias or an id) in `graph` is, apart from its
/// name: core's `NodeDefinition`, or null. As on NAPI and Python.
#[wasm_bindgen(js_name = nodeDefinition)]
pub fn node_definition(graph: &StaticGraph, node: &str) -> Result<JsValue, JsError> {
    let core_graph: &CoreStaticGraph = graph;
    let definition = alizarin_core::NodeDefinition::of(core_graph, node);
    crate::js_json::to_value(&definition).map_err(|e| JsError::new(&e.to_string()))
}

/// The stable fingerprint of a node definition (JSON, as `nodeDefinition`
/// gives it). As on NAPI and Python.
#[wasm_bindgen(js_name = nodeDefinitionFingerprint)]
pub fn node_definition_fingerprint(definition_json: &str) -> Result<String, JsError> {
    alizarin_core::NodeDefinition::fingerprint_from_json(definition_json)
        .map_err(|e| JsError::new(&e))
}

/// Apply mutations that may create a new graph.
///
/// If `graph` is null/undefined, the first mutation must be CreateGraph which
/// creates a new graph from scratch. Remaining mutations are applied to the new graph.
///
/// If `graph` is provided, the first mutation must NOT be CreateGraph,
/// and all mutations are applied to the existing graph.
///
/// # Arguments
/// * `mutations_json` - JSON string containing a MutationRequest
/// * `graph` - Optional existing graph
///
/// # Returns
/// The resulting graph
#[wasm_bindgen(js_name = applyMutationsCreate)]
pub fn apply_mutations_create(
    mutations_json: &str,
    graph: Option<StaticGraph>,
) -> Result<StaticGraph, JsError> {
    let existing_graph = graph.map(|g| {
        let core: &CoreStaticGraph = &g;
        core.clone()
    });

    core_apply_mutations_create(mutations_json, existing_graph.as_ref())
        .map(StaticGraph::from)
        .map_err(|e| JsError::new(&e))
}

/// Build options from JS: core's `{autocreate_card, autocreate_widget,
/// skip_publication, published_time}`, each optional (undefined: defaults).
fn build_options(options: JsValue) -> Result<MutatorOptions, JsError> {
    let json: serde_json::Value = if options.is_undefined() || options.is_null() {
        serde_json::json!({})
    } else {
        crate::js_json::from_value(options)
            .map_err(|e| JsError::new(&format!("Invalid build options: {e}")))?
    };
    serde_json::from_value::<MutationRequestOptions>(json)
        .map(Into::into)
        .map_err(|e| JsError::new(&format!("Invalid build options: {e}")))
}

/// Build or mutate a graph from CSV instructions (`action`, `subject`,
/// `object`, `params.*`; the first row `create_model`, `create_branch` or
/// `load_graph`), unknown actions going to the registered extension
/// mutations: core's, as NAPI's and Python's `buildGraphFromCsv`.
#[wasm_bindgen(js_name = buildGraphFromCsv)]
pub fn build_graph_from_csv(csv_text: &str, options: JsValue) -> Result<StaticGraph, JsError> {
    let registry = build_mutation_registry();
    build_graph_from_instructions_csv_with_extensions(
        csv_text,
        build_options(options)?,
        Some(&registry),
    )
    .map(StaticGraph::from)
    .map_err(|e| JsError::new(&e))
}

/// `buildGraphFromCsv`, validating the graph's classes and properties against
/// `ontologyValidator`, as Python's `build_graph_from_csv(...,
/// ontology_validator=...)` (a separate function, as wasm-bindgen can't take
/// an optional object).
#[wasm_bindgen(js_name = buildGraphFromCsvWithOntology)]
pub fn build_graph_from_csv_with_ontology(
    csv_text: &str,
    options: JsValue,
    ontology_validator: &OntologyValidator,
) -> Result<StaticGraph, JsError> {
    let registry = build_mutation_registry();
    let options = MutatorOptions {
        ontology_validator: Some(ontology_validator.inner.clone()),
        ..build_options(options)?
    };
    build_graph_from_instructions_csv_with_extensions(csv_text, options, Some(&registry))
        .map(StaticGraph::from)
        .map_err(|e| JsError::new(&e))
}

/// Core's ontology validator, from RDFS/XML texts (the base ontology first,
/// extensions after), as NAPI's and Python's `OntologyValidator`.
#[wasm_bindgen]
pub struct OntologyValidator {
    /// Shared with each build it's given to, not copied
    inner: std::sync::Arc<alizarin_core::OntologyValidator>,
}

#[wasm_bindgen]
impl OntologyValidator {
    #[wasm_bindgen(constructor)]
    pub fn new(rdfs_xml: Vec<String>) -> Result<OntologyValidator, JsError> {
        let texts: Vec<&str> = rdfs_xml.iter().map(String::as_str).collect();
        alizarin_core::OntologyValidator::from_rdfs_xml(&texts)
            .map(|inner| OntologyValidator {
                inner: std::sync::Arc::new(inner),
            })
            .map_err(|e| JsError::new(&e.to_string()))
    }

    /// Whether a class URI is in the ontology.
    #[wasm_bindgen(js_name = isValidClass)]
    pub fn is_valid_class(&self, class_uri: &str) -> bool {
        self.inner.is_valid_class(class_uri)
    }

    /// Throws if `property` isn't valid from `domainClass` to `rangeClass`.
    #[wasm_bindgen(js_name = validateEdge)]
    pub fn validate_edge(
        &self,
        domain_class: &str,
        property: &str,
        range_class: &str,
    ) -> Result<(), JsError> {
        self.inner
            .validate_edge(domain_class, property, range_class)
            .map_err(|e| JsError::new(&e.to_string()))
    }

    /// The number of known classes.
    #[wasm_bindgen(getter = classCount)]
    pub fn class_count(&self) -> usize {
        self.inner.class_count()
    }
}

/// Build a graph from JSON instructions, `{instructions, options}`: core's,
/// as NAPI's and Python's `buildGraphFromInstructions`.
#[wasm_bindgen(js_name = buildGraphFromInstructions)]
pub fn build_graph_from_instructions(instructions_json: &str) -> Result<StaticGraph, JsError> {
    build_graph_from_instructions_json(instructions_json)
        .map(StaticGraph::from)
        .map_err(|e| JsError::new(&e))
}

/// Build a graph and collections from the 3-CSV model format.
///
/// Parses graph.csv, nodes.csv, and collections.csv, validates them,
/// and builds the graph via the standard mutation pipeline.
///
/// # Arguments
/// * `graph_csv` - Contents of graph.csv
/// * `nodes_csv` - Contents of nodes.csv
/// * `collections_csv` - Contents of collections.csv (optional, pass null/undefined if none)
/// * `rdm_namespace` - RDM namespace string (UUID or URL) for deterministic ID generation
/// * `autocreate_card` / `autocreate_widget` - Whether to create cards for
///   nodegroups and widgets for nodes (default true each), as Python's
///
/// # Returns
/// JSON string containing `{ "graph": <graph>, "collections": [<collection>, ...], "diagnostics": [...] }`
#[wasm_bindgen(js_name = buildGraphFromModelCsvs)]
pub fn build_graph_from_model_csvs(
    graph_csv: &str,
    nodes_csv: &str,
    collections_csv: Option<String>,
    rdm_namespace: &str,
    autocreate_card: Option<bool>,
    autocreate_widget: Option<bool>,
) -> Result<JsValue, JsError> {
    use alizarin_core::csv_model_loader;

    let result = csv_model_loader::build_graph_from_model_csvs(
        graph_csv,
        nodes_csv,
        collections_csv.as_deref(),
        rdm_namespace,
        MutatorOptions {
            autocreate_card: autocreate_card.unwrap_or(true),
            autocreate_widget: autocreate_widget.unwrap_or(true),
            ..MutatorOptions::default()
        },
    );

    match result {
        // Core's serialisation (plain objects, sorted keys), as NAPI's.
        Ok(built) => crate::js_json::to_value(&alizarin_core::GraphFromCsvs::from(built))
            .map_err(|e| JsError::new(&format!("Serialization error: {}", e))),
        Err(e) => Err(JsError::new(&format!("{}", e))),
    }
}

/// Validate 3-CSV model files without building.
///
/// Returns diagnostics as a JSON array of `{ level, file, line, message }`.
#[wasm_bindgen(js_name = validateModelCsvs)]
pub fn validate_model_csvs(
    graph_csv: &str,
    nodes_csv: &str,
    collections_csv: Option<String>,
) -> Result<JsValue, JsError> {
    use alizarin_core::csv_model_loader;

    let diagnostics = csv_model_loader::validate_model_csvs_from_strings(
        graph_csv,
        nodes_csv,
        collections_csv.as_deref(),
    );

    crate::js_json::to_value(&diagnostics)
        .map_err(|e| JsError::new(&format!("Serialization error: {}", e)))
}

/// Build resource instances from a business data CSV.
///
/// Resolves node aliases to UUIDs from the graph, concept labels to UUIDs
/// from the collections. Generates deterministic UUIDs for resources and tiles.
///
/// # Arguments
/// * `csv_data` - The CSV string with ResourceID as first column, node aliases as remaining columns
/// * `graph_json` - JSON string of the built StaticGraph (from buildGraphFromModelCsvs)
/// * `collections_json` - JSON string of the built collections array (from buildGraphFromModelCsvs)
/// * `default_language` - Default language code (optional, defaults to "en")
/// * `strict_concepts` - Whether to error on unresolved concept labels (optional, defaults to true)
/// * `uuid_namespace` - Layer namespace (a UUID): given, multi-valued tile ids are derived
///   and reproducible, and each layer must use its own; omitted, they are random
///
/// # Returns
/// JSON object: `{ "business_data": { "resources": [...] }, "warnings": [...] }`
#[wasm_bindgen(js_name = buildResourcesFromBusinessCsv)]
pub fn build_resources_from_business_csv(
    csv_data: &str,
    graph_json: &str,
    collections_json: &str,
    default_language: Option<String>,
    strict_concepts: Option<bool>,
    uuid_namespace: Option<String>,
) -> Result<JsValue, JsError> {
    use alizarin_core::csv_business_data_loader;

    let options = csv_business_data_loader::BusinessDataCsvOptions {
        default_language: default_language.unwrap_or_else(|| "en".to_string()),
        strict_concepts: strict_concepts.unwrap_or(true),
        uuid_namespace,
    };
    // Core's, as NAPI and Python: extension types through the registry.
    let registry = crate::extension_registry::build_extension_registry();
    let wrapped = csv_business_data_loader::business_data_from_csv_json(
        csv_data,
        graph_json,
        collections_json,
        options,
        Some(&registry),
    )
    .map_err(|e| JsError::new(&e))?;
    crate::js_json::to_value(&wrapped).map_err(|e| JsError::new(&e.to_string()))
}
