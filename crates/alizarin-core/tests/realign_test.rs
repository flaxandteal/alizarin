//! Realigning a schema, phase 1 (`notes/realign-design.md`): a person model
//! whose free-text `status` becomes a term, as in Rós Madair's trial, and a
//! repeatable `aliases` field.

use alizarin_core::graph_mutator::{apply_mutations, create_skeleton_graph, MutatorOptions};
use alizarin_core::realign::{
    apply_tile_transform, plan_realignment, undecided_values, CollapseKeep, MapEntry, RealignError,
    RealignStep, TileTransform,
};
use alizarin_core::{StaticGraph, StaticResource};
use serde_json::{json, Value};

fn options() -> MutatorOptions {
    // No widgets, so ChangeNodeType may retype a node
    MutatorOptions {
        autocreate_widget: false,
        ..MutatorOptions::default()
    }
}

fn add(alias: &str, datatype: &str, cardinality: &str) -> Value {
    json!({"AddNode": {
        "parent_alias": "person", "alias": alias, "name": alias, "cardinality": cardinality,
        "datatype": datatype, "ontology_class": null, "parent_property": "",
        "description": null, "config": null, "options": {}
    }})
}

fn person() -> StaticGraph {
    let skeleton = create_skeleton_graph("Person", "person", true, None);
    let mutations = json!([add("status", "string", "1"), add("aliases", "string", "n")]);
    apply_mutations(
        &skeleton,
        serde_json::from_value(mutations).unwrap(),
        options(),
    )
    .unwrap()
}

fn id(graph: &StaticGraph, alias: &str) -> String {
    graph.find_node_by_alias(alias).unwrap().nodeid.clone()
}

fn publication(graph: &StaticGraph) -> Value {
    graph.publication.as_ref().unwrap()["publicationid"].clone()
}

/// A resource of `graph`: a status, and two aliases (sortorder 1 then 0)
fn resource(graph: &StaticGraph, status: &str) -> StaticResource {
    let tile = |tileid: &str, node: &str, value: Value, sortorder: Option<i32>| {
        json!({
            "tileid": tileid, "nodegroup_id": id(graph, node), "parenttile_id": null,
            "resourceinstance_id": "r1", "sortorder": sortorder,
            "data": {id(graph, node): value}
        })
    };
    serde_json::from_value(json!({
        "resourceinstance": {
            "resourceinstanceid": "r1", "graph_id": graph.graphid, "name": "R",
            "graph_publication_id": publication(graph)
        },
        "tiles": [
            tile("t-status", "status", json!({"en": {"value": status, "direction": "ltr"}}), None),
            tile("t-alias-1", "aliases", json!({"en": {"value": "Bob", "direction": "ltr"}}), Some(1)),
            tile("t-alias-0", "aliases", json!({"en": {"value": "Robert", "direction": "ltr"}}), Some(0)),
        ]
    }))
    .unwrap()
}

fn text(value: &str) -> Value {
    json!({"en": {"value": value, "direction": "ltr"}})
}

fn step(mutation: Value, data: Option<Value>) -> RealignStep {
    serde_json::from_value(json!({"Graph": {"mutation": mutation, "data": data}})).unwrap()
}

fn plan(graph: &StaticGraph, steps: &[RealignStep]) -> Result<TileTransform, RealignError> {
    plan_realignment(graph, steps, &options(), None).map(|r| r.transform)
}

const DECEASED: &str = "0e0e0e0e-0000-4000-8000-0000000000d1";
const LEADER: &str = "0e0e0e0e-0000-4000-8000-0000000000d2";

fn retype_status(table: Vec<(&str, &str)>) -> RealignStep {
    let table: Vec<MapEntry> = table
        .into_iter()
        .map(|(from, to)| MapEntry {
            from: text(from),
            to: json!(to),
        })
        .collect();
    step(
        json!({"ChangeNodeType": {"node_id": "status", "datatype": "concept"}}),
        Some(json!({"Map": {"node": "status", "table": table}})),
    )
}

#[test]
fn a_step_that_may_leave_values_behind_needs_a_rule() {
    let graph = person();
    let bare = |mutation: Value| plan(&graph, &[step(mutation, None)]).unwrap_err();
    for (mutation, needs) in [
        (
            json!({"ChangeNodeType": {"node_id": "status", "datatype": "concept"}}),
            "Map, Convert or Drop",
        ),
        (json!({"DeleteNode": {"node_id": "aliases"}}), "Drop"),
        (
            json!({"ChangeCardinality": {"node_id": "aliases", "cardinality": "1"}}),
            "Collapse",
        ),
    ] {
        let error = bare(mutation).to_string();
        assert!(error.contains(needs), "{error}");
    }
    // A rule for another node doesn't count
    let wrong_node = step(
        json!({"DeleteNode": {"node_id": "aliases"}}),
        Some(json!({"Drop": {"node": "status"}})),
    );
    assert!(plan(&graph, &[wrong_node]).is_err());
}

#[test]
fn text_becomes_a_term_by_a_map_the_caller_decides() {
    let graph = person();
    let resource = resource(&graph, "leads the Brackenfolk");

    // A partial table: what's left is the caller's to decide
    let partial = plan(&graph, &[retype_status(vec![("dead", DECEASED)])]).unwrap();
    assert_ne!(partial.from_publication, partial.to_publication);
    let undecided = undecided_values(&resource, &partial).unwrap();
    assert_eq!(
        undecided.get(&id(&graph, "status")),
        Some(&vec![text("leads the Brackenfolk")])
    );
    let refused = apply_tile_transform(&resource, &partial).unwrap_err();
    assert!(refused.contains("undecided"), "{refused}");

    // Decided: applied, and the resource now names the new model version
    let full = plan(
        &graph,
        &[retype_status(vec![
            ("dead", DECEASED),
            ("leads the Brackenfolk", LEADER),
        ])],
    )
    .unwrap();
    assert!(undecided_values(&resource, &full).unwrap().is_empty());
    let (after, report) = apply_tile_transform(&resource, &full).unwrap();
    let status = after.tiles.as_ref().unwrap()[0].data[&id(&graph, "status")].clone();
    assert_eq!(status, json!(LEADER));
    assert_eq!(report.rules[0].values_mapped, 1);
    assert_eq!(
        after.resourceinstance.graph_publication_id,
        full.to_publication
    );
}

#[test]
fn a_transform_applies_only_to_its_model_version() {
    let graph = person();
    let transform = plan(&graph, &[retype_status(vec![("dead", DECEASED)])]).unwrap();

    let mut other = resource(&graph, "dead");
    other.resourceinstance.graph_publication_id = Some("another-version".to_string());
    assert!(apply_tile_transform(&other, &transform)
        .unwrap_err()
        .contains("another-version"));

    // No version named, as Arches exports have it: the caller's choice of
    // transform states it
    let mut unversioned = resource(&graph, "dead");
    unversioned.resourceinstance.graph_publication_id = None;
    let (after, report) = apply_tile_transform(&unversioned, &transform).unwrap();
    assert!(report.unversioned);
    assert_eq!(
        after.resourceinstance.graph_publication_id,
        transform.to_publication
    );
}

#[test]
fn delete_drops_and_collapse_keeps_one() {
    let graph = person();
    let resource = resource(&graph, "dead");
    let tiles_of = |r: &StaticResource, alias: &str| -> Vec<String> {
        r.tiles
            .as_ref()
            .unwrap()
            .iter()
            .filter(|t| t.nodegroup_id == id(&graph, alias))
            .filter_map(|t| t.tileid.clone())
            .collect()
    };

    let delete = plan(
        &graph,
        &[step(
            json!({"DeleteNode": {"node_id": "aliases"}}),
            Some(json!({"Drop": {"node": "aliases"}})),
        )],
    )
    .unwrap();
    let (after, report) = apply_tile_transform(&resource, &delete).unwrap();
    assert!(tiles_of(&after, "aliases").is_empty());
    assert_eq!(tiles_of(&after, "status"), ["t-status"]);
    assert_eq!(
        (
            report.rules[0].tiles_dropped,
            report.rules[0].values_dropped
        ),
        (2, 2)
    );

    let collapse = |keep: CollapseKeep| {
        let keep = serde_json::to_value(keep).unwrap();
        plan(
            &graph,
            &[step(
                json!({"ChangeCardinality": {"node_id": "aliases", "cardinality": "1"}}),
                Some(json!({"Collapse": {"node": "aliases", "keep": keep}})),
            )],
        )
        .unwrap()
    };
    let (first, _) = apply_tile_transform(&resource, &collapse(CollapseKeep::First)).unwrap();
    assert_eq!(tiles_of(&first, "aliases"), ["t-alias-0"]);
    let (last, _) = apply_tile_transform(&resource, &collapse(CollapseKeep::Last)).unwrap();
    assert_eq!(tiles_of(&last, "aliases"), ["t-alias-1"]);
    assert!(apply_tile_transform(&resource, &collapse(CollapseKeep::Refuse)).is_err());
}

#[test]
fn a_resource_whose_tiles_arent_all_loaded_is_refused() {
    // Lazily loaded: transforming the tiles in memory and stamping the new
    // model version would leave the rest unrealigned
    let graph = person();
    let mut lazy = resource(&graph, "dead");
    lazy.tiles_loaded = Some(false);
    let transform = plan(&graph, &[retype_status(vec![("dead", DECEASED)])]).unwrap();
    assert!(apply_tile_transform(&lazy, &transform)
        .unwrap_err()
        .contains("not loaded"));
    assert!(undecided_values(&lazy, &transform).is_err());
}

#[test]
fn a_tile_whose_parent_is_in_another_layer_is_left_alone() {
    // Removing one group's tiles takes the tiles under them, not a tile whose
    // parent this layer doesn't hold
    let graph = person();
    let mut layer = resource(&graph, "dead");
    layer.tiles.as_mut().unwrap()[0].parenttile_id = Some("t-in-another-layer".to_string());
    let delete = plan(
        &graph,
        &[step(
            json!({"DeleteNode": {"node_id": "aliases"}}),
            Some(json!({"Drop": {"node": "aliases"}})),
        )],
    )
    .unwrap();
    let (after, _) = apply_tile_transform(&layer, &delete).unwrap();
    assert_eq!(after.tiles.as_ref().unwrap().len(), 1);
}

/// `status` retyped to a number, through text in English with `.` as the
/// decimal mark; `exceptions` are the caller's decisions
fn status_to_number(exceptions: Value) -> RealignStep {
    step(
        json!({"ChangeNodeType": {"node_id": "status", "datatype": "number"}}),
        Some(json!({"Convert": {
            "node": "status",
            "via": {"name": "string-to-number@1", "params": {"language": "en", "decimal_mark": "."}},
            "exceptions": exceptions
        }})),
    )
}

#[test]
fn a_retype_converts_by_a_named_conversion_and_the_caller_settles_the_rest() {
    let graph = person();
    let transform = plan(&graph, &[status_to_number(json!([]))]).unwrap();

    let (converted, report) = apply_tile_transform(&resource(&graph, "40"), &transform).unwrap();
    let status = id(&graph, "status");
    let tile = |r: &StaticResource| r.tiles.as_ref().unwrap()[0].data[&status].clone();
    assert_eq!(tile(&converted), json!(40));
    assert_eq!(
        (
            report.rules[0].values_converted,
            report.rules[0].values_mapped
        ),
        (1, 0)
    );

    // A value the conversion has no answer for is undecided, never guessed
    let forty = resource(&graph, "about forty");
    assert_eq!(
        undecided_values(&forty, &transform).unwrap()[&status],
        vec![text("about forty")]
    );
    let refused = apply_tile_transform(&forty, &transform);
    assert!(
        refused.as_ref().is_err_and(|e| e.contains("undecided")),
        "{refused:?}"
    );

    // ... until the caller decides it
    let settled = plan(
        &graph,
        &[status_to_number(
            json!([{"from": text("about forty"), "to": 40}]),
        )],
    )
    .unwrap();
    let (converted, report) = apply_tile_transform(&forty, &settled).unwrap();
    assert_eq!(tile(&converted), json!(40));
    assert_eq!(
        (
            report.rules[0].values_converted,
            report.rules[0].values_mapped
        ),
        (0, 1)
    );
}

#[test]
fn a_conversion_must_fit_the_retype_and_state_its_parameters() {
    let graph = person();
    let with = |name: &str, params: Value, datatype: &str| {
        plan(
            &graph,
            &[step(
                json!({"ChangeNodeType": {"node_id": "status", "datatype": datatype}}),
                Some(
                    json!({"Convert": {"node": "status", "via": {"name": name, "params": params}}}),
                ),
            )],
        )
    };
    // Another pair of datatypes
    let other = with("number-to-string@1", json!({}), "number");
    assert!(
        matches!(
            other,
            Err(RealignError::InvalidRule {
                rule: "Convert",
                ..
            })
        ),
        "{other:?}"
    );
    // A parameter left out: none has a default
    let unstated = with("string-to-number@1", json!({"decimal_mark": "."}), "number");
    assert!(
        unstated
            .as_ref()
            .is_err_and(|e| e.to_string().contains("needs the parameter language")),
        "{unstated:?}"
    );
    // Not in the catalogue
    let unknown = with("string-to-number@9", json!({}), "number");
    assert!(unknown.is_err());
    // Only with a ChangeNodeType of its node
    let misplaced = plan(
        &graph,
        &[step(
            json!({"DeleteNode": {"node_id": "status"}}),
            Some(
                json!({"Convert": {"node": "status", "via": {"name": "string-to-number@1", "params": {}}}}),
            ),
        )],
    );
    assert!(misplaced.is_err());
    // Plain text in a stated language
    let plain = with(
        "string-to-non-localized-string@1",
        json!({"language": "en"}),
        "non-localized-string",
    )
    .unwrap();
    let (converted, _) = apply_tile_transform(&resource(&graph, "alive"), &plain).unwrap();
    assert_eq!(
        converted.tiles.as_ref().unwrap()[0].data[&id(&graph, "status")],
        json!("alive")
    );
}
