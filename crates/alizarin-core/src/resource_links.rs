//! A resource's links to other resources, each with its property: the edges
//! a link index (Rós Madair's, for budgeted search and a reverse index) is
//! built from. Arches graph semantics, so every backend and every consumer
//! read a link's property alike; what a hop costs is the consumer's.
//!
//! A link is a value of a `resource-instance` or `resource-instance-list`
//! node, or a `Link` key of an extension datatype's index spec, from the
//! resource holding the tile to the resource it names. Its property, most
//! specific first, each of the two directions on its own:
//!
//! 1. the value's own `ontologyProperty` / `inverseOntologyProperty`
//!    (Arches writes one per link; an empty string is none);
//! 2. the node config's `graphs[]` entry for the target's graph;
//! 3. the ontology property of the edge into the node (forward only: an
//!    edge has no inverse).
//!
//! The target's graph comes from the resource lookup given, else the
//! resource's own `__cache`, else the node config if it allows one graph
//! only; `null` if none of them says.

use std::collections::HashMap;

use serde::Serialize;
use serde_json::Value;

use crate::extension_type_registry::ExtensionTypeRegistry;
use crate::graph::{GraphLookup, StaticNode, StaticResource};
use crate::value_cache::{ResourceLookup, ValueCache};

/// One link from a resource to another. Every binding returns these as
/// they serialise.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ResourceLink {
    /// The resource holding the tile.
    pub from: String,
    /// The resource it names.
    pub to: String,
    /// The target's graph, if known.
    pub to_graph: Option<String>,
    /// The node holding the value, by id.
    pub node: String,
    /// That node's alias.
    pub alias: Option<String>,
    /// The tile holding the value.
    pub tile: Option<String>,
    /// The property from `from` to `to`.
    pub property: Option<String>,
    /// The property from `to` back to `from`.
    pub inverse_property: Option<String>,
}

/// Every link in `resource`, in tile order, then node order, then value
/// order. `resources` (a registry, say) names targets' graphs before the
/// resource's own `__cache` does; `extensions` gives extension datatypes'
/// `Link` keys.
pub fn resource_links(
    resource: &StaticResource,
    graph: &dyn GraphLookup,
    resources: Option<&dyn ResourceLookup>,
    extensions: Option<&ExtensionTypeRegistry>,
) -> Vec<ResourceLink> {
    let from = &resource.resourceinstance.resourceinstanceid;
    let own_cache = ValueCache::of(resource.cache.as_ref());
    let mut edge_properties: HashMap<&str, Option<&str>> = HashMap::new();
    let mut links = Vec::new();
    for tile in resource.tiles.iter().flatten() {
        for node in graph.get_nodes_in_nodegroup(&tile.nodegroup_id) {
            let Some(value) = tile.data.get(&node.nodeid).filter(|v| !v.is_null()) else {
                continue;
            };
            // Each target with its value entry, if the value has entries.
            let targets: Vec<(String, Option<&Value>)> = match node.datatype.as_str() {
                "resource-instance" | "resource-instance-list" => value
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|entry| {
                        let id = entry.get("resourceId").and_then(Value::as_str)?;
                        Some((id.to_string(), Some(entry)))
                    })
                    .collect(),
                datatype => match extensions.and_then(|registry| {
                    registry.index_spec(datatype, value, graph.node_config_value(&node.nodeid))
                }) {
                    Some(spec) if matches!(spec.class, crate::IndexClass::Link) => {
                        spec.keys.into_iter().map(|id| (id, None)).collect()
                    }
                    _ => continue,
                },
            };
            let edge_property = *edge_properties
                .entry(node.nodeid.as_str())
                .or_insert_with(|| edge_property(graph, &node.nodeid));
            for (to, entry) in targets {
                let to_graph = resources
                    .and_then(|r| r.related_entry(&to))
                    .or_else(|| own_cache.related_entry(&to))
                    .map(|e| e.graph_id)
                    .filter(|id| !id.is_empty())
                    .or_else(|| only_graph(node).map(str::to_string));
                let configured = to_graph.as_deref().and_then(|id| graph_config(node, id));
                let property = own(entry, "ontologyProperty")
                    .or_else(|| configured.and_then(|c| own(Some(c), "ontologyProperty")))
                    .or(edge_property)
                    .map(str::to_string);
                let inverse_property = own(entry, "inverseOntologyProperty")
                    .or_else(|| configured.and_then(|c| own(Some(c), "inverseOntologyProperty")))
                    .map(str::to_string);
                links.push(ResourceLink {
                    from: from.clone(),
                    to,
                    to_graph,
                    node: node.nodeid.clone(),
                    alias: node.alias.clone(),
                    tile: tile.tileid.clone(),
                    property,
                    inverse_property,
                });
            }
        }
    }
    links
}

/// [`resource_links`] of a resource's JSON (`{resourceinstance, tiles}`)
/// against registered graph `graph_id` (plain or layered), serialised: every
/// binding's `resource_links_from_json`.
pub fn resource_links_from_json(
    resource_json: &str,
    graph_id: &str,
    resources: Option<&dyn ResourceLookup>,
    extensions: Option<&ExtensionTypeRegistry>,
) -> Result<Value, String> {
    let resource: StaticResource = serde_json::from_str(resource_json)
        .map_err(|e| format!("Failed to parse resource: {e}"))?;
    let graph = crate::registry::registered_graph(graph_id)?;
    serde_json::to_value(resource_links(&resource, &graph, resources, extensions))
        .map_err(|e| format!("Failed to serialize links: {e}"))
}

/// A non-empty string field of a value entry or a `graphs[]` entry.
fn own<'v>(entry: Option<&'v Value>, key: &str) -> Option<&'v str> {
    entry?.get(key)?.as_str().filter(|s| !s.is_empty())
}

/// The node config's `graphs[]` entry for `graph_id`.
fn graph_config<'n>(node: &'n StaticNode, graph_id: &str) -> Option<&'n Value> {
    node.config
        .get("graphs")?
        .as_array()?
        .iter()
        .find(|g| g.get("graphid").and_then(Value::as_str) == Some(graph_id))
}

/// The one graph the node config allows, if it allows only one.
fn only_graph(node: &StaticNode) -> Option<&str> {
    match node.config.get("graphs")?.as_array()?.as_slice() {
        [only] => only.get("graphid")?.as_str().filter(|s| !s.is_empty()),
        _ => None,
    }
}

/// The ontology property of the edge into `node_id`.
fn edge_property<'g>(graph: &'g dyn GraphLookup, node_id: &str) -> Option<&'g str> {
    graph
        .edges_slice()
        .iter()
        .find(|e| e.rangenode_id == node_id)?
        .ontologyproperty
        .as_deref()
        .filter(|s| !s.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    const DATA: &str = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../tests/data/output-parity"
    );

    fn fixture() -> (crate::StaticGraph, StaticResource) {
        let read = |name: &str| std::fs::read_to_string(format!("{DATA}/{name}")).unwrap();
        let graph = serde_json::from_str::<crate::GraphWrapper>(&read("links-graph.json"))
            .unwrap()
            .graph
            .remove(0);
        let resource = serde_json::from_str(&read("links-resource.json")).unwrap();
        (graph, resource)
    }

    /// A link as (its target's last digit, its graph's, property, inverse).
    type Summary = (String, Option<String>, Option<String>, Option<String>);

    fn summary(links: &[ResourceLink]) -> Vec<Summary> {
        links
            .iter()
            .map(|l| {
                (
                    l.to[l.to.len() - 1..].to_string(),
                    l.to_graph.as_ref().map(|g| g[g.len() - 1..].to_string()),
                    l.property.clone(),
                    l.inverse_property.clone(),
                )
            })
            .collect()
    }

    fn p(name: &str) -> Option<String> {
        Some(format!("http://example.org/{name}"))
    }

    #[test]
    fn each_link_takes_its_property_from_the_most_specific_source() {
        let (graph, resource) = fixture();
        let links = resource_links(&resource, &graph, None, None);
        assert_eq!(
            summary(&links),
            vec![
                // Its own property; the inverse, empty there, from the
                // config entry for the graph its __cache entry names.
                ("1".into(), Some("a".into()), p("own"), p("P46")),
                // No graph known, two allowed: the edge's, no inverse.
                ("4".into(), None, p("edge-part"), None),
                // Empty own properties: the config's, for the one graph
                // the node allows.
                ("2".into(), Some("b".into()), p("P67"), p("P67i")),
                ("3".into(), Some("b".into()), p("P67"), p("P67i")),
            ]
        );
        assert_eq!(links[0].alias.as_deref(), Some("part_of"));
        assert_eq!(links[0].from, "1a1a1a1a-0000-4000-8000-0000000000f1");
        assert_eq!(
            links[2].tile.as_deref(),
            Some("1a1a1a1a-0000-4000-8000-0000000000c3")
        );
    }

    /// An extension datatype whose index spec names the resources it links.
    struct LinkedText;
    impl crate::extension_type_registry::ExtensionTypeHandler for LinkedText {
        fn capabilities(&self) -> crate::extension_type_registry::HandlerCapabilities {
            crate::extension_type_registry::HandlerCapabilities {
                can_index: true,
                ..Default::default()
            }
        }
        fn index_spec(
            &self,
            tile_data: &Value,
            _config: Option<&Value>,
        ) -> Result<Option<crate::IndexSpec>, crate::extension_type_registry::ExtensionError>
        {
            Ok(Some(crate::IndexSpec {
                class: crate::IndexClass::Link,
                keys: serde_json::from_value(tile_data["links"].clone()).unwrap(),
            }))
        }
    }

    #[test]
    fn an_extension_datatypes_link_keys_are_links() {
        // `refers_to` as an extension datatype: no value entries, so the
        // properties come from its config's one graph.
        let read = |name: &str| std::fs::read_to_string(format!("{DATA}/{name}")).unwrap();
        let graph_json = read("links-graph.json").replace("resource-instance-list", "linked-text");
        let graph = serde_json::from_str::<crate::GraphWrapper>(&graph_json)
            .unwrap()
            .graph
            .remove(0);
        let mut resource: StaticResource =
            serde_json::from_str(&read("links-resource.json")).unwrap();
        let tiles = resource.tiles.as_mut().unwrap();
        tiles[2].data.insert(
            "1a1a1a1a-0000-4000-8000-000000000021".into(),
            serde_json::json!({"links": ["1c1c1c1c-0000-4000-8000-000000000002"]}),
        );
        let mut registry = ExtensionTypeRegistry::new();
        registry.register("linked-text", std::sync::Arc::new(LinkedText));
        let links = resource_links(&resource, &graph, None, Some(&registry));
        assert_eq!(
            summary(&links[2..]),
            vec![("2".into(), Some("b".into()), p("P67"), p("P67i"))]
        );
        // Without the handler, the value is no link.
        assert_eq!(resource_links(&resource, &graph, None, None).len(), 2);
    }

    #[test]
    fn a_lookup_names_a_targets_graph_before_the_resources_own_cache() {
        let (graph, resource) = fixture();
        // Target 4 in graph B, whose config entry has empty properties: the
        // edge's still. Target 1 moved to B: its own forward property stays,
        // and B's config gives no inverse.
        let mut lookup = ValueCache::default();
        for id in ["1", "4"] {
            let id = format!("1c1c1c1c-0000-4000-8000-00000000000{id}");
            let entry = serde_json::json!({
                "datatype": "resource-instance", "id": id, "type": "B",
                "graphId": "1b1b1b1b-0000-4000-8000-00000000000b",
            });
            lookup
                .resources
                .insert(id, serde_json::from_value(entry).unwrap());
        }
        let links = resource_links(&resource, &graph, Some(&lookup), None);
        assert_eq!(
            summary(&links[..2]),
            vec![
                ("1".into(), Some("b".into()), p("own"), None),
                ("4".into(), Some("b".into()), p("edge-part"), None),
            ]
        );
    }
}
