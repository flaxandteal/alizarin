//! A graph built from mutations makes a Derive declaration per nodegroup it
//! fills, naming nodegroups by node alias, as a mutation written before the
//! graph has ids must: `add_function` stores them as ids, and a declaration
//! written by alias reads as one written by id.

use alizarin_core::graph_mutator::{
    build_graph_from_instructions, GraphInstruction, MutatorOptions,
};
use alizarin_core::{derive_functions, StaticGraph, COMPUTE_TILES_FUNCTION_ID};
use serde_json::{json, Value};

fn node(parent: &str, alias: &str, collector: bool) -> GraphInstruction {
    let mut instr = GraphInstruction::new("add_node", parent, alias)
        .with_str("datatype", "string")
        .with_str("cardinality", "1")
        .with_str("ontology_class", "http://example.org/Text")
        .with_str("parent_property", "http://example.org/has_text");
    if collector {
        instr = instr.with_param("options", json!({"is_collector": true}));
    }
    instr
}

fn declaration(source: &str, rendered: &str) -> GraphInstruction {
    GraphInstruction::new("add_function", COMPUTE_TILES_FUNCTION_ID, "").with_param(
        "config",
        json!({
            "provider": "echo", "mode": "on_render",
            "nodegroup": rendered, "sources": [source, source],
            "nodes": {"source": source, "rendered": rendered}
        }),
    )
}

fn build(extra: Vec<GraphInstruction>) -> Result<StaticGraph, String> {
    let mut instructions = vec![
        GraphInstruction::new("create_model", "letter", "")
            .with_str("name", "Letter")
            .with_str("ontology_class", "http://example.org/Letter"),
        node("letter", "body", true),
        node("body", "body_rendered", true),
        node("letter", "note", true),
        node("note", "note_rendered", true),
    ];
    instructions.extend(extra);
    build_graph_from_instructions(instructions, MutatorOptions::default())
}

fn nodegroup(graph: &StaticGraph, alias: &str) -> String {
    graph
        .nodes
        .iter()
        .find(|n| n.alias.as_deref() == Some(alias))
        .and_then(|n| n.nodegroup_id.clone())
        .unwrap()
}

#[test]
fn a_graph_declares_a_derive_function_per_nodegroup_by_alias() {
    let graph = build(vec![
        declaration("body", "body_rendered"),
        declaration("note", "note_rendered"),
    ])
    .unwrap();
    let declared: Vec<&Value> = graph
        .functions_x_graphs
        .iter()
        .flatten()
        .map(|f| &f.config)
        .collect();
    assert_eq!(declared.len(), 2);
    // Stored as ids, the sources once each.
    assert_eq!(declared[0]["nodegroup"], nodegroup(&graph, "body_rendered"));
    assert_eq!(declared[0]["sources"], json!([nodegroup(&graph, "body")]));
    assert_eq!(declared[1]["nodegroup"], nodegroup(&graph, "note_rendered"));
    let ids: Vec<&str> = graph
        .functions_x_graphs
        .iter()
        .flatten()
        .map(|f| f.id.as_str())
        .collect();
    assert_ne!(ids[0], ids[1]);

    // Read back, each fills its own nodegroup.
    let read = derive_functions(&graph);
    assert_eq!(read.len(), 2);
    assert_eq!(read[1].sources, [nodegroup(&graph, "note")]);

    // A second declaration for one nodegroup is refused, as is a name the
    // graph lacks.
    let twice = build(vec![
        declaration("body", "body_rendered"),
        declaration("note", "body_rendered"),
    ])
    .unwrap_err();
    assert!(twice.contains("already fills nodegroup"), "{twice}");
    let unknown = build(vec![declaration("body", "nowhere")]).unwrap_err();
    assert!(
        unknown.contains("'nowhere' is neither a nodegroup nor a node alias"),
        "{unknown}"
    );
}

#[test]
fn a_declaration_written_by_alias_reads_as_one_written_by_id() {
    let mut graph = build(vec![]).unwrap();
    graph.functions_x_graphs = Some(vec![serde_json::from_value(json!({
        "id": "d0000000-0000-4000-8000-000000000001",
        "function_id": COMPUTE_TILES_FUNCTION_ID,
        "graph_id": graph.graphid,
        "config": {
            "provider": "echo", "mode": "on_render",
            "nodegroup": "body_rendered", "sources": ["body", nodegroup(&graph, "body")],
            "nodes": {"source": "body", "rendered": "body_rendered"}
        }
    }))
    .unwrap()]);
    let read = derive_functions(&graph);
    assert_eq!(read[0].nodegroup, nodegroup(&graph, "body_rendered"));
    assert_eq!(read[0].sources, [nodegroup(&graph, "body")]);
}

#[test]
fn a_source_under_a_node_is_every_nodegroup_under_it_but_the_one_filled() {
    let under = |graph: &StaticGraph| {
        let mut graph = graph.clone();
        graph.functions_x_graphs = Some(vec![serde_json::from_value(json!({
            "id": "d0000000-0000-4000-8000-000000000002",
            "function_id": COMPUTE_TILES_FUNCTION_ID,
            "graph_id": graph.graphid,
            "config": {
                "provider": "echo", "mode": "on_render",
                "nodegroup": "body_rendered", "sources": [{"under": "body"}],
                "nodes": {"source": "body", "rendered": "body_rendered"}
            }
        }))
        .unwrap()]);
        let mut sources = derive_functions(&graph).remove(0).sources;
        sources.sort();
        sources
    };
    // body and a field two nodegroups down; not body_rendered, nor note.
    let graph = build(vec![
        node("body", "gate", true),
        node("gate", "gate_keeper", true),
    ])
    .unwrap();
    let mut expected = vec![
        nodegroup(&graph, "body"),
        nodegroup(&graph, "gate"),
        nodegroup(&graph, "gate_keeper"),
    ];
    expected.sort();
    assert_eq!(under(&graph), expected);

    // Stored as written by add_function, so it's read against the graph as
    // registered.
    let declared = build(vec![GraphInstruction::new(
        "add_function",
        COMPUTE_TILES_FUNCTION_ID,
        "",
    )
    .with_param(
        "config",
        json!({"provider": "echo", "mode": "on_render", "nodegroup": "body_rendered",
                   "sources": [{"under": "body"}],
                   "nodes": {"source": "body", "rendered": "body_rendered"}}),
    )])
    .unwrap();
    let config = &declared.functions_x_graphs.as_ref().unwrap()[0].config;
    assert_eq!(config["sources"], json!([{"under": "body"}]));
}
