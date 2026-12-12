//! Realigning a schema, phase 2: `MoveNode` and the `Move` rule
//! (`notes/realign-design.md`, "Moving between groups"). A monument whose
//! `postcode` moves out of `details` into `location.addresses`, as in the
//! design's example, and whose groups move under one another.

use alizarin_core::graph_mutator::{apply_mutations, create_skeleton_graph, MutatorOptions};
use alizarin_core::realign::{
    apply_tile_transform, apply_tile_transform_in_context, plan_realignment, RealignError,
    RealignStep, TileTransform,
};
use alizarin_core::StaticTile;
use alizarin_core::{allocate_multi_tile_id, canonical_tile_id, StaticGraph, StaticResource};
use serde_json::{json, Value};

fn options() -> MutatorOptions {
    MutatorOptions {
        autocreate_widget: false,
        ..MutatorOptions::default()
    }
}

fn add(parent: &str, alias: &str, datatype: &str, cardinality: &str) -> Value {
    json!({"AddNode": {
        "parent_alias": parent, "alias": alias, "name": alias, "cardinality": cardinality,
        "datatype": datatype, "ontology_class": null, "parent_property": "",
        "description": null, "config": null, "options": {}
    }})
}

/// monument
///   details (1): postcode, note, extra (semantic, in details' group): aside
///   location (1)
///     addresses (n): street
fn monument() -> StaticGraph {
    let skeleton = create_skeleton_graph("Monument", "monument", true, None);
    let mutations = json!([
        add("monument", "details", "semantic", "1"),
        add("details", "postcode", "string", "1"),
        add("details", "note", "string", "1"),
        add("details", "extra", "semantic", "1"),
        add("extra", "aside", "string", "1"),
        add("monument", "location", "semantic", "1"),
        add("location", "addresses", "semantic", "n"),
        add("addresses", "street", "string", "1"),
    ]);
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

fn group(graph: &StaticGraph, alias: &str) -> String {
    graph
        .find_node_by_alias(alias)
        .unwrap()
        .nodegroup_id
        .clone()
        .unwrap()
}

fn text(value: &str) -> Value {
    json!({"en": {"value": value, "direction": "ltr"}})
}

fn tile(graph: &StaticGraph, tileid: &str, ng: &str, parent: Option<&str>, data: Value) -> Value {
    json!({
        "tileid": tileid, "nodegroup_id": group(graph, ng), "parenttile_id": parent,
        "resourceinstance_id": "r1", "sortorder": null, "data": data
    })
}

fn resource(graph: &StaticGraph, tiles: Vec<Value>) -> StaticResource {
    serde_json::from_value(json!({
        "resourceinstance": {
            "resourceinstanceid": "r1", "graph_id": graph.graphid, "name": "R",
            "graph_publication_id": graph.publication.as_ref().unwrap()["publicationid"]
        },
        "tiles": tiles
    }))
    .unwrap()
}

/// A details tile with a postcode, a location tile, and `addresses` address
/// tiles under it
fn with_addresses(graph: &StaticGraph, addresses: usize) -> StaticResource {
    let mut tiles = vec![
        tile(
            graph,
            "t-details",
            "details",
            None,
            json!({id(graph, "postcode"): text("BT1 1AA"), id(graph, "note"): text("listed")}),
        ),
        tile(graph, "t-location", "location", None, json!({})),
    ];
    for k in 0..addresses {
        tiles.push(tile(
            graph,
            &format!("t-address-{k}"),
            "addresses",
            Some("t-location"),
            json!({id(graph, "street"): text("Main St")}),
        ));
    }
    resource(graph, tiles)
}

fn move_step(node: &str, parent: &str, placement: Option<&str>) -> RealignStep {
    let data = placement.map(|p| json!({"Move": {"node": node, "placement": p}}));
    serde_json::from_value(json!({"Graph": {
        "mutation": {"MoveNode": {"node_id": node, "parent_id": parent, "parent_property": ""}},
        "data": data
    }}))
    .unwrap()
}

fn plan(
    graph: &StaticGraph,
    steps: &[RealignStep],
) -> Result<(StaticGraph, TileTransform), RealignError> {
    plan_realignment(graph, steps, &options(), None).map(|r| (r.graph, r.transform))
}

fn tile_of<'a>(resource: &'a StaticResource, tileid: &str) -> &'a StaticTile {
    resource
        .tiles
        .as_ref()
        .unwrap()
        .iter()
        .find(|t| t.tileid.as_deref() == Some(tileid))
        .unwrap()
}

#[test]
fn a_move_across_groups_needs_a_rule_and_one_within_does_not() {
    let graph = monument();
    let across = plan(&graph, &[move_step("postcode", "addresses", None)]);
    assert!(
        matches!(
            &across,
            Err(RealignError::MissingDataRule { needs: "Move", .. })
        ),
        "{across:?}"
    );
    // `extra` is in details' group: no tile changes
    let (after, transform) = plan(&graph, &[move_step("note", "extra", None)]).unwrap();
    assert!(transform.rules.is_empty());
    assert_eq!(group(&after, "note"), group(&graph, "details"));
}

#[test]
fn a_move_rule_goes_with_a_move_node_step() {
    let graph = monument();
    let step: RealignStep = serde_json::from_value(json!({"Graph": {
        "mutation": {"RenameNode": {"node_id": "note", "alias": "remark"}},
        "data": {"Move": {"node": "note", "placement": "ParentTile"}}
    }}))
    .unwrap();
    let planned = plan(&graph, &[step]);
    assert!(
        matches!(
            planned,
            Err(RealignError::MisplacedRule { rule: "Move", .. })
        ),
        "{planned:?}"
    );
}

#[test]
fn a_value_moves_into_the_one_tile_where_it_goes() {
    let graph = monument();
    let (after, transform) = plan(
        &graph,
        &[move_step("postcode", "addresses", Some("ParentTile"))],
    )
    .unwrap();
    // The node keeps its id and joins the addresses group
    assert_eq!(id(&after, "postcode"), id(&graph, "postcode"));
    assert_eq!(group(&after, "postcode"), group(&graph, "addresses"));

    let (moved, report) = apply_tile_transform(&with_addresses(&graph, 1), &transform).unwrap();
    let postcode = id(&graph, "postcode");
    assert_eq!(
        tile_of(&moved, "t-address-0").data[&postcode],
        text("BT1 1AA")
    );
    assert!(!tile_of(&moved, "t-details").data.contains_key(&postcode));
    assert_eq!(
        tile_of(&moved, "t-details").data[&id(&graph, "note")],
        text("listed")
    );
    assert_eq!(report.rules[0].values_moved, 1);
    assert_eq!(report.rules[0].tiles_created, 0);
}

#[test]
fn parent_tile_refuses_several_and_new_tile_makes_one() {
    let graph = monument();
    let (_, parent_tile) = plan(
        &graph,
        &[move_step("postcode", "addresses", Some("ParentTile"))],
    )
    .unwrap();
    let several = apply_tile_transform(&with_addresses(&graph, 2), &parent_tile);
    assert!(
        several
            .as_ref()
            .is_err_and(|e| e.contains("has 2 tiles where one is needed")),
        "{several:?}"
    );

    let (_, new_tile) = plan(
        &graph,
        &[move_step("postcode", "addresses", Some("NewTile"))],
    )
    .unwrap();
    let (moved, report) = apply_tile_transform(&with_addresses(&graph, 2), &new_tile).unwrap();
    assert_eq!(report.rules[0].tiles_created, 1);
    let made: Vec<&StaticTile> = moved
        .tiles
        .as_ref()
        .unwrap()
        .iter()
        .filter(|t| t.data.contains_key(&id(&graph, "postcode")))
        .collect();
    assert_eq!(made.len(), 1);
    assert_eq!(made[0].parenttile_id.as_deref(), Some("t-location"));
    // A replay makes the same tile
    let (again, _) = apply_tile_transform(&with_addresses(&graph, 2), &new_tile).unwrap();
    assert_eq!(
        serde_json::to_value(&again.tiles).unwrap(),
        serde_json::to_value(&moved.tiles).unwrap()
    );
}

#[test]
fn a_missing_tile_is_made_with_the_id_every_writer_gives_it() {
    let graph = monument();
    // Multi-valued: the first free slot
    let (_, transform) = plan(
        &graph,
        &[move_step("postcode", "addresses", Some("ParentTile"))],
    )
    .unwrap();
    let (moved, report) = apply_tile_transform(&with_addresses(&graph, 0), &transform).unwrap();
    assert_eq!(report.rules[0].tiles_created, 1);
    let addresses = group(&graph, "addresses");
    let (expected, _) = allocate_multi_tile_id(None, "r1", &addresses, 0, |_| false);
    let made = tile_of(&moved, &expected);
    assert_eq!(made.parenttile_id.as_deref(), Some("t-location"));

    // Single-valued: the canonical id
    let (_, transform) = plan(
        &graph,
        &[move_step("postcode", "location", Some("ParentTile"))],
    )
    .unwrap();
    let only_details = resource(
        &graph,
        vec![tile(
            &graph,
            "t-details",
            "details",
            None,
            json!({id(&graph, "postcode"): text("BT1 1AA")}),
        )],
    );
    let (moved, _) = apply_tile_transform(&only_details, &transform).unwrap();
    let location = tile_of(
        &moved,
        &canonical_tile_id("r1", &group(&graph, "location"), None),
    );
    assert_eq!(location.data[&id(&graph, "postcode")], text("BT1 1AA"));
}

#[test]
fn a_moved_group_takes_its_tiles_renumbered_and_reported() {
    let graph = monument();
    let (after, transform) = plan(
        &graph,
        &[move_step("location", "details", Some("ParentTile"))],
    )
    .unwrap();
    assert_eq!(
        after
            .nodegroups
            .iter()
            .find(|ng| ng.nodegroupid == group(&graph, "location"))
            .unwrap()
            .parentnodegroup_id,
        Some(group(&graph, "details"))
    );
    let (moved, report) = apply_tile_transform(&with_addresses(&graph, 1), &transform).unwrap();
    // Single-valued, so keyed on its new parent: renumbered, and reported
    let renumbered = canonical_tile_id("r1", &group(&graph, "location"), Some("t-details"));
    assert_eq!(report.rules[0].tiles_reparented, 1);
    assert_eq!(
        report.rules[0].tiles_renamed.get("t-location"),
        Some(&renumbered)
    );
    assert_eq!(
        tile_of(&moved, &renumbered).parenttile_id.as_deref(),
        Some("t-details")
    );
    // The multi-valued tile under it keeps its id, under the new one
    assert_eq!(
        tile_of(&moved, "t-address-0").parenttile_id.as_deref(),
        Some(renumbered.as_str())
    );
}

#[test]
fn a_layer_writes_only_its_own_tiles() {
    let graph = monument();
    let everything = with_addresses(&graph, 1);
    let (layer, context): (Vec<StaticTile>, Vec<StaticTile>) = everything
        .tiles
        .clone()
        .unwrap()
        .into_iter()
        .partition(|t| t.tileid.as_deref() == Some("t-details"));
    let mut details_layer = everything.clone();
    details_layer.tiles = Some(layer);

    // The postcode's tile is in the other layer
    let (_, transform) = plan(
        &graph,
        &[move_step("postcode", "addresses", Some("ParentTile"))],
    )
    .unwrap();
    let into_context = apply_tile_transform_in_context(&details_layer, &transform, &context);
    assert!(
        into_context
            .as_ref()
            .is_err_and(|e| e.contains("in another layer")),
        "{into_context:?}"
    );

    // A renumbered tile with a tile under it in the other layer
    let (location_layer, context): (Vec<StaticTile>, Vec<StaticTile>) = everything
        .tiles
        .clone()
        .unwrap()
        .into_iter()
        .partition(|t| t.tileid.as_deref() == Some("t-location"));
    let mut layer = everything.clone();
    layer.tiles = Some(location_layer);
    let (_, transform) = plan(
        &graph,
        &[move_step("location", "details", Some("ParentTile"))],
    )
    .unwrap();
    let stranded = apply_tile_transform_in_context(&layer, &transform, &context);
    assert!(
        stranded
            .as_ref()
            .is_err_and(|e| e.contains("renumbered by the move")),
        "{stranded:?}"
    );
}

fn step(mutation: Value, data: Option<Value>) -> RealignStep {
    serde_json::from_value(json!({"Graph": {"mutation": mutation, "data": data}})).unwrap()
}

fn merge(from: &str, into: &str, conflict: &str) -> RealignStep {
    step(
        json!({"DeleteNode": {"node_id": from}}),
        Some(json!({"Merge": {"from": from, "into": into, "conflict": conflict}})),
    )
}

#[test]
fn a_merge_goes_on_the_delete_of_its_from() {
    let graph = monument();
    // The delete needs a Drop or a Merge
    let bare = plan(
        &graph,
        &[step(json!({"DeleteNode": {"node_id": "note"}}), None)],
    );
    assert!(
        bare.as_ref()
            .is_err_and(|e| e.to_string().contains("Drop or Merge")),
        "{bare:?}"
    );
    // ... of the node it deletes
    let elsewhere = plan(
        &graph,
        &[step(
            json!({"DeleteNode": {"node_id": "aside"}}),
            Some(json!({"Merge": {"from": "note", "into": "postcode", "conflict": "Refuse"}})),
        )],
    );
    assert!(
        matches!(
            elsewhere,
            Err(RealignError::MissingDataRule { .. } | RealignError::MisplacedRule { .. })
        ),
        "{elsewhere:?}"
    );
    // Two datatypes, or a semantic node, don't merge
    let (with_count, _) = plan(
        &graph,
        &[step(add("details", "count", "number", "1"), None)],
    )
    .unwrap();
    let typed = plan(&with_count, &[merge("note", "count", "Refuse")]);
    assert!(
        typed
            .as_ref()
            .is_err_and(|e| e.to_string().contains("Map or Convert one first")),
        "{typed:?}"
    );
    // Deleting `extra` would delete `aside`'s values too
    let takes_more = plan(&graph, &[merge("extra", "note", "Refuse")]);
    assert!(
        matches!(takes_more, Err(RealignError::InvalidRule { .. })),
        "{takes_more:?}"
    );
}

#[test]
fn a_merge_in_one_tile_settles_each_conflict_as_it_says() {
    let graph = monument();
    let both = with_addresses(&graph, 0);
    let (postcode, note) = (id(&graph, "postcode"), id(&graph, "note"));

    let (after, refuse) = plan(&graph, &[merge("note", "postcode", "Refuse")]).unwrap();
    assert!(after.find_node_by_alias("note").is_none());
    let refused = apply_tile_transform(&both, &refuse);
    assert!(
        refused
            .as_ref()
            .is_err_and(|e| e.contains("Merge is set to refuse")),
        "{refused:?}"
    );

    let (_, prefer_into) = plan(&graph, &[merge("note", "postcode", "PreferInto")]).unwrap();
    let (kept, report) = apply_tile_transform(&both, &prefer_into).unwrap();
    let details = tile_of(&kept, "t-details");
    assert_eq!(details.data[&postcode], text("BT1 1AA"));
    assert!(!details.data.contains_key(&note));
    assert_eq!(
        (report.rules[0].values_moved, report.rules[0].values_dropped),
        (0, 1)
    );

    let (_, prefer_from) = plan(&graph, &[merge("note", "postcode", "PreferFrom")]).unwrap();
    let (replaced, _) = apply_tile_transform(&both, &prefer_from).unwrap();
    assert_eq!(
        tile_of(&replaced, "t-details").data[&postcode],
        text("listed")
    );

    // No conflict where `into` is empty
    let only_note = resource(
        &graph,
        vec![tile(
            &graph,
            "t-details",
            "details",
            None,
            json!({&note: text("listed")}),
        )],
    );
    let (merged, report) = apply_tile_transform(&only_note, &refuse).unwrap();
    assert_eq!(
        tile_of(&merged, "t-details").data[&postcode],
        text("listed")
    );
    assert_eq!(report.rules[0].values_moved, 1);
}

#[test]
fn a_merge_into_a_list_adds_an_entry_and_a_merged_group_goes() {
    let graph = monument();
    // Into a multi-valued group: an entry of its own
    let (_, transform) = plan(&graph, &[merge("note", "street", "Refuse")]).unwrap();
    let (merged, report) = apply_tile_transform(&with_addresses(&graph, 1), &transform).unwrap();
    let streets: Vec<&Value> = merged
        .tiles
        .as_ref()
        .unwrap()
        .iter()
        .filter_map(|t| t.data.get(&id(&graph, "street")))
        .collect();
    assert_eq!(streets, vec![&text("Main St"), &text("listed")]);
    assert_eq!(report.rules[0].tiles_created, 1);

    // From a group of its own (`former`, n): its values join `note`, and its
    // tiles go with the group
    let (with_former, _) = plan(
        &graph,
        &[step(add("monument", "former", "string", "n"), None)],
    )
    .unwrap();
    let former = |k: usize, value: &str| {
        tile(
            &with_former,
            &format!("t-former-{k}"),
            "former",
            None,
            json!({id(&with_former, "former"): text(value)}),
        )
    };
    let details = tile(&graph, "t-details", "details", None, json!({}));
    let (_, transform) = plan(&with_former, &[merge("former", "note", "Refuse")]).unwrap();
    let one = resource(&with_former, vec![details.clone(), former(0, "a mill")]);
    let (merged, report) = apply_tile_transform(&one, &transform).unwrap();
    assert_eq!(merged.tiles.as_ref().unwrap().len(), 1);
    assert_eq!(
        tile_of(&merged, "t-details").data[&id(&graph, "note")],
        text("a mill")
    );
    assert_eq!(report.rules[0].tiles_dropped, 1);
    // Two entries into one single-valued field: the conflict rule decides
    let two = resource(
        &with_former,
        vec![details, former(0, "a mill"), former(1, "a forge")],
    );
    assert!(apply_tile_transform(&two, &transform).is_err());
}

#[test]
fn a_move_fills_a_field_of_each_entry_it_moves() {
    let graph = monument();
    // A value into a new address tile, whose street is filled
    let (_, transform) = plan(
        &graph,
        &[step(
            json!({"MoveNode": {"node_id": "postcode", "parent_id": "addresses", "parent_property": ""}}),
            Some(json!({"Move": {
                "node": "postcode", "placement": "NewTile",
                "fill": [{"node": "street", "value": text("unknown")}]
            }})),
        )],
    )
    .unwrap();
    let (moved, report) = apply_tile_transform(&with_addresses(&graph, 1), &transform).unwrap();
    let made = moved
        .tiles
        .as_ref()
        .unwrap()
        .iter()
        .find(|t| t.data.contains_key(&id(&graph, "postcode")))
        .unwrap();
    assert_eq!(made.data[&id(&graph, "street")], text("unknown"));
    assert_eq!(report.rules[0].values_filled, 1);
    // The existing address is untouched
    assert_eq!(
        tile_of(&moved, "t-address-0").data[&id(&graph, "street")],
        text("Main St")
    );

    // A group moves, and a new field of it gets "the kind of role"
    let (_, transform) = plan(
        &graph,
        &[
            step(add("addresses", "kind", "string", "1"), None),
            step(
                json!({"MoveNode": {"node_id": "addresses", "parent_id": "details", "parent_property": ""}}),
                Some(json!({"Move": {
                    "node": "addresses", "placement": "ParentTile",
                    "fill": [{"node": "kind", "value": text("postal")}]
                }})),
            ),
        ],
    )
    .unwrap();
    let (moved, report) = apply_tile_transform(&with_addresses(&graph, 2), &transform).unwrap();
    assert_eq!(report.rules[0].values_filled, 2);
    let kinds = moved
        .tiles
        .as_ref()
        .unwrap()
        .iter()
        .filter(|t| t.nodegroup_id == group(&graph, "addresses"))
        .filter(|t| t.parenttile_id.as_deref() == Some("t-details"))
        .count();
    assert_eq!(kinds, 2);

    // A fill of a field the move doesn't reach
    let stray = plan(
        &graph,
        &[step(
            json!({"MoveNode": {"node_id": "postcode", "parent_id": "addresses", "parent_property": ""}}),
            Some(json!({"Move": {
                "node": "postcode", "placement": "NewTile",
                "fill": [{"node": "note", "value": text("x")}]
            }})),
        )],
    );
    assert!(
        matches!(stray, Err(RealignError::InvalidRule { rule: "Move", .. })),
        "{stray:?}"
    );
}

#[test]
fn a_node_cannot_move_beneath_itself_or_under_a_value() {
    let graph = monument();
    let mutate = |node: &str, parent: &str| {
        apply_mutations(
            &graph,
            serde_json::from_value(json!([{"MoveNode": {"node_id": node, "parent_id": parent, "parent_property": ""}}])).unwrap(),
            options(),
        )
    };
    assert!(mutate("location", "street").is_err_and(|e| e.contains("beneath it")));
    assert!(mutate("note", "postcode").is_err_and(|e| e.contains("only a semantic node")));
    assert!(mutate("note", "monument").is_err_and(|e| e.contains("a group of its own")));
}
