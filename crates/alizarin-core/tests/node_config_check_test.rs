//! A datatype's handler can refuse a node config (ABI 12's `check_node_config`):
//! graph mutations that add a node, change its config or change its datatype
//! ask it first, and fail with its reason.

use std::sync::Arc;

use alizarin_core::extension_type_registry::{
    ExtensionTypeHandler, ExtensionTypeRegistry, HandlerCapabilities,
};
use alizarin_core::graph_mutator::{apply_mutations, create_skeleton_graph, MutatorOptions};
use alizarin_core::set_global_extension_registry;
use alizarin_core::StaticGraph;
use serde_json::{json, Value};

/// Needs a `unit`, which can never change once set.
struct Scaled;

impl ExtensionTypeHandler for Scaled {
    fn capabilities(&self) -> HandlerCapabilities {
        HandlerCapabilities::default()
    }

    fn check_node_config(&self, old: Option<&Value>, new: &Value) -> Result<(), String> {
        let unit = new.get("unit").ok_or("scaled: needs a unit")?;
        match old.and_then(|o| o.get("unit")) {
            Some(was) if was != unit => Err(format!("scaled: unit is fixed at {was}")),
            _ => Ok(()),
        }
    }
}

/// Register `scaled` (process-wide; every test here sets the same registry).
fn register() {
    let mut registry = ExtensionTypeRegistry::new();
    registry.register("scaled", Arc::new(Scaled));
    set_global_extension_registry(registry);
}

fn options() -> MutatorOptions {
    MutatorOptions {
        autocreate_widget: false,
        ..MutatorOptions::default()
    }
}

fn mutate(graph: &StaticGraph, mutations: Value) -> Result<StaticGraph, String> {
    apply_mutations(graph, serde_json::from_value(mutations).unwrap(), options())
        .map_err(|e| e.to_string())
}

fn add(alias: &str, datatype: &str, config: Value) -> Value {
    json!({"AddNode": {
        "parent_alias": "voyage", "alias": alias, "name": alias, "cardinality": "1",
        "datatype": datatype, "ontology_class": null, "parent_property": "",
        "description": null, "config": config, "options": {}
    }})
}

/// A mutation giving the `length` node `config` (merged with what it has).
fn update_length(config: Value) -> Value {
    json!([{"UpdateNode": {
        "node_id": "length", "config": config, "options": {}
    }}])
}

fn voyage() -> StaticGraph {
    register();
    let skeleton = create_skeleton_graph("Voyage", "voyage", true, None);
    mutate(
        &skeleton,
        json!([
            add("length", "scaled", json!({"unit": "day"})),
            add("note", "string", json!({}))
        ]),
    )
    .unwrap()
}

fn config(graph: &StaticGraph, alias: &str) -> Value {
    serde_json::to_value(&graph.find_node_by_alias(alias).unwrap().config).unwrap()
}

#[test]
fn adding_a_node_asks_its_handler() {
    let graph = voyage();
    assert_eq!(config(&graph, "length")["unit"], "day");
    let refused = mutate(&graph, json!([add("span", "scaled", json!({}))])).unwrap_err();
    assert!(refused.contains("scaled: needs a unit"), "{refused}");
}

#[test]
fn updating_a_config_asks_with_the_old_one() {
    let graph = voyage();
    let refused = mutate(&graph, update_length(json!({"unit": "hour"}))).unwrap_err();
    assert!(refused.contains("unit is fixed at \"day\""), "{refused}");
    // Another key is merged in: the unit stays, so it is accepted.
    let updated = mutate(&graph, update_length(json!({"label": "days at sea"}))).unwrap();
    assert_eq!(
        config(&updated, "length"),
        json!({"unit": "day", "label": "days at sea"})
    );
}

#[test]
fn changing_to_the_datatype_asks_with_no_old_config() {
    let graph = voyage();
    let change = |config: Value| {
        json!([{"ChangeNodeType": {
            "node_id": "note", "datatype": "scaled", "config": config, "options": {}
        }}])
    };
    let refused = mutate(&graph, change(json!({}))).unwrap_err();
    assert!(refused.contains("scaled: needs a unit"), "{refused}");
    let changed = mutate(&graph, change(json!({"unit": "hour"}))).unwrap();
    assert_eq!(config(&changed, "note")["unit"], "hour");
}

#[test]
fn a_datatype_without_a_handler_takes_any_config() {
    let graph = voyage();
    mutate(
        &graph,
        json!([add("other", "string", json!({"anything": 1}))]),
    )
    .unwrap();
}
