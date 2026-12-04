//! A graft's identity: Rós Madair's hand-off on branch grafts, items 2, 4, 5,
//! 6 and 7. Ids are salted by the attach node (and `alias_suffix`), so one
//! branch can be grafted at two places; a second copy at one place needs a
//! suffix; aliases clash in one flat namespace, renamed or refused; a branch's
//! publication mark follows its content.

use alizarin_core::graph_mutator::{
    apply_mutations, apply_mutations_from_json_validated, create_skeleton_graph, grafted_id,
    GraftedItem, MutatorOptions,
};
use alizarin_core::StaticGraph;
use serde_json::json;

fn add_node(parent: &str, alias: &str) -> serde_json::Value {
    json!({"AddNode": {
        "parent_alias": parent, "alias": alias, "name": alias, "cardinality": "1",
        "datatype": "semantic", "ontology_class": null, "parent_property": "",
        "description": null, "config": null, "options": {}
    }})
}

fn build(graph: StaticGraph, mutations: serde_json::Value) -> StaticGraph {
    apply_mutations(
        &graph,
        serde_json::from_value(mutations).unwrap(),
        MutatorOptions::default(),
    )
    .unwrap()
}

/// A model with two places to graft at: its root and `components`.
fn host() -> StaticGraph {
    build(
        create_skeleton_graph("Monument", "monument", true, None),
        json!([add_node("monument", "components")]),
    )
}

/// The `description` branch, with `extra` fields as well as `text`.
fn branch(extra: &[&str]) -> StaticGraph {
    let mut mutations = vec![add_node("description", "text")];
    mutations.extend(extra.iter().map(|alias| add_node("description", alias)));
    build(
        create_skeleton_graph("Description", "description", false, None),
        json!(mutations),
    )
}

fn graft_params(branch: &StaticGraph, target: &str, extra: serde_json::Value) -> serde_json::Value {
    let mut params = json!({"subgraph": branch, "target_node_id": target, "ontology_property": ""});
    params
        .as_object_mut()
        .unwrap()
        .extend(extra.as_object().unwrap().clone());
    params
}

/// Apply `mutations` to `graph` with `options` (as a JSON request's).
fn apply(
    graph: &StaticGraph,
    mutations: serde_json::Value,
    options: serde_json::Value,
) -> Result<StaticGraph, String> {
    let request = json!({"mutations": mutations, "options": options});
    apply_mutations_from_json_validated(graph, &request.to_string(), None, None)
}

fn graft(graph: &StaticGraph, branch: &StaticGraph, target: &str) -> Result<StaticGraph, String> {
    apply(
        graph,
        json!([{"AddSubgraph": graft_params(branch, target, json!({}))}]),
        json!({}),
    )
}

fn node_id(graph: &StaticGraph, alias: &str) -> String {
    graph
        .find_node_by_alias(alias)
        .unwrap_or_else(|| panic!("no {alias}"))
        .nodeid
        .clone()
}

#[test]
fn one_branch_grafts_at_two_places_with_its_own_ids_at_each() {
    let description = branch(&[]);
    let once = graft(&host(), &description, "monument").unwrap();
    let twice = graft(&once, &description, "components").unwrap();

    // The ids are grafted_id's, salted by the attach node: no id repeats.
    let ids: std::collections::HashSet<&str> =
        twice.nodes.iter().map(|n| n.nodeid.as_str()).collect();
    assert_eq!(ids.len(), twice.nodes.len(), "an id repeats");
    let branch_text = node_id(&description, "text");
    for (attach, alias) in [("monument", "text"), ("components", "text_n1")] {
        let expected = grafted_id(
            &twice.graphid,
            GraftedItem::Node,
            &branch_text,
            &node_id(&twice, attach),
            None,
        );
        assert_eq!(node_id(&twice, alias), expected, "{alias} at {attach}");
    }
    // The root's alias is renamed like the others (it used to repeat).
    assert!(twice.find_node_by_alias("description").is_some());
    assert!(twice.find_node_by_alias("description_n1").is_some());
}

#[test]
fn a_second_copy_at_one_place_needs_a_suffix() {
    let description = branch(&[]);
    let once = graft(&host(), &description, "monument").unwrap();
    let again = graft(&once, &description, "monument").unwrap_err();
    assert!(again.contains("already grafted at monument"), "{again}");

    let suffixed = json!([{"AddSubgraph": graft_params(&description, "monument", json!({"alias_suffix": "b"}))}]);
    assert!(apply(&once, suffixed, json!({})).is_ok());
}

#[test]
fn an_alias_clash_is_renamed_or_refused_and_a_prefix_reaches_the_root() {
    let description = branch(&[]);
    let once = graft(&host(), &description, "monument").unwrap();
    let at_components =
        json!([{"AddSubgraph": graft_params(&description, "components", json!({}))}]);
    let refused = apply(&once, at_components, json!({"alias_clash": "refuse"})).unwrap_err();
    assert!(refused.contains("description"), "{refused}");

    let prefixed = json!([{"AddSubgraph": graft_params(&description, "components", json!({"alias_prefix": "part"}))}]);
    let graph = apply(&once, prefixed, json!({"alias_clash": "refuse"})).unwrap();
    assert!(graph.find_node_by_alias("part_description").is_some());
    assert!(graph.find_node_by_alias("part_text").is_some());
}

#[test]
fn a_branch_and_a_model_of_one_name_are_two_graphs() {
    let model = create_skeleton_graph("Description", "description", true, None);
    let branch = create_skeleton_graph("Description", "description", false, None);
    assert_ne!(model.graphid, branch.graphid);
}

/// A branch's publication mark changes with its content and only then; the
/// graft's root nodegroup names the branch.
#[test]
fn a_branch_mark_follows_its_content() {
    let mark = |graph: &StaticGraph| graph.publication.as_ref().unwrap()["publicationid"].clone();
    assert_eq!(mark(&branch(&[])), mark(&branch(&[])));
    assert_ne!(mark(&branch(&[])), mark(&branch(&["language"])));

    let description = branch(&[]);
    let graph = graft(&host(), &description, "monument").unwrap();
    let root = graph.find_node_by_alias("description").unwrap();
    assert_eq!(
        root.sourcebranchpublication_id.as_deref(),
        mark(&description).as_str()
    );
    let root_nodegroup = graph
        .nodegroups
        .iter()
        .find(|ng| Some(&ng.nodegroupid) == root.nodegroup_id.as_ref())
        .unwrap();
    assert_eq!(
        root_nodegroup.sourcebranch_graph_id.as_deref(),
        Some(description.graphid.as_str())
    );
}

/// UpdateSubgraph finds the earlier graft though the branch's mark changed,
/// brings its nodes to the new version, and adds what the branch gained.
#[test]
fn an_update_finds_the_graft_and_moves_it_to_the_new_version() {
    let old = branch(&[]);
    let graph = graft(&host(), &old, "monument").unwrap();
    let text_before = node_id(&graph, "text");

    let new = branch(&["language"]);
    let update = json!([{"UpdateSubgraph": graft_params(&new, "monument", json!({}))}]);
    let updated = apply(&graph, update, json!({})).unwrap();

    assert_eq!(
        node_id(&updated, "text"),
        text_before,
        "the same node, updated"
    );
    assert!(updated.find_node_by_alias("language").is_some());
    assert!(
        updated.find_node_by_alias("text_n1").is_none(),
        "not grafted again"
    );
    let new_mark = new.publication.as_ref().unwrap()["publicationid"]
        .as_str()
        .unwrap()
        .to_string();
    for alias in ["description", "text", "language"] {
        let node = updated.find_node_by_alias(alias).unwrap();
        assert_eq!(
            node.sourcebranchpublication_id.as_deref(),
            Some(new_mark.as_str()),
            "{alias}"
        );
    }
}
