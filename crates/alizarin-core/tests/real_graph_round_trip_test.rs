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
    // The descriptors too: the fixture's are as Arches exports them, the
    // placeholder where there's no descriptions tile (B-14)
    for resource in resources() {
        let name = &resource["resourceinstance"]["name"];
        let tree = tree_of(&resource, &graph);
        let back = round_trip(&tree, &graph);
        let again = tree_of(&serde_json::to_value(&back).unwrap(), &graph);
        assert_eq!(tree, again, "{name}");
    }
}

#[test]
fn arches_own_exports_survive_a_round_trip_through_the_tree() {
    // Arches' test exports (`tests/data/arches-upstream/`, from
    // `scripts/fixtures/arches_upstream.py`). The tree alone could come back
    // equal and empty (as it did while their nodes had no aliases), so every
    // tile must come back too.
    for case in ["data_types", "jsonld", "resource_export", "spatial_views"] {
        let graph = serde_json::from_str::<GraphWrapper>(&data(&format!(
            "arches-upstream/{case}/graph.json"
        )))
        .unwrap()
        .graph
        .remove(0);
        let file: Value =
            serde_json::from_str(&data(&format!("arches-upstream/{case}/business_data.json")))
                .unwrap();
        // Descriptors aside (`_name` and the like): the way back computes
        // them, where some exports stored none; output parity pins them
        let without_descriptors = |mut tree: Value| {
            tree.as_object_mut()
                .unwrap()
                .retain(|k, _| !k.starts_with('_'));
            tree
        };
        for resource in file["business_data"]["resources"].as_array().unwrap() {
            let id = &resource["resourceinstance"]["resourceinstanceid"];
            let tree = tree_of(resource, &graph);
            let back = round_trip(&tree, &graph);
            let tiles = resource["tiles"].as_array().unwrap().len();
            assert_eq!(
                back.tiles.as_ref().map_or(0, Vec::len),
                tiles,
                "{case} {id}"
            );
            let again = tree_of(&serde_json::to_value(&back).unwrap(), &graph);
            assert_eq!(
                without_descriptors(tree),
                without_descriptors(again),
                "{case} {id}"
            );
        }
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
fn an_outer_node_with_nothing_under_it_round_trips_as_its_own_value() {
    // monument_name_type (a reference) has a child, monument_name_metatype;
    // with the child empty the tree writes the type's value alone, not
    // {"_": ...}, and tree → tiles must read it back as that value
    let graph = monument();
    let mut resource = resources()[2].clone();
    let metatype = graph
        .nodes
        .iter()
        .find(|n| n.alias.as_deref() == Some("monument_name_metatype"))
        .unwrap()
        .nodeid
        .clone();
    resource["tiles"][0]["data"]
        .as_object_mut()
        .unwrap()
        .remove(&metatype);
    let tree = tree_of(&resource, &graph);
    assert!(tree["monument_names"][0]["monument_name_type"].is_array());
    let back = round_trip(&tree, &graph);
    let again = tree_of(&serde_json::to_value(&back).unwrap(), &graph);
    assert_eq!(tree, again);
}

#[test]
fn a_mixed_outer_node_entry_is_an_error_when_strict() {
    // Neither an entry (a key no child has) nor the node's own value (a key
    // a child has): strict refuses it, naming the stray key
    let graph = monument();
    let mut tree = tree_of(&resources()[2], &graph);
    tree["monument_names"][0]["monument_name_type"] =
        serde_json::json!({"monument_name_metatype": null, "stray": 1});
    let err = tree_to_tiles_with_options(
        &tree,
        &graph,
        true,
        None,
        false,
        true,
        true,
        None,
        ValidationMode::Off,
    )
    .unwrap_err();
    assert!(
        err.contains("Unknown field 'stray' in 'monument_name_type'"),
        "{err}"
    );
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
