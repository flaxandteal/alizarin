//! Realigning a schema, phase 3 (`notes/realign-design.md`, item 5): term
//! lists changed in the same ordered list as the graph, ids made once and
//! kept on a relabel, and the rule for data that holds a deleted concept.

use alizarin_core::graph_mutator::{apply_mutations, create_skeleton_graph, MutatorOptions};
use alizarin_core::rdm_cache::{RdmCache, RdmCollection, RdmValue};
use alizarin_core::rdm_editing::{CollectionMutation, RdmLabel};
use alizarin_core::realign::{
    apply_tile_transform, plan_realignment, plan_realignment_with_collections, RealignError,
    RealignStep, Realignment,
};
use alizarin_core::{StaticGraph, StaticResource};
use serde_json::{json, Value};

const LIST: &str = "6f1c7d1e-0000-4000-8000-000000000001";
const LISTED: &str = "6f1c7d1e-0000-4000-8000-0000000000a1";
const SCHEDULED: &str = "6f1c7d1e-0000-4000-8000-0000000000b1";
const LISTED_EN: &str = "6f1c7d1e-0000-4000-8000-0000000000a2";
const LISTED_GA: &str = "6f1c7d1e-0000-4000-8000-0000000000a3";
const SCHEDULED_EN: &str = "6f1c7d1e-0000-4000-8000-0000000000b2";

fn options() -> MutatorOptions {
    MutatorOptions {
        autocreate_widget: false,
        ..MutatorOptions::default()
    }
}

/// A designation list: "Listed" (English and Irish) and "Scheduled"
fn designations() -> RdmCache {
    let collection: RdmCollection = serde_json::from_value(json!({
        "id": LIST, "name": "Designations",
        "concepts": [
            {"id": LISTED, "prefLabel": {
                "en": {"id": LISTED_EN, "value": "Listed"},
                "ga": {"id": LISTED_GA, "value": "Liostaithe"}
            }},
            {"id": SCHEDULED, "prefLabel": {"en": {"id": SCHEDULED_EN, "value": "Scheduled"}}}
        ]
    }))
    .unwrap();
    let mut cache = RdmCache::new();
    cache.add_collection(collection);
    cache
}

fn add(alias: &str, datatype: &str, cardinality: &str) -> Value {
    json!({"AddNode": {
        "parent_alias": "monument", "alias": alias, "name": alias, "cardinality": cardinality,
        "datatype": datatype, "ontology_class": null, "parent_property": "",
        "description": null, "config": {"rdmCollection": LIST}, "options": {}
    }})
}

/// A monument with a designation and a list of further designations, both
/// drawing from the list
fn monument() -> StaticGraph {
    let skeleton = create_skeleton_graph("Monument", "monument", true, None);
    let mutations = json!([
        add("designation", "concept", "1"),
        add("others", "concept-list", "1")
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

fn resource(graph: &StaticGraph, designation: &str, others: Value) -> StaticResource {
    let tile = |tileid: &str, node: &str, value: Value| {
        json!({
            "tileid": tileid, "nodegroup_id": id(graph, node), "parenttile_id": null,
            "resourceinstance_id": "r1", "sortorder": null,
            "data": {id(graph, node): value}
        })
    };
    serde_json::from_value(json!({
        "resourceinstance": {
            "resourceinstanceid": "r1", "graph_id": graph.graphid, "name": "R",
            "graph_publication_id": graph.publication.as_ref().unwrap()["publicationid"]
        },
        "tiles": [
            tile("t-designation", "designation", json!(designation)),
            tile("t-others", "others", others),
        ]
    }))
    .unwrap()
}

fn collection_step(mutation: Value, data: Option<Value>) -> RealignStep {
    serde_json::from_value(json!({"Collection": {"mutation": mutation, "data": data}})).unwrap()
}

fn delete_listed(data: Option<Value>) -> RealignStep {
    collection_step(
        json!({"DeleteConcept": {"collection": LIST, "concept": LISTED}}),
        data,
    )
}

fn plan(steps: &[RealignStep]) -> Result<Realignment, RealignError> {
    plan_realignment_with_collections(&monument(), Some(&designations()), steps, &options(), None)
}

fn mutate(cache: &mut RdmCache, mutation: Value) -> Result<(), String> {
    let mutation: CollectionMutation = serde_json::from_value(mutation).unwrap();
    cache.apply_collection_mutation(&mutation)
}

#[test]
fn ids_are_made_once_and_kept_on_a_relabel() {
    let mut cache = designations();

    // Added with one language, its id is derived from the text, as a plain
    // label's is (the CSV loader's)
    mutate(
        &mut cache,
        json!({"AddConcept": {"collection": LIST, "labels": {"en": "Protected"}}}),
    )
    .unwrap();
    let derived = cache
        .get_collection(LIST)
        .unwrap()
        .concept_id_for_label(&RdmLabel::Plain("Protected".into()))
        .unwrap();
    let protected = cache.lookup_by_label(LIST, "Protected").unwrap();
    assert_eq!(protected.id, derived);
    assert_eq!(
        protected.pref_label["en"].id,
        RdmValue::generate_id(&derived, "Protected", "en")
    );
    assert!(mutate(
        &mut cache,
        json!({"AddConcept": {"collection": LIST, "labels": {"en": "Protected"}}})
    )
    .unwrap_err()
    .contains("already exists"));

    // A relabel keeps the concept id and the value id of each language it
    // relabels; a new language gets a value of its own; the old text no
    // longer finds it
    mutate(
        &mut cache,
        json!({"RelabelConcept": {"collection": LIST, "concept": SCHEDULED,
            "labels": {"en": "Scheduled monument", "ga": "Séadchomhartha sceidealta"}}}),
    )
    .unwrap();
    let scheduled = cache.lookup_concept(LIST, SCHEDULED).unwrap();
    assert_eq!(scheduled.pref_label["en"].id, SCHEDULED_EN);
    assert_eq!(scheduled.pref_label["en"].value, "Scheduled monument");
    assert_eq!(
        scheduled.pref_label["ga"].id,
        RdmValue::generate_id(SCHEDULED, "Séadchomhartha sceidealta", "ga")
    );
    assert_eq!(
        cache.lookup_value(LIST, SCHEDULED_EN).unwrap().value,
        "Scheduled monument"
    );
    assert!(cache.lookup_by_label(LIST, "Scheduled").is_none());
    assert_eq!(
        cache
            .lookup_by_label(LIST, "Scheduled monument")
            .unwrap()
            .id,
        SCHEDULED
    );
    // Listed's labels are untouched
    assert_eq!(
        cache.lookup_concept(LIST, LISTED).unwrap().pref_label["en"].id,
        LISTED_EN
    );
}

#[test]
fn concepts_move_and_are_deleted_only_without_narrower_ones() {
    let mut cache = designations();
    mutate(
        &mut cache,
        json!({"MoveConcept": {"collection": LIST, "concept": SCHEDULED, "broader": LISTED}}),
    )
    .unwrap();
    let collection = cache.get_collection(LIST).unwrap();
    assert_eq!(collection.get_parent_id(SCHEDULED).as_deref(), Some(LISTED));
    let tops: Vec<&str> = collection
        .get_top_concepts()
        .iter()
        .map(|c| c.id.as_str())
        .collect();
    assert_eq!(tops, [LISTED]);

    // Not under itself or one below it
    assert!(mutate(
        &mut cache,
        json!({"MoveConcept": {"collection": LIST, "concept": LISTED, "broader": SCHEDULED}})
    )
    .unwrap_err()
    .contains("is it or below it"));
    // Not deleted while it has narrower concepts
    assert!(mutate(
        &mut cache,
        json!({"DeleteConcept": {"collection": LIST, "concept": LISTED}})
    )
    .unwrap_err()
    .contains("narrower"));

    // Back to the top, then deleted: its values no longer resolve
    mutate(
        &mut cache,
        json!({"MoveConcept": {"collection": LIST, "concept": SCHEDULED}}),
    )
    .unwrap();
    assert_eq!(
        cache.get_collection(LIST).unwrap().get_top_concepts().len(),
        2
    );
    mutate(
        &mut cache,
        json!({"DeleteConcept": {"collection": LIST, "concept": LISTED}}),
    )
    .unwrap();
    assert!(cache.lookup_concept(LIST, LISTED).is_none());
    assert!(cache.lookup_value(LIST, LISTED_GA).is_none());
    assert!(cache.lookup_by_label(LIST, "Listed").is_none());
}

#[test]
fn a_deleted_concept_a_node_may_hold_needs_a_rule() {
    let graph = monument();
    match plan(&[delete_listed(None)]) {
        Err(RealignError::MissingConceptRule { concept, nodes, .. }) => {
            assert_eq!(concept, LISTED);
            assert_eq!(nodes, [id(&graph, "designation"), id(&graph, "others")]);
        }
        other => panic!("expected MissingConceptRule, got {other:?}"),
    }
    // Only a DeleteConcept takes one
    let relabel = collection_step(
        json!({"RelabelConcept": {"collection": LIST, "concept": LISTED, "labels": {"en": "L"}}}),
        Some(json!({"Drop": {}})),
    );
    assert!(matches!(
        plan(&[relabel]),
        Err(RealignError::MisplacedRule {
            goes_with: "DeleteConcept",
            ..
        })
    ));
    // A Map to another concept of the same collection
    for to in [LISTED, "6f1c7d1e-0000-4000-8000-0000000000ff"] {
        assert!(matches!(
            plan(&[delete_listed(Some(json!({"Map": {"to": to}})))]),
            Err(RealignError::InvalidRule { rule: "Map", .. })
        ));
    }
    // A collection step needs the collections
    assert!(plan_realignment(
        &graph,
        &[delete_listed(Some(json!({"Drop": {}})))],
        &options(),
        None
    )
    .unwrap_err()
    .to_string()
    .contains("needs the collections"));
}

#[test]
fn a_deleted_concept_is_mapped_or_dropped_in_every_node_drawing_from_it() {
    let graph = monument();
    // Listed in English, and in Irish beside Scheduled in the list
    let before = resource(&graph, LISTED_EN, json!([LISTED_GA, SCHEDULED_EN]));

    // Mapped to Scheduled: the Irish label to its English one (it has no
    // Irish), and the list keeps one of each
    let mapped = plan(&[delete_listed(Some(json!({"Map": {"to": SCHEDULED}})))]).unwrap();
    let collections = mapped.collections.as_ref().unwrap();
    assert!(collections[0].get_concept(LISTED).is_none());
    let (after, report) = apply_tile_transform(&before, &mapped.transform).unwrap();
    let tiles = after.tiles.unwrap();
    assert_eq!(
        tiles[0].data[&id(&graph, "designation")],
        json!(SCHEDULED_EN)
    );
    assert_eq!(tiles[1].data[&id(&graph, "others")], json!([SCHEDULED_EN]));
    assert_eq!(report.rules[0].values_mapped, 2);

    // Dropped: the field is null, the list loses it
    let dropped = plan(&[delete_listed(Some(json!({"Drop": {}})))]).unwrap();
    let (after, report) = apply_tile_transform(&before, &dropped.transform).unwrap();
    let tiles = after.tiles.unwrap();
    assert_eq!(tiles[0].data[&id(&graph, "designation")], Value::Null);
    assert_eq!(tiles[1].data[&id(&graph, "others")], json!([SCHEDULED_EN]));
    assert_eq!(report.rules[0].values_dropped, 2);

    // A list left empty is null; a concept no rule names is untouched
    let only_listed = resource(&graph, SCHEDULED_EN, json!([LISTED_EN]));
    let (after, _) = apply_tile_transform(&only_listed, &dropped.transform).unwrap();
    let tiles = after.tiles.unwrap();
    assert_eq!(
        tiles[0].data[&id(&graph, "designation")],
        json!(SCHEDULED_EN)
    );
    assert_eq!(tiles[1].data[&id(&graph, "others")], Value::Null);
}

#[test]
fn a_term_field_may_point_at_a_collection_an_earlier_step_made() {
    const PERIODS: &str = "6f1c7d1e-0000-4000-8000-000000000002";
    let strict = MutatorOptions {
        strict_ontology: true,
        ..options()
    };
    let point = serde_json::from_value::<RealignStep>(json!({"Graph": {"mutation":
        {"ConceptChangeCollection": {"node_id": "designation", "collection_id": PERIODS}}}}))
    .unwrap();
    let create = collection_step(
        json!({"CreateCollection": {"id": PERIODS, "name": "Periods"}}),
        None,
    );
    let add = collection_step(
        json!({"AddConcept": {"collection": PERIODS, "labels": {"en": "Medieval"}}}),
        None,
    );

    let realigned = plan_realignment_with_collections(
        &monument(),
        Some(&designations()),
        &[create, add, point.clone()],
        &strict,
        None,
    )
    .unwrap();
    let collections = realigned.collections.unwrap();
    assert_eq!(collections.len(), 2);
    assert!(collections[1].find_by_label("Medieval").is_some());
    // Without the step that makes it, the collection is unknown
    let error = plan_realignment_with_collections(
        &monument(),
        Some(&designations()),
        &[point],
        &strict,
        None,
    )
    .unwrap_err()
    .to_string();
    assert!(
        error.contains("collection") && error.contains(PERIODS),
        "{error}"
    );
}
