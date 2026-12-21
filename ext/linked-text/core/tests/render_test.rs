//! linked-text through alizarin-core, as a native binding uses it: its handler
//! and render Derive function registered over the C ABI, the shared fixture's
//! tree converted to tiles (coercion checking its links), its on-render
//! function run, and its links cached. The bindings check the same from
//! `tests/data/linked-text/fixture.json`.

use std::sync::Arc;

use serde_json::{json, Value};

use alizarin_core::graph_model_access::GraphModelAccess;
use alizarin_core::json_conversion::{tree_to_tiles_from_json, TreeToTilesOptions};
use alizarin_core::{ResourceInstanceWrapperCore, StaticGraph};
use alizarin_linked_text_core::{c_abi, resource_id};

const COMPUTE_TILES: &str = "60000000-0000-0000-0000-000000000002";

fn fixture() -> Value {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../../tests/data/linked-text/fixture.json"
    );
    serde_json::from_str(&std::fs::read_to_string(path).expect("fixture")).expect("fixture JSON")
}

fn register() {
    unsafe {
        alizarin_core::extension_abi::register_handler_from_ptr(
            c_abi::linked_text_handler_type_info(),
        )
        .expect("handler registers");
        alizarin_core::derive_abi::register_derive_provider_from_ptr(
            c_abi::render_derive_provider_info(),
        )
        .expect("provider registers");
    }
}

/// The fixture's graph, with its on-render declarations.
fn graph(fixture: &Value) -> StaticGraph {
    let graph = alizarin_core::graph_mutator::apply_mutations_create_from_json(
        &fixture["mutations"].to_string(),
        None,
    )
    .expect("graph builds");
    let mut raw = serde_json::to_value(&graph).unwrap();
    let nodegroup = |alias: &str| -> Value {
        raw["nodes"]
            .as_array()
            .unwrap()
            .iter()
            .find(|n| n["alias"] == alias)
            .map(|n| n["nodegroup_id"].clone())
            .unwrap_or_else(|| panic!("no node {alias}"))
    };
    let functions: Vec<Value> = fixture["functions"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| {
            json!({
                "id": f["id"], "function_id": COMPUTE_TILES, "graph_id": graph.graphid,
                "config": {
                    "provider": f["provider"], "mode": f["mode"], "member_of": "base",
                    "nodegroup": nodegroup(f["target"].as_str().unwrap()),
                    "sources": f["sources"].as_array().unwrap().iter()
                        .map(|s| nodegroup(s.as_str().unwrap())).collect::<Vec<_>>(),
                    "nodes": f["nodes"],
                },
            })
        })
        .collect();
    raw["functions_x_graphs"] = Value::Array(functions);
    serde_json::from_value(raw).expect("graph with functions")
}

fn node_id(graph: &StaticGraph, alias: &str) -> String {
    graph
        .nodes
        .iter()
        .find(|n| n.alias.as_deref() == Some(alias))
        .map(|n| n.nodeid.clone())
        .unwrap()
}

/// The fixture's resource, loaded, and its graph.
fn loaded() -> (
    ResourceInstanceWrapperCore,
    Arc<GraphModelAccess>,
    StaticGraph,
    Value,
) {
    register();
    let fixture = fixture();
    let graph = graph(&fixture);
    let registry = alizarin_core::extension_abi::build_extension_registry_from_registered();
    let resource = tree_to_tiles_from_json(
        &fixture["tree"].to_string(),
        &graph,
        &TreeToTilesOptions {
            resource_id: None,
            id_key: None,
            from_camel: false,
            strict: true,
            random_ids: false,
            scopes: None,
            tile_namespace: None,
        },
        Some(&registry),
        None,
    )
    .expect("tree converts");
    let resource = &resource.business_data.resources[0];
    let model =
        alizarin_core::registry::register_model(Arc::new(graph.clone()), true).expect("model");
    let mut core = ResourceInstanceWrapperCore::new(graph.graphid.clone());
    core.load_permitted_tiles(resource.tiles.clone().unwrap_or_default(), &model);
    (core, model, graph, fixture)
}

fn rendered<'a>(core: &'a ResourceInstanceWrapperCore, node: &str) -> Vec<&'a Value> {
    core.tiles()
        .map(|t| t.values().filter_map(|tile| tile.data.get(node)).collect())
        .unwrap_or_default()
}

#[test]
fn rendering_waits_for_human_readable_output() {
    let (mut core, model, graph, fixture) = loaded();
    let description = node_id(&graph, "description_rendered");
    assert!(
        rendered(&core, &description).is_empty(),
        "nothing renders on load"
    );

    core.derive_on_render(&model);
    let expected = &fixture["expected"];
    let found = rendered(&core, &description);
    assert_eq!(found.len(), 1);
    for (lang, text) in expected["description_rendered"].as_object().unwrap() {
        assert_eq!(found[0][lang]["value"], *text, "description in {lang}");
    }

    let mut notes: Vec<&str> = rendered(&core, &node_id(&graph, "note_rendered"))
        .iter()
        .map(|v| v["en"]["value"].as_str().unwrap())
        .collect();
    notes.sort();
    let mut want: Vec<&str> = expected["note_rendered"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap())
        .collect();
    want.sort();
    assert_eq!(notes, want, "each note renders from its own tile");

    // Never stored.
    assert!(core
        .stored_tiles()
        .iter()
        .all(|t| !t.data.contains_key(&description)));
}

#[test]
fn a_rendered_tile_sits_under_its_source_tile() {
    let (mut core, model, graph, _) = loaded();
    core.derive_on_render(&model);
    let tiles = core.tiles().unwrap();
    let text = node_id(&graph, "note_text");
    let note_rendered = node_id(&graph, "note_rendered");
    for tile in tiles
        .values()
        .filter(|t| t.data.contains_key(&note_rendered))
    {
        let parent = &tiles[tile.parenttile_id.as_deref().expect("parented")];
        let source = parent.data[&text]["en"]["value"].as_str().unwrap();
        let out = tile.data[&note_rendered]["en"]["value"].as_str().unwrap();
        assert_eq!(
            source.starts_with("Surveyed"),
            out.starts_with("Surveyed"),
            "{out} renders {source}"
        );
    }
}

#[test]
fn links_are_cached_as_related_resources() {
    let (core, _, graph, fixture) = loaded();
    let registry = alizarin_core::StaticResourceRegistry::new();
    let build = core.value_cache(&registry, None).expect("cache builds");
    let models = json!({
        "place": "91ace000-0000-4000-8000-000000000001",
        "company": "c0000000-0000-4000-8000-000000000001",
    });
    for (alias, targets) in fixture["expected"]["linked"].as_object().unwrap() {
        let node = node_id(&graph, alias);
        let mut found: Vec<&str> = build
            .unknown_references
            .iter()
            .filter(|r| r.node_id == node)
            .map(|r| r.referenced_id.as_str())
            .collect();
        found.sort();
        let mut want: Vec<&str> = Vec::new();
        for (target, id) in targets.as_object().unwrap() {
            let (model, key) = target.split_once('/').unwrap();
            assert_eq!(resource_id(models[model].as_str().unwrap(), key), *id);
            want.push(id.as_str().unwrap());
        }
        want.sort();
        assert_eq!(found, want, "{alias} links");
    }
}

#[test]
fn a_link_without_a_known_model_fails_conversion() {
    register();
    let fixture = fixture();
    let graph = graph(&fixture);
    let registry = alizarin_core::extension_abi::build_extension_registry_from_registered();
    let convert = |text: &str| {
        tree_to_tiles_from_json(
            &json!({"resourceinstanceid": "d0c00000-0000-4000-8000-0000000000bb", "description": text})
                .to_string(),
            &graph,
            &TreeToTilesOptions {
                resource_id: None,
                id_key: None,
                from_camel: false,
                strict: true,
                random_ids: false,
                scopes: None,
                tile_namespace: None,
            },
            Some(&registry),
            None,
        )
    };
    let bare = convert("See [[derry]]").expect_err("a bare name fails");
    assert!(bare.contains("needs a model"), "{bare}");
    let unknown = convert("See [[person/ann]]").expect_err("an unknown model fails");
    assert!(unknown.contains("no model 'person'"), "{unknown}");
}
