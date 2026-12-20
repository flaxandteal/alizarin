//! The serde field names of every static type, recorded in
//! `tests/data/static-fields.json`: the JS wrappers (`js/static`, one
//! camelCase name per field) are checked against it, so a field core gains
//! can't go unwrapped (notes/static-wrapper-design.md).
//!
//! Regenerate with `ALIZARIN_UPDATE_GOLDEN=1 cargo test -p alizarin-core --test
//! static_fields_test` and review the diff.

use alizarin_core::*;
use serde_aux::serde_introspection::serde_introspect;
use std::collections::BTreeMap;

/// A type's serde field names.
fn of<'de, T: serde::Deserialize<'de>>() -> Vec<&'static str> {
    serde_introspect::<T>().to_vec()
}

fn fields() -> BTreeMap<&'static str, Vec<&'static str>> {
    let mut out = BTreeMap::from([
        ("card", of::<StaticCard>()),
        ("cards_x_nodes_x_widgets", of::<StaticCardsXNodesXWidgets>()),
        ("constraint", of::<StaticConstraint>()),
        ("edge", of::<StaticEdge>()),
        ("functions_x_graphs", of::<StaticFunctionsXGraphs>()),
        ("graph", of::<StaticGraph>()),
        ("node", of::<StaticNode>()),
        ("nodegroup", of::<StaticNodegroup>()),
        ("publication", of::<StaticPublication>()),
        ("resource", of::<StaticResource>()),
        ("resource_metadata", of::<StaticResourceMetadata>()),
        ("resource_reference", of::<StaticResourceReference>()),
        ("resource_summary", of::<StaticResourceSummary>()),
        ("tile", of::<StaticTile>()),
    ]);
    // Hand-written Deserialize impls, which introspection can't see: their
    // fields as the structs declare them (graph meta's other keys are its
    // flattened `extra_fields`).
    out.insert(
        "graph_meta",
        vec![
            "graphid",
            "author",
            "cards",
            "cards_x_nodes_x_widgets",
            "color",
            "description",
            "edges",
            "iconclass",
            "is_editable",
            "isresource",
            "jsonldcontext",
            "name",
            "nodegroups",
            "nodes",
            "ontology_id",
            "publication",
            "relatable_resource_model_ids",
            "resource_2_resource_constraints",
            "root",
            "slug",
            "subtitle",
            "version",
        ],
    );
    out.insert(
        "resource_descriptors",
        vec!["name", "map_popup", "description", "slug", "point"],
    );
    for list in out.values_mut() {
        list.sort_unstable();
        list.dedup();
    }
    out
}

/// Every hand-listed field is one core writes: a fully populated value's JSON
/// has no key outside its list.
#[test]
fn hand_listed_fields_cover_what_core_writes() {
    let mut descriptors = StaticResourceDescriptors {
        slug: Some("s".into()),
        point: Some("p".into()),
        ..Default::default()
    };
    descriptors.set(DescriptorField::Name, "en", Some("n".into()));
    descriptors.set(DescriptorField::MapPopup, "en", Some("m".into()));
    descriptors.set(DescriptorField::Description, "en", Some("d".into()));
    let written = serde_json::to_value(&descriptors).unwrap();
    let listed = &fields()["resource_descriptors"];
    // Each key is a field, or a language whose keys are
    for (key, value) in written.as_object().unwrap() {
        let keys: Vec<&String> = match value.as_object() {
            Some(by_field) => by_field.keys().collect(),
            None => vec![key],
        };
        for key in keys {
            assert!(
                listed.contains(&key.as_str()),
                "resource_descriptors writes {key}, unlisted"
            );
        }
    }
}

#[test]
fn static_fields_match_the_recorded_list() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/data/static-fields.json");
    let actual = serde_json::to_string_pretty(&fields()).unwrap() + "\n";
    if std::env::var("ALIZARIN_UPDATE_GOLDEN").is_ok() {
        std::fs::write(&path, &actual).unwrap();
        return;
    }
    let recorded = std::fs::read_to_string(&path).expect("tests/data/static-fields.json");
    assert_eq!(
        recorded, actual,
        "regenerate with ALIZARIN_UPDATE_GOLDEN=1 and review the diff"
    );
}
