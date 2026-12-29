//! A graph registered in layers (`register_layered_graph`): a base and its
//! overlays under the base's id, read as their merge by every model reader,
//! and refused by what needs one concrete graph.
//!
//! The registry is process-wide, so each test uses its own graph ids.

use std::sync::Arc;

use alizarin_core::instance_wrapper_core::ModelAccess;
use alizarin_core::{
    get_graph, register_graph_owned, register_layered_graph, register_model, registered_graph_json,
    registered_graph_schema, registered_static_graph, tiles_to_tree_from_json_registered,
    tree_to_tiles_registered, GraphLookup, StaticGraph, TreeToTilesOptions,
};
use serde_json::{json, Value};

/// A base model: root (no alias, and not marked `istopnode`, so only the
/// graph's `root` says which node it is) -> `name` (string, ng1).
fn base(id: &str) -> StaticGraph {
    let mut graph: StaticGraph = serde_json::from_value(json!({
        "graphid": id,
        "name": {"en": "Base"},
        "isresource": true,
        "root": {"nodeid": "root", "name": "Root", "datatype": "semantic", "graph_id": id},
        "nodes": [
            {"nodeid": "root", "name": "Root", "datatype": "semantic", "graph_id": id},
            {"nodeid": "n1", "name": "Name", "datatype": "string", "graph_id": id,
             "alias": "name", "nodegroup_id": "ng1"}
        ],
        "nodegroups": [{"nodegroupid": "ng1", "cardinality": "1"}],
        "edges": [{"edgeid": "e1", "domainnode_id": "root", "rangenode_id": "n1", "graph_id": id}]
    }))
    .unwrap();
    graph.build_indices();
    graph
}

/// An overlay adding `description` (string, ng2) under the base's root. It
/// carries its own top node too, as an Arches export of it would.
fn overlay(id: &str) -> StaticGraph {
    let mut graph: StaticGraph = serde_json::from_value(json!({
        "graphid": id,
        "name": {"en": "Overlay"},
        "root": {"nodeid": format!("{id}-root"), "name": "Overlay root", "datatype": "semantic",
                 "graph_id": id, "istopnode": true},
        "nodes": [
            {"nodeid": format!("{id}-root"), "name": "Overlay root", "datatype": "semantic",
             "graph_id": id, "istopnode": true},
            {"nodeid": "n2", "name": "Description", "datatype": "string", "graph_id": id,
             "alias": "description", "nodegroup_id": "ng2"}
        ],
        "nodegroups": [{"nodegroupid": "ng2", "cardinality": "1"}],
        "edges": [{"edgeid": "e2", "domainnode_id": "root", "rangenode_id": "n2", "graph_id": id}]
    }))
    .unwrap();
    graph.build_indices();
    graph
}

fn register_stack(id: &str) {
    register_layered_graph(
        Arc::new(base(id)),
        vec![Arc::new(overlay(&format!("{id}-overlay")))],
    )
    .unwrap();
}

fn string(value: &str) -> Value {
    json!({"en": {"value": value, "direction": "ltr"}})
}

/// A resource of `graph_id` with a value in the base's nodegroup and the
/// overlay's.
fn resource(graph_id: &str) -> String {
    json!({
        "resourceinstanceid": "rrrrrrrr-0000-4000-8000-000000000001",
        "graph_id": graph_id,
        "tiles": [
            {"tileid": "t1", "nodegroup_id": "ng1", "parenttile_id": null,
             "resourceinstance_id": "rrrrrrrr-0000-4000-8000-000000000001",
             "data": {"n1": string("Ráth Mór")}},
            {"tileid": "t2", "nodegroup_id": "ng2", "parenttile_id": null,
             "resourceinstance_id": "rrrrrrrr-0000-4000-8000-000000000001",
             "data": {"n2": string("A ringfort")}}
        ]
    })
    .to_string()
}

#[test]
fn a_layered_registration_is_under_the_bases_id_and_reads_as_the_merge() {
    register_stack("layered-reads");
    let graph = get_graph("layered-reads").unwrap();
    assert!(graph.is_layered());
    assert_eq!(graph.graph_id(), "layered-reads");
    assert!(graph.as_static().is_none());
    assert_eq!(graph.base().graphid, "layered-reads");
    assert!(graph.get_node_by_alias("name").is_some());
    assert!(graph.get_node_by_alias("description").is_some());
}

#[test]
fn a_model_of_a_layered_graph_has_the_bases_root_and_every_layers_nodes() {
    register_stack("layered-model");
    let model = register_model(get_graph("layered-model").unwrap(), true).unwrap();
    assert_eq!(model.get_root_node().unwrap().nodeid, "root");
    let children = model.get_child_nodes("root");
    let mut aliases: Vec<&str> = children.keys().map(String::as_str).collect();
    aliases.sort();
    assert_eq!(aliases, ["description", "name"]);
    // The overlay's own top node is no root.
    assert_eq!(model.get_node_by_alias("").unwrap().nodeid, "root");
}

#[test]
fn a_resource_of_a_layered_graph_reads_every_layers_values() {
    register_stack("layered-tree");
    let tree = tiles_to_tree_from_json_registered(&resource("layered-tree")).unwrap();
    let text = tree.to_string();
    assert!(text.contains("Ráth Mór"), "{text}");
    assert!(text.contains("A ringfort"), "{text}");
}

#[test]
fn what_needs_one_graph_refuses_a_layered_one() {
    register_stack("layered-refuses");
    let refusal = |result: Result<(), String>| {
        let error = result.expect_err("refused");
        assert!(error.contains("registered in layers"), "{error}");
    };
    refusal(registered_graph_json("layered-refuses").map(|_| ()));
    refusal(registered_graph_schema("layered-refuses").map(|_| ()));
    refusal(registered_static_graph("layered-refuses", "a test").map(|_| ()));
    refusal(
        tree_to_tiles_registered(
            r#"{"name": "x"}"#,
            "layered-refuses",
            &TreeToTilesOptions::default(),
            None,
            None,
        )
        .map(|_| ()),
    );

    let mut model =
        alizarin_core::GraphModelAccess::new(get_graph("layered-refuses").unwrap(), true);
    refusal(model.prune_graph(None));
    refusal(model.set_graph_nodes(Vec::new()));
}

#[test]
fn a_descriptor_template_changes_the_base_and_keeps_the_layers() {
    register_stack("layered-descriptors");
    alizarin_core::override_registered_graph_descriptor_template(
        "layered-descriptors",
        "name",
        "<Name>",
    )
    .unwrap();
    let graph = get_graph("layered-descriptors").unwrap();
    assert!(graph.is_layered(), "still layered");
    assert!(graph.get_node_by_alias("description").is_some());
    assert!(graph
        .base()
        .functions_x_graphs
        .as_ref()
        .is_some_and(|f| !f.is_empty()));
}

#[test]
fn a_layered_graph_registers_from_json_and_reads_its_bases_meta() {
    // A publication as Arches exports it, with a non-string value.
    let mut base_value = serde_json::to_value(base("layered-json")).unwrap();
    base_value["publication"] = json!({
        "graph_id": "layered-json", "notes": null, "publicationid": "p1",
        "published_time": "2022-07-18T15:38:38.858", "user_id": 1
    });
    let base_json = base_value.to_string();
    // An overlay in the wrapped form an Arches export has.
    let overlays_json = json!([{"graph": [overlay("layered-json-overlay")]}]).to_string();
    let graph_id =
        alizarin_core::register_layered_graph_from_json(&base_json, &overlays_json, true).unwrap();
    assert_eq!(graph_id, "layered-json");
    assert!(get_graph("layered-json").unwrap().is_layered());

    let meta = alizarin_core::registered_graph_meta("layered-json").unwrap();
    assert_eq!(meta.graphid, "layered-json");
    // The base's own fields; the merged graph's counts.
    assert_eq!(meta.isresource, Some(true));
    assert_eq!(meta.nodes, Some(4));
    assert_eq!(meta.nodegroups, Some(2));
    let publication = meta.publication.unwrap();
    assert_eq!(publication["publicationid"].as_deref(), Some("p1"));
    assert!(!publication.contains_key("user_id"));

    let error =
        alizarin_core::register_layered_graph_from_json(&base_json, "{}", true).unwrap_err();
    assert!(error.contains("a JSON array"), "{error}");
}

#[test]
fn node_configs_load_from_every_layer() {
    // Each layer's string node made boolean, with its labels.
    let boolean = |mut graph: StaticGraph, yes: &str, no: &str| {
        graph.nodes[1].datatype = "boolean".into();
        graph.nodes[1].config =
            serde_json::from_value(json!({"trueLabel": {"en": yes}, "falseLabel": {"en": no}}))
                .unwrap();
        graph.build_indices();
        Arc::new(graph)
    };
    let base = boolean(base("layered-configs"), "Yes", "No");
    let overlay = boolean(overlay("layered-configs-overlay"), "Is", "Níl");
    register_layered_graph(base, vec![overlay]).unwrap();

    let mut configs = alizarin_core::node_config::NodeConfigManager::new();
    configs.build_from_registered("layered-configs").unwrap();
    assert!(configs.get_boolean("n1").is_some());
    assert!(configs.get_boolean("n2").is_some());
}

/// The base, its `name` node a boolean configured with `labels` (none if
/// `null`), as layer `id` describes it.
fn labelled(base_id: &str, id: &str, labels: Value) -> Arc<StaticGraph> {
    // Through the graph's JSON, as a layer is read: a null config is one.
    let mut graph = serde_json::to_value(base(base_id)).unwrap();
    graph["graphid"] = json!(id);
    graph["nodes"][1]["datatype"] = json!("boolean");
    graph["nodes"][1]["config"] = labels;
    let mut graph: StaticGraph = serde_json::from_value(graph).unwrap();
    graph.build_indices();
    Arc::new(graph)
}

fn yes_no(yes: &str) -> Value {
    json!({"trueLabel": {"en": yes}, "falseLabel": {"en": "No"}})
}

/// The `name` node's config in the graph registered under `graph_id`.
fn name_config(graph_id: &str) -> Option<Value> {
    get_graph(graph_id)
        .unwrap()
        .node_config_value("n1")
        .cloned()
}

#[test]
fn layers_configuring_a_node_differently_without_a_merge_refuse_the_registration() {
    let id = "layered-config-conflict";
    let stack = || {
        (
            labelled(id, id, yes_no("Yes")),
            vec![labelled(id, "layered-config-conflict-o", yes_no("Is"))],
        )
    };
    let (base, overlays) = stack();
    let error = register_layered_graph(base, overlays).unwrap_err();
    assert!(error.contains("node name"), "{error}");
    assert!(error.contains("has no merge"), "{error}");
    assert!(get_graph(id).is_none());

    // Not strict: the topmost layer's config, and a warning saying so.
    let (base, overlays) = stack();
    alizarin_core::register_layered_graph_with(base, overlays, false).unwrap();
    assert_eq!(name_config(id), Some(yes_no("Is")));
    let warnings = alizarin_core::layered_graph_warnings(id).unwrap();
    assert_eq!(warnings.len(), 1, "{warnings:?}");
    assert!(warnings[0].contains("the topmost layer's config is used"));
}

#[test]
fn a_layer_leaving_a_node_unconfigured_neither_conflicts_nor_overrides() {
    let id = "layered-config-unset";
    for unset in [json!({}), Value::Null] {
        // The topmost layer leaves it unset: the base's stands.
        register_layered_graph(
            labelled(id, id, yes_no("Yes")),
            vec![labelled(id, "layered-config-unset-o", unset.clone())],
        )
        .unwrap();
        assert_eq!(name_config(id), Some(yes_no("Yes")));
        assert!(alizarin_core::layered_graph_warnings(id)
            .unwrap()
            .is_empty());
    }
    // The same config in every layer is no conflict either.
    register_layered_graph(
        labelled(id, id, yes_no("Yes")),
        vec![labelled(id, "layered-config-unset-o", yes_no("Yes"))],
    )
    .unwrap();
    assert_eq!(name_config(id), Some(yes_no("Yes")));
    // A plain graph has nothing to warn of; an unregistered one is an error.
    register_graph_owned(base("layered-config-plain")).unwrap();
    assert!(
        alizarin_core::layered_graph_warnings("layered-config-plain")
            .unwrap()
            .is_empty()
    );
    assert!(alizarin_core::layered_graph_warnings("layered-config-none").is_err());
}

/// A provider whose declarations merge by their `sources`' union, the rest
/// having to agree (as linked-text's do), or, `merges: false`, don't merge.
struct Sources {
    merges: bool,
}

impl alizarin_extension_api::ExtDeriveProvider for Sources {
    fn derive(
        &self,
        _resource_id: &str,
        _graph: &dyn alizarin_extension_api::DeriveLookup,
        _tiles: &[alizarin_core::StaticTile],
        _config: &alizarin_core::DeriveConfig,
    ) -> Result<Vec<alizarin_core::StaticTile>, String> {
        Ok(Vec::new())
    }

    fn merge_declarations(&self, configs: &[Value]) -> Option<Result<Value, String>> {
        if !self.merges {
            return None;
        }
        let mut merged = configs[0].clone();
        let mut sources: Vec<Value> = Vec::new();
        for config in configs {
            if config["nodegroup"] != merged["nodegroup"] {
                return Some(Err("their nodegroups differ".to_string()));
            }
            for source in config["sources"].as_array().unwrap() {
                if !sources.contains(source) {
                    sources.push(source.clone());
                }
            }
        }
        merged["sources"] = Value::Array(sources);
        Some(Ok(merged))
    }
}

fn register_provider(id: &str, merges: bool) {
    alizarin_core::with_global_functions_registry_mut(|registry| {
        registry.register(
            id,
            alizarin_core::RegisteredFunction::Derive(Arc::new(
                alizarin_core::derive_abi::InProcess(Sources { merges }),
            )),
        )
    })
    .unwrap();
}

/// `graph`, declaring function `fxg-1` of `provider` into `nodegroup`, rerun
/// by `sources`.
fn declaring(
    mut graph: StaticGraph,
    provider: &str,
    nodegroup: &str,
    sources: &[&str],
) -> Arc<StaticGraph> {
    graph.functions_x_graphs = Some(
        serde_json::from_value(json!([{
            "id": "fxg-1",
            "function_id": alizarin_core::COMPUTE_TILES_FUNCTION_ID,
            "graph_id": graph.graphid,
            "config": {"provider": provider, "mode": "on_render", "nodegroup": nodegroup,
                       "sources": sources}
        }]))
        .unwrap(),
    );
    Arc::new(graph)
}

/// The config `fxg-1` runs with in the graph registered under `graph_id`.
fn declared(graph_id: &str) -> Value {
    let graph = get_graph(graph_id).unwrap();
    let functions = graph.functions_x_graphs();
    let function = functions.iter().find(|f| f.id == "fxg-1").unwrap();
    function.config.clone()
}

#[test]
fn layers_declaring_one_function_run_it_as_its_provider_merges_them() {
    register_provider("layered-test-sources", true);
    register_layered_graph(
        declaring(
            base("layered-merge"),
            "layered-test-sources",
            "ng9",
            &["ng1"],
        ),
        vec![declaring(
            overlay("layered-merge-overlay"),
            "layered-test-sources",
            "ng9",
            &["ng2"],
        )],
    )
    .unwrap();
    // Topmost first.
    assert_eq!(declared("layered-merge")["sources"], json!(["ng2", "ng1"]));
}

#[test]
fn without_a_merge_the_topmost_declaration_runs() {
    register_provider("layered-test-topmost", false);
    for (graph_id, provider) in [
        ("layered-topmost", "layered-test-topmost"),
        // No provider registered under the id: the same.
        ("layered-unregistered", "layered-test-unregistered"),
    ] {
        register_layered_graph(
            declaring(base(graph_id), provider, "ng9", &["ng1"]),
            vec![declaring(
                overlay(&format!("{graph_id}-overlay")),
                provider,
                "ng9",
                &["ng2"],
            )],
        )
        .unwrap();
        assert_eq!(declared(graph_id)["sources"], json!(["ng2"]));
    }
}

#[test]
fn declarations_that_dont_merge_refuse_the_registration() {
    register_provider("layered-test-disagree", true);
    let error = register_layered_graph(
        declaring(
            base("layered-disagree"),
            "layered-test-disagree",
            "ng1",
            &["ng1"],
        ),
        vec![declaring(
            overlay("layered-disagree-overlay"),
            "layered-test-disagree",
            "ng2",
            &["ng2"],
        )],
    )
    .unwrap_err();
    assert!(error.contains("fxg-1"), "{error}");
    assert!(error.contains("their nodegroups differ"), "{error}");
    assert!(
        get_graph("layered-disagree").is_none(),
        "nothing registered"
    );

    // Two providers for one function don't merge either.
    let error = register_layered_graph(
        declaring(
            base("layered-providers"),
            "layered-test-disagree",
            "ng9",
            &["ng1"],
        ),
        vec![declaring(
            overlay("layered-providers-overlay"),
            "layered-test-topmost",
            "ng9",
            &["ng2"],
        )],
    )
    .unwrap_err();
    assert!(error.contains("different providers"), "{error}");
}

#[test]
fn registering_again_under_the_id_replaces_the_stack() {
    register_stack("layered-again");
    // Every layer toggled off: the base alone, as a plain graph.
    register_layered_graph(Arc::new(base("layered-again")), Vec::new()).unwrap();
    let graph = get_graph("layered-again").unwrap();
    assert!(graph.get_node_by_alias("description").is_none());
    assert!(!graph.is_layered());

    register_graph_owned(base("layered-again")).unwrap();
    let graph = get_graph("layered-again").unwrap();
    assert!(!graph.is_layered());
    assert!(registered_static_graph("layered-again", "a test").is_ok());
}
