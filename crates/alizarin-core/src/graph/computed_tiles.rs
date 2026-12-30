//! Computed tile layer support: JIT tile generation via `functions_x_graphs`.

use std::collections::BTreeMap;

use super::descriptors::COMPUTE_TILES_FUNCTION_ID;
use super::graph_lookup::GraphLookup;
#[cfg(test)]
use super::static_graph::StaticGraph;

/// Defined in the extension API, so an extension's derive provider needs no
/// core to read its declaration.
pub use alizarin_extension_api::{DeriveConfig, DeriveMode, ResolvedNode};

/// A declaration's nodegroup, `name`: a nodegroup id, or a node's alias for
/// that node's nodegroup, so a declaration written before the graph has ids
/// (a mutation, a model CSV) can name it.
fn resolve_nodegroup(name: &str, graph: &dyn GraphLookup) -> String {
    graph
        .get_node_by_alias(name)
        .and_then(|node| node.nodegroup_id.clone())
        .unwrap_or_else(|| name.to_string())
}

/// `config` with its [`nodes`](DeriveConfig::nodes) resolved against `graph`,
/// by alias or else by node id: an error naming the first that isn't there.
/// Its `nodegroup` and `sources` may name a node's alias for its nodegroup.
pub fn resolve_derive_nodes(
    config: &DeriveConfig,
    graph: &dyn GraphLookup,
) -> Result<DeriveConfig, String> {
    let mut resolved = BTreeMap::new();
    for (role, name) in &config.nodes {
        let node = graph
            .get_node_by_alias(name)
            .or_else(|| graph.get_node_by_id(name))
            .ok_or_else(|| {
                format!(
                    "derive function {}: role '{role}' names node '{name}', which the \
                     graph doesn't have",
                    config.provider
                )
            })?;
        resolved.insert(
            role.clone(),
            ResolvedNode {
                nodeid: node.nodeid.clone(),
                nodegroup_id: node.nodegroup_id.clone(),
                datatype: node.datatype.clone(),
                alias: node.alias.clone(),
            },
        );
    }
    // Sources once each, in order: layers' declarations unioned may name one
    // nodegroup by alias and by id.
    let mut sources: Vec<String> = Vec::new();
    for source in &config.sources {
        let source = resolve_nodegroup(source, graph);
        if !sources.contains(&source) {
            sources.push(source);
        }
    }
    Ok(DeriveConfig {
        resolved,
        nodegroup: resolve_nodegroup(&config.nodegroup, graph),
        sources,
        ..config.clone()
    })
}

/// A declaration's JSON `config` as `graph` reads it. A `sources` entry
/// `{"under": "<alias>"}` is the nodegroups of that node and of every node
/// under it, at any depth, less the nodegroup the declaration fills. It's
/// expanded against the graph as registered, a layered graph composed, so a
/// layer's field under the node is a source with nothing restated.
pub fn parse_derive_config(
    config: &serde_json::Value,
    graph: &dyn GraphLookup,
) -> Result<DeriveConfig, String> {
    use serde_json::Value;
    let mut config = config.clone();
    let target = config
        .get("nodegroup")
        .and_then(Value::as_str)
        .map(|name| resolve_nodegroup(name, graph));
    if let Some(sources) = config.get_mut("sources").and_then(Value::as_array_mut) {
        let mut expanded = Vec::new();
        for source in sources.drain(..) {
            let Some(name) = source.get("under").and_then(Value::as_str) else {
                expanded.push(source);
                continue;
            };
            let node = graph
                .get_node_by_alias(name)
                .or_else(|| graph.get_node_by_id(name))
                .ok_or_else(|| {
                    format!("derive function: source {{\"under\": \"{name}\"}} names no node of the graph")
                })?;
            let mut stack = vec![node];
            while let Some(node) = stack.pop() {
                if let Some(nodegroup) = &node.nodegroup_id {
                    if Some(nodegroup) != target.as_ref() {
                        expanded.push(Value::String(nodegroup.clone()));
                    }
                }
                stack.extend(graph.get_children(&node.nodeid));
            }
        }
        *sources = expanded;
    }
    let parsed: DeriveConfig = serde_json::from_value(config).map_err(|e| e.to_string())?;
    check_transient_target(&parsed, target.as_deref().unwrap_or_default(), graph)?;
    Ok(parsed)
}

/// An error if a declaration fills a transient node's nodegroup (see
/// `StaticNode::is_transient`) in any mode but `on_render`, which would keep
/// or expose a display artifact as data.
pub fn check_transient_target(
    config: &DeriveConfig,
    nodegroup: &str,
    graph: &dyn GraphLookup,
) -> Result<(), String> {
    if config.mode == DeriveMode::OnRender {
        return Ok(());
    }
    match graph
        .get_nodes_in_nodegroup(nodegroup)
        .into_iter()
        .find(|node| node.is_transient())
    {
        Some(node) => Err(format!(
            "derive function {}: it fills transient node {}, so it must be on_render",
            config.provider,
            node.display_alias()
        )),
        None => Ok(()),
    }
}

/// The Derive declarations (compute-tiles functions) of every
/// `functions_x_graphs` entry visible through the lookup, with their [`nodes`]
/// (DeriveConfig::nodes) resolved. For a [`LayeredGraph`] this includes
/// an overlay (computed layer) whose fxg the base graph does not carry. A
/// declaration that doesn't parse, or names a node the graph lacks, is left out
/// (the stored-mode reader, `stored_derive_functions`, errors instead).
pub fn derive_functions(graph: &dyn GraphLookup) -> Vec<DeriveConfig> {
    graph
        .functions_x_graphs()
        .into_iter()
        .filter(|f| f.function_id == COMPUTE_TILES_FUNCTION_ID)
        .filter_map(|f| parse_derive_config(&f.config, graph).ok())
        .filter_map(|config| resolve_derive_nodes(&config, graph).ok())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_graph(functions_x_graphs: Vec<serde_json::Value>) -> StaticGraph {
        let json = serde_json::json!({
            "graphid": "test-graph",
            "name": {"en": "Test"},
            "root": {"nodeid": "root", "name": "Root", "datatype": "semantic", "graph_id": "test-graph"},
            "nodes": [
                {"nodeid": "root", "name": "Root", "datatype": "semantic", "graph_id": "test-graph"},
            ],
            "edges": [],
            "nodegroups": [],
            "cards": [],
            "cards_x_nodes_x_widgets": [],
            "functions_x_graphs": functions_x_graphs,
        });
        serde_json::from_value(json).expect("test graph should deserialize")
    }

    fn compute_fxg() -> serde_json::Value {
        serde_json::json!({
            "id": "fxg-001",
            "function_id": COMPUTE_TILES_FUNCTION_ID,
            "graph_id": "test-graph",
            "config": {
                "provider": "test",
                "nodegroup": "forms",
                "member_of": "test-layer",
                "cache": true,
            }
        })
    }

    #[test]
    fn extract_derive_functions() {
        let graph = test_graph(vec![compute_fxg()]);
        let funcs = derive_functions(&graph);
        assert_eq!(funcs.len(), 1);
        assert_eq!(funcs[0].provider, "test");
        assert_eq!(funcs[0].nodegroup, "forms");
        assert_eq!(funcs[0].member_of, "test-layer");
        assert!(funcs[0].cache);
    }

    #[test]
    fn skips_non_compute_functions() {
        let graph = test_graph(vec![serde_json::json!({
            "id": "fxg-desc",
            "function_id": "60000000-0000-0000-0000-000000000001",
            "graph_id": "test-graph",
            "config": { "descriptor_types": {} }
        })]);
        assert!(derive_functions(&graph).is_empty());
    }

    #[test]
    fn skips_bad_config() {
        let graph = test_graph(vec![serde_json::json!({
            "id": "fxg-bad",
            "function_id": COMPUTE_TILES_FUNCTION_ID,
            "graph_id": "test-graph",
            "config": { "not_a_valid_config": true }
        })]);
        assert!(derive_functions(&graph).is_empty());
    }
}
