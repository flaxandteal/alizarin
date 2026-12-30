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

/// The resources a display names related resources from: the fixture's
/// `related`, in a registry as a binding's resource store holds them.
fn names(fixture: &Value) -> alizarin_core::StaticResourceRegistry {
    let related: Vec<alizarin_core::StaticResource> =
        serde_json::from_value(fixture["related"].clone()).expect("related resources");
    let mut registry = alizarin_core::StaticResourceRegistry::new();
    registry.merge_from_resources(&related, false, false);
    registry
}

/// A rendered value in `lang` as a binding's display shows it: each value
/// part by its node's config, naming resources from `names`.
fn shown(
    value: &Value,
    lang: &str,
    graph: &StaticGraph,
    names: Option<&alizarin_core::StaticResourceRegistry>,
) -> String {
    let mut configs = alizarin_core::node_config::NodeConfigManager::new();
    configs.build_from_graph(graph);
    let extensions = alizarin_core::extension_abi::build_extension_registry_from_registered();
    let ctx = alizarin_core::type_serialization::SerializationContext {
        resource_resolver: names
            .map(|n| n as &dyn alizarin_core::type_serialization::ResourceDisplayResolver),
        extension_registry: Some(&extensions),
        ..alizarin_core::type_serialization::SerializationContext::empty()
    };
    let options = alizarin_core::SerializationOptions::display(lang);
    alizarin_core::rendered_text::show(value, &options, &ctx, Some(&configs)).unwrap_or_else(|| {
        alizarin_core::type_serialization::serialize_value("string", value, &options, None)
            .value
            .as_str()
            .unwrap_or_default()
            .to_string()
    })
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
    let names = names(&fixture);
    let expected = &fixture["expected"];
    let found = rendered(&core, &description);
    assert_eq!(found.len(), 1);
    for (lang, text) in expected["description_rendered"].as_object().unwrap() {
        assert_eq!(
            shown(found[0], lang, &graph, Some(&names)),
            *text,
            "description in {lang}"
        );
    }

    let mut notes: Vec<String> = rendered(&core, &node_id(&graph, "note_rendered"))
        .iter()
        .map(|v| shown(v, "en", &graph, Some(&names)))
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

/// Given no resources to name: an unlabelled link shows `model/key`, and a
/// resource-instance embed is left as written, never as an id. Read as a
/// plain string, the rendered value is the same: text as written.
#[test]
fn without_names_links_show_their_keys() {
    let (mut core, model, graph, _) = loaded();
    core.derive_on_render(&model);
    let description = rendered(&core, &node_id(&graph, "description_rendered"));
    let en = shown(description[0], "en", &graph, None);
    assert!(en.contains("walled, near {{#.site}};"), "{en}");
    let as_written = description[0]["en"]["value"].as_str().unwrap();
    assert!(as_written.contains("near {{#.site}};"), "{as_written}");
    assert!(description[0]["en"]["parts"].is_array());
    let notes: Vec<String> = rendered(&core, &node_id(&graph, "note_rendered"))
        .iter()
        .map(|v| shown(v, "en", &graph, None))
        .collect();
    assert!(
        notes.contains(&"Mapped by Thomas Phillips near place/culmore".to_string()),
        "{notes:?}"
    );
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
fn layers_declarations_merge_with_every_layers_sources() {
    use alizarin_linked_text_core::render::merge_declarations;
    let config =
        |sources: Value| json!({"provider": "linked-text", "nodegroup": "t", "sources": sources});
    // Topmost first, then each lower layer's new ones.
    let merged =
        merge_declarations(&[config(json!(["b", "a"])), config(json!(["a", "c"]))]).unwrap();
    assert_eq!(merged, config(json!(["b", "a", "c"])));
    // A layer without sources adds none, and none anywhere stays none.
    let bare = json!({"provider": "linked-text", "nodegroup": "t"});
    let merged = merge_declarations(&[bare.clone(), config(json!(["a"]))]).unwrap();
    assert_eq!(merged, config(json!(["a"])));
    assert_eq!(
        merge_declarations(&[bare.clone(), bare.clone()]).unwrap(),
        bare
    );
    // Anything else has to agree, a key one lacks included.
    let mut other = config(json!(["a"]));
    other["nodegroup"] = json!("u");
    let error = merge_declarations(&[config(json!(["a"])), other]).unwrap_err();
    assert!(error.contains("differ in `nodegroup`"), "{error}");
    let mut extra = config(json!(["a"]));
    extra["overwrite"] = json!(false);
    let error = merge_declarations(&[config(json!(["a"])), extra]).unwrap_err();
    assert!(error.contains("differ in `overwrite`"), "{error}");
}

#[test]
fn a_layered_graph_renders_with_every_layers_sources() {
    use alizarin_core::instance_wrapper_core::ModelAccess;
    use alizarin_core::GraphLookup;
    register();
    let fixture = fixture();
    // Its own id: the registries are process-wide.
    let mut base = graph(&fixture);
    base.graphid = "d0c00000-0000-4000-8000-0000000000a1".to_string();
    let nodegroup = |alias: &str| {
        base.nodes
            .iter()
            .find(|n| n.alias.as_deref() == Some(alias))
            .and_then(|n| n.nodegroup_id.clone())
            .unwrap()
    };
    let (title, description, caption, target) = (
        nodegroup("title"),
        nodegroup("description"),
        nodegroup("caption"),
        nodegroup("description_rendered"),
    );
    // An overlay declaring the description's function again, its text
    // embedding the title, so with the title as a source.
    let overlay = |change: &dyn Fn(&mut Value)| {
        let mut overlay = base.clone();
        overlay.graphid = "d0c00000-0000-4000-8000-0000000000a2".to_string();
        let mut function = base
            .functions_x_graphs
            .iter()
            .flatten()
            .find(|f| f.id == "fxg-description")
            .unwrap()
            .clone();
        function.config["sources"] = json!([title]);
        change(&mut function.config);
        overlay.functions_x_graphs = Some(vec![function]);
        Arc::new(overlay)
    };

    alizarin_core::register_layered_graph(Arc::new(base.clone()), vec![overlay(&|_| {})])
        .expect("registers");
    let graph = alizarin_core::get_graph(&base.graphid).unwrap();
    let functions = graph.functions_x_graphs();
    let function = functions
        .iter()
        .find(|f| f.id == "fxg-description")
        .unwrap();
    assert_eq!(
        function.config["sources"],
        json!([title, description, caption])
    );

    // A lazy resource fetches every layer's sources before rendering.
    let model = alizarin_core::registry::register_model(graph, true).expect("model");
    let mut core = ResourceInstanceWrapperCore::new(base.graphid.clone());
    core.set_lazy(true);
    let to_fetch = core.nodegroups_to_fetch(&target, &*model as &dyn ModelAccess);
    for source in [&title, &description, &caption] {
        assert!(to_fetch.contains(source), "{to_fetch:?}");
    }

    // Declarations that disagree on more than their sources don't register.
    let error = alizarin_core::register_layered_graph(
        Arc::new(base.clone()),
        vec![overlay(&|config| {
            config["nodes"]["source"] = json!("note_text");
        })],
    )
    .unwrap_err();
    assert!(error.contains("fxg-description"), "{error}");
    assert!(error.contains("differ in `nodes`"), "{error}");
}

#[test]
fn sibling_layers_each_add_link_targets() {
    use alizarin_core::GraphLookup;
    register();
    let fixture = fixture();
    // Its own id: the registries are process-wide.
    let mut base = graph(&fixture);
    base.graphid = "d0c00000-0000-4000-8000-0000000000a3".to_string();
    base.functions_x_graphs = None;
    let description = node_id(&base, "description");
    // Each overlay re-describes the text node, mapping one more model: links
    // into a model only that layer has.
    let overlay = |id: &str, slug: &str, graph_id: &str| {
        let mut overlay = base.clone();
        overlay.graphid = id.to_string();
        let node = overlay
            .nodes
            .iter_mut()
            .find(|n| n.nodeid == description)
            .unwrap();
        node.config = [("models".to_string(), json!({ slug: graph_id }))]
            .into_iter()
            .collect();
        Arc::new(overlay)
    };
    alizarin_core::register_layered_graph(
        Arc::new(base.clone()),
        vec![
            overlay(
                "d0c00000-0000-4000-8000-0000000000a4",
                "person",
                "9e750000-0000-4000-8000-000000000001",
            ),
            overlay(
                "d0c00000-0000-4000-8000-0000000000a5",
                "ship",
                "5e190000-0000-4000-8000-000000000001",
            ),
        ],
    )
    .expect("registers");
    let graph = alizarin_core::get_graph(&base.graphid).unwrap();
    let config = graph.node_config_value(&description).cloned();
    let links = alizarin_linked_text_core::resolve_links(
        "[[place/derry]], [[company/acme]], [[person/ann]] and [[ship/argo]]",
        config.as_ref(),
    );
    assert_eq!(links.map(|l| l.len()), Ok(4), "{config:?}");

    // Two layers mapping one model to different graphs don't register, even
    // when not strict: the datatype refuses the merge.
    let error = alizarin_core::register_layered_graph_with(
        Arc::new(base.clone()),
        vec![overlay(
            "d0c00000-0000-4000-8000-0000000000a6",
            "place",
            "9e750000-0000-4000-8000-000000000002",
        )],
        false,
    )
    .unwrap_err();
    assert!(error.contains("node description"), "{error}");
    assert!(
        error.contains("model 'place' to different graphs"),
        "{error}"
    );
}

#[test]
fn a_link_to_an_unknown_model_fails_conversion_and_a_bare_name_is_words() {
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
    // A bare name is kept as written: no link, so no related resource.
    let bare = convert("See [[Derry]] or [[Derry|the city]]").expect("a bare name converts");
    let tile = &bare.business_data.resources[0].tiles.as_ref().unwrap()[0];
    let stored = serde_json::to_string(&tile.data).unwrap();
    assert!(
        stored.contains("See [[Derry]] or [[Derry|the city]]"),
        "{stored}"
    );
    let unknown = convert("See [[person/ann]]").expect_err("an unknown model fails");
    assert!(unknown.contains("no model 'person'"), "{unknown}");
}
