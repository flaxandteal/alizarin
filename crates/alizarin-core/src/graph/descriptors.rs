//! Resource descriptor types and configuration.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Descriptor function UUID (from Arches)
pub const DESCRIPTOR_FUNCTION_ID: &str = "60000000-0000-0000-0000-000000000001";

/// Compute-tiles function UUID: a `functions_x_graphs` entry with this
/// `function_id` declares that a nodegroup's tiles are materialised on demand
/// by a registered provider rather than read from a bundled head.
pub const COMPUTE_TILES_FUNCTION_ID: &str = "60000000-0000-0000-0000-000000000002";

/// Aggregate function UUID: a `functions_x_graphs` entry with this `function_id`
/// declares node values on the resource that a registered provider computes
/// from a slice of other resources (e.g. a Layer resource's span values from its
/// members). See `functions::apply_aggregate_functions`.
pub const AGGREGATE_FUNCTION_ID: &str = "60000000-0000-0000-0000-000000000003";

/// Descriptors for resource display
///
/// Deserializes from either form:
/// - Flat (alizarin's own output): `{"name": "...", "slug": "..."}`
/// - Language-nested (Arches export): `{"en": {"name": "...", ...}}`, resolved
///   to "en", else the lowest language key.
///
/// Always serializes flat.
#[derive(Clone, Debug, Serialize, Default)]
pub struct StaticResourceDescriptors {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub map_popup: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub slug: Option<String>,
    /// Representative display point as a geojson `Point`
    /// (`{"type":"Point","coordinates":[lng,lat]}`), computed from the resource's
    /// primary geometry (centroid / point-on-surface) — the "location descriptor",
    /// a sibling of `name`/`map_popup`. Consumers (e.g. ros-madair-emit's grid edge)
    /// use it to place a pin without reading the full geometry. `None` until a
    /// descriptor template / builder populates it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub point: Option<String>,
}

impl StaticResourceDescriptors {
    /// Check if all descriptors are empty
    pub fn is_empty(&self) -> bool {
        self.name.is_none()
            && self.map_popup.is_none()
            && self.description.is_none()
            && self.slug.is_none()
            && self.point.is_none()
    }

    /// Create empty descriptors
    pub fn empty() -> Self {
        Self::default()
    }
}

/// The flat form, field for field; what both forms deserialize through.
#[derive(Clone, Deserialize)]
struct FlatDescriptors {
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    map_popup: Option<String>,
    #[serde(default)]
    description: Option<String>,
    #[serde(default)]
    slug: Option<String>,
    #[serde(default)]
    point: Option<String>,
}

const DESCRIPTOR_FIELDS: [&str; 5] = ["name", "map_popup", "description", "slug", "point"];

impl From<FlatDescriptors> for StaticResourceDescriptors {
    fn from(flat: FlatDescriptors) -> Self {
        StaticResourceDescriptors {
            name: flat.name,
            map_popup: flat.map_popup,
            description: flat.description,
            slug: flat.slug,
            point: flat.point,
        }
    }
}

impl<'de> Deserialize<'de> for StaticResourceDescriptors {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        let value = serde_json::Value::deserialize(deserializer)?;
        // Language-nested: a non-empty object of objects, none keyed by a
        // descriptor field.
        let nested = match &value {
            serde_json::Value::Object(map) => {
                !map.is_empty()
                    && map.values().all(serde_json::Value::is_object)
                    && !map.keys().any(|k| DESCRIPTOR_FIELDS.contains(&k.as_str()))
            }
            _ => false,
        };
        if nested {
            let by_lang: HashMap<String, FlatDescriptors> =
                serde_json::from_value(value).map_err(serde::de::Error::custom)?;
            return Ok(by_lang
                .get("en")
                .or_else(|| crate::sorted_serde::lowest_key_value(&by_lang))
                .cloned()
                .map(Into::into)
                .unwrap_or_default());
        }
        serde_json::from_value::<FlatDescriptors>(value)
            .map(Into::into)
            .map_err(serde::de::Error::custom)
    }
}

/// Configuration for a single descriptor type (name, description, map_popup)
///
/// The default descriptor function stores a single `nodegroup_id` because all
/// placeholders must come from the same nodegroup.  Non-default functions (such
/// as the Multi-card Resource Descriptor) may reference nodes across multiple
/// nodegroups, in which case `nodegroup_ids` is populated instead.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DescriptorTypeConfig {
    /// Single nodegroup (default descriptor function).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub nodegroup_id: Option<String>,
    /// Multiple nodegroups (non-default descriptor functions).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub nodegroup_ids: Option<Vec<String>>,
    pub string_template: String,
}

impl DescriptorTypeConfig {
    /// Return all nodegroup IDs referenced by this config.
    pub fn all_nodegroup_ids(&self) -> Vec<&str> {
        if let Some(ids) = &self.nodegroup_ids {
            ids.iter().map(|s| s.as_str()).collect()
        } else if let Some(id) = &self.nodegroup_id {
            vec![id.as_str()]
        } else {
            vec![]
        }
    }

    /// Whether this config spans multiple nodegroups.
    pub fn is_multi_nodegroup(&self) -> bool {
        self.nodegroup_ids.as_ref().is_some_and(|ids| ids.len() > 1)
    }
}

/// Complete descriptor configuration from functions_x_graphs
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DescriptorConfig {
    #[serde(serialize_with = "crate::sorted_serde::sorted_map")]
    pub descriptor_types: HashMap<String, DescriptorTypeConfig>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::graph::{StaticGraph, StaticTile};

    /// Build a minimal graph via JSON deserialization with descriptor function config
    fn build_test_graph(descriptor_types: Vec<(&str, &str, &str)>) -> StaticGraph {
        let dt: HashMap<String, serde_json::Value> = descriptor_types
            .into_iter()
            .map(|(dtype, ng_id, template)| {
                (
                    dtype.to_string(),
                    serde_json::json!({
                        "nodegroup_id": ng_id,
                        "string_template": template,
                    }),
                )
            })
            .collect();

        let graph_json = serde_json::json!({
            "graphid": "test-graph",
            "name": {"en": "Test Graph"},
            "root": {
                "nodeid": "root-id",
                "name": "Root",
                "datatype": "semantic",
                "graph_id": "test-graph"
            },
            "nodes": [
                {
                    "nodeid": "root-id",
                    "name": "Root",
                    "datatype": "semantic",
                    "graph_id": "test-graph"
                },
                {
                    "nodeid": "name-node-id",
                    "name": "Name",
                    "alias": "name",
                    "datatype": "string",
                    "nodegroup_id": "name-ng",
                    "graph_id": "test-graph"
                },
                {
                    "nodeid": "slug-node-id",
                    "name": "Slug",
                    "alias": "slug",
                    "datatype": "string",
                    "nodegroup_id": "slug-ng",
                    "graph_id": "test-graph"
                }
            ],
            "nodegroups": [
                { "nodegroupid": "name-ng", "cardinality": "1" },
                { "nodegroupid": "slug-ng", "cardinality": "1" }
            ],
            "edges": [
                { "domainnode_id": "root-id", "rangenode_id": "name-node-id" },
                { "domainnode_id": "root-id", "rangenode_id": "slug-node-id" }
            ],
            "functions_x_graphs": [
                {
                    "config": { "descriptor_types": dt },
                    "function_id": DESCRIPTOR_FUNCTION_ID,
                    "graph_id": "test-graph",
                    "id": "fxg-1"
                }
            ]
        });

        let graph: StaticGraph = serde_json::from_value(graph_json).expect("test graph JSON");
        graph
    }

    fn make_tile(nodegroup_id: &str, node_id: &str, value: &str) -> StaticTile {
        let mut tile = StaticTile::new_empty(nodegroup_id.to_string());
        tile.resourceinstance_id = "res-1".to_string();
        tile.tileid = Some("tile-1".to_string());
        tile.data.insert(
            node_id.to_string(),
            serde_json::json!({"en": {"value": value, "direction": "ltr"}}),
        );
        tile
    }

    #[test]
    fn test_build_descriptors_slug() {
        let indexed = build_test_graph(vec![
            ("name", "name-ng", "<Name>"),
            ("slug", "slug-ng", "<Slug>"),
        ]);

        let tiles = vec![
            make_tile("name-ng", "name-node-id", "My Resource"),
            make_tile("slug-ng", "slug-node-id", "My Resource"),
        ];

        let descriptors = indexed.build_descriptors(&tiles);

        assert_eq!(descriptors.name.as_deref(), Some("My Resource"));
        assert_eq!(descriptors.slug.as_deref(), Some("my-resource"));
        assert_eq!(descriptors.description, None);
        assert_eq!(descriptors.map_popup, None);
    }

    #[test]
    fn a_multicard_function_names_nodes_by_alias() {
        // Another descriptors function (a multicard one): a placeholder is an
        // alias, in any nodegroup, valued from its first tile by sortorder
        // (unordered last); "" with no tile, or for an empty template, and
        // never "Undefined"; an unknown alias keeps its placeholder
        let mut graph = build_test_graph(vec![
            ("name", "", "<name> <slug>"),
            ("description", "", ""),
            ("map_popup", "", "<nope>"),
        ]);
        graph.functions_x_graphs.as_mut().unwrap()[0].function_id = "multicard".to_string();
        let mut unordered = make_tile("name-ng", "name-node-id", "Unordered");
        unordered.sortorder = None;
        let mut later = make_tile("name-ng", "name-node-id", "Later");
        later.sortorder = Some(1);
        let mut first = make_tile("name-ng", "name-node-id", "First");
        first.sortorder = Some(0);

        let descriptors = graph.build_descriptors(&[unordered, later, first]);
        assert_eq!(descriptors.name.as_deref(), Some("First "));
        assert_eq!(descriptors.description.as_deref(), Some(""));
        assert_eq!(descriptors.map_popup.as_deref(), Some("<nope>"));
        assert_eq!(graph.build_descriptors(&[]).name.as_deref(), Some(" "));
    }

    /// A graph whose primary descriptor config is `name` over nodegroup
    /// `ng`, with a node named "Name" in it and another, of the same name,
    /// in `other`, plus the domain and file nodes `nodes` (in `ng`)
    fn arches_rule_graph(template: &str, nodes: Vec<serde_json::Value>) -> StaticGraph {
        let node = |id: &str, name: &str, datatype: &str, ng: &str| {
            serde_json::json!({
                "nodeid": id, "name": name, "alias": id, "datatype": datatype,
                "nodegroup_id": ng, "graph_id": "g"
            })
        };
        let root = serde_json::json!({"nodeid": "root", "name": "Root", "datatype": "semantic", "graph_id": "g"});
        let mut all = vec![
            root.clone(),
            node("other-name", "Name", "string", "other"),
            node("name", "Name", "string", "ng"),
        ];
        all.extend(nodes);
        serde_json::from_value(serde_json::json!({
            "graphid": "g", "name": {"en": "G"}, "root": root, "nodes": all,
            "nodegroups": [{"nodegroupid": "ng", "cardinality": "n"}, {"nodegroupid": "other", "cardinality": "1"}],
            "edges": [],
            "functions_x_graphs": [{
                "config": {"descriptor_types": {"name": {"nodegroup_id": "ng", "string_template": template}}},
                "function_id": DESCRIPTOR_FUNCTION_ID, "graph_id": "g", "id": "f"
            }]
        }))
        .expect("test graph JSON")
    }

    fn tile_with(
        nodegroup_id: &str,
        sortorder: Option<i32>,
        data: serde_json::Value,
    ) -> StaticTile {
        let mut tile = StaticTile::new_empty(nodegroup_id.to_string());
        tile.resourceinstance_id = "res-1".to_string();
        tile.sortorder = sortorder;
        tile.data = serde_json::from_value(data).unwrap();
        tile
    }

    fn text(value: &str) -> serde_json::Value {
        serde_json::json!({"en": {"value": value, "direction": "ltr"}})
    }

    #[test]
    fn a_primary_descriptor_names_nodes_of_its_nodegroup_in_its_first_tile_by_sortorder() {
        // As Arches' primary descriptors function: the configured
        // nodegroup's node of that name (not the other nodegroup's), from
        // the first tile by sortorder (unordered last) only, even when it
        // has no value and a later tile does
        let graph = arches_rule_graph("<Name>", vec![]);
        let other = tile_with(
            "other",
            Some(0),
            serde_json::json!({"other-name": text("Wrong")}),
        );
        let unordered = tile_with("ng", None, serde_json::json!({"name": text("Unordered")}));
        let second = tile_with("ng", Some(1), serde_json::json!({"name": text("Second")}));
        let first = tile_with("ng", Some(0), serde_json::json!({"name": text("First")}));
        let tiles = [other.clone(), unordered.clone(), second.clone(), first];
        assert_eq!(
            graph.build_descriptors(&tiles).name.as_deref(),
            Some("First")
        );

        let empty = tile_with("ng", Some(0), serde_json::json!({"name": null}));
        let tiles = [other.clone(), unordered.clone(), second.clone(), empty];
        assert_eq!(
            graph.build_descriptors(&tiles).name.as_deref(),
            Some("Undefined")
        );

        // A node the tile has no key for keeps its placeholder, as does
        // every node when the nodegroup has no tile
        let keyless = tile_with("ng", Some(0), serde_json::json!({}));
        assert_eq!(
            graph.build_descriptors(&[keyless]).name.as_deref(),
            Some("<Name>")
        );
        assert_eq!(
            graph.build_descriptors(&[other]).name.as_deref(),
            Some("<Name>")
        );
    }

    #[test]
    fn descriptors_do_not_depend_on_the_order_tiles_come_in() {
        // Ties of sortorder (and none) go by tile id, where Arches leaves
        // them to the database; the slug's first tile with a value too
        let graph = build_test_graph(vec![
            ("name", "name-ng", "<Name>"),
            ("slug", "name-ng", "<Name>"),
        ]);
        let tile = |id: &str, sortorder: Option<i32>, value: &str| {
            let mut tile = make_tile("name-ng", "name-node-id", value);
            tile.tileid = Some(id.to_string());
            tile.sortorder = sortorder;
            tile
        };
        for tiles in [
            vec![tile("b", Some(0), "Bee"), tile("a", Some(0), "Ay")],
            vec![tile("b", None, "Bee"), tile("a", None, "Ay")],
        ] {
            let mut reversed = tiles.clone();
            reversed.reverse();
            for order in [tiles, reversed] {
                let descriptors = graph.build_descriptors(&order);
                assert_eq!(descriptors.name.as_deref(), Some("Ay"));
                assert_eq!(descriptors.slug.as_deref(), Some("ay"));
            }
        }
    }

    #[test]
    fn a_primary_descriptor_renders_domain_values_and_files_as_arches_does() {
        let options = serde_json::json!({"options": [
            {"id": "o1", "selected": false, "text": {"en": "john", "de": "Johann"}},
            {"id": "o2", "selected": false, "text": {"en": "Paul"}}
        ]});
        let mut domain = serde_json::json!({
            "nodeid": "domain", "name": "Domain", "alias": "domain",
            "datatype": "domain-value", "nodegroup_id": "ng", "graph_id": "g"
        });
        domain["config"] = options.clone();
        let mut domains = domain.clone();
        domains["nodeid"] = "domains".into();
        domains["name"] = "Domains".into();
        domains["alias"] = "domains".into();
        domains["datatype"] = "domain-value-list".into();
        let files = serde_json::json!({
            "nodeid": "files", "name": "Files", "alias": "files",
            "datatype": "file-list", "nodegroup_id": "ng", "graph_id": "g"
        });
        let graph = arches_rule_graph("<Domain>; <Domains>; <Files>", vec![domain, domains, files]);
        let tile = tile_with(
            "ng",
            Some(0),
            serde_json::json!({
                "domain": "o2",
                "domains": ["o1", "missing", "o2"],
                "files": [{"url": "/files/a", "name": "a"}, {"url": "/files/b", "name": "b"}]
            }),
        );
        assert_eq!(
            graph.build_descriptors(&[tile]).name.as_deref(),
            Some("Paul; john,Paul; /files/a | /files/b")
        );
    }

    #[test]
    fn test_build_descriptors_slug_absent_is_none() {
        let indexed = build_test_graph(vec![("name", "name-ng", "<Name>")]);

        let tiles = vec![make_tile("name-ng", "name-node-id", "My Resource")];

        let descriptors = indexed.build_descriptors(&tiles);

        assert_eq!(descriptors.name.as_deref(), Some("My Resource"));
        assert!(descriptors.slug.is_none());
    }

    #[test]
    fn test_descriptors_is_empty() {
        let d = StaticResourceDescriptors::default();
        assert!(d.is_empty());

        let d = StaticResourceDescriptors {
            slug: Some("test".to_string()),
            ..Default::default()
        };
        assert!(!d.is_empty());
    }

    #[test]
    fn test_descriptors_serde_roundtrip_with_slug() {
        let d = StaticResourceDescriptors {
            name: Some("Test".to_string()),
            slug: Some("test-slug".to_string()),
            description: None,
            map_popup: None,
            point: None,
        };
        let json = serde_json::to_string(&d).unwrap();
        let parsed: StaticResourceDescriptors = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed.slug.as_deref(), Some("test-slug"));
        assert_eq!(parsed.name.as_deref(), Some("Test"));
    }

    #[test]
    fn test_descriptors_deserialize_without_slug_is_backwards_compatible() {
        let json = r#"{"name": "Test"}"#;
        let parsed: StaticResourceDescriptors = serde_json::from_str(json).unwrap();
        assert_eq!(parsed.name.as_deref(), Some("Test"));
        assert!(parsed.slug.is_none());
    }

    #[test]
    fn test_descriptors_deserialize_language_nested() {
        let json = r#"{"de": {"name": "Gruppe"}, "en": {"name": "Group", "map_popup": "A group"}}"#;
        let parsed: StaticResourceDescriptors = serde_json::from_str(json).unwrap();
        assert_eq!(parsed.name.as_deref(), Some("Group"));
        assert_eq!(parsed.map_popup.as_deref(), Some("A group"));

        // No "en": the lowest language key
        let json = r#"{"ga": {"name": "Grúpa"}, "de": {"name": "Gruppe"}}"#;
        let parsed: StaticResourceDescriptors = serde_json::from_str(json).unwrap();
        assert_eq!(parsed.name.as_deref(), Some("Gruppe"));

        // Serializes flat
        let out = serde_json::to_value(&parsed).unwrap();
        assert_eq!(out, serde_json::json!({"name": "Gruppe"}));
    }

    #[test]
    fn test_descriptors_deserialize_empty_and_malformed() {
        let parsed: StaticResourceDescriptors = serde_json::from_str("{}").unwrap();
        assert!(parsed.is_empty());
        assert!(serde_json::from_str::<StaticResourceDescriptors>(r#"{"name": 5}"#).is_err());
        assert!(
            serde_json::from_str::<StaticResourceDescriptors>(r#"{"en": {"name": 5}}"#).is_err()
        );
    }

    #[test]
    fn test_build_descriptors_multi_nodegroup() {
        // Build a graph with a non-default descriptor function using nodegroup_ids
        let graph_json = serde_json::json!({
            "graphid": "test-graph",
            "name": {"en": "Test Graph"},
            "root": {
                "nodeid": "root-id",
                "name": "Root",
                "datatype": "semantic",
                "graph_id": "test-graph"
            },
            "nodes": [
                {
                    "nodeid": "root-id",
                    "name": "Root",
                    "datatype": "semantic",
                    "graph_id": "test-graph"
                },
                {
                    "nodeid": "name-node-id",
                    "name": "Name",
                    "alias": "name",
                    "datatype": "string",
                    "nodegroup_id": "name-ng",
                    "graph_id": "test-graph"
                },
                {
                    "nodeid": "desc-node-id",
                    "name": "Description",
                    "alias": "description",
                    "datatype": "string",
                    "nodegroup_id": "desc-ng",
                    "graph_id": "test-graph"
                }
            ],
            "nodegroups": [
                { "nodegroupid": "name-ng", "cardinality": "1" },
                { "nodegroupid": "desc-ng", "cardinality": "1" }
            ],
            "edges": [
                { "domainnode_id": "root-id", "rangenode_id": "name-node-id" },
                { "domainnode_id": "root-id", "rangenode_id": "desc-node-id" }
            ],
            "functions_x_graphs": [
                {
                    "config": {
                        "descriptor_types": {
                            "name": {
                                "nodegroup_ids": ["name-ng", "desc-ng"],
                                // Names: an alias first, failing that a name
                                "string_template": "<Name> - <description>"
                            }
                        }
                    },
                    "function_id": "00b2d15a-fda0-4578-b79a-784e4138664b",
                    "graph_id": "test-graph",
                    "id": "fxg-1"
                }
            ]
        });

        let graph: StaticGraph = serde_json::from_value(graph_json).expect("test graph JSON");
        let indexed = graph;

        let tiles = vec![
            make_tile("name-ng", "name-node-id", "Heritage Item 42"),
            make_tile("desc-ng", "desc-node-id", "A fine building"),
        ];

        let descriptors = indexed.build_descriptors(&tiles);
        assert_eq!(
            descriptors.name.as_deref(),
            Some("Heritage Item 42 - A fine building")
        );
    }
}
