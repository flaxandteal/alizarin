//! Card serialisation from a wrapper's pseudo cache (`serialize_cards`, every
//! binding's `serializeRootCards`/`serializeCard`, and so both ORMs' card
//! traversal), on the output-parity fixture.

use std::sync::Arc;

use alizarin_core::graph_model_access::GraphModelAccess;
use alizarin_core::type_coercion::set_current_language;
use alizarin_core::{ResourceInstanceWrapperCore, StaticGraph, StaticResource};
use serde_json::{json, Value};

const DIR: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../tests/data/output-parity"
);

fn read(name: &str) -> String {
    std::fs::read_to_string(format!("{DIR}/{name}")).unwrap()
}

fn setup() -> (StaticGraph, GraphModelAccess, ResourceInstanceWrapperCore) {
    let graph = StaticGraph::from_json_string(&read("graph.json")).unwrap();
    let model = GraphModelAccess::new_eager(Arc::new(graph.clone()), true);
    let resource: StaticResource = serde_json::from_str(&read("resource.json")).unwrap();
    let mut core = ResourceInstanceWrapperCore::new(graph.graphid.clone());
    core.load_resource(resource, &model, true);
    let nodegroups: Vec<String> = graph
        .nodegroups
        .iter()
        .map(|ng| ng.nodegroupid.clone())
        .collect();
    core.populate(
        false,
        &nodegroups,
        graph.root.alias.as_deref().unwrap(),
        &model,
    )
    .unwrap();
    (graph, model, core)
}

/// The Name card's tile and its `name` widget's value.
fn name_card(core: &ResourceInstanceWrapperCore, model: &GraphModelAccess) -> (Value, Value) {
    let cards = core
        .serialize_cards(None, None, None, None, model, None)
        .unwrap();
    let card = cards
        .as_array()
        .unwrap()
        .iter()
        .find(|card| card["slug"] == "name")
        .unwrap()
        .clone();
    (card["tile_id"].clone(), card["widgets"][0]["value"].clone())
}

#[test]
fn cards_name_each_card_by_its_slug_and_find_each_instances_tile() {
    let (_, model, core) = setup();
    let cards = core
        .serialize_cards(None, None, None, None, &model, None)
        .unwrap();
    let slugs: Vec<&Value> = cards
        .as_array()
        .unwrap()
        .iter()
        .map(|card| &card["slug"])
        .collect();
    assert_eq!(slugs, vec![&json!("name"), &json!("part")]);
    let part = &cards[1];
    let tiles: Vec<&Value> = part["instances"]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| &i["tile_id"])
        .collect();
    assert_eq!(
        tiles,
        vec![
            &json!("0c0c0c0c-0000-4000-8000-000000000002"),
            &json!("0c0c0c0c-0000-4000-8000-000000000003")
        ]
    );
}

#[test]
fn cards_after_an_edit_show_the_edited_tile() {
    set_current_language("en");
    let (_, model, mut core) = setup();
    let (tile, _) = name_card(&core, &model);
    assert_eq!(tile, json!("0c0c0c0c-0000-4000-8000-000000000001"));

    // The edit drops the cache entries of the nodegroup it changed; the cards
    // rebuild them from the tiles rather than losing the card's tile.
    let ops: Vec<alizarin_core::EditOp> = serde_json::from_value(json!([
        {"op": "set", "tile": tile, "alias": "name", "value": "Dún"},
    ]))
    .unwrap();
    core.apply_edits(&ops, &model).unwrap();
    let (tile_after, value) = name_card(&core, &model);
    assert_eq!(tile_after, tile);
    assert_eq!(value["en"]["value"], json!("Dún"));
}
