//! A transient node, one whose alias begins `@`, is a display artifact:
//! only a node said to be transient may have such an alias, only an
//! `on_render` Derive function may fill it, and it can't be written.

use alizarin_core::graph_mutator::{
    build_graph_from_instructions, GraphInstruction, MutatorOptions,
};
use alizarin_core::json_conversion::{tree_to_tiles_from_json, TreeToTilesOptions};
use alizarin_core::{StaticGraph, COMPUTE_TILES_FUNCTION_ID};
use serde_json::json;

fn node(parent: &str, alias: &str, options: serde_json::Value) -> GraphInstruction {
    GraphInstruction::new("add_node", parent, alias)
        .with_str("datatype", "string")
        .with_str("cardinality", "1")
        .with_str("ontology_class", "http://example.org/Text")
        .with_str("parent_property", "http://example.org/has_text")
        .with_param("options", options)
}

fn declaration(mode: &str) -> GraphInstruction {
    GraphInstruction::new("add_function", COMPUTE_TILES_FUNCTION_ID, "").with_param(
        "config",
        json!({"provider": "echo", "mode": mode, "nodegroup": "@body",
               "sources": ["body"], "nodes": {"source": "body", "rendered": "@body"}}),
    )
}

fn build(extra: Vec<GraphInstruction>) -> Result<StaticGraph, String> {
    let mut instructions = vec![
        GraphInstruction::new("create_model", "letter", "")
            .with_str("name", "Letter")
            .with_str("ontology_class", "http://example.org/Letter"),
        node("letter", "body", json!({"is_collector": true})),
    ];
    instructions.extend(extra);
    build_graph_from_instructions(instructions, MutatorOptions::default())
}

fn transient() -> GraphInstruction {
    node(
        "body",
        "@body",
        json!({"is_collector": true, "transient": true}),
    )
}

#[test]
fn only_a_node_said_to_be_transient_has_an_at_alias() {
    let graph = build(vec![transient(), declaration("on_render")]).unwrap();
    let rendered = graph
        .nodes
        .iter()
        .find(|n| n.alias.as_deref() == Some("@body"))
        .unwrap();
    assert!(rendered.is_transient());

    let unsaid = build(vec![node("body", "@body", json!({"is_collector": true}))]).unwrap_err();
    assert!(unsaid.contains("only a generated node is"), "{unsaid}");
    let unmarked = build(vec![node("body", "rendered", json!({"transient": true}))]).unwrap_err();
    assert!(unmarked.contains("alias begins '@'"), "{unmarked}");
    let renamed = build(vec![
        transient(),
        GraphInstruction::new("rename_node", "@body", "rendered"),
    ])
    .unwrap_err();
    assert!(renamed.contains("whether it is transient"), "{renamed}");
}

#[test]
fn only_an_on_render_function_fills_a_transient_node() {
    for mode in ["stored", "on_load"] {
        let refused = build(vec![transient(), declaration(mode)]).unwrap_err();
        assert!(refused.contains("must be on_render"), "{mode}: {refused}");
    }
}

#[test]
fn a_transient_node_is_not_written() {
    let graph = build(vec![transient(), declaration("on_render")]).unwrap();
    let options = TreeToTilesOptions {
        resource_id: None,
        id_key: None,
        from_camel: false,
        strict: true,
        random_ids: false,
        scopes: None,
        tile_namespace: None,
    };
    let convert = |tree: serde_json::Value| {
        tree_to_tiles_from_json(&tree.to_string(), &graph, &options, None, None).map(|_| ())
    };
    convert(
        json!({"resourceinstanceid": "1e77e400-0000-4000-8000-000000000003",
                   "body": {"_": {"en": "Text"}}}),
    )
    .unwrap();
    let written = convert(
        json!({"resourceinstanceid": "1e77e400-0000-4000-8000-000000000003",
                                 "body": {"_": {"en": "Text"}, "@body": {"en": "Rendered"}}}),
    )
    .unwrap_err();
    assert!(written.contains("@body is transient"), "{written}");
}
