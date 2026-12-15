//! NAPI bindings for node and graft identity (`addedNodeId`, `graftedId`,
//! `nodeDefinition`, `nodeDefinitionFingerprint`) and the ontology-validated
//! forms of applying mutations and planning a realignment, mirroring WASM's
//! (`alizarin-wasm/src/graph_mutator_wasm.rs`) and Python's. All logic is core's.

use napi::bindgen_prelude::*;
use napi_derive::napi;

use crate::{NapiStaticGraph, OntologyValidator};

/// `planRealignment`, checking classes and properties against
/// `ontologyValidator`, as WASM's, and Python's `plan_realignment(...,
/// ontology_validator=...)`.
#[napi(js_name = "planRealignmentWithOntology")]
pub fn plan_realignment_with_ontology(
    graph: &NapiStaticGraph,
    request_json: String,
    ontology_validator: &OntologyValidator,
    collections_json: Option<String>,
) -> Result<crate::js::Value> {
    alizarin_core::mutation_abi::with_extension_mutations(|registry| {
        alizarin_core::realign::plan_realignment_json(
            &graph.inner,
            &request_json,
            collections_json.as_deref(),
            Some(ontology_validator.inner.clone()),
            Some(registry),
        )
    })
    .and_then(|planned| planned)
    .and_then(|planned| serde_json::to_value(planned).map_err(|e| e.to_string()))
    .map_err(napi::Error::from_reason)
    .map(crate::js::Value)
}

/// `applyMutationsWithExtensions`, checking classes and properties against
/// `ontologyValidator`, as WASM's, and Python's
/// `apply_mutations_with_extensions(..., ontology_validator=...)`.
#[napi(js_name = "applyMutationsWithOntology")]
pub fn apply_mutations_with_ontology(
    graph: &NapiStaticGraph,
    mutations_json: String,
    ontology_validator: &OntologyValidator,
) -> Result<NapiStaticGraph> {
    alizarin_core::mutation_abi::apply_mutations_validated_with_registered_extensions(
        &graph.inner,
        &mutations_json,
        Some(ontology_validator.inner.clone()),
    )
    .map(|inner| NapiStaticGraph { inner })
    .map_err(napi::Error::from_reason)
}

/// The id `AddNode` gives a node aliased `alias` in the graph `graphId`:
/// core's, as on WASM and Python.
#[napi(js_name = "addedNodeId")]
pub fn added_node_id(graph_id: String, alias: String) -> String {
    alizarin_core::added_node_id(&graph_id, &alias)
}

/// The id a branch's item gets when the branch is grafted into `hostGraphId`
/// at `attachNodeId` (with `aliasSuffix`, if one was given). `item` is
/// `node`, `nodegroup`, `edge`, `card`, `card_x_node_x_widget`, `constraint`
/// or `connecting_edge`. Core's, as on WASM and Python.
#[napi(js_name = "graftedId")]
pub fn grafted_id(
    host_graph_id: String,
    item: String,
    branch_item_id: String,
    attach_node_id: String,
    alias_suffix: Option<String>,
) -> Result<String> {
    let item = alizarin_core::GraftedItem::from_name(&item).map_err(napi::Error::from_reason)?;
    Ok(alizarin_core::grafted_id(
        &host_graph_id,
        item,
        &branch_item_id,
        &attach_node_id,
        alias_suffix.as_deref(),
    ))
}

/// What the node `node` (an alias or an id) in `graph` is, apart from its
/// name: core's `NodeDefinition`, or null. As on WASM and Python.
#[napi(js_name = "nodeDefinition")]
pub fn node_definition(graph: &NapiStaticGraph, node: String) -> Result<crate::js::Value> {
    serde_json::to_value(alizarin_core::NodeDefinition::of(&graph.inner, &node))
        .map_err(|e| napi::Error::from_reason(e.to_string()))
        .map(crate::js::Value)
}

/// The stable fingerprint of a node definition (JSON, as `nodeDefinition`
/// gives it). As on WASM and Python.
#[napi(js_name = "nodeDefinitionFingerprint")]
pub fn node_definition_fingerprint(definition_json: String) -> Result<String> {
    alizarin_core::NodeDefinition::fingerprint_from_json(&definition_json)
        .map_err(napi::Error::from_reason)
}
