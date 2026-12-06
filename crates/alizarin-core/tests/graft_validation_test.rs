//! Grafting a branch, adding an edge and adding a node, checked against an
//! ontology: Rós Madair's hand-off on branch grafts, items 1, 3 and 8. A toy
//! ontology in which `has_sign` runs from a Being to a Sign.

use alizarin_core::graph_mutator::{
    added_node_id, apply_mutations, apply_mutations_from_json_validated, create_skeleton_graph,
    MutatorOptions, NodeDefinition,
};
use alizarin_core::{OntologyValidator, StaticGraph};
use serde_json::json;
use std::sync::Arc;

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

fn validator() -> Arc<OntologyValidator> {
    Arc::new(OntologyValidator::from_rdfs_xml(&[ONTOLOGY]).unwrap())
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
    apply_mutations_from_json_validated(&host(), &request.to_string(), Some(validator()), None)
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
        apply_mutations_from_json_validated(&host(), &request.to_string(), Some(validator()), None)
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

// A node's identity: the realign hand-off, item 6. Its alias is its id; its
// definition is what tells two same-named fields apart.

#[test]
fn same_named_fields_share_an_id_and_their_definitions_tell_them_apart() {
    // Two copies of one model each add `standing`: a Sign by has_sign, a
    // Place by lives_at
    let add = |class: &str, property: &str| {
        apply_mutations(
            &host(),
            serde_json::from_value(json!([add_node(
                "person",
                "standing",
                Some(class),
                &toy(property)
            )]))
            .unwrap(),
            MutatorOptions::default(),
        )
        .unwrap()
    };
    let (sign, place) = (add("Sign", "has_sign"), add("Place", "lives_at"));
    let id = |graph: &StaticGraph| graph.find_node_by_alias("standing").unwrap().nodeid.clone();
    assert_eq!(id(&sign), id(&place));
    assert_eq!(id(&sign), added_node_id(&sign.graphid, "standing"));

    let definition = |graph: &StaticGraph| NodeDefinition::of(graph, "standing").unwrap();
    assert_eq!(definition(&sign).classes, [toy("Sign")]);
    assert_eq!(definition(&place).property, Some(toy("lives_at")));
    assert_ne!(
        definition(&sign).fingerprint(),
        definition(&place).fingerprint()
    );
    // The same definition, built twice: the same fingerprint
    assert_eq!(
        definition(&sign).fingerprint(),
        definition(&add("Sign", "has_sign")).fingerprint()
    );
}

#[test]
fn retyping_keeps_a_nodes_id_and_changes_its_fingerprint() {
    let before = host_with_sign();
    let after = retype(update_node("home", Some("Sign"), Some("has_sign")), false).unwrap();
    let home = |graph: &StaticGraph| graph.find_node_by_alias("home").unwrap().nodeid.clone();
    assert_eq!(home(&before), home(&after));
    let fingerprint =
        |graph: &StaticGraph| NodeDefinition::of(graph, "home").unwrap().fingerprint();
    assert_ne!(fingerprint(&before), fingerprint(&after));
}

// Retyping a node: Rós Madair's hand-off on realigning a schema, item 3.
// UpdateNode and ChangeNodeType re-check the node's links as AddNode checks a
// new node's.

/// The host with a Sign (`sign`, by has_sign) holding a Meaning
/// (`sign_meaning`, by has_meaning).
fn host_with_sign() -> StaticGraph {
    let mutations = json!([
        add_node("person", "sign", Some("Sign"), &toy("has_sign")),
        add_node("sign", "sign_meaning", Some("Meaning"), &toy("has_meaning")),
    ]);
    apply_mutations(
        &host(),
        serde_json::from_value(mutations).unwrap(),
        MutatorOptions::default(),
    )
    .unwrap()
}

fn retype(mutation: serde_json::Value, strict: bool) -> Result<StaticGraph, String> {
    let request = json!({"mutations": [mutation], "options": {"strict_ontology": strict}});
    apply_mutations_from_json_validated(
        &host_with_sign(),
        &request.to_string(),
        Some(validator()),
        None,
    )
}

fn update_node(alias: &str, class: Option<&str>, property: Option<&str>) -> serde_json::Value {
    json!({"UpdateNode": {
        "node_id": alias, "ontology_class": class.map(toy), "parent_property": property.map(toy)
    }})
}

#[test]
fn retyping_a_node_rechecks_its_link_from_its_parent() {
    // home is a Place, by lives_at, under a Being
    let class_only = retype(update_node("home", Some("Sign"), None), false).unwrap_err();
    assert!(class_only.contains("lives_at"), "{class_only}");
    let property_only = retype(update_node("home", None, Some("has_sign")), false).unwrap_err();
    assert!(property_only.contains("has_sign"), "{property_only}");
    assert!(retype(update_node("home", Some("Sign"), Some("has_sign")), false).is_ok());

    let unknown = retype(
        json!({"ChangeNodeType": {
            "node_id": "home", "datatype": "concept",
            "ontology_class": toy("Omen"), "parent_property": toy("has_omen")
        }}),
        false,
    )
    .unwrap_err();
    assert!(
        unknown.contains("Omen") || unknown.contains("has_omen"),
        "{unknown}"
    );
}

#[test]
fn retyping_a_node_rechecks_its_links_to_its_children() {
    // sign holds a Meaning by has_meaning, which runs from a Sign only: as a
    // Place (by lives_at, which a Being may have) it can't hold it
    let refused = retype(update_node("sign", Some("Place"), Some("lives_at")), false).unwrap_err();
    assert!(refused.contains("has_meaning"), "{refused}");
}

#[test]
fn a_retyped_property_is_on_the_edge_as_on_the_node() {
    // The edge's ontologyproperty is what Arches reads; it was left stale
    let graph = retype(update_node("home", Some("Sign"), Some("has_sign")), false).unwrap();
    let home = graph.find_node_by_alias("home").unwrap();
    let edge = graph
        .edges
        .iter()
        .find(|e| e.rangenode_id == home.nodeid)
        .unwrap();
    assert_eq!(
        home.parentproperty.as_deref(),
        Some(toy("has_sign").as_str())
    );
    assert_eq!(
        edge.ontologyproperty.as_deref(),
        Some(toy("has_sign").as_str())
    );
}

#[test]
fn retyping_is_unchecked_without_a_validator_and_strict_refuses_blanks() {
    let unchecked = apply_mutations(
        &host_with_sign(),
        serde_json::from_value(json!([update_node("home", Some("Sign"), None)])).unwrap(),
        MutatorOptions::default(),
    );
    assert!(unchecked.is_ok());

    // loose has no property: lenient skips the check, strict refuses it
    assert!(retype(update_node("loose", Some("Place"), None), false).is_ok());
    let strict = retype(update_node("loose", Some("Place"), None), true).unwrap_err();
    assert!(strict.contains("no property"), "{strict}");
}
