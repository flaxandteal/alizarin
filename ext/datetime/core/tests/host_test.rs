//! duration and relative-time through alizarin-core, as a native binding uses
//! them: the handlers registered over the C ABI, a node's config checked by
//! graph mutations, a tree converted to tiles, its values displayed with the
//! node's config, and a query bound read on the node's scale.

use serde_json::{json, Value};

use alizarin_core::graph_mutator::{apply_mutations, create_skeleton_graph, MutatorOptions};
use alizarin_core::json_conversion::{tree_to_tiles_from_json, TreeToTilesOptions};
use alizarin_core::node_config::NodeConfigManager;
use alizarin_core::type_serialization::SerializationContext;
use alizarin_core::StaticGraph;
use alizarin_datetime_core::c_abi;
use alizarin_extension_api::IndexClass;

fn register() {
    unsafe {
        for info in [
            c_abi::duration_handler_type_info(),
            c_abi::relative_time_handler_type_info(),
        ] {
            alizarin_core::extension_abi::register_handler_from_ptr(info)
                .expect("handler registers");
        }
    }
}

fn mutate(graph: &StaticGraph, mutations: Value) -> Result<StaticGraph, String> {
    let options = MutatorOptions {
        autocreate_widget: false,
        ..MutatorOptions::default()
    };
    apply_mutations(graph, serde_json::from_value(mutations).unwrap(), options)
        .map_err(|e| e.to_string())
}

fn add(alias: &str, datatype: &str, config: Value) -> Value {
    json!({"AddNode": {
        "parent_alias": "voyage", "alias": alias, "name": alias, "cardinality": "1",
        "datatype": datatype, "ontology_class": null, "parent_property": "",
        "description": null, "config": config, "options": {}
    }})
}

/// A mutation giving the `length` node `config` (merged with what it has).
fn update_length(config: Value) -> Value {
    json!([{"UpdateNode": {
        "node_id": "length", "config": config, "options": {}
    }}])
}

/// A voyage: its length in quarter-days (precision 2 of a day), and the
/// day it made landfall, counted from its departure.
fn voyage() -> StaticGraph {
    register();
    let skeleton = create_skeleton_graph("Voyage", "voyage", true, None);
    mutate(
        &skeleton,
        json!([
            add("length", "duration", json!({"unit": "day", "precision": 2})),
            add(
                "landfall",
                "relative-time",
                json!({"unit": "day", "epochDefault": "departure"})
            ),
        ]),
    )
    .unwrap()
}

fn node_config(graph: &StaticGraph, alias: &str) -> Value {
    let node = graph.find_node_by_alias(alias).unwrap();
    serde_json::to_value(&node.config).unwrap()
}

#[test]
fn a_nodes_config_is_checked_and_its_scale_fixed() {
    let graph = voyage();
    let refused = mutate(
        &graph,
        json!([add("bad", "duration", json!({"unit": "week"}))]),
    )
    .unwrap_err();
    assert!(refused.contains("unknown unit 'week'"), "{refused}");

    let refused = mutate(&graph, update_length(json!({"precision": 3}))).unwrap_err();
    assert!(refused.contains("fixed once set"), "{refused}");
    let labelled = mutate(&graph, update_length(json!({"label": "at sea"}))).unwrap();
    assert_eq!(node_config(&labelled, "length")["label"], "at sea");
}

#[test]
fn a_tree_converts_and_displays_on_its_nodes_scale() {
    let graph = voyage();
    let registry = alizarin_core::extension_abi::build_extension_registry_from_registered();
    let tree = json!({"length": "P8DT6H", "landfall": "P7D"});
    let converted = tree_to_tiles_from_json(
        &tree.to_string(),
        &graph,
        &TreeToTilesOptions {
            resource_id: None,
            id_key: None,
            from_camel: false,
            strict: true,
            random_ids: true,
            scopes: None,
            tile_namespace: None,
        },
        Some(&registry),
        None,
    )
    .expect("tree converts");
    let tiles = converted.business_data.resources[0].tiles.clone().unwrap();
    let value = |alias: &str| -> Value {
        let id = &graph.find_node_by_alias(alias).unwrap().nodeid;
        tiles.iter().find_map(|t| t.data.get(id).cloned()).unwrap()
    };
    assert_eq!(value("length"), json!({"ticks": 825}));
    assert_eq!(value("landfall"), json!({"ticks": 7}));

    // Displayed through core, which hands the handler the node's config.
    let node = graph.find_node_by_alias("length").unwrap();
    let config = NodeConfigManager::config_for_node("duration", &node.config);
    let ctx = SerializationContext {
        node_config: config.as_ref(),
        ..SerializationContext::empty()
    };
    let shown = registry.render_display("duration", &json!({"ticks": 36}), "en", Some(&ctx));
    // 36 hundredths of a day.
    assert_eq!(shown.unwrap(), Some("PT8H38M24S".to_string()));

    // As every binding's extension_render_display: the node's raw config.
    let raw = node_config(&graph, "length");
    let shown =
        registry.render_display_with_config("duration", &json!({"ticks": 36}), "en", Some(&raw));
    assert_eq!(shown.unwrap(), Some("PT8H38M24S".to_string()));
}

/// A value embedded in rendered text (linked-text's `{{#.length}}`) is shown
/// as its node shows it: this extension's handler, by the node's display,
/// which may change once set.
#[test]
fn a_value_in_rendered_text_is_shown_by_its_node() {
    let graph = mutate(
        &voyage(),
        update_length(json!({"display": "friendly:verbose"})),
    )
    .expect("the display may change");
    let mut configs = alizarin_core::node_config::NodeConfigManager::new();
    configs.build_from_graph(&graph);
    let registry = alizarin_core::extension_abi::build_extension_registry_from_registered();
    let ctx = SerializationContext {
        extension_registry: Some(&registry),
        ..SerializationContext::empty()
    };
    // Stored values, as tree conversion gives them (see above).
    let part = |alias: &str, ticks: u32| {
        let node = graph.find_node_by_alias(alias).unwrap();
        json!({"datatype": node.datatype, "value": {"ticks": ticks},
               "fallback": format!("{{{{#.{alias}}}}}"), "node": node.nodeid})
    };
    let text = json!({"en": {"value": "as written", "direction": "ltr", "parts": [
        "lasting ", part("length", 825), ", landing at ", part("landfall", 7),
    ]}});
    let shown = alizarin_core::rendered_text::show(
        &text,
        &alizarin_core::SerializationOptions::display("en"),
        &ctx,
        Some(&configs),
    );
    // `landfall` has no display set: ISO.
    assert_eq!(
        shown.as_deref(),
        Some("lasting 8 days 6 hours, landing at P7D")
    );
}

#[test]
fn a_query_bound_is_read_as_the_values_were() {
    let graph = voyage();
    let registry = alizarin_core::extension_abi::build_extension_registry_from_registered();
    let config = node_config(&graph, "length");
    let bounds = |raw: &str| {
        alizarin_core::quantize::ordered_bounds(&registry, "duration", raw, Some(&config))
    };
    assert_eq!(bounds("P8DT6H"), Some((825, 825)));
    assert_eq!(bounds("PT36H"), Some((150, 150)));
    assert_eq!(bounds("PT1H"), None, "between ticks");
    assert_eq!(bounds("P1M"), None, "a calendar unit");
}

#[test]
fn a_field_is_ordered_whatever_one_value_holds() {
    // A host classifies a field by asking for a null value's spec; without a
    // class from the handler, core would fall back to DetailOnly.
    let graph = voyage();
    let registry = alizarin_core::extension_abi::build_extension_registry_from_registered();
    let landfall = node_config(&graph, "landfall");
    for (datatype, config) in [
        ("duration", node_config(&graph, "length")),
        ("relative-time", landfall.clone()),
    ] {
        let spec = alizarin_core::datatype_index_spec(
            datatype,
            &Value::Null,
            Some(&config),
            Some(&registry),
        );
        assert_eq!(spec.class, IndexClass::Ordered, "{datatype}");
        assert!(spec.keys.is_empty(), "{datatype}");
    }
    // A value on another epoch than the node's: the field's class, no key.
    let other = alizarin_core::datatype_index_spec(
        "relative-time",
        &json!({"ticks": 7, "epoch": "return"}),
        Some(&landfall),
        Some(&registry),
    );
    assert_eq!(other.class, IndexClass::Ordered);
    assert!(other.keys.is_empty());
}
