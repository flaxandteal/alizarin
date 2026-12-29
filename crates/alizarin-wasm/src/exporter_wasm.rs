//! WASM bindings for PrebuildExporter.
//!
//! Returns export data as JavaScript objects. The caller is responsible
//! for writing to whatever storage is appropriate (IndexedDB, download, etc).

use wasm_bindgen::prelude::*;

/// Core's export output as JS: `{relativePath, content}` files.
fn to_js<T: serde::Serialize>(value: &T) -> Result<JsValue, JsError> {
    crate::js_json::to_value(value).map_err(|e| JsError::new(&e.to_string()))
}

/// Export registered graphs as data (no filesystem).
///
/// Returns an array of `{relativePath, content}` objects.
#[wasm_bindgen(js_name = exportGraphs)]
pub fn export_graphs(graph_ids: Vec<String>) -> Result<JsValue, JsError> {
    to_js(&alizarin_core::export_graphs(&graph_ids).map_err(|e| JsError::new(&e.to_string()))?)
}

/// Export all registered graphs as data.
///
/// Returns an array of `{relativePath, content}` objects.
#[wasm_bindgen(js_name = exportAllGraphs)]
pub fn export_all_graphs() -> Result<JsValue, JsError> {
    to_js(&alizarin_core::export_all_graphs().map_err(|e| JsError::new(&e.to_string()))?)
}

/// Build complete prebuild export data (no RDM from WASM): core's
/// `{graphFiles, referenceDataFiles, businessDataFiles}`, each a list of
/// `{relativePath, content}`, as NAPI's `buildExportData`. `graphIds`
/// limits it to those graphs (all registered ones without).
#[wasm_bindgen(js_name = buildPrebuildExport)]
pub fn build_prebuild_export(
    base_uri: &str,
    graph_ids: Option<Vec<String>>,
) -> Result<JsValue, JsError> {
    let data = alizarin_core::build_prebuild_export(graph_ids.as_deref(), None, base_uri)
        .map_err(|e| JsError::new(&e.to_string()))?;
    to_js(&data)
}

/// Get IDs of all registered graphs.
#[wasm_bindgen(js_name = getRegisteredGraphIds)]
pub fn get_registered_graph_ids() -> Vec<String> {
    alizarin_core::get_registered_graph_ids()
}

// The graph registry: core's, as NAPI's and Python's.

/// Parse a graph (the graph, or `{graph: [graph]}`) and register it: its id.
#[wasm_bindgen(js_name = registerGraph)]
pub fn register_graph(graph_json: &str) -> Result<String, JsError> {
    alizarin_core::register_graph_from_json(graph_json).map_err(|e| JsError::new(&e))
}

/// Parse a base graph and a JSON array of overlay graphs (lowest first) and
/// register them as one layered graph under the base's id, replacing what was
/// registered there: the base's id. Strict unless `strict` is false: then a
/// node its layers configure differently, whose datatype has no merge, keeps
/// the topmost layer's config, as `layeredGraphWarnings` reports.
#[wasm_bindgen(js_name = registerLayeredGraph)]
pub fn register_layered_graph(
    base_json: &str,
    overlays_json: &str,
    strict: Option<bool>,
) -> Result<String, JsError> {
    alizarin_core::register_layered_graph_from_json(
        base_json,
        overlays_json,
        strict.unwrap_or(true),
    )
    .map_err(|e| JsError::new(&e))
}

/// What composing a registered graph's layers set aside (an overlay's
/// lifecycle, a node's config kept from the topmost layer): none for a plain
/// graph.
#[wasm_bindgen(js_name = layeredGraphWarnings)]
pub fn layered_graph_warnings(graph_id: &str) -> Result<Vec<String>, JsError> {
    alizarin_core::layered_graph_warnings(graph_id).map_err(|e| JsError::new(&e))
}

/// A registered graph's metadata (a layered graph's base's, with the merged
/// counts), for a model's WKRM.
#[wasm_bindgen(js_name = getGraphMeta)]
pub fn get_graph_meta(graph_id: &str) -> Result<JsValue, JsError> {
    to_js(&alizarin_core::registered_graph_meta(graph_id).map_err(|e| JsError::new(&e))?)
}

/// A registered graph as pretty JSON, its keys sorted.
#[wasm_bindgen(js_name = getGraphJson)]
pub fn get_graph_json(graph_id: &str) -> Result<String, JsError> {
    alizarin_core::registered_graph_json(graph_id).map_err(|e| JsError::new(&e))
}

/// A registered graph's schema: its node aliases and structure.
#[wasm_bindgen(js_name = getGraphSchema)]
pub fn get_graph_schema(graph_id: &str) -> Result<JsValue, JsError> {
    to_js(&alizarin_core::registered_graph_schema(graph_id).map_err(|e| JsError::new(&e))?)
}

/// Override a registered graph's descriptor template (`slug`, `name`,
/// `description`, `map_popup`), `<Node Name>` placeholders and all, in place:
/// a migration's change is the `SetDescriptorTemplate` mutation.
#[wasm_bindgen(js_name = overrideDescriptorTemplate)]
pub fn override_descriptor_template(
    graph_id: &str,
    descriptor_type: &str,
    string_template: &str,
) -> Result<(), JsError> {
    alizarin_core::override_registered_graph_descriptor_template(
        graph_id,
        descriptor_type,
        string_template,
    )
    .map_err(|e| JsError::new(&e))
}
