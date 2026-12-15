//! Static types as core reads them from JSON, for the bindings that hand them
//! back as plain data: NAPI's `createStatic*` (WASM's are classes over the
//! same structs) and Python's `to_dict`.

use crate::graph::{
    StaticCard, StaticCardsXNodesXWidgets, StaticConstraint, StaticEdge, StaticFunctionsXGraphs,
    StaticGraph, StaticGraphMeta, StaticNode, StaticNodegroup, StaticPublication, StaticResource,
    StaticResourceDescriptors, StaticResourceMetadata, StaticResourceReference,
    StaticResourceSummary, StaticTile,
};
use serde::de::DeserializeOwned;
use serde::Serialize;
use serde_json::Value;

fn via<T: DeserializeOwned + Serialize>(json: Value) -> Result<Value, String> {
    let typed: T = serde_json::from_value(json).map_err(|e| e.to_string())?;
    serde_json::to_value(&typed).map_err(|e| e.to_string())
}

/// Parse `json` as the static type `kind` (`"node"`, `"resource"`, ...) and
/// serialise it back: core's reading of it, with defaults filled, aliases
/// resolved and empty fields as core writes them.
pub fn canonical_static(kind: &str, json: Value) -> Result<Value, String> {
    match kind {
        "node" => via::<StaticNode>(json),
        "nodegroup" => via::<StaticNodegroup>(json),
        "edge" => via::<StaticEdge>(json),
        "card" => via::<StaticCard>(json),
        "constraint" => via::<StaticConstraint>(json),
        "cards_x_nodes_x_widgets" => via::<StaticCardsXNodesXWidgets>(json),
        "functions_x_graphs" => via::<StaticFunctionsXGraphs>(json),
        "publication" => via::<StaticPublication>(json),
        "graph_meta" => via::<StaticGraphMeta>(json),
        "tile" => via::<StaticTile>(json),
        "resource" => via::<StaticResource>(json),
        "resource_descriptors" => via::<StaticResourceDescriptors>(json),
        "resource_summary" => via::<StaticResourceSummary>(json),
        "resource_metadata" => via::<StaticResourceMetadata>(json),
        "resource_reference" => via::<StaticResourceReference>(json),
        "graph" => via::<StaticGraph>(json),
        other => Err(format!("unknown static type: {other}")),
    }
    .map_err(|e| format!("{kind}: {e}"))
}

/// A resource built from input, as every binding's constructor builds one:
/// parsed, with `tiles_loaded` settled ([`StaticResource::infer_tiles_loaded`]).
pub fn construct_static_resource(json: Value) -> Result<StaticResource, String> {
    let mut resource: StaticResource =
        serde_json::from_value(json).map_err(|e| format!("resource: {e}"))?;
    resource.infer_tiles_loaded();
    Ok(resource)
}

/// The static type `kind` built from input: [`canonical_static`], except that
/// a resource is [`construct_static_resource`]'s.
pub fn construct_static(kind: &str, json: Value) -> Result<Value, String> {
    if kind == "resource" {
        serde_json::to_value(construct_static_resource(json)?).map_err(|e| e.to_string())
    } else {
        canonical_static(kind, json)
    }
}

/// The summaries of a business data file's resources, without reading their
/// tiles: each `resourceinstance`'s fields, absent ones empty, a nameless one
/// `<Unnamed>`, and the resource's `metadata`. (WASM's
/// `StaticResourceSummary.summariesFromBusinessDataJsonString`, moved here.)
pub fn summaries_from_business_data_json(json: &str) -> Result<Vec<StaticResourceSummary>, String> {
    let value: Value = serde_json::from_str(json)
        .map_err(|e| format!("Failed to parse business_data JSON: {e}"))?;
    let resources = value
        .get("business_data")
        .and_then(|bd| bd.get("resources"))
        .and_then(|r| r.as_array())
        .ok_or_else(|| "Invalid business_data structure".to_string())?;
    resources
        .iter()
        .map(|resource| {
            let ri = resource
                .get("resourceinstance")
                .ok_or_else(|| "Missing resourceinstance".to_string())?;
            let text = |key: &str| ri.get(key).and_then(|v| v.as_str()).map(str::to_string);
            let mut summary = StaticResourceSummary {
                resourceinstanceid: text("resourceinstanceid").unwrap_or_default(),
                graph_id: text("graph_id").unwrap_or_default(),
                name: text("name").unwrap_or_default(),
                descriptors: ri
                    .get("descriptors")
                    .and_then(|v| serde_json::from_value(v.clone()).ok()),
                metadata: resource
                    .get("metadata")
                    .and_then(|v| serde_json::from_value(v.clone()).ok())
                    .unwrap_or_default(),
                createdtime: text("createdtime"),
                lastmodified: text("lastmodified"),
                publication_id: text("publication_id"),
                principaluser_id: ri
                    .get("principaluser_id")
                    .and_then(|v| v.as_i64())
                    .map(|n| n as i32),
                legacyid: text("legacyid"),
                graph_publication_id: text("graph_publication_id"),
                resource_instance_lifecycle_state_id: ri
                    .get("resource_instance_lifecycle_state_id")
                    .or_else(|| ri.get("resource_instance_lifecycle_state"))
                    .and_then(|v| v.as_str())
                    .map(str::to_string),
                lifecycle_state_conflict: ri
                    .get("lifecycle_state_conflict")
                    .and_then(|v| serde_json::from_value(v.clone()).ok())
                    .unwrap_or_default(),
            };
            if summary.name.is_empty() {
                summary.name = "<Unnamed>".to_string();
            }
            Ok(summary)
        })
        .collect()
}

/// The resources of a business data file, as core's one reader of them
/// ([`crate::parse_business_data_bytes`]) gives them.
pub fn resources_from_business_data_json(json: &str) -> Result<Vec<StaticResource>, String> {
    crate::parse_business_data_bytes(json.as_bytes())
        .map_err(|e| format!("Failed to parse business_data JSON: {e}"))
}
