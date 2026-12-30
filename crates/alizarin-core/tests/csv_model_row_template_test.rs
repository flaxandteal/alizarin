//! A datatype's handler declares what a model CSV row of it brings with it
//! (`model_row`): nodes under the row and function mappings, filled in from
//! the row, as linked-text's rendered node and on-render declaration.

use std::sync::Arc;

use alizarin_core::csv_model_loader::build_graph_from_model_csvs;
use alizarin_core::extension_type_registry::{
    ExtensionTypeHandler, ExtensionTypeRegistry, HandlerCapabilities,
};
use alizarin_core::graph_mutator::MutatorOptions;
use alizarin_core::{
    apply_handler_declarations, set_global_extension_registry, StaticGraph,
    COMPUTE_TILES_FUNCTION_ID,
};
use serde_json::json;

const NAMESPACE: &str = "1a79f1c8-9505-4bea-a18e-28a053f725ca";
const CRM: &str = "http://www.cidoc-crm.org/cidoc-crm/";
const GRAPH: &str = "name,ontology_class,author,description,is_resource
Letter,http://www.cidoc-crm.org/cidoc-crm/E31_Document,,,true";

struct Echo;

impl ExtensionTypeHandler for Echo {
    fn capabilities(&self) -> HandlerCapabilities {
        HandlerCapabilities::default()
    }
}

fn register() {
    let mut registry = ExtensionTypeRegistry::new();
    registry.register("echo-text", Arc::new(Echo));
    set_global_extension_registry(registry);
    apply_handler_declarations(
        "echo-text",
        &json!({
            "widget_for_datatype": {"echo-text": "text-widget"},
            "model_row": {
                "nodes": [{"alias": "{alias}_echo", "name": "{name} (echo)",
                           "datatype": "string", "options": {"is_collector": true}}],
                "functions": [{"function_id": COMPUTE_TILES_FUNCTION_ID, "config": {
                    "provider": "echo", "mode": "on_render",
                    "nodegroup": "{alias}_echo", "sources": ["{alias}", "{descendants}"],
                    "nodes": {"source": "{alias}", "rendered": "{alias}_echo"}}}]
            }
        }),
    )
    .unwrap();
}

/// `parent,alias,datatype,cardinality,class,property` rows under the root.
fn nodes(rows: &[(&str, &str, &str, &str, &str)]) -> String {
    let mut csv =
        "parent_alias,alias,name,datatype,cardinality,ontology_class,parent_property\n".to_string();
    for (parent, alias, datatype, cardinality, class) in rows {
        csv.push_str(&format!(
            "{parent},{alias},{alias},{datatype},{cardinality},{CRM}{class},{CRM}P3_has_note\n"
        ));
    }
    csv
}

fn build(nodes_csv: &str) -> StaticGraph {
    build_graph_from_model_csvs(GRAPH, nodes_csv, None, NAMESPACE, MutatorOptions::default())
        .unwrap_or_else(|e| panic!("{e}"))
        .0
}

fn node<'a>(graph: &'a StaticGraph, alias: &str) -> &'a alizarin_core::StaticNode {
    graph
        .nodes
        .iter()
        .find(|n| n.alias.as_deref() == Some(alias))
        .unwrap_or_else(|| panic!("no node {alias}"))
}

fn declarations(graph: &StaticGraph) -> Vec<serde_json::Value> {
    graph
        .functions_x_graphs
        .iter()
        .flatten()
        .filter(|f| f.function_id == COMPUTE_TILES_FUNCTION_ID)
        .map(|f| f.config.clone())
        .collect()
}

// One test: the registries are process-wide.
#[test]
fn a_row_brings_what_its_datatypes_template_declares() {
    register();
    let graph = build(&nodes(&[
        ("", "body", "echo-text", "1", "E33_Linguistic_Object"),
        ("body", "year", "number", "1", "E52_Time-Span"),
        ("body", "caption", "string", "n", "E33_Linguistic_Object"),
        ("", "note", "echo-text", "1", "E33_Linguistic_Object"),
    ]));

    // Its node, under the row, in a nodegroup of its own, of the row's
    // ontology unless the template says.
    let echo = node(&graph, "body_echo");
    assert_eq!(echo.datatype, "string");
    assert_eq!(echo.name, "body (echo)");
    assert_eq!(
        echo.ontologyclass.as_deref(),
        Some(&[format!("{CRM}E33_Linguistic_Object")][..])
    );
    assert_ne!(echo.nodegroup_id, node(&graph, "body").nodegroup_id);
    let parent = graph
        .edges
        .iter()
        .find(|e| e.rangenode_id == echo.nodeid)
        .unwrap();
    assert_eq!(parent.domainnode_id, node(&graph, "body").nodeid);

    // Its declaration, one per row, by id: the row's nodegroup and those of
    // the rows under it, once each, not its own.
    let ng = |alias: &str| node(&graph, alias).nodegroup_id.clone().unwrap();
    let declared = declarations(&graph);
    assert_eq!(declared.len(), 2);
    assert_eq!(declared[0]["nodegroup"], ng("body_echo"));
    assert_eq!(declared[0]["sources"], json!([ng("body"), ng("caption")]));
    assert_eq!(
        declared[0]["nodes"],
        json!({"source": "body", "rendered": "body_echo"})
    );
    assert_eq!(declared[1]["nodegroup"], ng("note_echo"));
    assert_eq!(declared[1]["sources"], json!([ng("note")]));

    // A node the CSV gives itself isn't added again, and isn't a source;
    // the declaration still is.
    let given = build(&nodes(&[
        ("", "body", "echo-text", "1", "E33_Linguistic_Object"),
        ("body", "body_echo", "string", "1", "E33_Linguistic_Object"),
    ]));
    assert_eq!(
        given
            .nodes
            .iter()
            .filter(|n| n.alias.as_deref() == Some("body_echo"))
            .count(),
        1
    );
    let declared = declarations(&given);
    assert_eq!(declared.len(), 1);
    assert_eq!(
        declared[0]["sources"],
        json!([node(&given, "body").nodegroup_id])
    );
}
