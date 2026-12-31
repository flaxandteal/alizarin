//! Output parity: core's serialisation of every static type is the one
//! definition of alizarin's output, and `tests/data/output-parity/expected.json`
//! records it for the fixture in that directory. Every binding is held to the
//! same file, byte for byte:
//!
//! - WASM and NAPI: `tests/dual-backend/outputParity.test.ts`
//! - Python: `crates/alizarin-python/tests/test_output_parity.py`
//!
//! Each entry is the compact JSON of `serde_json::to_value(x)`, so keys are in
//! `serde_json`'s sorted order, as a JS object built from it (NAPI, and WASM
//! through `js_json::to_value`) stringifies.
//!
//! A deliberate change to the output: rerun with `ALIZARIN_UPDATE_GOLDEN=1` and
//! review the diff of `expected.json`.

use alizarin_core::graph::{
    compose_resource_layers_from_json, lifecycle_state_from_json, transition_from_json,
};
use alizarin_core::realign::{
    apply_tile_transform_from_json, plan_realignment_json, undecided_values_from_json,
};
use alizarin_core::{
    added_node_id, batch_tiles_to_trees_from_json, cards_to_tree_from_json, grafted_id,
    tiles_to_tree_from_json, GraftedItem, GraphWrapper, NodeDefinition, StaticGraphMeta,
    StaticPublication, StaticResource, StaticTile, StaticTranslatableString,
};
use serde::Serialize;
use std::collections::BTreeMap;
use std::path::PathBuf;

/// Arches' Standard lifecycle, as in `graph.json`.
const ACTIVE: &str = "f75bb034-36e3-4ab4-8167-f520cf0b4c58";
const RETIRED: &str = "d95d9c0e-0e2c-4450-93a3-d788b91abcc8";
/// Fixes the ids `tree_to_tiles` gives cardinality-n tiles.
const TILE_NAMESPACE: &str = "0d0d0d0d-0000-4000-8000-000000000001";
/// A tree whose `name` (a string node) can't be coerced: `tiles:batch:dropped`.
const DROPPED_TREES: &str =
    r#"[{"resourceinstanceid": "0e0e0e0e-0000-4000-8000-000000000001", "name": true}]"#;
/// The RDM namespace the CSV fixtures' graph is built in.
const CSV_NAMESPACE: &str = "https://example.org/parity";
/// The values `realign:propose` proposes a Map for (the same literal in the
/// WASM, NAPI and Python tests).
const PROPOSE_VALUES: &str =
    r#"["fort", {"ga": {"value": "Ráth", "direction": "ltr"}}, ["Monument", "Fort"], "Castle"]"#;

fn dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/data/output-parity")
}

/// The cases in `tests/data/arches-upstream/` (`scripts/fixtures/arches_upstream.py`)
const UPSTREAM_CASES: [&str; 4] = ["data_types", "jsonld", "resource_export", "spatial_views"];

fn read(name: &str) -> String {
    std::fs::read_to_string(dir().join(name)).unwrap()
}

fn canonical<T: Serialize + ?Sized>(value: &T) -> String {
    serde_json::to_string(&serde_json::to_value(value).unwrap()).unwrap()
}

/// Every output the bindings are checked against, by label.
fn outputs() -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    let mut put = |label: String, json: String| {
        assert!(out.insert(label.clone(), json).is_none(), "{label} twice");
    };

    let graph_json = read("graph.json");
    let graph = serde_json::from_str::<GraphWrapper>(&graph_json)
        .unwrap()
        .graph
        .remove(0);
    put("graph".into(), canonical(&graph));
    // The graph read as its metadata: counts for its lists, Arches' other
    // fields kept as they came.
    let graph_value: serde_json::Value = serde_json::from_str(&graph_json).unwrap();
    let meta: StaticGraphMeta = serde_json::from_value(graph_value["graph"][0].clone()).unwrap();
    put("graph_meta".into(), canonical(&meta));
    put("graph.name".into(), canonical(&graph.name));
    put("graph.root".into(), canonical(&graph.root));
    for node in &graph.nodes {
        put(
            format!("node:{}", node.alias.as_deref().unwrap()),
            canonical(node),
        );
    }
    for nodegroup in &graph.nodegroups {
        put(
            format!("nodegroup:{}", nodegroup.nodegroupid),
            canonical(nodegroup),
        );
    }
    for edge in &graph.edges {
        put(format!("edge:{}", edge.edgeid), canonical(edge));
    }
    for card in graph.cards.as_deref().unwrap_or_default() {
        put(format!("card:{}", card.cardid), canonical(card));
        for constraint in &card.constraints {
            put(
                format!("constraint:{}", constraint.constraintid),
                canonical(constraint),
            );
        }
    }
    for cxnxw in graph.cards_x_nodes_x_widgets.as_deref().unwrap_or_default() {
        put(format!("cxnxw:{}", cxnxw.id), canonical(cxnxw));
    }
    for fxg in graph.functions_x_graphs.as_deref().unwrap_or_default() {
        put(format!("fxg:{}", fxg.id), canonical(fxg));
    }
    let publication: StaticPublication =
        serde_json::from_value(graph.publication.clone().unwrap()).unwrap();
    put("publication".into(), canonical(&publication));

    let resource: StaticResource = serde_json::from_str(&read("resource.json")).unwrap();
    put("resource".into(), canonical(&resource));
    let by_language: StaticResource =
        serde_json::from_str(&resource_descriptors_by_language()).unwrap();
    put("resource:by_language".into(), canonical(&by_language));
    put("resource.summary".into(), canonical(&resource.to_summary()));
    put(
        "resource.summary.metadata".into(),
        canonical(&resource.to_summary().to_metadata()),
    );
    put(
        "resource.from_summary".into(),
        canonical(&StaticResource::from_summary(&resource.to_summary())),
    );
    for tile in resource.tiles.as_deref().unwrap_or_default() {
        put(
            format!("tile:{}", tile.tileid.as_deref().unwrap()),
            canonical(tile),
        );
    }

    // Tiles to trees: by node, by card, and as a batch.
    let resource_json = read("resource.json");
    put(
        "tree".into(),
        canonical(&tiles_to_tree_from_json(&resource_json, &graph).unwrap()),
    );
    put(
        "tree:cards".into(),
        canonical(&cards_to_tree_from_json(&resource_json, &graph).unwrap()),
    );
    put(
        "trees:batch".into(),
        canonical(
            &batch_tiles_to_trees_from_json(&format!("[{resource_json}]"), Some(&graph), true)
                .unwrap(),
        ),
    );

    // Trees back to tiles, with a tile namespace so the ids are fixed, and
    // resources merged: the fixture with its layer copy (the same id).
    let tree =
        serde_json::to_string(&tiles_to_tree_from_json(&resource_json, &graph).unwrap()).unwrap();
    let single = alizarin_core::TreeToTilesOptions {
        strict: true,
        tile_namespace: Some(TILE_NAMESPACE),
        ..Default::default()
    };
    let tiles = alizarin_core::tree_to_tiles_from_json(&tree, &graph, &single, None, None);
    put("tiles:tree".into(), canonical(&tiles.unwrap()));
    // The same tree under a graph whose descriptors are a multicard
    // function's: placeholders by alias, then name, from any nodegroup.
    let multicard = alizarin_core::StaticGraph::from_json_string(&multicard_graph_json()).unwrap();
    let tiles = alizarin_core::tree_to_tiles_from_json(&tree, &multicard, &single, None, None);
    put(
        "descriptors:multicard".into(),
        canonical(
            &tiles.unwrap().business_data.resources[0]
                .resourceinstance
                .descriptors,
        ),
    );
    // In the languages the process asks for: "ga" has the name's Irish and
    // no text for nodes without one
    alizarin_core::set_descriptor_languages(vec!["en".into(), "ga".into()]).unwrap();
    let tiles = alizarin_core::tree_to_tiles_from_json(&tree, &multicard, &single, None, None);
    alizarin_core::set_descriptor_languages(vec!["en".into()]).unwrap();
    put(
        "descriptors:multicard:languages".into(),
        canonical(
            &tiles.unwrap().business_data.resources[0]
                .resourceinstance
                .descriptors,
        ),
    );
    let batch = alizarin_core::BatchOptions {
        graph_id: &graph.graphid,
        from_camel: false,
        strict: true,
        random_ids: false,
        resolve_markers: false,
        id_keys: None,
        scopes: None,
        tile_namespace: Some(TILE_NAMESPACE),
    };
    let trees = format!("[{tree}]");
    let tiles = alizarin_core::batch_trees_to_tiles_from_json(&trees, &graph, &batch, None, None);
    put("tiles:batch".into(), canonical(&tiles.unwrap()));
    // Not strict, a value that can't be coerced is left out, with a warning.
    let lenient = alizarin_core::BatchOptions {
        graph_id: &graph.graphid,
        from_camel: false,
        strict: false,
        random_ids: false,
        resolve_markers: false,
        id_keys: None,
        scopes: None,
        tile_namespace: Some(TILE_NAMESPACE),
    };
    let dropped =
        alizarin_core::batch_trees_to_tiles_from_json(DROPPED_TREES, &graph, &lenient, None, None);
    put("tiles:batch:dropped".into(), canonical(&dropped.unwrap()));
    let layer_json = read("resource-layer.json");
    // Batch merging unifies single-valued tiles by the registered graph, as
    // each binding has it registered.
    alizarin_core::registry::register_graph(&graph.graphid, std::sync::Arc::new(graph.clone()))
        .unwrap();
    put(
        "merged".into(),
        canonical(
            &alizarin_core::merge_resources_from_json(&format!("[{resource_json},{layer_json}]"))
                .unwrap(),
        ),
    );
    // Deterministic ids from fixed inputs, in the CSV fixtures' namespace.
    use alizarin_core::rdm_namespace as ns;
    ns::set_rdm_namespace(CSV_NAMESPACE).unwrap();
    let collection = ns::generate_collection_uuid_in_namespace("Name Types").unwrap();
    let concept =
        ns::generate_concept_uuid_from_str(&collection.to_string(), "Preferred Name").unwrap();
    let labels = std::collections::HashMap::from([
        ("en".to_string(), "Fort".to_string()),
        ("ga".to_string(), "Ráth".to_string()),
    ]);
    let ids = serde_json::json!({
        "namespace": ns::parse_rdm_namespace(CSV_NAMESPACE).unwrap().to_string(),
        "collection": collection.to_string(),
        "concept": concept.to_string(),
        "value": ns::generate_value_uuid(&concept.to_string(), "Preferred Name", "en").to_string(),
        "labels": ns::labels_to_deterministic_string(&labels),
        "uuidV5": alizarin_core::graph_mutator::generate_uuid_v5(("node", Some("g1")), "name"),
    });
    ns::clear_rdm_namespace();
    put("ids".into(), canonical(&ids));

    // RDM cache lookups over collection.json, on a cache and on the global
    // cache, as every binding's lookups return them.
    let collection: serde_json::Value = serde_json::from_str(&read("collection.json")).unwrap();
    let (cid, monument, fort) = (
        "parity-collection",
        "c0000000-0000-4000-8000-000000000001",
        "c0000000-0000-4000-8000-000000000002",
    );
    let mut cache = alizarin_core::RdmCache::new();
    cache
        .add_collection_from_json(cid, &collection["concepts"].to_string())
        .unwrap();
    let rdm = serde_json::json!({
        "collectionIds": cache.get_collection_ids(),
        "labelEn": cache.lookup_label(cid, fort, "en"),
        "labelGa": cache.lookup_label(cid, fort, "ga"),
        "labelMissing": cache.lookup_label(cid, "nope", "en"),
        "concept": cache.lookup_concept(cid, fort),
        "value": cache.lookup_value_info(cid, "v0000000-0000-4000-8000-000000000004"),
        "conceptIdForValue": cache.get_concept_id_for_value(cid, "v0000000-0000-4000-8000-000000000004"),
        "validValue": cache.validate_value(cid, "v0000000-0000-4000-8000-000000000003"),
        "invalidValue": cache.validate_value(cid, "nope"),
        "parent": cache.get_parent_id(cid, fort),
        "topParent": cache.get_parent_id(cid, monument),
    });
    put("rdm".into(), canonical(&rdm));
    alizarin_core::set_global_rdm_cache(cache);
    let global = serde_json::json!({
        "has": alizarin_core::has_global_rdm_cache(),
        "collectionIds": alizarin_core::global_rdm_get_collection_ids(),
        "hasCollection": alizarin_core::global_rdm_has_collection(cid),
        "label": alizarin_core::global_rdm_lookup_label(cid, fort, "ga"),
        "parent": alizarin_core::global_rdm_get_parent_id(cid, fort),
        "removed": alizarin_core::remove_from_global_rdm_cache(cid),
        "removedAgain": alizarin_core::remove_from_global_rdm_cache(cid),
        "hasCollectionAfter": alizarin_core::global_rdm_has_collection(cid),
    });
    alizarin_core::clear_global_rdm_cache();
    put("rdm:global".into(), canonical(&global));

    // Collection editing, on a cache and then the global cache: labels (plain,
    // multilingual, repeated) and a nested structure whose children keep
    // their order (Stripes before Mane), lookups by label, search, a SKOS
    // JSON collection, compositions.
    {
        use alizarin_core::{NestedLabels, RdmCache, RdmLabel};
        let colours = "c0c0c0c0-0000-4000-8000-000000000001";
        let skos_id = "c1c1c1c1-0000-4000-8000-000000000001";
        let labels =
            |json: serde_json::Value| -> Vec<RdmLabel> { serde_json::from_value(json).unwrap() };
        let mut cache = RdmCache::new();
        cache.add_collection(
            serde_json::from_value(
                serde_json::json!({"id": colours, "name": "Colours", "concepts": []}),
            )
            .unwrap(),
        );
        let added = cache
            .update_collection(
                colours,
                &labels(serde_json::json!(["Red", {"en": "Green", "ga": "Glas"}, " Red "])),
            )
            .unwrap();
        let nested =
            NestedLabels::from_json(r#"{"Zebra": {"Stripes": null, "Mane": null}, "Ant": null}"#)
                .unwrap();
        let added_nested = cache.update_collection_nested(colours, &nested).unwrap();
        let red = cache.lookup_by_label(colours, "red").unwrap().clone();
        let skos_dropped = cache.load_skos_json(&read("skos-collection.json")).unwrap();
        put(
            "skos:read".into(),
            canonical(
                &alizarin_core::read_skos_collections_json(&read("skos-collection.json")).unwrap(),
            ),
        );
        let editing = serde_json::json!({
            "skosDropped": skos_dropped,
            "added": added,
            "addedNested": added_nested,
            "allByLabel": cache.lookup_all_by_label(colours, "Red"),
            "byLabel": cache.lookup_by_label(colours, "glas"),
            "collection": cache.get_collection(colours),
            "collectionIds": cache.get_collection_ids(),
            "search": cache.search_all_owned("an", None),
            "skos": cache.get_collection(skos_id),
            "validConcept": [
                cache.validate_concept(colours, &red.id),
                cache.validate_concept(colours, "nope"),
            ],
        });
        put("rdm:editing".into(), canonical(&editing));

        alizarin_core::set_global_rdm_cache(cache);
        let red_value = red.pref_label["en"].id.clone();
        let global = serde_json::json!({
            "updated": alizarin_core::update_collection_in_global_rdm_cache(
                colours,
                &labels(serde_json::json!(["Blue", "Red"])),
            )
            .unwrap(),
            "updatedNested": alizarin_core::update_collection_nested_in_global_rdm_cache(
                colours,
                &NestedLabels::from_json(r#"{"Zebra": {"Hooves": null}}"#).unwrap(),
            )
            .unwrap(),
            "value": alizarin_core::global_rdm_lookup_value(colours, &red_value),
            "prefLabel": alizarin_core::global_rdm_concept_pref_label(colours, &red.id, "ga"),
            "skosAdded": alizarin_core::add_to_global_rdm_cache_from_skos_json(
                &read("skos-collection.json"),
            )
            .unwrap(),
            "composed": alizarin_core::compose_collections_in_global_rdm_cache(
                "c2c2c2c2-0000-4000-8000-000000000001",
                Some("Composed".into()),
                &[colours.to_string(), skos_id.to_string()],
            ),
            "composedFromCsv": alizarin_core::compose_collections_from_csv_in_global_rdm_cache(
                "target,sources,name\nc3c3c3c3-0000-4000-8000-000000000001,c2c2c2c2-0000-4000-8000-000000000001,Again\n",
            )
            .unwrap(),
            "collectionIds": alizarin_core::get_global_rdm_cache().unwrap().get_collection_ids(),
        });
        alizarin_core::clear_global_rdm_cache();
        put("rdm:globalEditing".into(), canonical(&global));
    }

    // A graph and its business data built from CSVs (csv/): the graph with
    // its collections, then the resources, multi-valued tile ids fixed by
    // the tile namespace.
    let csv = |name: &str| read(&format!("csv/{name}"));
    let built = alizarin_core::build_graph_from_model_csvs(
        &csv("graph.csv"),
        &csv("nodes.csv"),
        Some(&csv("collections.csv")),
        CSV_NAMESPACE,
        Default::default(),
    )
    .unwrap();
    let built = alizarin_core::GraphFromCsvs::from(built);
    put("csv:graph".into(), canonical(&built));
    let options = alizarin_core::csv_business_data_loader::BusinessDataCsvOptions {
        default_language: "en".into(),
        strict_concepts: true,
        uuid_namespace: Some(TILE_NAMESPACE.into()),
    };
    let business = alizarin_core::csv_business_data_loader::business_data_from_csv_json(
        &csv("business.csv"),
        &serde_json::to_string(&built.graph).unwrap(),
        &serde_json::to_string(&built.collections).unwrap(),
        options,
        None,
    );
    put("csv:business_data".into(), canonical(&business.unwrap()));
    // A load that succeeds with warnings (a column matching no node, and a
    // concept label that resolves to nothing, not strict) returns them.
    let lenient = alizarin_core::csv_business_data_loader::BusinessDataCsvOptions {
        default_language: "en".into(),
        strict_concepts: false,
        uuid_namespace: Some(TILE_NAMESPACE.into()),
    };
    let with_warnings = alizarin_core::csv_business_data_loader::business_data_from_csv_json(
        &csv("business-warnings.csv"),
        &serde_json::to_string(&built.graph).unwrap(),
        &serde_json::to_string(&built.collections).unwrap(),
        lenient,
        None,
    );
    put(
        "csv:business_data:warnings".into(),
        canonical(&with_warnings.unwrap()),
    );
    put(
        "csv:diagnostics".into(),
        canonical(
            &alizarin_core::csv_model_loader::validate_model_csvs_from_strings(
                &csv("graph.csv"),
                &csv("nodes.csv"),
                Some(&csv("collections.csv")),
            ),
        ),
    );

    // Bare tiles as a tree, against the registered graph; a tree's concept
    // labels to tiles against the CSV graph's own collections, as each
    // datatype resolves them (value ids, in the node's own collection).
    put(
        "tree:fromTiles".into(),
        canonical(
            &alizarin_core::build_tree_from_tiles(
                &serde_json::to_string(&resource.tiles).unwrap(),
                &resource.resourceinstance.resourceinstanceid,
                &graph.graphid,
            )
            .unwrap(),
        ),
    );
    {
        let graph_id =
            alizarin_core::register_graph_from_json(&serde_json::to_string(&built.graph).unwrap())
                .unwrap();
        // In the global RDM cache, as every binding can put them there.
        alizarin_core::clear_global_rdm_cache();
        alizarin_core::add_to_global_rdm_cache_from_skos_json(
            &serde_json::to_string(&built.collections).unwrap(),
        )
        .unwrap();
        let tree = serde_json::json!({
            "resourceinstanceid": "0c0c0c0c-0000-4000-8000-000000000001",
            "person_type": "Historical Figure",
            "names": [{"name_value": "John Smith", "name_type": "Preferred Name"}],
        });
        let opts = alizarin_core::json_conversion::TreeToTilesOptions {
            strict: true,
            tile_namespace: Some(TILE_NAMESPACE),
            ..Default::default()
        };
        let registered =
            alizarin_core::registry::registered_static_graph(&graph_id, "a test").unwrap();
        let tiles = alizarin_core::json_conversion::tree_to_tiles_from_json(
            &tree.to_string(),
            &registered,
            &opts,
            None,
            None,
        )
        .unwrap();
        put("tree:conceptTiles".into(), canonical(&tiles));
        // The same resource loaded as JSON, checked: clean as built, then with
        // person_type holding name_type's value (another collection's).
        let node_id = |alias: &str| {
            registered
                .nodes
                .iter()
                .find(|n| n.alias.as_deref() == Some(alias))
                .unwrap()
                .nodeid
                .clone()
        };
        let mut business = serde_json::to_value(&tiles).unwrap();
        let clean = alizarin_core::validate_concept_values_from_json(
            &business.to_string(),
            &graph_id,
            None,
        )
        .unwrap();
        let (person_type, name_type) = (node_id("person_type"), node_id("name_type"));
        let resource_tiles = business["business_data"]["resources"][0]["tiles"]
            .as_array_mut()
            .unwrap();
        let name_value = resource_tiles
            .iter()
            .find_map(|t| t["data"].get(&name_type).cloned())
            .unwrap();
        for tile in resource_tiles.iter_mut() {
            if let Some(v) = tile["data"].get_mut(&person_type) {
                *v = name_value.clone();
            }
        }
        let wrong = alizarin_core::validate_concept_values_from_json(
            &business.to_string(),
            &graph_id,
            None,
        )
        .unwrap();
        // The value cache of a resource with concepts and related resources
        // (the fixture resource, held, and one not): what every route builds,
        // populate_caches and the ORM's getValueCache alike.
        let cached_tree = serde_json::json!({
            "resourceinstanceid": "0c0c0c0c-0000-4000-8000-000000000002",
            "person_type": "Historical Figure",
            "occupations": ["Fictional Character", "Historical Figure"],
            "related_place": [{"resourceId": "0b0b0b0b-0000-4000-8000-000000000001"}],
            "related_people": [
                {"resourceId": "0b0b0b0b-0000-4000-8000-000000000001"},
                {"resourceId": "0d0d0d0d-0000-4000-8000-000000000009"},
            ],
        });
        let cached_tiles = alizarin_core::json_conversion::tree_to_tiles_from_json(
            &cached_tree.to_string(),
            &registered,
            &opts,
            None,
            None,
        )
        .unwrap();
        let mut held = alizarin_core::StaticResourceRegistry::new();
        held.merge_from_resources(std::slice::from_ref(&resource), true, true);
        let populated = held
            .populate_caches_from_json(
                &serde_json::to_string(&cached_tiles.business_data.resources).unwrap(),
                &registered,
                false,
                false,
                false,
            )
            .unwrap();
        put(
            "cache:value".into(),
            canonical(&populated.resources[0].cache),
        );
        put("cache:populated".into(), canonical(&populated));
        alizarin_core::clear_global_rdm_cache();
        put(
            "concepts:validation".into(),
            canonical(&serde_json::json!({"clean": clean, "wrong": wrong})),
        );
        // The concept nodes' aliases and collections, sorted by alias.
        let alias_map = alizarin_core::alias_to_collection_map_from_json(
            &serde_json::to_string(&built.graph).unwrap(),
            None,
            None,
            None,
        )
        .unwrap();
        // The collections a tree's labels need, sorted.
        let needed = alizarin_core::find_needed_collections(
            &serde_json::json!({
                "person_type": "Historical Figure",
                "names": [{"name_value": "John Smith", "name_type": "Preferred Name"}],
            }),
            &alias_map.clone().into_iter().collect(),
        );
        // The same, against the registered graph: every binding's
        // collections_for_tree.
        let registered =
            alizarin_core::register_graph_from_json(&serde_json::to_string(&built.graph).unwrap())
                .unwrap();
        let tree = r#"{"person_type": "Historical Figure",
            "names": [{"name_value": "John Smith", "name_type": "Preferred Name"}]}"#;
        assert_eq!(
            alizarin_core::collections_for_tree_json(tree, &registered).unwrap(),
            needed.iter().cloned().collect::<Vec<_>>()
        );
        put("labels:neededCollections".into(), canonical(&needed));
        put("labels:aliasMap".into(), canonical(&alias_map));
    }

    // Graphs built from instructions (CSV, and JSON), unstamped; then the CSV
    // one registered and read back through the registry: its schema, a
    // descriptor template set, its JSON and its export.
    {
        use alizarin_core::graph_mutator::{
            build_graph_from_instructions_csv_with_extensions, build_graph_from_instructions_json,
            MutatorOptions,
        };
        let options = MutatorOptions {
            skip_publication: true,
            ..Default::default()
        };
        let from_csv = build_graph_from_instructions_csv_with_extensions(
            &read("graph-instructions.csv"),
            options,
            None,
        )
        .unwrap();
        put("graph:fromCsv".into(), canonical(&from_csv));
        let from_json =
            build_graph_from_instructions_json(&read("graph-instructions.json")).unwrap();
        put("graph:fromInstructions".into(), canonical(&from_json));

        let id =
            alizarin_core::register_graph_from_json(&serde_json::to_string(&from_csv).unwrap())
                .unwrap();
        let schema = alizarin_core::registered_graph_schema(&id).unwrap();
        alizarin_core::override_registered_graph_descriptor_template(&id, "name", "<Name>")
            .unwrap();
        let registry = serde_json::json!({
            "id": id,
            "registered": alizarin_core::get_registered_graph_ids().contains(&id),
            "schema": schema,
            "json": alizarin_core::registered_graph_json(&id).unwrap(),
            "exported": alizarin_core::export_graphs(std::slice::from_ref(&id)).unwrap(),
        });
        alizarin_core::unregister_graph(&id);
        put("graph:registry".into(), canonical(&registry));
    }

    // The registered graph exported as prebuild files.
    let ids = [graph.graphid.clone()];
    let export = alizarin_core::build_prebuild_export(Some(&ids), None, "http://localhost/");
    put("export:prebuild".into(), canonical(&export.unwrap()));

    let batches = [resource_json.clone(), layer_json];
    let merged = alizarin_core::batch_merge_resources_from_json(&batches, false, false);
    put("merged:batch".into(), canonical(&merged.unwrap()));
    // The same two read from their files one at a time; and written to a file,
    // which then holds them as business data.
    let files = ["resource.json", "resource-layer.json"]
        .map(|name| dir().join(name).to_string_lossy().into_owned());
    let streamed = alizarin_core::streamed_merge_from_files(&files, 1, false, false, None).unwrap();
    put("merged:streamed".into(), canonical(&streamed));
    let written_to = std::env::temp_dir().join("alizarin-streamed-merge-golden.json");
    let out_path = written_to.to_string_lossy().into_owned();
    match alizarin_core::streamed_merge_from_files(&files, 1, false, false, Some(&out_path)) {
        Ok(alizarin_core::StreamedMerge::Written {
            warnings,
            output_path,
        }) => {
            assert_eq!(output_path, out_path);
            let alizarin_core::StreamedMerge::Merged(merged) = &streamed else {
                panic!("no output path, so merged in memory");
            };
            assert_eq!(warnings, merged.warnings);
            let written: serde_json::Value =
                serde_json::from_str(&std::fs::read_to_string(&written_to).unwrap()).unwrap();
            assert_eq!(
                written["business_data"]["resources"],
                serde_json::to_value(&merged.resources).unwrap()
            );
        }
        other => panic!("expected the written form, got {other:?}"),
    }
    std::fs::remove_file(written_to).unwrap();

    // A business data file loaded into a registry: one ref per resource, and
    // whether its `__scopes` make it public.
    let refs = alizarin_core::StaticResourceRegistry::new()
        .load_from_business_data_bytes(read("business-data.json").as_bytes(), true, true)
        .unwrap();
    put("business_data:refs".into(), canonical(&refs));

    // A registry's own reads, after loading business-data.json (two
    // resources, one public) and resource.json (tiles with names): every
    // binding's registry methods over the same contents.
    let mut registry = alizarin_core::StaticResourceRegistry::new();
    for file in ["business-data.json", "resource.json"] {
        registry
            .load_from_business_data_bytes(read(file).as_bytes(), true, true)
            .unwrap();
    }
    let mut all_full: Vec<String> = registry
        .iter_full()
        .map(|(_, r)| r.resourceinstance.resourceinstanceid.clone())
        .collect();
    all_full.sort();
    let public = "0b0b0b0b-0000-4000-8000-000000000003";
    let filtered = |scope: Option<&str>| {
        registry
            .get_filtered_tile_values(&graph, "name", &["Fort"], "name", true, None, scope)
            .unwrap()
    };
    let reads = serde_json::json!({
        "allFull": all_full,
        "contains": [registry.contains(public), registry.contains("nope")],
        "filtered": filtered(None),
        "filteredPublic": filtered(Some("public")),
        // In registration order, not sorted: the order is part of the read.
        "fullIdsForGraph": registry
            .iter_full_for_graph(&graph.graphid)
            .map(|(id, _)| id.clone())
            .collect::<Vec<_>>(),
        "graphId": registry.get_graph_id(public),
        "isEmpty": registry.is_empty(),
        "length": registry.len(),
        "memoryStats": registry.memory_stats(),
        "valueIndex": registry.get_value_to_resources_index(&graph, "name", true).unwrap(),
    });
    put("registry:reads".into(), canonical(&reads));

    // populateCaches over the fixture resource (it references nothing), and a
    // path resolved through the fixture graph.
    let mut registry = alizarin_core::StaticResourceRegistry::new();
    registry.merge_from_resources(std::slice::from_ref(&resource), true, true);
    put(
        "populate_caches".into(),
        canonical(
            &registry
                .populate_caches_from_json(
                    &format!("[{}]", read("resource.json")),
                    &graph,
                    true,
                    false,
                    false,
                )
                .unwrap(),
        ),
    );
    put(
        "resolve_path:part".into(),
        canonical(&alizarin_core::ResolvedPath::from(
            &alizarin_core::resolve_path_in_graph(&graph, "part").unwrap(),
        )),
    );

    // A populate of the fixture resource's nodegroups (in order): each
    // alias's value state and each nodegroup's load state.
    {
        let model =
            alizarin_core::GraphModelAccess::new_eager(std::sync::Arc::new(graph.clone()), true);
        let mut core = alizarin_core::ResourceInstanceWrapperCore::new(graph.graphid.clone());
        core.load_resource(resource.clone(), &model, true);
        let nodegroup_ids: Vec<String> = resource
            .tiles
            .iter()
            .flatten()
            .map(|tile| tile.nodegroup_id.clone())
            .collect::<std::collections::BTreeSet<_>>()
            .into_iter()
            .collect();
        let result = core
            .populate(
                false,
                &nodegroup_ids,
                graph.root.alias.as_deref().unwrap(),
                &model,
            )
            .unwrap();
        let maps = serde_json::json!({
            "allNodegroupsMap": result.all_nodegroups_map.into_iter().collect::<BTreeMap<_, _>>(),
            "allValuesMap": result.all_values_map.into_iter().collect::<BTreeMap<_, _>>(),
        });
        put("populate:maps".into(), canonical(&maps));

        // The resource as the instance wrapper's toJson gives it (the ORM's
        // cascaded forJson root): tile data, from the populated pseudo cache.
        core.ensure_populated(&model).unwrap();
        let cache = core.pseudo_cache.read().unwrap();
        let ctx = alizarin_core::pseudo_value_core::VisitorContext::new(
            &cache,
            model.get_nodes_by_alias_internal().unwrap(),
            model.get_edges_internal().unwrap(),
        );
        let root = cache.get(graph.root.alias.as_deref().unwrap()).unwrap();
        put("instance:toJson".into(), canonical(&root.to_json(&ctx)));
    }

    // Nested nodegroups: a group with no tiles (`notes`) is absent from a tree,
    // and a tile with no parent tile (`address`, whose parent group `location`
    // has none) sits under a tile-less `location`. By node, and as the
    // instance wrapper's toJson. (The fixture is the ORM scenarios' too.)
    {
        let nested_graph =
            serde_json::from_str::<GraphWrapper>(&read("../nested-groups/graph.json"))
                .unwrap()
                .graph
                .remove(0);
        let nested_json = read("../nested-groups/resource.json");
        put(
            "nested:tree".into(),
            canonical(&tiles_to_tree_from_json(&nested_json, &nested_graph).unwrap()),
        );

        let nested: StaticResource = serde_json::from_str(&nested_json).unwrap();
        let model = alizarin_core::GraphModelAccess::new_eager(
            std::sync::Arc::new(nested_graph.clone()),
            true,
        );
        let mut core =
            alizarin_core::ResourceInstanceWrapperCore::new(nested_graph.graphid.clone());
        core.load_resource(nested, &model, true);
        core.ensure_populated(&model).unwrap();
        let cache = core.pseudo_cache.read().unwrap();
        let ctx = alizarin_core::pseudo_value_core::VisitorContext::new(
            &cache,
            model.get_nodes_by_alias_internal().unwrap(),
            model.get_edges_internal().unwrap(),
        );
        let root = cache
            .get(nested_graph.root.alias.as_deref().unwrap())
            .unwrap();
        put(
            "nested:instance:toJson".into(),
            canonical(&root.to_json(&ctx)),
        );
    }

    // A real Arches 8 graph (arches-her's Monument) and resources made against
    // it (`../monument/`, B-6): each resource's tree, and the orphans' (a
    // geometry tile with no location_data tile) as the instance wrapper's
    // toJson.
    {
        let monument = serde_json::from_str::<GraphWrapper>(&read("../models/Monument.json"))
            .unwrap()
            .graph
            .remove(0);
        let file: serde_json::Value =
            serde_json::from_str(&read("../monument/business_data.json")).unwrap();
        let resources = file["business_data"]["resources"].as_array().unwrap();
        let trees: Vec<_> = resources
            .iter()
            .map(|r| tiles_to_tree_from_json(&r.to_string(), &monument).unwrap())
            .collect();
        put("monument:tree".into(), canonical(&trees));

        let orphans: StaticResource = serde_json::from_value(resources[1].clone()).unwrap();
        let model =
            alizarin_core::GraphModelAccess::new_eager(std::sync::Arc::new(monument.clone()), true);
        let mut core = alizarin_core::ResourceInstanceWrapperCore::new(monument.graphid.clone());
        core.load_resource(orphans, &model, true);
        core.ensure_populated(&model).unwrap();
        let cache = core.pseudo_cache.read().unwrap();
        let ctx = alizarin_core::pseudo_value_core::VisitorContext::new(
            &cache,
            model.get_nodes_by_alias_internal().unwrap(),
            model.get_edges_internal().unwrap(),
        );
        let root = cache.get(monument.root.alias.as_deref().unwrap()).unwrap();
        put(
            "monument:instance:toJson".into(),
            canonical(&root.to_json(&ctx)),
        );
    }

    // Arches' own test exports (`../arches-upstream/`, B-6), by case: each
    // resource's tree, and its descriptors as a batch merge recomputes them.
    {
        let mut trees = BTreeMap::new();
        let mut descriptors = BTreeMap::new();
        for case in UPSTREAM_CASES {
            let graph_json = read(&format!("../arches-upstream/{case}/graph.json"));
            let graph = serde_json::from_str::<GraphWrapper>(&graph_json)
                .unwrap()
                .graph
                .remove(0);
            alizarin_core::registry::register_graph_owned(graph.clone()).unwrap();
            let data = read(&format!("../arches-upstream/{case}/business_data.json"));
            let file: serde_json::Value = serde_json::from_str(&data).unwrap();
            let case_trees: Vec<_> = file["business_data"]["resources"]
                .as_array()
                .unwrap()
                .iter()
                .map(|r| tiles_to_tree_from_json(&r.to_string(), &graph).unwrap())
                .collect();
            trees.insert(case, case_trees);
            let merged =
                alizarin_core::batch_merge_resources_from_json(&[data], true, false).unwrap();
            let case_descriptors: Vec<_> = merged
                .resources
                .iter()
                .map(|r| r.resourceinstance.descriptors.clone())
                .collect();
            descriptors.insert(case, case_descriptors);
        }
        put("upstream:tree".into(), canonical(&trees));
        put("upstream:descriptors".into(), canonical(&descriptors));
    }

    // The model wrapper's graph lookups: every node's children (aliases, in
    // order), every alias's node id, the nodegroups (in order) and their names,
    // and the root.
    {
        use alizarin_core::ModelAccess;
        let model =
            alizarin_core::GraphModelAccess::new_eager(std::sync::Arc::new(graph.clone()), true);
        let mut children = BTreeMap::new();
        let mut node_ids = BTreeMap::new();
        for node in &graph.nodes {
            let child_nodes = model.get_child_nodes(&node.nodeid);
            children.insert(
                node.nodeid.clone(),
                child_nodes.keys().cloned().collect::<Vec<_>>(),
            );
            if let Some(alias) = &node.alias {
                node_ids.insert(alias.clone(), node.nodeid.clone());
            }
        }
        let nodegroup_ids =
            alizarin_core::sorted_serde::sorted_keys(model.get_nodegroups().unwrap().keys());
        let nodegroup_names: BTreeMap<_, _> = nodegroup_ids
            .iter()
            .map(|id| (id.clone(), model.nodegroup_name(id).unwrap()))
            .collect();
        let lookups = serde_json::json!({
            "childNodeAliases": children,
            "nodeIdFromAlias": node_ids,
            "nodegroupIds": nodegroup_ids,
            "nodegroupNames": nodegroup_names,
            "rootNode": model.get_root_node().unwrap().nodeid,
        });
        put("model:lookups".into(), canonical(&lookups));
        put(
            "model:asTree".into(),
            canonical(&model.alias_tree().unwrap()),
        );
    }

    // The markdown renderers' markup for each kind of value.
    {
        let inputs: Vec<serde_json::Value> =
            serde_json::from_str(&read("markdown-fragments.json")).unwrap();
        let fragments: Vec<_> = inputs
            .iter()
            .map(|input| {
                alizarin_core::markdown::render_fragment_from_json(&input.to_string()).unwrap()
            })
            .collect();
        put("markdown:fragments".into(), canonical(&fragments));
    }

    // A render tree with every leaf kind (rendered text, an extension's file
    // leaves), rendered against the registered graph: in its shape, flat and
    // as elements, with a URL template per kind (the same templates in the
    // WASM, NAPI and Python tests).
    {
        use alizarin_core::renderers::{render_tree_from_json, RenderFormat};
        let tree = read("render-tree.json");
        // The tree carries a leaf with its own url (it wins) and a markup
        // leaf, as a consumer's edit would.
        let options = serde_json::json!({
            "templates": {
                "resource": {"*": "/resource/{id}"}, "node": "/node/{alias}",
                "concept": "/concept", "domainValue": "/domain_value", "geojson": "/geojson",
            },
            "resourceId": "eeeeeeee-1111-2222-3333-444444444444",
        });
        for (label, format) in [
            ("render:markdown_tree", RenderFormat::Markdown),
            ("render:flat_markdown_tree", RenderFormat::FlatMarkdown),
            ("render:elements_tree", RenderFormat::Elements),
        ] {
            let rendered =
                render_tree_from_json(&tree, &graph.graphid, format, options.clone()).unwrap();
            put(label.into(), canonical(&rendered));
        }
    }

    // A resource's JSON rendered against the registered graph, no model
    // wrapper: its tree, and its flat markdown in Irish.
    {
        use alizarin_core::renderers::render_resource_json;
        use alizarin_core::type_serialization::SerializationContext;
        let resource_json = read("resource.json");
        let render = |request: serde_json::Value| {
            let context = SerializationContext::empty();
            render_resource_json(&resource_json, &graph.graphid, request, context).unwrap()
        };
        put(
            "render:resource".into(),
            canonical(&render(serde_json::Value::Null)),
        );
        put(
            "render:resource_flat_markdown".into(),
            canonical(&render(serde_json::json!({
                "format": "flat_markdown", "language": "ga",
                "templates": {"node": "/node/{alias}"},
            }))),
        );
        put(
            "render:resource_elements".into(),
            canonical(&render(serde_json::json!({
                "format": "elements", "language": "ga", "elementPrefix": "her",
            }))),
        );
        put(
            "resource:id_for_key".into(),
            canonical(&alizarin_core::resource_id_for_key(
                &graph.graphid,
                "ráth-mór",
            )),
        );
        // A resource's reference (forJson's envelope) from its cache entry,
        // in Irish and English: the graph's class name and name, the
        // descriptors' name as the title.
        let entry: serde_json::Value = serde_json::from_str(&read("reference-entry.json")).unwrap();
        let references: Vec<_> = ["ga", "en"]
            .iter()
            .map(|language| {
                alizarin_core::resource_reference_from_json(entry.clone(), Some(language), None)
                    .unwrap()
            })
            .collect();
        put("resource:reference".into(), canonical(&references));
    }

    // A resource's links with their properties, one from each source: the
    // value's own, the node config's for the target's graph, the edge's.
    {
        let graph_id = alizarin_core::register_graph_from_json(&read("links-graph.json")).unwrap();
        let links = alizarin_core::resource_links::resource_links_from_json(
            &read("links-resource.json"),
            &graph_id,
            None,
            None,
        )
        .unwrap();
        put("resource:links".into(), canonical(&links));
    }

    // EDTF values' bounds and qualifiers (`null` for one that can't be read).
    {
        let values: Vec<String> = serde_json::from_str(&read("edtf-values.json")).unwrap();
        let bounds: Vec<_> = values
            .iter()
            .map(|value| alizarin_core::quantize::quantize_edtf_json(value))
            .collect();
        put("edtf:bounds".into(), canonical(&bounds));
    }

    // A deny-by-default model's effective permissions after rules keyed by a
    // grouping node's alias (a conditional) and the root: the default fills
    // the other nodegroup.
    {
        let (model_id, _) =
            alizarin_core::register_model_with_id(std::sync::Arc::new(graph.clone()), false)
                .unwrap();
        let rules = alizarin_core::PermissionRule::rules_from_json(&serde_json::json!({
            "": true,
            "part": {"path": ".data.0a0a0a0a-0000-4000-8000-000000000022", "allowed": ["b", "a"]},
        }))
        .unwrap();
        alizarin_core::set_model_permissions(&model_id, rules).unwrap();
        let model = alizarin_core::get_model(&model_id).unwrap();
        let permissions =
            alizarin_core::PermissionRule::rules_to_json(model.get_permitted_nodegroups_rules());
        put("model:permissions".into(), canonical(&permissions));
        alizarin_core::unregister_model(&model_id);
    }

    // Resources built from input, as the bindings' constructors build them.
    put(
        "resource:constructed".into(),
        canonical(
            &alizarin_core::construct_static_resource(
                serde_json::from_str(&read("resource.json")).unwrap(),
            )
            .unwrap(),
        ),
    );
    put(
        "resource:by_language:constructed".into(),
        canonical(
            &alizarin_core::construct_static_resource(
                serde_json::from_str(&resource_descriptors_by_language()).unwrap(),
            )
            .unwrap(),
        ),
    );
    put(
        "business_data:resources".into(),
        canonical(
            &alizarin_core::resources_from_business_data_json(&read("business-data.json")).unwrap(),
        ),
    );
    put(
        "business_data:summaries".into(),
        canonical(
            &alizarin_core::summaries_from_business_data_json(&read("business-data.json")).unwrap(),
        ),
    );

    // A tile with every optional field empty, as `createStaticTile` makes one.
    let mut empty = StaticTile::new_empty("0a0a0a0a-0000-4000-8000-000000000011".into());
    empty.resourceinstance_id = "0b0b0b0b-0000-4000-8000-000000000001".into();
    put("tile:empty".into(), canonical(&empty));

    // composeResourceLayers, BRACE's route: the layer copy over the base.
    let layer: serde_json::Value = serde_json::from_str(&read("resource-layer.json")).unwrap();
    let base: serde_json::Value = serde_json::from_str(&read("resource.json")).unwrap();
    let base_graph = serde_json::to_string(&graph).unwrap();
    let composed = compose_resource_layers_from_json(
        &serde_json::json!([layer, base]).to_string(),
        &base_graph,
        "[]",
        false,
    )
    .unwrap();
    put("composed".into(), canonical(&composed));

    // A single-valued group under another, across three layers with their own
    // tile ids: one `site` and one `entrance` survive, the topmost with a value.
    let nested_single_graph: serde_json::Value =
        serde_json::from_str(&read("nested-single-graph.json")).unwrap();
    put(
        "composed:nestedSingle".into(),
        canonical(
            &compose_resource_layers_from_json(
                &read("nested-single-layers.json"),
                &nested_single_graph["graph"][0].to_string(),
                "[]",
                false,
            )
            .unwrap(),
        ),
    );

    // Lifecycles: the base is Active and the layer copy Draft, so the
    // composed resource above is a Conflict.
    let lifecycle = serde_json::to_string(&graph.resource_instance_lifecycle).unwrap();
    let composed_json = serde_json::to_string(&composed.resource).unwrap();
    put(
        "lifecycle:state".into(),
        canonical(&lifecycle_state_from_json(&resource_json, &lifecycle).unwrap()),
    );
    put(
        "lifecycle:state:composed".into(),
        canonical(&lifecycle_state_from_json(&composed_json, &lifecycle).unwrap()),
    );
    put(
        "lifecycle:state:none".into(),
        canonical(&lifecycle_state_from_json(&resource_json, "null").unwrap()),
    );
    put(
        "lifecycle:transition".into(),
        canonical(&transition_from_json(&resource_json, &lifecycle, RETIRED, true).unwrap()),
    );
    put(
        "lifecycle:transition:resolve".into(),
        canonical(&transition_from_json(&composed_json, &lifecycle, ACTIVE, false).unwrap()),
    );

    // Realigning: `part_label` becomes a term by a decided map and `part` one
    // tile; a partial map leaves its value undecided.
    let requests: serde_json::Value = serde_json::from_str(&read("realign-request.json")).unwrap();
    let realigned =
        plan_realignment_json(&graph, &requests["decided"].to_string(), None, None, None).unwrap();
    put("realign:plan".into(), canonical(&realigned));
    let transform = serde_json::to_string(&realigned.transform).unwrap();
    put(
        "realign:apply".into(),
        canonical(&apply_tile_transform_from_json(&resource_json, &transform, None).unwrap()),
    );
    // A move: `name`'s group under a new `place` group (renumbered), and
    // `part_label`'s values into new `place` tiles
    let moved =
        plan_realignment_json(&graph, &requests["move"].to_string(), None, None, None).unwrap();
    put("realign:move:plan".into(), canonical(&moved.transform));
    put(
        "realign:move:apply".into(),
        canonical(
            &apply_tile_transform_from_json(
                &resource_json,
                &serde_json::to_string(&moved.transform).unwrap(),
                None,
            )
            .unwrap(),
        ),
    );
    // A conversion: `part_label` to plain text, its English
    let converted =
        plan_realignment_json(&graph, &requests["convert"].to_string(), None, None, None).unwrap();
    put(
        "realign:convert:plan".into(),
        canonical(&converted.transform),
    );
    put(
        "realign:convert:apply".into(),
        canonical(
            &apply_tile_transform_from_json(
                &resource_json,
                &serde_json::to_string(&converted.transform).unwrap(),
                None,
            )
            .unwrap(),
        ),
    );
    // A merge: `name` (a group of its own) into `part_label`, a list, so an
    // entry of its own; `name`'s tile goes with its group
    let merged =
        plan_realignment_json(&graph, &requests["merge"].to_string(), None, None, None).unwrap();
    put("realign:merge:plan".into(), canonical(&merged.transform));
    put(
        "realign:merge:apply".into(),
        canonical(
            &apply_tile_transform_from_json(
                &resource_json,
                &serde_json::to_string(&merged.transform).unwrap(),
                None,
            )
            .unwrap(),
        ),
    );
    // Term lists in the same steps: `part_label` becomes a term of
    // collection.json's, Monument is relabelled (its ids kept), Castle added,
    // and Fort deleted, its values Castle's (Irish to Castle's English)
    let collections = format!("[{}]", read("collection.json"));
    let concepts = plan_realignment_json(
        &graph,
        &requests["concepts"].to_string(),
        Some(&collections),
        None,
        None,
    )
    .unwrap();
    put(
        "realign:concepts:plan".into(),
        canonical(&serde_json::json!({
            "collections": concepts.collections,
            "transform": concepts.transform,
        })),
    );
    put(
        "realign:concepts:apply".into(),
        canonical(
            &apply_tile_transform_from_json(
                &resource_json,
                &serde_json::to_string(&concepts.transform).unwrap(),
                None,
            )
            .unwrap(),
        ),
    );
    // The check for orphans (reads leave them out and don't warn): of a
    // top tile, a child under it, and a child under a tile that isn't there,
    // only the last
    put(
        "orphans".into(),
        canonical(
            &alizarin_core::json_conversion::orphaned_tiles_from_json(&read("orphans.json"))
                .unwrap(),
        ),
    );
    // A proposed Map into collection.json: by English and Irish label, a
    // list, and a term nothing matches
    put(
        "realign:propose".into(),
        canonical(
            &alizarin_core::realign::propose_concept_map_from_json(
                PROPOSE_VALUES,
                &read("collection.json"),
                None,
                "en",
            )
            .unwrap(),
        ),
    );
    let partial =
        plan_realignment_json(&graph, &requests["partial"].to_string(), None, None, None).unwrap();
    put(
        "realign:undecided".into(),
        canonical(
            &undecided_values_from_json(
                &resource_json,
                &serde_json::to_string(&partial.transform).unwrap(),
            )
            .unwrap(),
        ),
    );

    // A node's identity: its definition and fingerprint, the id `AddNode`
    // gives an alias, and the id a graft gives a branch item.
    let definition = NodeDefinition::of(&graph, "part_label").unwrap();
    put("identity:definition".into(), canonical(&definition));
    put(
        "identity:definition:none".into(),
        canonical(&NodeDefinition::of(&graph, "no_such_node")),
    );
    put(
        "identity:fingerprint".into(),
        canonical(&definition.fingerprint()),
    );
    put(
        "identity:added".into(),
        canonical(&added_node_id(&graph.graphid, "part_label")),
    );
    put(
        "identity:grafted".into(),
        canonical(&grafted_id(
            &graph.graphid,
            GraftedItem::CardXNodeXWidget,
            "0a0a0a0a-0000-4000-8000-000000000a22",
            "0a0a0a0a-0000-4000-8000-000000000a21",
            Some("copy"),
        )),
    );

    // A translatable string with several languages: the key order must not
    // depend on the HashMap it is held in.
    let mut names = std::collections::HashMap::new();
    for lang in ["ga", "en", "fr", "de"] {
        names.insert(lang.to_string(), format!("name-{lang}"));
    }
    put(
        "translatable:many".into(),
        canonical(&StaticTranslatableString::from_translations(names, None)),
    );
    out
}

#[test]
fn the_golden_file_is_cores_output() {
    let path = dir().join("expected.json");
    let mut actual = serde_json::to_string_pretty(&outputs()).unwrap();
    actual.push('\n');
    if std::env::var_os("ALIZARIN_UPDATE_GOLDEN").is_some() {
        std::fs::write(&path, &actual).unwrap();
        return;
    }
    let expected = std::fs::read_to_string(&path)
        .expect("tests/data/output-parity/expected.json: run with ALIZARIN_UPDATE_GOLDEN=1");
    assert_eq!(
        expected, actual,
        "core's output changed: if deliberate, rerun with ALIZARIN_UPDATE_GOLDEN=1 and review"
    );
}

/// `graph.json` with `multicard-function.json` overlaid: another id, and a
/// multicard descriptors function.
fn multicard_graph_json() -> String {
    let mut graph: serde_json::Value = serde_json::from_str(&read("graph.json")).unwrap();
    let overlay: serde_json::Value =
        serde_json::from_str(&read("multicard-function.json")).unwrap();
    for key in ["graphid", "functions_x_graphs"] {
        graph["graph"][0][key] = overlay[key].clone();
    }
    graph.to_string()
}

/// `resource.json` with its descriptors in Arches' per-language form: the
/// fixture's own (flat, so "en") under "en", and a name under "de". The
/// bindings read it through the same routes as `resource.json`
/// (the golden's "resource:by_language").
fn resource_descriptors_by_language() -> String {
    let mut resource: serde_json::Value = serde_json::from_str(&read("resource.json")).unwrap();
    let flat = resource["resourceinstance"]["descriptors"].take();
    let mut by_language = serde_json::json!({"de": {"name": "Parität eins"}, "en": {}});
    for (key, value) in flat.as_object().unwrap() {
        match key.as_str() {
            "slug" | "point" => by_language[key] = value.clone(),
            _ => by_language["en"][key] = value.clone(),
        }
    }
    resource["resourceinstance"]["descriptors"] = by_language;
    resource.to_string()
}

/// The former flat descriptors are read as "en", so the per-language
/// resource is the flat one with "de" added: no language read is lost.
#[test]
fn per_language_descriptors_keep_every_language() {
    let by_language: StaticResource =
        serde_json::from_str(&resource_descriptors_by_language()).unwrap();
    let flat: StaticResource = serde_json::from_str(&read("resource.json")).unwrap();
    let mut expected = serde_json::to_value(&flat).unwrap();
    expected["resourceinstance"]["descriptors"]["de"] = serde_json::json!({"name": "Parität eins"});
    assert_eq!(serde_json::to_value(&by_language).unwrap(), expected);
}

/// A struct serialised straight to a string (as `exportTilesJson` and the
/// exporters do) keeps its maps' iteration order, so a `HashMap` field would
/// make the output differ from run to run. Serialising the same values from
/// fresh maps many times must always give the same bytes.
#[test]
fn direct_serialisation_is_byte_stable() {
    let graph_json = read("graph.json");
    let resource_json = read("resource.json");
    // Parsed afresh each time, so each run fills new HashMaps.
    let direct = || {
        let graphs = serde_json::from_str::<GraphWrapper>(&graph_json).unwrap();
        let resource = serde_json::from_str::<StaticResource>(&resource_json).unwrap();
        (
            serde_json::to_string(&graphs.graph).unwrap(),
            serde_json::to_string(&resource).unwrap(),
        )
    };
    let first = direct();
    for _ in 0..32 {
        assert_eq!(first, direct(), "a HashMap field serialised in hash order");
    }
}
