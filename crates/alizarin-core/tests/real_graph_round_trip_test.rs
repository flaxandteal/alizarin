//! Tiles → tree → tiles → tree over a real Arches 8 graph (arches-her's
//! Monument, `tests/data/models/Monument.json`) and resources made against it
//! (`tests/data/monument/`, from `scripts/fixtures/monument_resources.py`):
//! every nodegroup filled, Heritage Item's orphans, and names only
//! (PARITY-RESEARCH.md, B-6).

use alizarin_core::graph::{StaticGraph, StaticResource};
use alizarin_core::{
    tiles_to_tree_from_json, tree_to_tiles_with_options, GraphWrapper, ValidationMode,
};
use serde_json::Value;
use std::path::PathBuf;

fn data(name: &str) -> String {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/data")
        .join(name);
    std::fs::read_to_string(path).unwrap()
}

fn monument() -> StaticGraph {
    serde_json::from_str::<GraphWrapper>(&data("models/Monument.json"))
        .unwrap()
        .graph
        .remove(0)
}

fn resources() -> Vec<Value> {
    let file: Value = serde_json::from_str(&data("monument/business_data.json")).unwrap();
    file["business_data"]["resources"]
        .as_array()
        .unwrap()
        .clone()
}

fn tree_of(resource: &Value, graph: &StaticGraph) -> Value {
    tiles_to_tree_from_json(&resource.to_string(), graph).unwrap()
}

fn round_trip(tree: &Value, graph: &StaticGraph) -> StaticResource {
    // strict, with `reference` and `bngcentrepoint` passed through as an
    // extension's datatypes, as the bindings do
    let (mut wrapper, _) = tree_to_tiles_with_options(
        tree,
        graph,
        true,
        None,
        false,
        true,
        true,
        None,
        ValidationMode::Off,
    )
    .unwrap();
    wrapper.business_data.resources.remove(0)
}

fn alias_of<'a>(graph: &'a StaticGraph, nodeid: &str) -> &'a str {
    graph
        .nodes
        .iter()
        .find(|n| n.nodeid == nodeid)
        .and_then(|n| n.alias.as_deref())
        .unwrap()
}

#[test]
fn a_real_graphs_tiles_survive_a_round_trip_through_the_tree() {
    let graph = monument();
    for resource in resources() {
        let name = resource["resourceinstance"]["name"]
            .as_str()
            .unwrap()
            .to_string();
        let mut tree = tree_of(&resource, &graph);
        let back = round_trip(&tree, &graph);
        let mut again = tree_of(&serde_json::to_value(&back).unwrap(), &graph);
        // Arches stores "Undefined" for a descriptor whose nodegroup has no
        // tile; alizarin leaves the template's placeholder (B-14, open)
        if !name.ends_with("of full") {
            assert_eq!(again["_description"], "<Description>", "{name}");
            for t in [&mut tree, &mut again] {
                t.as_object_mut().unwrap().remove("_description");
            }
        }
        assert_eq!(tree, again, "{name}");
    }
}

#[test]
fn a_reference_without_clm_stays_a_list() {
    // `reference` is a list datatype only once clm registers it; a leaf that
    // holds one value keeps its array whole either way
    let graph = monument();
    let resource = &resources()[2];
    let back = round_trip(&tree_of(resource, &graph), &graph);
    let tile = &back.tiles.as_ref().unwrap()[0];
    let original = &resource["tiles"][0]["data"];
    let mut references = 0;
    for (nodeid, value) in &tile.data {
        if value.is_array() || original[nodeid].is_array() {
            assert_eq!(value, &original[nodeid], "{}", alias_of(&graph, nodeid));
            references += 1;
        }
    }
    assert!(references > 0);
}

#[test]
fn an_orphans_parent_tile_is_written_on_the_way_back() {
    // geometry has no location_data tile in the input; tree → tiles writes
    // the empty parent tile, as Arches' get_blank_tile does, and nothing in
    // it shows in the tree (label-based graph v2's is_valid_semantic_node)
    let graph = monument();
    let resource = &resources()[1];
    let tree = tree_of(resource, &graph);
    assert_eq!(
        tree["location_data"]
            .as_object()
            .unwrap()
            .keys()
            .collect::<Vec<_>>(),
        ["geometry"]
    );
    let back = round_trip(&tree, &graph);
    let tiles = back.tiles.as_ref().unwrap();
    assert_eq!(tiles.len(), resource["tiles"].as_array().unwrap().len() + 1);
    let by_alias = |alias: &str| {
        tiles
            .iter()
            .find(|t| alias_of(&graph, &t.nodegroup_id) == alias)
            .unwrap()
    };
    let location = by_alias("location_data");
    assert_eq!(location.parenttile_id, None);
    assert_eq!(by_alias("geometry").parenttile_id, location.tileid);
}
