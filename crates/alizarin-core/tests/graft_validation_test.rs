//! Grafting a branch, adding an edge and adding a node, checked against an
//! ontology: Rós Madair's hand-off on branch grafts, items 1, 3 and 8. A toy
//! ontology in which `has_sign` runs from a Being to a Sign.

use alizarin_core::graph_mutator::{
    apply_mutations, apply_mutations_from_json_validated, create_skeleton_graph, MutatorOptions,
};
use alizarin_core::{OntologyValidator, StaticGraph};
use serde_json::json;

const TOY: &str = "http://example.org/toy/";

const ONTOLOGY: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#"
         xmlns:rdfs="http://www.w3.org/2000/01/rdf-schema#"
         xml:base="http://example.org/toy/">
<rdfs:Class rdf:about="Being"/>
<rdfs:Class rdf:about="Place"/>
<rdfs:Class rdf:about="Sign"/>
<rdfs:Class rdf:about="Meaning"/>
<rdf:Property rdf:about="has_sign">
    <rdfs:domain rdf:resource="Being"/>
    <rdfs:range rdf:resource="Sign"/>
</rdf:Property>
<rdf:Property rdf:about="has_meaning">
    <rdfs:domain rdf:resource="Sign"/>
    <rdfs:range rdf:resource="Meaning"/>
</rdf:Property>
<rdf:Property rdf:about="lives_at">
    <rdfs:domain rdf:resource="Being"/>
    <rdfs:range rdf:resource="Place"/>
</rdf:Property>
</rdf:RDF>"#;

fn toy(name: &str) -> String {
    format!("{TOY}{name}")
}

fn validator() -> OntologyValidator {
    OntologyValidator::from_rdfs_xml(&[ONTOLOGY]).unwrap()
}

fn add_node(parent: &str, alias: &str, class: Option<&str>, property: &str) -> serde_json::Value {
    json!({"AddNode": {
        "parent_alias": parent, "alias": alias, "name": alias, "cardinality": "1",
        "datatype": "semantic", "ontology_class": class.map(toy), "parent_property": property,
        "description": null, "config": null, "options": {}
    }})
}

/// A Being with a Place (`home`), and a node with no class (`loose`).
fn host() -> StaticGraph {
    let graph = create_skeleton_graph("Person", "person", true, Some(&[toy("Being")]));
    let mutations = json!([
        add_node("person", "home", Some("Place"), &toy("lives_at")),
        add_node("person", "loose", None, ""),
    ]);
    apply_mutations(
        &graph,
        serde_json::from_value(mutations).unwrap(),
        MutatorOptions::default(),
    )
    .unwrap()
}

/// A published Sign branch with a Meaning under it, classed by `meaning`.
fn branch(meaning: &str) -> StaticGraph {
    let graph = create_skeleton_graph("Sign", "sign", false, Some(&[toy("Sign")]));
    let mutations = json!([add_node(
        "sign",
        "sign_meaning",
        Some(meaning),
        &toy("has_meaning")
    )]);
    apply_mutations(
        &graph,
        serde_json::from_value(mutations).unwrap(),
        MutatorOptions::default(),
    )
    .unwrap()
}

/// Graft `branch` at `target` by `property`, validated, `strict` or not.
fn graft(
    branch: &StaticGraph,
    target: &str,
    property: &str,
    strict: bool,
) -> Result<StaticGraph, String> {
    let request = json!({
        "mutations": [{"AddSubgraph": {
            "subgraph": branch, "target_node_id": target, "ontology_property": property
        }}],
        "options": {"strict_ontology": strict}
    });
    apply_mutations_from_json_validated(&host(), &request.to_string(), Some(&validator()), None)
}

#[test]
fn a_graft_is_checked_against_the_ontology() {
    let sign = branch("Meaning");
    assert!(graft(&sign, "person", &toy("has_sign"), false).is_ok());

    let wrong_domain = graft(&sign, "home", &toy("has_sign"), false).unwrap_err();
    assert!(wrong_domain.contains("has_sign"), "{wrong_domain}");
    let unknown_property = graft(&sign, "person", &toy("has_omen"), false).unwrap_err();
    assert!(unknown_property.contains("has_omen"), "{unknown_property}");
    let unknown_inside = graft(&branch("Omen"), "person", &toy("has_sign"), false).unwrap_err();
    assert!(unknown_inside.contains("Omen"), "{unknown_inside}");
}

/// Lenient, a graft with no property, or at a node with no class, isn't
/// checked; strict, it is refused.
#[test]
fn strict_refuses_what_lenient_skips() {
    let sign = branch("Meaning");
    assert!(graft(&sign, "person", "", false).is_ok());
    assert!(graft(&sign, "loose", &toy("has_sign"), false).is_ok());

    let no_property = graft(&sign, "person", "", true).unwrap_err();
    assert!(no_property.contains("no property"), "{no_property}");
    let classless = graft(&sign, "loose", &toy("has_sign"), true).unwrap_err();
    assert!(classless.contains("no class at the start"), "{classless}");
}

/// AddNode and AddEdge take the same rule.
#[test]
fn nodes_and_edges_take_the_same_rule() {
    let apply = |mutation: serde_json::Value, strict: bool| {
        let request = json!({"mutations": [mutation], "options": {"strict_ontology": strict}});
        apply_mutations_from_json_validated(&host(), &request.to_string(), Some(&validator()), None)
    };
    // A node with a class and no property.
    let node = add_node("person", "sign", Some("Sign"), "");
    assert!(apply(node.clone(), false).is_ok());
    assert!(apply(node, true).unwrap_err().contains("no property"));

    let graph = host();
    let id = |alias: &str| graph.find_node_by_alias(alias).unwrap().nodeid.clone();
    let edge = |property: &str| {
        json!({"AddEdge": {
            "from_node_id": id("home"), "to_node_id": id("person"),
            "ontology_property": property, "name": null, "description": null
        }})
    };
    let wrong = apply(edge(&toy("lives_at")), false).unwrap_err();
    assert!(wrong.contains("lives_at"), "{wrong}");
}
