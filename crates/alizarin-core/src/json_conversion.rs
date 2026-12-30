use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::cell::RefCell;
/// Hierarchical tree conversion for resources
///
/// This module provides bidirectional conversion between:
/// - **Tiled format**: `{"business_data": {"resources": [StaticResource, ...]}}` (Arches export format)
/// - **Tree format**: Array of nested hierarchical JSON using node aliases as keys `[{...}, {...}]`
///
/// These are NOT simple serialization functions - they perform structural transformation:
/// - `tiles_to_tree()`: Tiled resources → Array of nested tree objects
/// - `tree_to_tiles()`: Array of nested tree objects → Tiled resources with business_data wrapper
use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::Arc;

use crate::extension_type_registry::ExtensionTypeRegistry;
use crate::graph::GraphLookup;
use crate::graph::{allocate_multi_tile_id, canonical_tile_id, StaticGraph};
use crate::graph::{StaticResource, StaticResourceMetadata};
use crate::graph_mutator::generate_uuid_v5;
use crate::instance_wrapper_core::is_node_single_cardinality_with;
use crate::pseudo_value_core::{
    PseudoListCore, PseudoValueCore, TileBuilderContext, TileBuilderMap, VisitorContext,
};
use crate::registry::is_list_datatype;
use crate::string_utils::snake_to_camel;
use crate::type_coercion::coerce_value_with_concepts;
use crate::{StaticNode, StaticTile};

/// Wrapper for business data import/export format
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BusinessDataWrapper {
    pub business_data: BusinessData,
}

/// Business data containing resources
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BusinessData {
    pub resources: Vec<StaticResource>,
}

/// The id a resource of `graph_id` gets from its key: the uuid5 conversion
/// gives a tree without a `resourceinstanceid` from its `id_key` (or its
/// slug), and the CSV loader a bare ResourceID. So a host can name a
/// record before converting it.
pub fn resource_id_for_key(graph_id: &str, key: &str) -> String {
    generate_uuid_v5(("resource", Some(graph_id)), key)
}

/// Create a StaticResource from basic components with computed descriptors
pub fn create_static_resource(
    resourceinstanceid: String,
    graph_id: String,
    tiles: Vec<StaticTile>,
    graph: &impl GraphLookup,
) -> StaticResource {
    let descriptors = graph.build_descriptors(&tiles);

    // Use name from descriptors, or fallback to resourceinstanceid
    let name = descriptors
        .name()
        .map_or_else(|| resourceinstanceid.clone(), str::to_string);

    StaticResource {
        resourceinstance: StaticResourceMetadata {
            descriptors,
            graph_id,
            name,
            resourceinstanceid,
            publication_id: None,
            principaluser_id: None,
            legacyid: None,
            graph_publication_id: None,
            createdtime: None,
            lastmodified: None,
            resource_instance_lifecycle_state_id: None,
            lifecycle_state_conflict: Vec::new(),
        },
        tiles: Some(tiles),
        metadata: HashMap::new(),
        cache: None,
        scopes: None,
        tiles_loaded: Some(true),
    }
}

/// Convert tiled resources to nested tree array
///
/// **Structural transformation** (not just serialization):
/// - Input: `{"business_data": {"resources": [StaticResource, ...]}}` OR single StaticResource
/// - Output: Array of nested JSON tree objects `[{...}, {...}]`
///
/// Each resource tree uses node aliases as keys.
pub fn tiles_to_tree(input: &Value, graph: &impl GraphLookup) -> Result<Value, String> {
    let resources = extract_resources(input)?;

    let mut tree_resources = Vec::new();

    for resource in resources {
        let tiles = resource
            .tiles
            .as_ref()
            .ok_or_else(|| "Resource has no tiles".to_string())?;

        let tree = resource_tiles_to_tree(tiles, &resource.resourceinstance, graph)?;
        tree_resources.push(tree);
    }

    Ok(Value::Array(tree_resources))
}

/// Convert a single resource's tiles to tree format. Pass the tiles by value
/// (or as `Arc`s) to spare copying them, or borrowed ([`IntoSharedTile`]).
pub fn resource_tiles_to_tree(
    tiles: impl IntoIterator<Item = impl IntoSharedTile>,
    metadata: &StaticResourceMetadata,
    graph: &impl GraphLookup,
) -> Result<Value, String> {
    let nodes_by_alias = graph
        .nodes_by_alias_arc()
        .ok_or_else(|| "Graph indices not built - call build_indices() first".to_string())?;

    let edges = graph
        .edges_map()
        .ok_or_else(|| "Graph indices not built - call build_indices() first".to_string())?;

    // Build pseudo_cache from tiles
    let pseudo_cache = build_pseudo_cache_from_tiles(tiles, nodes_by_alias, graph, edges);

    // Create root pseudo value
    let root = graph.root_node();
    let root_alias = root.alias.clone().unwrap_or_default();

    let child_node_ids = graph
        .get_child_ids(&root.nodeid)
        .cloned()
        .unwrap_or_default();

    let root_pseudo =
        PseudoValueCore::from_node_and_tile(Arc::new(root.clone()), None, None, child_node_ids);

    let root_list =
        PseudoListCore::from_values_with_cardinality(root_alias.clone(), vec![root_pseudo], true);

    let mut full_cache = pseudo_cache;
    full_cache.insert(root_alias.clone(), root_list.clone());

    let ctx = VisitorContext::new(&full_cache, nodes_by_alias, edges);

    let mut tree = if let Some(root_value) = root_list.values.first() {
        root_value.to_json(&ctx)
    } else {
        Value::Object(Map::new())
    };

    attach_tree_metadata(&mut tree, metadata);

    Ok(tree)
}

/// Attach the resource-level metadata keys (`resourceinstanceid`, `graph_id`,
/// `_name`/`_description`/`_slug`, `legacyid`) onto a built tree root.
fn attach_tree_metadata(tree: &mut Value, metadata: &StaticResourceMetadata) {
    if let Some(obj) = tree.as_object_mut() {
        obj.insert(
            "resourceinstanceid".to_string(),
            Value::String(metadata.resourceinstanceid.clone()),
        );
        obj.insert(
            "graph_id".to_string(),
            Value::String(metadata.graph_id.clone()),
        );
        // In the current language, as the bindings show them
        if let Some(name) = metadata.descriptors.name() {
            obj.insert("_name".to_string(), Value::String(name.to_string()));
        }
        if let Some(desc) = metadata.descriptors.description() {
            obj.insert("_description".to_string(), Value::String(desc.to_string()));
        }
        if let Some(ref slug) = metadata.descriptors.slug {
            obj.insert("_slug".to_string(), Value::String(slug.clone()));
        }
        match metadata.legacyid {
            Some(ref legacyid) => {
                obj.insert("legacyid".to_string(), Value::String(legacyid.clone()));
            }
            None => {
                obj.insert("legacyid".to_string(), Value::Null);
            }
        }
    }
}

/// Convert a single resource's tiles to a tree with a caller-supplied
/// [`SerializationOptions`] + [`SerializationContext`] -- the context-aware
/// counterpart of [`resource_tiles_to_tree`] (which pins TileData mode + an empty
/// context and so returns raw stored values). Takes the tiles as it does.
pub fn resource_tiles_to_tree_with_context(
    tiles: impl IntoIterator<Item = impl IntoSharedTile>,
    metadata: &StaticResourceMetadata,
    graph: &impl GraphLookup,
    options: &crate::type_serialization::SerializationOptions,
    ctx: &crate::type_serialization::SerializationContext,
) -> Result<Value, String> {
    use crate::node_config::NodeConfigManager;
    use crate::type_serialization::SerializationContext;

    let nodes_by_alias = graph
        .nodes_by_alias_arc()
        .ok_or_else(|| "Graph indices not built - call build_indices() first".to_string())?;

    let edges = graph
        .edges_map()
        .ok_or_else(|| "Graph indices not built - call build_indices() first".to_string())?;

    let pseudo_cache = build_pseudo_cache_from_tiles(tiles, nodes_by_alias, graph, edges);

    let root = graph.root_node();
    let root_alias = root.alias.clone().unwrap_or_default();

    let child_node_ids = graph
        .get_child_ids(&root.nodeid)
        .cloned()
        .unwrap_or_default();

    let root_pseudo =
        PseudoValueCore::from_node_and_tile(Arc::new(root.clone()), None, None, child_node_ids);

    let root_list =
        PseudoListCore::from_values_with_cardinality(root_alias.clone(), vec![root_pseudo], true);

    let mut full_cache = pseudo_cache;
    full_cache.insert(root_alias.clone(), root_list.clone());

    let mut node_config_manager = NodeConfigManager::new();
    node_config_manager.build_from_graph(graph);

    let mut visitor = VisitorContext::new(&full_cache, nodes_by_alias, edges);
    visitor.serialization_options = options.clone();
    visitor.serialization_context = SerializationContext {
        node_config: None,
        external_resolver: ctx.external_resolver,
        concept_lookup: ctx.concept_lookup,
        resource_resolver: ctx.resource_resolver,
        extension_registry: ctx.extension_registry,
    };
    visitor.node_config_manager = Some(&node_config_manager);

    let mut tree = if let Some(root_value) = root_list.values.first() {
        root_value.to_json(&visitor)
    } else {
        Value::Object(Map::new())
    };

    attach_tree_metadata(&mut tree, metadata);

    Ok(tree)
}

/// Build a tree from pre-extracted tiles without needing a full StaticResource wrapper.
///
/// This is the pluggable entry point for tile sources other than Arches JSON —
/// tiles can come from JSON strings, msgpack blobs, network, etc.
/// The caller provides tiles as JSON; alizarin provides schema-aware tree building.
///
/// The graph must already be registered via [`crate::register_graph_owned`].
pub fn build_tree_from_tiles(
    tiles_json: &str,
    resource_id: &str,
    graph_id: &str,
) -> Result<Value, String> {
    let tiles: Vec<StaticTile> =
        serde_json::from_str(tiles_json).map_err(|e| format!("Failed to parse tiles: {e}"))?;

    let graph = crate::get_graph(graph_id).ok_or_else(|| {
        format!("Graph '{graph_id}' not registered. Call register_graph() first.")
    })?;

    let metadata = StaticResourceMetadata {
        descriptors: crate::graph::StaticResourceDescriptors::default(),
        graph_id: graph_id.to_string(),
        name: resource_id.to_string(),
        resourceinstanceid: resource_id.to_string(),
        publication_id: None,
        principaluser_id: None,
        legacyid: None,
        graph_publication_id: None,
        createdtime: None,
        lastmodified: None,
        resource_instance_lifecycle_state_id: None,
        lifecycle_state_conflict: Vec::new(),
    };

    resource_tiles_to_tree(tiles, &metadata, &graph)
}

/// The graph id a resource names: `resourceinstance.graph_id`, or a flat
/// resource's `graph_id`.
pub fn resource_graph_id(resource: &Value) -> Option<&str> {
    resource
        .get("resourceinstance")
        .and_then(|ri| ri.get("graph_id"))
        .or_else(|| resource.get("graph_id"))
        .and_then(Value::as_str)
}

/// One resource, as the bindings' tiles-to-tree functions take it: either
/// `StaticResource` JSON, or flat `{resourceinstanceid, graph_id, tiles}`
/// (descriptors then built from `graph`). A graph id it names must be
/// `graph`'s. Its id is its own, else its tiles' `resourceinstance_id`; with
/// neither, it is an error (no id is invented).
pub fn resource_for_tree(
    resource: &Value,
    graph: &impl GraphLookup,
) -> Result<StaticResource, String> {
    if let Some(named) = resource_graph_id(resource) {
        if named != graph.graph_id() {
            return Err(format!(
                "Resource is of graph '{named}', not '{}'",
                graph.graph_id()
            ));
        }
    }
    if resource.get("resourceinstance").is_some() {
        return serde_json::from_value(resource.clone())
            .map_err(|e| format!("Failed to parse resource: {e}"));
    }
    let tiles: Vec<StaticTile> = match resource.get("tiles") {
        Some(tiles) => serde_json::from_value(tiles.clone())
            .map_err(|e| format!("Failed to parse tiles: {e}"))?,
        None => Vec::new(),
    };
    let resource_id = resource
        .get("resourceinstanceid")
        .and_then(Value::as_str)
        .map(String::from)
        .or_else(|| {
            tiles
                .iter()
                .map(|t| t.resourceinstance_id.as_str())
                .find(|id| !id.is_empty())
                .map(String::from)
        })
        .ok_or_else(|| "Resource has no resourceinstanceid, nor do its tiles".to_string())?;
    Ok(create_static_resource(
        resource_id,
        graph.graph_id().to_string(),
        tiles,
        graph,
    ))
}

pub(crate) fn parse_resource_json(resource_json: &str) -> Result<Value, String> {
    serde_json::from_str(resource_json).map_err(|e| format!("Failed to parse resource: {e}"))
}

/// The registered graph a resource names, for bindings that hold graphs in
/// core's registry.
pub(crate) fn registered_graph_for(
    resource: &Value,
) -> Result<crate::graph::RegisteredGraph, String> {
    let graph_id = resource_graph_id(resource).ok_or("Missing graph_id in resource")?;
    crate::get_graph(graph_id)
        .ok_or_else(|| format!("Graph '{graph_id}' not registered. Call register_graph() first."))
}

/// The tiles of `tiles` whose `parenttile_id` names no tile among `tiles`. No
/// read can place them, so every read leaves them out. (A nested tile with no
/// `parenttile_id` is placed: under its parent nodegroup's tile, or, if that
/// nodegroup has none, under a tile-less entry for it.)
pub fn orphaned_tiles(tiles: &[StaticTile]) -> Vec<&StaticTile> {
    let ids: HashSet<&str> = tiles.iter().filter_map(|t| t.tileid.as_deref()).collect();
    tiles
        .iter()
        .filter(|tile| {
            tile.parenttile_id
                .as_deref()
                .is_some_and(|parent| !ids.contains(parent))
        })
        .collect()
}

/// [`orphaned_tiles`] of a resource, at the JSON boundary: the check a
/// caller runs to learn what every read would leave out (reads don't warn).
pub fn orphaned_tiles_from_json(resource_json: &str) -> Result<Vec<StaticTile>, String> {
    let resource: crate::graph::StaticResource =
        serde_json::from_str(resource_json).map_err(|e| format!("Invalid resource: {e}"))?;
    let tiles = resource.tiles.unwrap_or_default();
    Ok(orphaned_tiles(&tiles).into_iter().cloned().collect())
}

/// One resource (see [`resource_for_tree`]) as a node tree, its root carrying
/// `resourceinstanceid` and `graph_id`. Strict, an orphaned tile
/// ([`orphaned_tiles`]) is an error; otherwise the tree leaves it out.
fn resource_to_tree(
    resource: &Value,
    graph: &impl GraphLookup,
    strict: bool,
) -> Result<Value, String> {
    let resource = resource_for_tree(resource, graph)?;
    let tiles = resource
        .tiles
        .ok_or_else(|| "Resource has no tiles".to_string())?;
    if strict {
        if let Some(orphan) = orphaned_tiles(&tiles).first() {
            return Err(format!(
                "tile {} of nodegroup {} names parent tile {}, which isn't in the resource",
                orphan.tileid.as_deref().unwrap_or("(no id)"),
                orphan.nodegroup_id,
                orphan.parenttile_id.as_deref().unwrap_or_default()
            ));
        }
    }
    resource_tiles_to_tree(tiles, &resource.resourceinstance, graph)
}

/// One resource's JSON (see [`resource_for_tree`]) as a node tree, its root
/// carrying `resourceinstanceid` and `graph_id`.
pub fn tiles_to_tree_from_json(
    resource_json: &str,
    graph: &impl GraphLookup,
) -> Result<Value, String> {
    resource_to_tree(&parse_resource_json(resource_json)?, graph, false)
}

/// [`tiles_to_tree_from_json`] against the registered graph the resource names.
pub fn tiles_to_tree_from_json_registered(resource_json: &str) -> Result<Value, String> {
    let resource = parse_resource_json(resource_json)?;
    resource_to_tree(&resource, &registered_graph_for(&resource)?, false)
}

/// What the bindings' batch tiles-to-trees returns. Every key is always
/// present.
#[derive(Debug, Serialize)]
pub struct BatchTreesOutcome {
    pub success: bool,
    pub results: Vec<Value>,
    pub count: usize,
    pub errors: Vec<String>,
    pub error_count: usize,
}

/// Each resource of a JSON array (see [`resource_for_tree`]) as a node tree:
/// against `graph`, or, given none, against the registered graph each names.
/// Strict, an orphaned tile fails its resource ([`resource_to_tree`]) and the
/// first failure (in input order) fails the batch; otherwise failures are
/// collected as `"Resource {i}: ..."`.
pub fn batch_tiles_to_trees_from_json(
    resources_json: &str,
    graph: Option<&StaticGraph>,
    strict: bool,
) -> Result<BatchTreesOutcome, String> {
    let resources: Vec<Value> = serde_json::from_str(resources_json)
        .map_err(|e| format!("Failed to parse resources: {e}"))?;
    let convert_one = |i: usize, resource: &Value| -> Result<Value, String> {
        match graph {
            Some(graph) => resource_to_tree(resource, graph, strict),
            None => resource_to_tree(resource, &registered_graph_for(resource)?, strict),
        }
        .map_err(|e| format!("Resource {i}: {e}"))
    };

    #[cfg(feature = "parallel")]
    let converted: Vec<Result<Value, String>> = {
        use rayon::prelude::*;
        resources
            .par_iter()
            .enumerate()
            .map(|(i, r)| convert_one(i, r))
            .collect()
    };
    #[cfg(not(feature = "parallel"))]
    let converted: Vec<Result<Value, String>> = resources
        .iter()
        .enumerate()
        .map(|(i, r)| convert_one(i, r))
        .collect();

    let mut results = Vec::with_capacity(converted.len());
    let mut errors = Vec::new();
    for r in converted {
        match r {
            Ok(tree) => results.push(tree),
            Err(e) if strict => return Err(format!("Strict mode error: {e}")),
            Err(e) => errors.push(e),
        }
    }
    Ok(BatchTreesOutcome {
        success: errors.is_empty(),
        count: results.len(),
        error_count: errors.len(),
        results,
        errors,
    })
}

/// Extract resources from input (handles both wrapper format and single resource)
pub(crate) fn extract_resources(input: &Value) -> Result<Vec<StaticResource>, String> {
    // Try business_data wrapper format first
    if let Some(bd) = input.get("business_data") {
        if let Some(resources) = bd.get("resources") {
            if let Some(arr) = resources.as_array() {
                let mut result = Vec::new();
                for r in arr {
                    let resource: StaticResource = serde_json::from_value(r.clone())
                        .map_err(|e| format!("Failed to parse resource: {}", e))?;
                    result.push(resource);
                }
                return Ok(result);
            }
        }
    }

    // Try single StaticResource
    if let Ok(resource) = serde_json::from_value::<StaticResource>(input.clone()) {
        return Ok(vec![resource]);
    }

    Err("Input must be BusinessDataWrapper or StaticResource".to_string())
}

/// The node with id `id`, as `nodes_by_alias` holds it: found through the
/// graph's id index rather than by testing every node.
fn node_by_id<'n>(
    graph: &impl GraphLookup,
    nodes_by_alias: &'n HashMap<String, Arc<StaticNode>>,
    id: &str,
) -> Option<&'n Arc<StaticNode>> {
    let alias = graph.get_node_by_id(id)?.alias.as_deref()?;
    nodes_by_alias.get(alias).filter(|node| node.nodeid == id)
}

/// A tile a conversion can hold without copying it when the caller can give
/// it up: an owned `StaticTile` is moved and an `Arc` shared; a borrowed
/// `&StaticTile` is copied, as a conversion always did.
pub trait IntoSharedTile {
    fn into_shared(self) -> Arc<StaticTile>;
}

impl IntoSharedTile for StaticTile {
    fn into_shared(self) -> Arc<StaticTile> {
        Arc::new(self)
    }
}

impl IntoSharedTile for &StaticTile {
    fn into_shared(self) -> Arc<StaticTile> {
        Arc::new(self.clone())
    }
}

impl IntoSharedTile for Arc<StaticTile> {
    fn into_shared(self) -> Arc<StaticTile> {
        self
    }
}

impl IntoSharedTile for &Arc<StaticTile> {
    fn into_shared(self) -> Arc<StaticTile> {
        Arc::clone(self)
    }
}

/// A nodegroup's node, with what each of its values shares: its alias, the
/// shared node, and its child ids.
type NodeForValues<'g> = (&'g StaticNode, &'g str, Arc<StaticNode>, Arc<[String]>);

/// Build pseudo_cache from tiles
///
/// This also creates synthetic entries for parent semantic collector nodes
/// when their child nodegroups have tiles but the parent nodegroup doesn't.
pub(crate) fn build_pseudo_cache_from_tiles(
    tiles: impl IntoIterator<Item = impl IntoSharedTile>,
    nodes_by_alias: &HashMap<String, Arc<StaticNode>>,
    graph: &impl GraphLookup,
    edges: &HashMap<String, Vec<String>>,
) -> HashMap<String, PseudoListCore> {
    use std::collections::HashSet;

    let tiles: Vec<Arc<StaticTile>> = tiles.into_iter().map(IntoSharedTile::into_shared).collect();

    // Each alias's values and cardinality, made into lists at the end: a list
    // sorts its values (stably, by tile sortorder) as it is made, so one sort
    // per alias rather than one per value added.
    let mut pseudo_cache: HashMap<String, (Vec<PseudoValueCore>, bool)> = HashMap::new();

    // Track which nodegroups have tiles
    let nodegroups_with_tiles: HashSet<&str> =
        tiles.iter().map(|t| t.nodegroup_id.as_str()).collect();
    // Each nodegroup's aliased nodes, each with its alias, shared node and
    // child ids, looked up once: every value of a node shares them.
    let mut nodes_by_nodegroup: HashMap<&str, Vec<NodeForValues>> = HashMap::new();
    // Nodegroups whose parents have been walked: every tile in one walks the same.
    let mut walked: HashSet<&str> = HashSet::new();

    for tile in &tiles {
        let nodes_in_ng = nodes_by_nodegroup
            .entry(tile.nodegroup_id.as_str())
            .or_insert_with(|| {
                graph
                    .get_nodes_in_nodegroup(&tile.nodegroup_id)
                    .into_iter()
                    .filter_map(|node| {
                        let alias = node.alias.as_deref().filter(|a| !a.is_empty())?;
                        let shared = nodes_by_alias
                            .get(alias)
                            .map(Arc::clone)
                            .unwrap_or_else(|| Arc::new(node.clone()));
                        let child_node_ids: Arc<[String]> = edges
                            .get(&node.nodeid)
                            .map_or_else(Arc::default, |ids| ids.as_slice().into());
                        Some((node, alias, shared, child_node_ids))
                    })
                    .collect()
            });

        for (node, alias, node_arc, child_node_ids) in nodes_in_ng.iter() {
            let tile_data = tile.data.get(&node.nodeid).cloned();

            let pv = PseudoValueCore::from_node_and_tile(
                Arc::clone(node_arc),
                Some(Arc::clone(tile)),
                tile_data,
                Arc::clone(child_node_ids),
            );

            pseudo_cache
                .entry(alias.to_string())
                .or_insert_with(|| {
                    // Use shared cardinality logic
                    let is_single = is_node_single_cardinality_with(node, |ng_id| {
                        graph
                            .get_nodegroup_by_id(ng_id)
                            .and_then(|ng| ng.cardinality.clone())
                    });
                    (Vec::new(), is_single)
                })
                .0
                .push(pv);
        }

        if !walked.insert(tile.nodegroup_id.as_str()) {
            continue;
        }

        // Create synthetic entries for parent semantic collector nodes
        // Walk up the parentnodegroup_id chain and create entries for
        // semantic collectors that don't have their own tiles
        let mut current_ng_id = Some(tile.nodegroup_id.clone());

        while let Some(ng_id) = current_ng_id {
            let nodegroup = match graph.get_nodegroup_by_id(&ng_id) {
                Some(ng) => ng,
                None => break,
            };

            // Get parent nodegroup
            let parent_ng_id = match &nodegroup.parentnodegroup_id {
                Some(pid) => pid.clone(),
                None => break, // No parent, we're done
            };

            // Check if parent nodegroup already has tiles
            if nodegroups_with_tiles.contains(parent_ng_id.as_str()) {
                // Parent has tiles, skip up to grandparent
                current_ng_id = Some(parent_ng_id);
                continue;
            }

            // Check if we already created an entry for the parent
            let parent_nodegroup = match graph.get_nodegroup_by_id(&parent_ng_id) {
                Some(ng) => ng,
                None => break,
            };

            // Find the grouping/semantic node for the parent nodegroup
            // This is the node that acts as the semantic collector
            let grouping_node_id = parent_nodegroup
                .grouping_node_id
                .as_ref()
                .unwrap_or(&parent_ng_id); // Fallback to nodegroup_id if not set

            // Find the semantic collector node
            let semantic_node = graph.get_node_by_id(grouping_node_id);

            if let Some(semantic_node) = semantic_node {
                if let Some(ref alias) = semantic_node.alias {
                    if !alias.is_empty() && !pseudo_cache.contains_key(alias) {
                        // Create a synthetic pseudo value for this semantic collector
                        let child_node_ids = edges
                            .get(&semantic_node.nodeid)
                            .cloned()
                            .unwrap_or_default();

                        let node_arc = nodes_by_alias
                            .get(alias)
                            .map(Arc::clone)
                            .unwrap_or_else(|| Arc::new(semantic_node.clone()));

                        // Create with no tile - this is a synthetic entry
                        let pv = PseudoValueCore::from_node_and_tile(
                            node_arc,
                            None, // No tile for synthetic collectors
                            None, // No tile data
                            child_node_ids,
                        );

                        let is_single = parent_nodegroup
                            .cardinality
                            .as_ref()
                            .map(|c| c != "n")
                            .unwrap_or(true);

                        pseudo_cache.insert(alias.clone(), (vec![pv], is_single));
                    }
                }
            }

            // Continue up to grandparent
            current_ng_id = Some(parent_ng_id);
        }
    }

    pseudo_cache
        .into_iter()
        .map(|(alias, (values, is_single))| {
            let list =
                PseudoListCore::from_values_with_cardinality(alias.clone(), values, is_single);
            (alias, list)
        })
        .collect()
}

/// Policy for the value-validation pass run during [`tree_to_tiles_with_options`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ValidationMode {
    /// Do not validate.
    Off,
    /// Validate every value, collecting all diagnostics. This is the default.
    #[default]
    Collect,
    /// Validate, aborting with an `Err` on the first invalid value.
    FailFast,
}

/// A single validation finding, located by nodegroup/node.
#[derive(Debug, Clone, PartialEq)]
pub struct ValidationDiagnostic {
    pub nodegroup_id: String,
    pub node_id: String,
    pub node_alias: Option<String>,
    /// `false` = error (value invalid); `true` = advisory warning.
    pub warning: bool,
    pub message: String,
}

/// Run the registered handlers' `validate` over every value in `data`, per node
/// datatype + config (mirrors how coercion resolves config). `Off` returns an
/// empty vec; `Collect` gathers all diagnostics; `FailFast` returns `Err` on the
/// first error. Values whose datatype has no `can_validate` handler are skipped
/// (implicitly valid). Rust-native — no per-value FFI.
pub fn validate_business_data(
    data: &BusinessDataWrapper,
    graph: &StaticGraph,
    registry: Option<&ExtensionTypeRegistry>,
    mode: ValidationMode,
) -> Result<Vec<ValidationDiagnostic>, String> {
    let mut diagnostics = Vec::new();
    if mode == ValidationMode::Off {
        return Ok(diagnostics);
    }
    let Some(registry) = registry else {
        return Ok(diagnostics);
    };
    for resource in &data.business_data.resources {
        let Some(tiles) = resource.tiles.as_ref() else {
            continue;
        };
        for tile in tiles {
            for (node_id, value) in &tile.data {
                let Some(node) = graph.get_node_by_id(node_id) else {
                    continue;
                };
                let config = if node.config.is_empty() {
                    None
                } else {
                    Some(Value::Object(node.config.clone().into_iter().collect()))
                };
                match registry.validate(&node.datatype, value, config.as_ref()) {
                    Ok(Some(result)) => {
                        for message in result.errors {
                            if mode == ValidationMode::FailFast {
                                return Err(format!(
                                    "validation failed for {} ({}): {}",
                                    node.alias.as_deref().unwrap_or(node_id),
                                    node.datatype,
                                    message
                                ));
                            }
                            diagnostics.push(ValidationDiagnostic {
                                nodegroup_id: tile.nodegroup_id.clone(),
                                node_id: node_id.clone(),
                                node_alias: node.alias.clone(),
                                warning: false,
                                message,
                            });
                        }
                        for message in result.warnings {
                            diagnostics.push(ValidationDiagnostic {
                                nodegroup_id: tile.nodegroup_id.clone(),
                                node_id: node_id.clone(),
                                node_alias: node.alias.clone(),
                                warning: true,
                                message,
                            });
                        }
                    }
                    Ok(None) => {}
                    Err(e) => {
                        return Err(format!("validator error for {}: {}", node.datatype, e));
                    }
                }
            }
        }
    }
    Ok(diagnostics)
}

/// Convert a nested tree array to tiled resource format with `business_data` wrapper.
///
/// **Structural transformation**:
/// - Input: array of nested tree objects `[{...}, {...}]` OR single tree object `{...}`
/// - Output: `{"business_data": {"resources": [StaticResource, ...]}}`
///
/// Descriptors are computed automatically from tiles. Thin wrapper over
/// [`tree_to_tiles_with_options`] with camelCase off, random ids, no extensions,
/// and validation off; discards the diagnostics vec.
///
/// # Arguments
/// * `strict` - If true, fails on unknown fields.
/// * `id_key` - Optional key for deterministic UUID v5 generation, used when the
///   tree has no `resourceinstanceid` (keyed by the id_key and graph ID).
pub fn tree_to_tiles(
    json: &Value,
    graph: &StaticGraph,
    strict: bool,
    id_key: Option<&str>,
) -> Result<BusinessDataWrapper, String> {
    tree_to_tiles_with_options(
        json,
        graph,
        strict,
        id_key,
        false,
        true,
        false,
        None,
        ValidationMode::Off,
    )
    .map(|(wrapper, _)| wrapper)
}

/// Convert tree to tiles with camelCase key support.
///
/// When `from_camel` is true, tree keys like `associatedActors` will match
/// node aliases like `associated_actors`. Value structures (like `{"resourceId": "..."}`)
/// are preserved unchanged.
/// * `has_extension_handlers` - If true, unknown datatypes are allowed through (extensions
///   will handle them post-coercion). If false in strict mode, unknown datatypes produce errors.
/// * `extension_registry` - Optional extension type registry for coercing extension types.
///   When provided, extension handlers are consulted for unknown datatypes during coercion.
/// * `validation` - Controls the post-build value-validation pass (see [`ValidationMode`]).
///
/// Returns the built wrapper together with its diagnostics: a warning for each
/// value left out as it could not be coerced (only when not `strict`, which
/// fails on one instead), then what `validation` gathers; `FailFast` instead
/// returns an `Err` on the first invalid value.
#[allow(clippy::too_many_arguments)]
pub fn tree_to_tiles_with_options(
    json: &Value,
    graph: &StaticGraph,
    strict: bool,
    id_key: Option<&str>,
    from_camel: bool,
    random_ids: bool,
    has_extension_handlers: bool,
    extension_registry: Option<&ExtensionTypeRegistry>,
    validation: ValidationMode,
) -> Result<(BusinessDataWrapper, Vec<ValidationDiagnostic>), String> {
    tree_to_tiles_with_namespace(
        json,
        graph,
        strict,
        id_key,
        from_camel,
        random_ids,
        has_extension_handlers,
        extension_registry,
        validation,
        None,
        None,
    )
}

/// [`tree_to_tiles_with_options`], plus a tile namespace for multi-valued tiles,
/// and the sources `concept`/`concept-list` values resolve in (see
/// [`coerce_concept_value`](crate::type_coercion::coerce_concept_value)).
///
/// * `tile_namespace` - `None` keeps today's behaviour: cardinality-n tiles get
///   random ids, so independently built layers can only ADD to a multi-valued
///   nodegroup, never collide in one. `Some(ns)` derives them instead
///   ([`multi_tile_id`](crate::graph::multi_tile_id)), so the same tree always
///   yields the same ids. Each layer must then use its OWN namespace, or two
///   layers adding to the same nodegroup would mint the same id and fuse their
///   tiles. A layer that means to amend, delete or override a lower layer's
///   tile addresses that tile's id directly; the namespace only keeps new
///   tiles apart.
#[allow(clippy::too_many_arguments)]
pub fn tree_to_tiles_with_namespace(
    json: &Value,
    graph: &StaticGraph,
    strict: bool,
    id_key: Option<&str>,
    from_camel: bool,
    random_ids: bool,
    has_extension_handlers: bool,
    extension_registry: Option<&ExtensionTypeRegistry>,
    validation: ValidationMode,
    tile_namespace: Option<&str>,
    concepts: Option<&crate::label_resolution::ConceptSources>,
) -> Result<(BusinessDataWrapper, Vec<ValidationDiagnostic>), String> {
    let trees = extract_tree_resources(json)?;

    // The graph's shared model, if a model wrapper registered one: its
    // permission rules are keyed by nodegroup id (aliases resolved at set-time).
    let model = crate::get_model(&graph.graphid);

    let mut resources = Vec::new();
    let mut dropped = Vec::new();

    for tree in trees {
        let mut resource = single_tree_to_resource(
            &tree,
            graph,
            strict,
            id_key,
            from_camel,
            random_ids,
            has_extension_handlers,
            extension_registry,
            tile_namespace,
            concepts,
            &mut dropped,
        )?;

        // Filter tiles by the model's permissions, if a model is registered:
        // each tile's nodegroup rule, else the model's default, and a dropped
        // tile takes the tiles under it.
        if let (Some(model), Some(tiles)) = (&model, resource.tiles.as_mut()) {
            model.retain_permitted_tiles(tiles);
        }

        resources.push(resource);
    }

    // Stored derive functions (e.g. UTM) run on the permitted tiles, and their
    // output is filtered by the same permissions, so a derived tile can't carry
    // a value its source's permissions hid.
    let changes =
        crate::graph::apply_stored_derive_functions_to_resources(&mut resources, graph, None)?;
    if let Some(model) = &model {
        for (resource, changes) in resources.iter_mut().zip(&changes) {
            if let (false, Some(tiles)) = (changes.upserted.is_empty(), resource.tiles.as_mut()) {
                model.retain_permitted_tiles(tiles);
            }
        }
    }

    let wrapper = BusinessDataWrapper {
        business_data: BusinessData { resources },
    };
    // What was left out, then what the handlers found in what was kept.
    dropped.extend(validate_business_data(
        &wrapper,
        graph,
        extension_registry,
        validation,
    )?);
    Ok((wrapper, dropped))
}

/// Extract tree resources from input (array or single object)
fn extract_tree_resources(json: &Value) -> Result<Vec<Value>, String> {
    // Array of tree objects
    if let Some(arr) = json.as_array() {
        return Ok(arr.clone());
    }

    // Single tree object
    if json.is_object() {
        return Ok(vec![json.clone()]);
    }

    Err("Input must be array of tree objects or single tree object".to_string())
}

/// Convert a single tree to StaticResource
#[allow(clippy::too_many_arguments)]
fn single_tree_to_resource(
    json: &Value,
    graph: &StaticGraph,
    strict: bool,
    id_key: Option<&str>,
    from_camel: bool,
    random_ids: bool,
    has_extension_handlers: bool,
    extension_registry: Option<&ExtensionTypeRegistry>,
    tile_namespace: Option<&str>,
    concepts: Option<&crate::label_resolution::ConceptSources>,
    dropped: &mut Vec<ValidationDiagnostic>,
) -> Result<StaticResource, String> {
    if let Some(ns) = tile_namespace {
        crate::graph_mutator::check_uuid_namespace(ns)?;
    }
    let obj = json
        .as_object()
        .ok_or_else(|| "JSON must be an object".to_string())?;

    // Extract metadata from tree
    // Priority: explicit resourceinstanceid > id_key (UUID v5) > slug (UUID v5) > random UUID v4
    let explicit_id = obj
        .get("resourceinstanceid")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string());
    let id_from_key = id_key.map(|key| resource_id_for_key(&graph.graphid, key));
    let needs_slug_id = explicit_id.is_none() && id_from_key.is_none() && !random_ids;

    // Use temp ID if slug-based; will be replaced after building tiles
    let resource_id = explicit_id
        .clone()
        .or(id_from_key)
        .unwrap_or_else(|| uuid::Uuid::new_v4().to_string());

    let graph_id = obj
        .get("graph_id")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string())
        .unwrap_or_else(|| graph.graphid.clone());

    let legacyid = obj
        .get("legacyid")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string());

    let nodes_by_alias = graph
        .nodes_by_alias_arc()
        .ok_or_else(|| "Graph indices not built - call build_indices() first".to_string())?;
    let edges = graph
        .edges_map()
        .ok_or_else(|| "Graph indices not built - call build_indices() first".to_string())?;

    // Strict mode validation
    let known_metadata = [
        "resourceinstanceid",
        "graph_id",
        "legacyid",
        "_name",
        "_description",
        "_map_popup",
        "_slug",
    ];
    if strict {
        for key in obj.keys() {
            // Check both exact key and snake_case version (for camelCase input)
            let key_matches = known_metadata.contains(&key.as_str())
                || nodes_by_alias.contains_key(key)
                || (from_camel && nodes_by_alias.contains_key(&crate::camel_to_snake(key)));
            if !key_matches {
                return Err(format!(
                    "Unknown field '{}' not found in graph aliases",
                    key
                ));
            }
        }
    }

    let mut pseudo_cache: HashMap<String, PseudoListCore> = HashMap::new();

    let root = graph.root_node();
    build_pseudo_values_from_json(
        obj,
        &Arc::new(root.clone()),
        nodes_by_alias,
        graph,
        edges,
        &resource_id,
        None,
        &mut pseudo_cache,
        strict,
        from_camel,
        has_extension_handlers,
        extension_registry,
        concepts,
        dropped,
    )?;

    // Track visited aliases to prevent O(n²) duplicate traversal
    let visited_aliases = RefCell::new(HashSet::new());

    let ctx = TileBuilderContext {
        pseudo_cache: &pseudo_cache,
        nodes_by_alias,
        edges,
        resourceinstance_id: resource_id.clone(),
        depth: 0,
        max_depth: 100,
        visited_aliases: &visited_aliases,
        nodes_by_id: Default::default(),
    };

    let mut tiles_map = TileBuilderMap::new();

    if let Some(child_ids) = edges.get(&root.nodeid) {
        for child_id in child_ids {
            let child_node = node_by_id(graph, nodes_by_alias, child_id);

            if let Some(child_node) = child_node {
                if let Some(alias) = &child_node.alias {
                    // Mark as visited before processing (prevents re-traversal from children)
                    visited_aliases.borrow_mut().insert(alias.clone());
                    if let Some(pseudo_list) = pseudo_cache.get(alias) {
                        pseudo_list.collect_tiles(&ctx, &mut tiles_map);
                    }
                }
            }
        }
    }

    let mut tiles: Vec<StaticTile> = tiles_map
        .values()
        .map(|builder| builder.to_static_tile())
        .collect();

    // Calculate descriptors from tiles, directly on &StaticGraph, no clone.
    let descriptors = graph.build_descriptors_with_context(
        &tiles,
        &mut Vec::new(),
        None,
        extension_registry,
        &crate::type_coercion::get_descriptor_languages(),
    );

    // If no explicit ID or id_key, derive resource ID from slug descriptor
    let resource_id = if needs_slug_id {
        let slug = descriptors.slug.as_ref().ok_or_else(|| {
            "No slug descriptor configured but slug-based ID generation requested. \
             Configure a slug template, provide id_keys, or set random_ids=true."
                .to_string()
        })?;
        // Detect unresolved <Placeholder> in the slug (template evaluation failed silently)
        if slug.contains('<') {
            return Err(format!(
                "Slug contains unresolved placeholder(s): '{}'. \
                 Check that all <Node Name> references in the slug template have matching tile data.",
                slug
            ));
        }
        let real_id = resource_id_for_key(&graph.graphid, slug);
        for tile in &mut tiles {
            tile.resourceinstance_id = real_id.clone();
        }
        real_id
    } else {
        resource_id
    };

    // Give every cardinality-1 tile its COMPOSABLE (deterministic) id, and, when
    // a tile namespace is given, every other tile a derived one too.
    //
    // This must happen HERE, after `resource_id` is final: a slug-derived
    // resource id is not known until the tiles exist (the slug is computed FROM
    // them), and every derived id is keyed on the resource. Assigning at mint
    // time would key them on the throwaway temp id.
    let multi = match tile_namespace {
        Some(ns) => MultiTileIds::Derive {
            namespace: Some(ns),
        },
        None => MultiTileIds::Keep,
    };
    assign_canonical_tile_ids(&mut tiles, cardinality_one(graph), &resource_id, multi);

    // Use name from descriptors, or fallback to resourceinstanceid
    let name = descriptors
        .name()
        .map_or_else(|| resource_id.clone(), str::to_string);

    Ok(StaticResource {
        resourceinstance: StaticResourceMetadata {
            descriptors,
            graph_id,
            name,
            resourceinstanceid: resource_id,
            publication_id: None,
            principaluser_id: None,
            legacyid,
            // Written against this version of the model, as Arches stamps a
            // resource on save
            graph_publication_id: graph.publication_id(),
            createdtime: None,
            lastmodified: None,
            resource_instance_lifecycle_state_id: None,
            lifecycle_state_conflict: Vec::new(),
        },
        tiles: Some(tiles),
        metadata: HashMap::new(),
        cache: None,
        scopes: None,
        tiles_loaded: Some(true),
    })
}

/// What [`assign_canonical_tile_ids`] does with tiles that are not cardinality-1.
pub(crate) enum MultiTileIds<'a> {
    /// Keep the ids they arrive with (the CSV loader has already derived them).
    Keep,
    /// Replace them with [`multi_tile_id`]s, numbered per nodegroup in the order
    /// the tiles are visited, so the same tree always yields the same ids.
    Derive { namespace: Option<&'a str> },
}

/// Give every **cardinality-1** tile its canonical, derivable id.
///
/// This is where alizarin makes tile ids composable: it is the only tile path
/// with a [`StaticGraph`], and therefore the only one that knows cardinality.
/// The scheme, the key, and why both halves of that key are load-bearing are
/// documented once, on [`canonical_tile_id`]. Only the mechanics are here.
///
/// * **Cardinality-1** -> canonical id.
/// * **Cardinality-n or unknown** -> per `multi`: kept as is, or given the next
///   free [`multi_tile_id`] for its nodegroup. Each derived id is checked
///   against every id already assigned, so even a nodegroup that turns out to
///   be multi-valued cannot have two tiles share one.
/// * **Parents before children**, remapping each child's `parenttile_id` to its
///   parent's new id on the way down: a child's id is keyed on its parent's,
///   so the parent must be renamed first. A tile whose parent isn't among
///   `tiles` starts a subtree and keeps its parent, so a subtree can be
///   renumbered on its own (realignment's `Move`).
///
/// `is_single` says which nodegroups are cardinality-1. The renames, old id to
/// new, for tiles that had an id and were given another.
pub(crate) fn assign_canonical_tile_ids(
    tiles: &mut [StaticTile],
    is_single: impl Fn(&str) -> bool,
    resource_id: &str,
    multi: MultiTileIds,
) -> BTreeMap<String, String> {
    let mut renames = BTreeMap::new();
    let mut children_of: HashMap<String, Vec<usize>> = HashMap::new();
    let mut queue: std::collections::VecDeque<(usize, Option<String>)> = Default::default();
    let present: HashSet<String> = tiles.iter().filter_map(|t| t.tileid.clone()).collect();

    for (idx, tile) in tiles.iter().enumerate() {
        match tile.parenttile_id.as_deref() {
            Some(parent) if !parent.is_empty() && present.contains(parent) => {
                children_of.entry(parent.to_string()).or_default().push(idx);
            }
            _ => queue.push_back((idx, None)),
        }
    }

    let mut visited: HashSet<usize> = HashSet::new();
    let mut assigned: HashSet<String> = HashSet::new();
    let mut next_slot: HashMap<String, u32> = HashMap::new();

    while let Some((idx, new_parent_id)) = queue.pop_front() {
        if !visited.insert(idx) {
            continue;
        }

        let old_id = tiles[idx].tileid.clone();

        if let Some(parent_id) = new_parent_id {
            tiles[idx].parenttile_id = Some(parent_id);
        }

        let nodegroup_id = tiles[idx].nodegroup_id.clone();
        let new_id = if is_single(&nodegroup_id) {
            let id = canonical_tile_id(
                resource_id,
                &nodegroup_id,
                tiles[idx].parenttile_id.as_deref(),
            );
            tiles[idx].tileid = Some(id.clone());
            id
        } else {
            match (&multi, tiles[idx].tileid.clone()) {
                (MultiTileIds::Derive { namespace }, _) => {
                    let slot = next_slot.entry(nodegroup_id.clone()).or_insert(0);
                    let (id, used) = allocate_multi_tile_id(
                        *namespace,
                        resource_id,
                        &nodegroup_id,
                        *slot,
                        |candidate| assigned.contains(candidate),
                    );
                    *slot = used + 1;
                    tiles[idx].tileid = Some(id.clone());
                    id
                }
                (MultiTileIds::Keep, Some(id)) => id,
                (MultiTileIds::Keep, None) => {
                    let id = uuid::Uuid::new_v4().to_string();
                    tiles[idx].tileid = Some(id.clone());
                    id
                }
            }
        };
        assigned.insert(new_id.clone());

        if let Some(old_id) = old_id {
            if let Some(child_idxs) = children_of.get(&old_id) {
                for &child_idx in child_idxs {
                    queue.push_back((child_idx, Some(new_id.clone())));
                }
            }
            if old_id != new_id {
                renames.insert(old_id, new_id);
            }
        }
    }
    renames
}

/// [`assign_canonical_tile_ids`]'s `is_single` for a graph: a nodegroup is
/// cardinality-1 if the graph says so (unknown counts as multi-valued)
pub(crate) fn cardinality_one(graph: &StaticGraph) -> impl Fn(&str) -> bool + '_ {
    |ng_id: &str| {
        graph
            .get_nodegroup_by_id(ng_id)
            .and_then(|ng| ng.cardinality.clone())
            .map(|c| c != "n")
            .unwrap_or(false)
    }
}

/// A value left out because it could not be coerced to its node's datatype,
/// as a warning: where strict conversion fails, the rest reports what it drops.
fn dropped_value(node: &StaticNode, error: &str) -> ValidationDiagnostic {
    ValidationDiagnostic {
        nodegroup_id: node.nodegroup_id.clone().unwrap_or_default(),
        node_id: node.nodeid.clone(),
        node_alias: node.alias.clone(),
        warning: true,
        message: format!(
            "value not stored: it could not be coerced to {}: {}",
            node.datatype, error
        ),
    }
}

/// Build PseudoValueCore tree from JSON and populate pseudo_cache. Each value
/// left out as it could not be coerced is added to `dropped`.
#[allow(clippy::too_many_arguments)]
fn build_pseudo_values_from_json(
    json_obj: &Map<String, Value>,
    current_node: &Arc<StaticNode>,
    nodes_by_alias: &HashMap<String, Arc<StaticNode>>,
    graph: &impl GraphLookup,
    edges: &HashMap<String, Vec<String>>,
    resource_id: &str,
    parent_tile: Option<Arc<StaticTile>>,
    pseudo_cache: &mut HashMap<String, PseudoListCore>,
    strict: bool,
    from_camel: bool,
    has_extension_handlers: bool,
    extension_registry: Option<&ExtensionTypeRegistry>,
    concepts: Option<&crate::label_resolution::ConceptSources>,
    dropped: &mut Vec<ValidationDiagnostic>,
) -> Result<(), String> {
    let child_ids = edges.get(&current_node.nodeid).cloned().unwrap_or_default();

    for child_id in child_ids {
        let child_node = match node_by_id(graph, nodes_by_alias, &child_id) {
            Some(n) => Arc::clone(n),
            None => continue,
        };

        let child_alias = match &child_node.alias {
            Some(a) if !a.is_empty() => a.clone(),
            _ => continue,
        };

        // Try exact alias first, then camelCase version if from_camel is true
        let json_value = json_obj.get(&child_alias).or_else(|| {
            if from_camel {
                let camel_key = snake_to_camel(&child_alias);
                json_obj.get(&camel_key)
            } else {
                None
            }
        });

        let json_value = match json_value {
            Some(v) => v,
            None => continue,
        };
        if child_node.is_transient() {
            return Err(format!(
                "{child_alias} is transient, shown on display only: it can't be written"
            ));
        }

        let nodegroup_id = child_node
            .nodegroup_id
            .as_ref()
            .ok_or_else(|| format!("Node {} has no nodegroup_id", child_id))?;

        // Use shared cardinality logic
        let is_single = is_node_single_cardinality_with(&child_node, |ng_id| {
            graph
                .get_nodegroup_by_id(ng_id)
                .and_then(|ng| ng.cardinality.clone())
        });

        let config_value = if child_node.config.is_empty() {
            None
        } else {
            Some(serde_json::Value::Object(
                child_node
                    .config
                    .iter()
                    .map(|(k, v)| (k.clone(), v.clone()))
                    .collect(),
            ))
        };

        let child_child_ids = edges.get(&child_node.nodeid).cloned().unwrap_or_default();

        let shares_nodegroup = parent_tile
            .as_ref()
            .map(|pt| pt.nodegroup_id == *nodegroup_id)
            .unwrap_or(false);

        // Extract parent tile ID for setting parenttile_id on new tiles
        // Only needed when NOT sharing nodegroup (creating a new tile)
        let parent_tile_id = if shares_nodegroup {
            None
        } else {
            parent_tile.as_ref().and_then(|pt| pt.tileid.as_ref())
        };

        let has_graph_children = !child_child_ids.is_empty();
        let mut values: Vec<PseudoValueCore> = Vec::new();

        // Check if this is an "outer" node: has children but also has its own non-semantic datatype
        // Outer nodes use "_" key for their own value
        let is_outer_node = has_graph_children && child_node.datatype != "semantic";

        let valid_child_aliases: std::collections::HashSet<&str> = if has_graph_children {
            let mut aliases: std::collections::HashSet<&str> = child_child_ids
                .iter()
                .filter_map(|id| node_by_id(graph, nodes_by_alias, id))
                .filter_map(|n| n.alias.as_deref())
                .collect();
            // Allow "_" for outer nodes (nodes with their own value plus children)
            if is_outer_node {
                aliases.insert("_");
            }
            aliases
        } else {
            std::collections::HashSet::new()
        };

        // For list-type datatypes (concept-list, resource-instance-list, reference, etc.),
        // the array IS the value - don't iterate over it.
        // Extensions register their list datatypes via register_list_datatype().
        // So is any array on a leaf that holds one value (a node in another
        // node's tile, or a cardinality-1 nodegroup's own): there's nowhere to
        // put a second, so the array can't be several values. This keeps an
        // unregistered list datatype (`reference` without clm) whole.
        // An outer node with nothing under it is written as its own value
        // alone (`flatten_empty_outer_nodes`). So for one, an object is an
        // entry if its keys are "_" or children's aliases, its own value if
        // none are, and, when strict, an error if it mixes the two; an array
        // on one holding a single value is its value unless it holds entries.
        let is_child_key = |k: &str| {
            valid_child_aliases.contains(k)
                || (from_camel && valid_child_aliases.contains(crate::camel_to_snake(k).as_str()))
        };
        let is_entry = |v: &Value| -> Result<bool, String> {
            let Some(obj) = v.as_object() else {
                return Ok(false);
            };
            if !is_outer_node {
                return Ok(true);
            }
            let children = obj.keys().filter(|k| is_child_key(k)).count();
            if strict && children > 0 && children < obj.len() {
                let unknown = obj.keys().find(|k| !is_child_key(k)).expect("counted");
                return Err(format!(
                    "Unknown field '{}' in '{}' - valid fields: {:?}",
                    unknown, child_alias, valid_child_aliases
                ));
            }
            Ok(children == obj.len())
        };
        let own_array = match json_value.as_array() {
            Some(items) if is_outer_node && is_single => {
                let mut all_entries = true;
                for item in items {
                    all_entries &= is_entry(item)?;
                }
                !all_entries
            }
            _ => false,
        };
        let is_list_type = is_list_datatype(&child_node.datatype)
            || (is_single && !has_graph_children)
            || own_array;

        if json_value.is_array() && !is_list_type {
            // SAFETY: is_array() check guarantees as_array() succeeds
            let array = json_value.as_array().expect("checked is_array()");
            for (idx, item) in array.iter().enumerate() {
                // Use array index as sortorder (0 = primary/first)
                let sortorder = Some(idx as i32);

                if has_graph_children && (!is_outer_node || is_entry(item)?) {
                    if let Some(item_obj) = item.as_object() {
                        if strict {
                            for key in item_obj.keys() {
                                // Check both exact key and snake_case version (for camelCase input)
                                let key_matches = valid_child_aliases.contains(key.as_str())
                                    || (from_camel
                                        && valid_child_aliases
                                            .contains(crate::camel_to_snake(key).as_str()));
                                if !key_matches {
                                    return Err(format!(
                                        "Unknown field '{}' in '{}' - valid fields: {:?}",
                                        key, child_alias, valid_child_aliases
                                    ));
                                }
                            }
                        }

                        let (pv, tile) = create_pseudo_value_from_json(
                            item_obj,
                            &child_node,
                            &child_child_ids,
                            nodegroup_id,
                            &config_value,
                            resource_id,
                            if shares_nodegroup {
                                parent_tile.clone()
                            } else {
                                None
                            },
                            parent_tile_id,
                            sortorder,
                            extension_registry,
                            concepts,
                            dropped,
                        );

                        values.push(pv);

                        build_pseudo_values_from_json(
                            item_obj,
                            &child_node,
                            nodes_by_alias,
                            graph,
                            edges,
                            resource_id,
                            Some(tile),
                            pseudo_cache,
                            strict,
                            from_camel,
                            has_extension_handlers,
                            extension_registry,
                            concepts,
                            dropped,
                        )?;
                    }
                } else {
                    let (pv, _tile) = create_pseudo_value_from_leaf(
                        item,
                        &child_node,
                        &child_child_ids,
                        nodegroup_id,
                        &config_value,
                        resource_id,
                        if shares_nodegroup {
                            parent_tile.clone()
                        } else {
                            None
                        },
                        parent_tile_id,
                        sortorder,
                        strict,
                        has_extension_handlers,
                        extension_registry,
                        concepts,
                        dropped,
                    )?;
                    values.push(pv);
                }
            }
        } else if has_graph_children && is_entry(json_value)? {
            // SAFETY: is_object() check guarantees as_object() succeeds
            let item_obj = json_value.as_object().expect("checked is_object()");

            if strict {
                for key in item_obj.keys() {
                    // Check both exact key and snake_case version (for camelCase input)
                    let key_matches = valid_child_aliases.contains(key.as_str())
                        || (from_camel
                            && valid_child_aliases.contains(crate::camel_to_snake(key).as_str()));
                    if !key_matches {
                        return Err(format!(
                            "Unknown field '{}' in '{}' - valid fields: {:?}",
                            key, child_alias, valid_child_aliases
                        ));
                    }
                }
            }

            // Single value gets sortorder 0 (primary)
            let (pv, tile) = create_pseudo_value_from_json(
                item_obj,
                &child_node,
                &child_child_ids,
                nodegroup_id,
                &config_value,
                resource_id,
                if shares_nodegroup {
                    parent_tile.clone()
                } else {
                    None
                },
                parent_tile_id,
                Some(0),
                extension_registry,
                concepts,
                dropped,
            );

            values.push(pv);

            build_pseudo_values_from_json(
                item_obj,
                &child_node,
                nodes_by_alias,
                graph,
                edges,
                resource_id,
                Some(tile),
                pseudo_cache,
                strict,
                from_camel,
                has_extension_handlers,
                extension_registry,
                concepts,
                dropped,
            )?;
        } else {
            // Single leaf value gets sortorder 0 (primary)
            let (pv, _tile) = create_pseudo_value_from_leaf(
                json_value,
                &child_node,
                &child_child_ids,
                nodegroup_id,
                &config_value,
                resource_id,
                if shares_nodegroup {
                    parent_tile.clone()
                } else {
                    None
                },
                parent_tile_id,
                Some(0),
                strict,
                has_extension_handlers,
                extension_registry,
                concepts,
                dropped,
            )?;
            values.push(pv);
        }

        if !values.is_empty() {
            let list = PseudoListCore::from_values_with_cardinality(
                child_alias.clone(),
                values,
                is_single,
            );

            pseudo_cache
                .entry(child_alias)
                .and_modify(|existing| existing.merge(list.clone()))
                .or_insert(list);
        }
    }

    Ok(())
}

/// Create a PseudoValueCore from a JSON object
#[allow(clippy::too_many_arguments)]
fn create_pseudo_value_from_json(
    json_obj: &Map<String, Value>,
    node: &Arc<StaticNode>,
    child_node_ids: &[String],
    nodegroup_id: &str,
    config: &Option<Value>,
    resource_id: &str,
    shared_tile: Option<Arc<StaticTile>>,
    parent_tile_id: Option<&String>,
    sortorder: Option<i32>,
    extension_registry: Option<&ExtensionTypeRegistry>,
    concepts: Option<&crate::label_resolution::ConceptSources>,
    dropped: &mut Vec<ValidationDiagnostic>,
) -> (PseudoValueCore, Arc<StaticTile>) {
    let tile = shared_tile.unwrap_or_else(|| {
        let tile_id = uuid::Uuid::new_v4().to_string();

        let mut new_tile = StaticTile::new_empty(nodegroup_id.to_string());
        new_tile.tileid = Some(tile_id);
        new_tile.resourceinstance_id = resource_id.to_string();
        new_tile.parenttile_id = parent_tile_id.cloned();
        new_tile.sortorder = sortorder;
        Arc::new(new_tile)
    });

    // "_" key holds the outer node's own value (for nodes with both value and semantic children)
    let tile_data = json_obj
        .get("_")
        .map(|value| {
            let coerced = coerce_value_with_concepts(
                &node.datatype,
                value,
                config.as_ref(),
                extension_registry,
                concepts,
            );
            if let Some(ref error) = coerced.error {
                dropped.push(dropped_value(node, error));
            }
            if !coerced.is_null() && coerced.error.is_none() {
                coerced.tile_data
            } else {
                Value::Null
            }
        })
        .filter(|v| !v.is_null());

    let pv = PseudoValueCore::from_node_and_tile(
        Arc::clone(node),
        Some(Arc::clone(&tile)),
        tile_data,
        child_node_ids.to_vec(),
    );

    (pv, tile)
}

/// Create a PseudoValueCore from a leaf JSON value
#[allow(clippy::too_many_arguments)]
fn create_pseudo_value_from_leaf(
    json_value: &Value,
    node: &Arc<StaticNode>,
    child_node_ids: &[String],
    nodegroup_id: &str,
    config: &Option<Value>,
    resource_id: &str,
    shared_tile: Option<Arc<StaticTile>>,
    parent_tile_id: Option<&String>,
    sortorder: Option<i32>,
    strict: bool,
    has_extension_handlers: bool,
    extension_registry: Option<&ExtensionTypeRegistry>,
    concepts: Option<&crate::label_resolution::ConceptSources>,
    dropped: &mut Vec<ValidationDiagnostic>,
) -> Result<(PseudoValueCore, Arc<StaticTile>), String> {
    let tile = shared_tile.unwrap_or_else(|| {
        let tile_id = uuid::Uuid::new_v4().to_string();

        let mut new_tile = StaticTile::new_empty(nodegroup_id.to_string());
        new_tile.tileid = Some(tile_id);
        new_tile.resourceinstance_id = resource_id.to_string();
        new_tile.parenttile_id = parent_tile_id.cloned();
        new_tile.sortorder = sortorder;
        Arc::new(new_tile)
    });

    // Check for "_" or "_value" key (outer node value conventions)
    let value_to_coerce = json_value
        .as_object()
        .and_then(|obj| obj.get("_").or_else(|| obj.get("_value")))
        .unwrap_or(json_value);

    let coerced = coerce_value_with_concepts(
        &node.datatype,
        value_to_coerce,
        config.as_ref(),
        extension_registry,
        concepts,
    );

    // In strict mode, report coercion errors
    if strict {
        if let Some(ref error) = coerced.error {
            let node_alias = node.alias.as_deref().unwrap_or(&node.nodeid);
            return Err(format!(
                "Coercion error for '{}' ({}): {}",
                node_alias, node.datatype, error
            ));
        }
        if coerced.passthrough && !has_extension_handlers {
            let node_alias = node.alias.as_deref().unwrap_or(&node.nodeid);
            return Err(format!(
                "Unknown datatype '{}' for node '{}'. If this is an extension type \
                 (e.g. 'reference'), ensure the extension is imported and skip_extensions \
                 is not set.",
                node.datatype, node_alias
            ));
        }
    }

    // Not strict, or it would have failed above.
    if let Some(ref error) = coerced.error {
        dropped.push(dropped_value(node, error));
    }
    let tile_data = if !coerced.is_null() && coerced.error.is_none() {
        Some(coerced.tile_data)
    } else {
        None
    };

    let pv = PseudoValueCore::from_node_and_tile(
        Arc::clone(node),
        Some(Arc::clone(&tile)),
        tile_data,
        child_node_ids.to_vec(),
    );

    Ok((pv, tile))
}

/// Resolve extension markers in a resource's tiles after coercion.
///
/// Walks each tile's data, looks up the node's datatype in the graph, and if the
/// registry has a `resolve_markers` handler for that datatype, calls it to replace
/// unresolved markers with final values.
pub fn resolve_extension_markers(
    resource: &mut StaticResource,
    graph: &impl GraphLookup,
    registry: &ExtensionTypeRegistry,
    language: &str,
    concepts: &crate::label_resolution::ConceptSources,
) -> Result<(), String> {
    resolve_extension_markers_cached(
        resource,
        graph,
        registry,
        language,
        concepts,
        &MarkerCache::default(),
    )
}

/// As [`resolve_extension_markers`], with values already resolved in this
/// batch taken from `cache`.
fn resolve_extension_markers_cached(
    resource: &mut StaticResource,
    graph: &impl GraphLookup,
    registry: &ExtensionTypeRegistry,
    language: &str,
    concepts: &crate::label_resolution::ConceptSources,
    cache: &MarkerCache,
) -> Result<(), String> {
    // Per value: the node by id and its config, both from the graph's indices
    // (built once per graph), the config lent to the handler; an unchanged
    // value is left alone.
    if let Some(ref mut tiles) = resource.tiles {
        for tile in tiles.iter_mut() {
            for (node_id, value) in tile.data.iter_mut() {
                let Some(node) = graph.get_node_by_id(node_id) else {
                    continue;
                };
                if !registry.has_marker_resolver(&node.datatype) {
                    continue;
                }
                let key = MarkerCache::key(node_id, language, value);
                let resolved = match cache.get(key, node_id, language, value) {
                    Some(hit) => hit.map(|resolved| (*resolved).clone()),
                    None => {
                        let config = graph.node_config_value(node_id);
                        let resolved = registry
                            .resolve_markers(&node.datatype, value, language, config, concepts)
                            .ok()
                            .flatten();
                        cache.insert(key, node_id, language, value, resolved.as_ref());
                        resolved
                    }
                };
                if let Some(resolved) = resolved {
                    *value = resolved;
                }
            }
        }
    }
    Ok(())
}

/// Extension values resolved during one batch conversion: a node's distinct
/// values are resolved once each and repeats take a copy. A handler's
/// resolution depends only on the value, node, language and concepts; the
/// concepts are fixed for the batch, and the rest is the key. A key is a
/// structural hash, confirmed by equality, so a collision costs a resolve and
/// nothing else. Holds at most [`MarkerCache::CAPACITY`] values.
///
/// One cache serves a whole batch, its workers included: per-worker caches
/// would each resolve every value again, and in parallel they are too small
/// to pay for themselves. It is split into locked shards, by key, so workers
/// seldom wait on each other, and a hit holds its lock only to take a pointer.
/// The CSV loader keeps one per file too.
pub(crate) struct MarkerCache {
    shards: Vec<std::sync::Mutex<HashMap<u64, Vec<MarkerEntry>>>>,
    len: std::sync::atomic::AtomicUsize,
}

struct MarkerEntry {
    node_id: String,
    language: String,
    value: Value,
    resolved: Option<Arc<Value>>,
}

impl Default for MarkerCache {
    fn default() -> Self {
        MarkerCache {
            shards: (0..Self::SHARDS).map(|_| Default::default()).collect(),
            len: Default::default(),
        }
    }
}

impl MarkerCache {
    /// Past this many values a batch's further values are resolved as they
    /// come: a bound on what a batch of all-distinct values keeps.
    const CAPACITY: usize = 4096;
    const SHARDS: usize = 32;

    fn shard(&self, key: u64) -> std::sync::MutexGuard<'_, HashMap<u64, Vec<MarkerEntry>>> {
        // A worker that panicked mid-insert leaves whole entries or none.
        self.shards[key as usize % Self::SHARDS]
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    pub(crate) fn key(node_id: &str, language: &str, value: &Value) -> u64 {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        node_id.hash(&mut h);
        language.hash(&mut h);
        hash_value(value, &mut h);
        h.finish()
    }

    /// `Some(None)`: held, and the handler left it unchanged.
    pub(crate) fn get(
        &self,
        key: u64,
        node_id: &str,
        language: &str,
        value: &Value,
    ) -> Option<Option<Arc<Value>>> {
        self.shard(key)
            .get(&key)?
            .iter()
            .find(|e| e.node_id == node_id && e.language == language && e.value == *value)
            .map(|e| e.resolved.clone())
    }

    pub(crate) fn insert(
        &self,
        key: u64,
        node_id: &str,
        language: &str,
        value: &Value,
        resolved: Option<&Value>,
    ) {
        use std::sync::atomic::Ordering;
        if self.len.load(Ordering::Relaxed) >= Self::CAPACITY {
            return;
        }
        let mut shard = self.shard(key);
        let entries = shard.entry(key).or_default();
        // Another worker may have resolved the same value meanwhile.
        if entries
            .iter()
            .any(|e| e.node_id == node_id && e.language == language && e.value == *value)
        {
            return;
        }
        entries.push(MarkerEntry {
            node_id: node_id.to_string(),
            language: language.to_string(),
            value: value.clone(),
            resolved: resolved.map(|r| Arc::new(r.clone())),
        });
        self.len.fetch_add(1, Ordering::Relaxed);
    }
}

/// Hash a JSON value by its structure, without serialising it.
fn hash_value<H: std::hash::Hasher>(value: &Value, h: &mut H) {
    use std::hash::Hash;
    match value {
        Value::Null => 0u8.hash(h),
        Value::Bool(b) => {
            1u8.hash(h);
            b.hash(h);
        }
        Value::Number(n) => {
            2u8.hash(h);
            n.hash(h);
        }
        Value::String(s) => {
            3u8.hash(h);
            s.hash(h);
        }
        Value::Array(items) => {
            4u8.hash(h);
            items.len().hash(h);
            for item in items {
                hash_value(item, h);
            }
        }
        Value::Object(map) => {
            5u8.hash(h);
            map.len().hash(h);
            for (k, v) in map {
                k.hash(h);
                hash_value(v, h);
            }
        }
    }
}

/// Convert a single JSON tree to a `StaticResource`, each value coerced by its
/// datatype and extension markers resolved inline.
///
/// This is the common pipeline shared by Python and WASM batch conversion:
/// 1. Ensure graph_id is present in the tree
/// 2. Call `tree_to_tiles_with_namespace`: each datatype coerces its own values,
///    `concept`/`concept-list` labels and ids resolving in the node's collection
///    against `concepts`, extension datatypes through their handlers
/// 3. Resolve extension markers (if registry + resolve_markers flag), against
///    `concepts` too
///
/// `tile_namespace` is as for [`tree_to_tiles_with_namespace`].
#[allow(clippy::too_many_arguments)]
pub fn convert_single_tree(
    tree: &Value,
    graph: &StaticGraph,
    graph_id: &str,
    id_key: Option<&str>,
    from_camel: bool,
    strict: bool,
    random_ids: bool,
    extension_registry: Option<&ExtensionTypeRegistry>,
    concepts: &crate::label_resolution::ConceptSources,
    resolve_markers: bool,
    tile_namespace: Option<&str>,
) -> Result<StaticResource, String> {
    convert_single_tree_with_diagnostics(
        tree,
        graph,
        graph_id,
        id_key,
        from_camel,
        strict,
        random_ids,
        extension_registry,
        concepts,
        resolve_markers,
        tile_namespace,
    )
    .map(|(resource, _warnings)| resource)
}

/// As [`convert_single_tree`], but also returns the advisory warnings gathered
/// during conversion: not `strict`, each value left out as it could not be
/// coerced; `strict`, the extension validation pass's. Errors still fail the
/// conversion in `strict`;
/// warnings are non-fatal and surfaced to the caller so bindings can report them
/// alongside other batch diagnostics.
#[allow(clippy::too_many_arguments)]
pub fn convert_single_tree_with_diagnostics(
    tree: &Value,
    graph: &StaticGraph,
    graph_id: &str,
    id_key: Option<&str>,
    from_camel: bool,
    strict: bool,
    random_ids: bool,
    extension_registry: Option<&ExtensionTypeRegistry>,
    concepts: &crate::label_resolution::ConceptSources,
    resolve_markers: bool,
    tile_namespace: Option<&str>,
) -> Result<(StaticResource, Vec<String>), String> {
    convert_tree_cached(
        tree,
        graph,
        graph_id,
        id_key,
        from_camel,
        strict,
        random_ids,
        extension_registry,
        concepts,
        resolve_markers,
        tile_namespace,
        &MarkerCache::default(),
    )
}

/// As [`convert_single_tree_with_diagnostics`], with extension values already
/// resolved in this batch taken from `cache`.
#[allow(clippy::too_many_arguments)]
fn convert_tree_cached(
    tree: &Value,
    graph: &StaticGraph,
    graph_id: &str,
    id_key: Option<&str>,
    from_camel: bool,
    strict: bool,
    random_ids: bool,
    extension_registry: Option<&ExtensionTypeRegistry>,
    concepts: &crate::label_resolution::ConceptSources,
    resolve_markers: bool,
    tile_namespace: Option<&str>,
    cache: &MarkerCache,
) -> Result<(StaticResource, Vec<String>), String> {
    let mut tree = tree.clone();

    if let Value::Object(ref mut map) = tree {
        if !map.contains_key("graph_id") {
            map.insert("graph_id".to_string(), Value::String(graph_id.to_string()));
        }
    }

    let has_extensions = extension_registry.is_some();
    // Reuse `strict` to gate validation: strict callers get the extension
    // validation pass; non-strict stays `Off` (zero hot-path cost). Use
    // `Collect` rather than `FailFast` so a single pass gathers *all*
    // diagnostics — both the errors we fail on and the advisory warnings we
    // surface. No handler validates unless it sets `can_validate`, so this is
    // inert for existing datatypes.
    let validation = if strict {
        ValidationMode::Collect
    } else {
        ValidationMode::Off
    };
    let (business_data, diagnostics) = tree_to_tiles_with_namespace(
        &tree,
        graph,
        strict,
        id_key,
        from_camel,
        random_ids,
        has_extensions,
        extension_registry,
        validation,
        tile_namespace,
        Some(concepts),
    )?;

    // Split diagnostics: errors fail the conversion (in strict), warnings pass
    // through. `format_diagnostic` locates each by alias/node for the caller.
    let mut errors = Vec::new();
    let mut warnings = Vec::new();
    for d in diagnostics {
        if d.warning {
            warnings.push(format_diagnostic(&d));
        } else {
            errors.push(format_diagnostic(&d));
        }
    }
    if !errors.is_empty() {
        // Only reachable in strict (Off collects nothing); mirror FailFast by
        // failing, but with every error rather than just the first.
        return Err(errors.join("; "));
    }

    let mut resource = business_data
        .business_data
        .resources
        .into_iter()
        .next()
        .ok_or_else(|| "No resources returned".to_string())?;

    if resolve_markers {
        if let Some(registry) = extension_registry {
            let language = crate::get_current_language();
            resolve_extension_markers_cached(
                &mut resource,
                graph,
                registry,
                &language,
                concepts,
                cache,
            )?;
        }
    }

    Ok((resource, warnings))
}

/// Format a [`ValidationDiagnostic`] as a human-readable, located message.
fn format_diagnostic(d: &ValidationDiagnostic) -> String {
    let location = d.node_alias.as_deref().unwrap_or(&d.node_id);
    format!("{}: {}", location, d.message)
}

/// Options for [`batch_convert_trees`], mirroring the per-tree `convert_single_tree`
/// parameters plus the batch-level `scopes`/`id_keys`.
pub struct BatchOptions<'a> {
    pub graph_id: &'a str,
    pub from_camel: bool,
    pub strict: bool,
    pub random_ids: bool,
    pub resolve_markers: bool,
    /// Per-tree deterministic-id keys; when present, length must equal `trees`.
    pub id_keys: Option<&'a [String]>,
    /// Optional scopes applied to every produced resource.
    pub scopes: Option<&'a Value>,
    /// Layer namespace for derived cardinality-n tile ids; `None` keeps them
    /// random (see [`tree_to_tiles_with_namespace`]).
    pub tile_namespace: Option<&'a str>,
}

/// Result of a batch conversion: the produced resources, any per-tree errors
/// (non-fatal in non-strict mode), and advisory warnings gathered during
/// conversion (see [`convert_single_tree_with_diagnostics`]).
#[derive(Debug)]
pub struct BatchOutcome {
    pub resources: Vec<StaticResource>,
    pub errors: Vec<String>,
    pub warnings: Vec<String>,
}

/// Convert many alias-keyed trees to resources in one pass — the shared batch
/// pipeline behind each binding's `batch_trees_to_tiles`. Owns the loop
/// (parallel with the `parallel` feature, sequential otherwise), scope
/// application, error partitioning, strict-mode failure, and slug-uniqueness.
///
/// Bindings stay thin: they resolve `graph`, `ext_registry`, and `concepts`
/// from their own registries/globals and convert `BatchOutcome` to their result
/// type. Marker resolution (when `opts.resolve_markers`) dispatches to the
/// registered extension handler — for `reference`, that is `alizarin-clm-core`.
pub fn batch_convert_trees(
    trees: &[Value],
    graph: &StaticGraph,
    ext_registry: Option<&ExtensionTypeRegistry>,
    concepts: &crate::label_resolution::ConceptSources,
    opts: &BatchOptions,
) -> Result<BatchOutcome, String> {
    if let Some(keys) = opts.id_keys {
        if keys.len() != trees.len() {
            return Err(format!(
                "id_keys length ({}) must match trees length ({})",
                keys.len(),
                trees.len()
            ));
        }
    }

    // A batch's values repeat (a few list terms across many resources), so
    // each resolved value is kept for the rest of the batch, for every worker.
    let cache = MarkerCache::default();

    // Each tree yields (resource, warnings) on success. Warnings are tree-tagged
    // so a caller can trace an advisory back to its input.
    let convert_one = |i: usize, tree: &Value| -> Result<(StaticResource, Vec<String>), String> {
        let id_key_ref = opts
            .id_keys
            .and_then(|keys| keys.get(i))
            .map(|s| s.as_str());
        let (mut resource, warnings) = convert_tree_cached(
            tree,
            graph,
            opts.graph_id,
            id_key_ref,
            opts.from_camel,
            opts.strict,
            opts.random_ids,
            ext_registry,
            concepts,
            opts.resolve_markers,
            opts.tile_namespace,
            &cache,
        )
        .map_err(|e| format!("Tree {}: {}", i, e))?;
        if let Some(scopes_val) = opts.scopes {
            resource.scopes = Some(scopes_val.clone());
        }
        let tagged = warnings
            .into_iter()
            .map(|w| format!("Tree {}: {}", i, w))
            .collect();
        Ok((resource, tagged))
    };

    #[cfg(feature = "parallel")]
    let results: Vec<Result<(StaticResource, Vec<String>), String>> = {
        use rayon::prelude::*;
        trees
            .par_iter()
            .enumerate()
            .map(|(i, tree)| convert_one(i, tree))
            .collect()
    };
    #[cfg(not(feature = "parallel"))]
    let results: Vec<Result<(StaticResource, Vec<String>), String>> = trees
        .iter()
        .enumerate()
        .map(|(i, tree)| convert_one(i, tree))
        .collect();

    let mut resources = Vec::with_capacity(results.len());
    let mut errors = Vec::new();
    let mut warnings = Vec::new();
    for r in results {
        match r {
            Ok((res, warns)) => {
                resources.push(res);
                warnings.extend(warns);
            }
            Err(e) => errors.push(e),
        }
    }

    if opts.strict && !errors.is_empty() {
        return Err(errors.remove(0));
    }

    // Slug uniqueness — only when slug-based deterministic ids are in play
    // (no explicit id_keys, not random). Reports the conflicting tree indices.
    if opts.id_keys.is_none() && !opts.random_ids {
        let mut seen_slugs: HashMap<String, usize> = HashMap::new();
        for (i, resource) in resources.iter().enumerate() {
            if let Some(slug) = resource.resourceinstance.descriptors.slug.as_deref() {
                if let Some(prev_idx) = seen_slugs.insert(slug.to_string(), i) {
                    let err_msg =
                        format!("Duplicate slug '{}' on trees {} and {}", slug, prev_idx, i);
                    if opts.strict {
                        return Err(err_msg);
                    }
                    errors.push(err_msg);
                }
            }
        }
    }

    Ok(BatchOutcome {
        resources,
        errors,
        warnings,
    })
}

/// Every binding's defaults for tree-to-tiles conversion, single and batch
/// (each binding's arguments default to these).
pub mod conversion_defaults {
    pub const FROM_CAMEL: bool = false;
    pub const STRICT: bool = true;
    /// Deterministic ids (from `id_key`, else the slug), not random ones.
    pub const RANDOM_IDS: bool = false;
    /// Extension markers resolved, so a reference is Arches' reference.
    pub const RESOLVE_MARKERS: bool = true;
    pub const SKIP_EXTENSIONS: bool = false;
}

/// Options for [`tree_to_tiles_from_json`]: [`convert_single_tree`]'s, plus
/// the resource's id (when the tree lacks one) and scopes.
#[derive(Debug, Default)]
pub struct TreeToTilesOptions<'a> {
    pub resource_id: Option<&'a str>,
    pub id_key: Option<&'a str>,
    pub from_camel: bool,
    pub strict: bool,
    pub random_ids: bool,
    pub scopes: Option<&'a Value>,
    pub tile_namespace: Option<&'a str>,
}

/// One alias-keyed tree to a resource, as a business data file: every
/// binding's `treeToTiles` / `json_tree_to_tiles`. Concept values resolve in
/// their node's collection against `cache`, else the global RDM cache (see
/// [`ConceptSources`](crate::label_resolution::ConceptSources)), and extension
/// markers through `ext_registry`.
pub fn tree_to_tiles_from_json(
    tree_json: &str,
    graph: &StaticGraph,
    opts: &TreeToTilesOptions,
    ext_registry: Option<&ExtensionTypeRegistry>,
    cache: Option<&crate::RdmCache>,
) -> Result<BusinessDataWrapper, String> {
    let mut tree: Value =
        serde_json::from_str(tree_json).map_err(|e| format!("Failed to parse tree: {e}"))?;
    if let (Some(id), Value::Object(map)) = (opts.resource_id, &mut tree) {
        map.insert("resourceinstanceid".into(), Value::String(id.into()));
    }
    let concepts = crate::label_resolution::ConceptSources::new(cache, None);
    let mut resource = convert_single_tree(
        &tree,
        graph,
        &graph.graphid,
        opts.id_key,
        opts.from_camel,
        opts.strict,
        opts.random_ids,
        ext_registry,
        &concepts,
        true,
        opts.tile_namespace,
    )?;
    if let Some(scopes) = opts.scopes {
        resource.scopes = Some(scopes.clone());
    }
    Ok(BusinessDataWrapper {
        business_data: BusinessData {
            resources: vec![resource],
        },
    })
}

/// What every binding's `batchTreesToTiles` / `batch_trees_to_tiles`
/// returns: the resources as a business data file, the per-tree errors (in
/// non-strict mode) and the advisory warnings, with their counts.
#[derive(Debug, Serialize)]
pub struct BatchTreesToTiles {
    pub business_data: BusinessData,
    pub errors: Vec<String>,
    pub error_count: usize,
    pub warnings: Vec<String>,
    pub warning_count: usize,
}

/// [`batch_convert_trees`] over a JSON array of trees, with concept values
/// resolved as in [`tree_to_tiles_from_json`]: every binding's batch entry point.
pub fn batch_trees_to_tiles_from_json(
    trees_json: &str,
    graph: &StaticGraph,
    opts: &BatchOptions,
    ext_registry: Option<&ExtensionTypeRegistry>,
    cache: Option<&crate::RdmCache>,
) -> Result<BatchTreesToTiles, String> {
    let trees: Vec<Value> =
        serde_json::from_str(trees_json).map_err(|e| format!("Failed to parse trees: {e}"))?;
    let concepts = crate::label_resolution::ConceptSources::new(cache, None);
    let outcome = batch_convert_trees(&trees, graph, ext_registry, &concepts, opts)?;
    Ok(BatchTreesToTiles {
        error_count: outcome.errors.len(),
        warning_count: outcome.warnings.len(),
        business_data: BusinessData {
            resources: outcome.resources,
        },
        errors: outcome.errors,
        warnings: outcome.warnings,
    })
}

/// The plain graph registered as `graph_id` to convert trees into, or why
/// there is none. A layered registration is refused: convert into a layer.
fn registered_graph(graph_id: &str) -> Result<Arc<StaticGraph>, String> {
    crate::registry::registered_static_graph(graph_id, "converting trees into it")
}

/// [`tree_to_tiles_from_json`] against registered graph `graph_id`: every
/// binding's `tree_to_tiles` (and an RDM cache's, with that cache).
pub fn tree_to_tiles_registered(
    tree_json: &str,
    graph_id: &str,
    opts: &TreeToTilesOptions,
    ext_registry: Option<&ExtensionTypeRegistry>,
    cache: Option<&crate::RdmCache>,
) -> Result<BusinessDataWrapper, String> {
    let graph = registered_graph(graph_id)?;
    tree_to_tiles_from_json(tree_json, &graph, opts, ext_registry, cache)
}

/// [`batch_trees_to_tiles_from_json`] against registered graph
/// `opts.graph_id`: every binding's `batch_trees_to_tiles` (and an RDM
/// cache's, with that cache).
pub fn batch_trees_to_tiles_registered(
    trees_json: &str,
    opts: &BatchOptions,
    ext_registry: Option<&ExtensionTypeRegistry>,
    cache: Option<&crate::RdmCache>,
) -> Result<BatchTreesToTiles, String> {
    let graph = registered_graph(opts.graph_id)?;
    batch_trees_to_tiles_from_json(trees_json, &graph, opts, ext_registry, cache)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::path::PathBuf;

    fn load_group_graph() -> StaticGraph {
        // Use workspace root for test data
        let workspace_root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .unwrap()
            .parent()
            .unwrap()
            .to_path_buf();
        let test_file = workspace_root.join("tests/data/models/Group.json");
        let json_str = fs::read_to_string(&test_file).expect("Failed to read Group.json");
        let json: serde_json::Value =
            serde_json::from_str(&json_str).expect("Failed to parse Group.json");

        let graph_data = json["graph"][0].clone();

        let mut core_graph: StaticGraph =
            serde_json::from_value(graph_data).expect("Failed to deserialize StaticGraph");
        core_graph.build_indices();

        core_graph
    }

    fn create_test_business_data(graph: &StaticGraph) -> BusinessDataWrapper {
        let mut tiles = Vec::new();

        let basic_info_ng = graph
            .nodegroups_slice()
            .iter()
            .find(|ng| {
                graph.nodes_slice().iter().any(|n| {
                    n.alias.as_deref() == Some("basic_info")
                        && n.nodegroup_id.as_ref() == Some(&ng.nodegroupid)
                })
            })
            .expect("Could not find basic_info nodegroup");

        let mut tile = StaticTile::new_empty(basic_info_ng.nodegroupid.clone());
        tile.resourceinstance_id = "test-resource-123".to_string();
        tile.tileid = Some("test-tile-1".to_string());

        if let Some(name_node) = graph
            .nodes_slice()
            .iter()
            .find(|n| n.alias.as_deref() == Some("name"))
        {
            tile.data.insert(
                name_node.nodeid.clone(),
                serde_json::json!({"en": "Test Group", "ga": "Grúpa Tástála"}),
            );
        }

        if let Some(desc_node) = graph
            .nodes_slice()
            .iter()
            .find(|n| n.alias.as_deref() == Some("description"))
        {
            tile.data.insert(
                desc_node.nodeid.clone(),
                serde_json::json!("A test group for unit testing"),
            );
        }

        tiles.push(tile);

        // Calculate descriptors
        let descriptors = graph.build_descriptors(&tiles);
        let name = descriptors
            .name()
            .map_or_else(|| "test-resource-123".to_string(), str::to_string);

        BusinessDataWrapper {
            business_data: BusinessData {
                resources: vec![StaticResource {
                    resourceinstance: StaticResourceMetadata {
                        descriptors,
                        graph_id: graph.graphid.clone(),
                        name,
                        resourceinstanceid: "test-resource-123".to_string(),
                        publication_id: None,
                        principaluser_id: None,
                        legacyid: None,
                        graph_publication_id: None,
                        createdtime: None,
                        lastmodified: None,
                        resource_instance_lifecycle_state_id: None,
                        lifecycle_state_conflict: Vec::new(),
                    },
                    tiles: Some(tiles),
                    metadata: HashMap::new(),
                    cache: None,
                    scopes: None,
                    tiles_loaded: Some(true),
                }],
            },
        }
    }

    #[test]
    fn test_tiles_to_tree_basic() {
        let graph = load_group_graph();
        let business_data = create_test_business_data(&graph);

        let input = serde_json::to_value(&business_data).unwrap();
        let tree = tiles_to_tree(&input, &graph).expect("tiles_to_tree failed");

        assert!(tree.is_array(), "Result should be an array");

        let resources = tree.as_array().unwrap();
        assert_eq!(resources.len(), 1, "Should have one resource");

        let resource_tree = &resources[0];
        // Tree format has resourceinstanceid and graph_id at root level (not nested in resourceinstance)
        assert!(
            resource_tree.get("resourceinstanceid").is_some(),
            "Should include resourceinstanceid"
        );
        assert!(
            resource_tree.get("graph_id").is_some(),
            "Should include graph_id"
        );
    }

    #[test]
    fn test_tree_to_tiles_array() {
        let graph = load_group_graph();

        // Input: array of tree objects
        // Note: description is in statement nodegroup, not basic_info
        let trees = serde_json::json!([{
            "resourceinstanceid": "test-resource-456",
            "graph_id": graph.graphid,
            "basic_info": [{
                "name": {"en": "JSON Test Group", "ga": "Grúpa Tástála JSON"}
            }],
            "statement": [{
                "description": "Created from JSON tree"
            }]
        }]);

        let result = tree_to_tiles(&trees, &graph, true, None).expect("tree_to_tiles failed");

        assert_eq!(result.business_data.resources.len(), 1);
        let resource = &result.business_data.resources[0];
        assert_eq!(
            resource.resourceinstance.resourceinstanceid,
            "test-resource-456"
        );
        assert_eq!(resource.resourceinstance.graph_id, graph.graphid);
        assert!(
            resource
                .tiles
                .as_ref()
                .map(|t| !t.is_empty())
                .unwrap_or(false),
            "Should have created tiles"
        );
    }

    #[test]
    fn test_tree_to_tiles_single_object() {
        let graph = load_group_graph();

        // Input: single tree object (no array wrapper)
        // Note: description is in statement nodegroup, not basic_info
        let tree = serde_json::json!({
            "resourceinstanceid": "test-resource-789",
            "graph_id": graph.graphid,
            "basic_info": [{
                "name": {"en": "Single Resource Test"}
            }],
            "statement": [{
                "description": "Testing single resource input"
            }]
        });

        let result = tree_to_tiles(&tree, &graph, true, None).expect("tree_to_tiles failed");

        assert_eq!(result.business_data.resources.len(), 1);
        let resource = &result.business_data.resources[0];
        assert_eq!(
            resource.resourceinstance.resourceinstanceid,
            "test-resource-789"
        );
    }

    #[test]
    fn test_round_trip() {
        let graph = load_group_graph();

        // Create initial tree array
        // Note: description is in statement nodegroup, not basic_info
        let initial_trees = serde_json::json!([{
            "resourceinstanceid": "round-trip-test",
            "graph_id": graph.graphid,
            "basic_info": [{
                "name": {"en": "Round Trip Test", "ga": "Tástáil Timpeall"}
            }],
            "statement": [{
                "description": "Testing round trip conversion"
            }]
        }]);

        // Convert to tiles (business_data format)
        let tiles_result =
            tree_to_tiles(&initial_trees, &graph, true, None).expect("tree_to_tiles failed");

        // Convert back to tree array
        let tiles_json = serde_json::to_value(&tiles_result).unwrap();
        let tree_result = tiles_to_tree(&tiles_json, &graph).expect("tiles_to_tree failed");

        // Verify structure
        assert!(tree_result.is_array());
        let resources = tree_result.as_array().unwrap();
        assert_eq!(resources.len(), 1);
        assert_eq!(resources[0]["resourceinstanceid"], "round-trip-test");
    }

    #[test]
    fn test_tree_to_tiles_serialization_format() {
        let graph = load_group_graph();

        let tree = serde_json::json!({
            "resourceinstanceid": "test-serialize",
            "graph_id": graph.graphid,
            "basic_info": [{
                "name": {"en": "Serialize Test"}
            }]
        });

        let result = tree_to_tiles(&tree, &graph, true, None).expect("tree_to_tiles failed");

        // Extract first resource
        let resource = &result.business_data.resources[0];

        // Serialize to JSON to see the format
        let json = serde_json::to_string_pretty(resource).unwrap();
        println!("Serialized StaticResource:\n{}", json);

        // Parse back and check structure
        let parsed: serde_json::Value = serde_json::from_str(&json).unwrap();

        // Check that resourceinstance is nested (not flattened)
        assert!(
            parsed.get("resourceinstance").is_some(),
            "Expected nested 'resourceinstance', got: {}",
            json
        );
        assert!(
            parsed.get("resourceinstanceid").is_none(),
            "Should NOT have 'resourceinstanceid' at root level, got: {}",
            json
        );
    }

    /// Test that parent semantic collectors appear in output even when
    /// only child nodegroups have tiles (like location_data -> Geometry)
    #[test]
    fn test_parent_semantic_collector_without_tile() {
        // Create graph from JSON - simpler than constructing manually
        let graph_json = serde_json::json!({
            "graphid": "test-graph",
            "name": {"en": "Test Graph"},
            "root": {
                "nodeid": "root-id",
                "name": "Heritage Item",
                "alias": "heritage_item",
                "datatype": "semantic",
                "graph_id": "test-graph",
                "istopnode": true
            },
            "nodes": [
                {
                    "nodeid": "root-id",
                    "name": "Heritage Item",
                    "alias": "heritage_item",
                    "datatype": "semantic",
                    "graph_id": "test-graph",
                    "istopnode": true
                },
                {
                    "nodeid": "location-data-id",
                    "name": "Location Data",
                    "alias": "location_data",
                    "datatype": "semantic",
                    "nodegroup_id": "parent-ng",
                    "graph_id": "test-graph",
                    "is_collector": true
                },
                {
                    "nodeid": "geometry-id",
                    "name": "Geometry",
                    "alias": "geometry",
                    "datatype": "semantic",
                    "nodegroup_id": "child-ng",
                    "graph_id": "test-graph"
                },
                {
                    "nodeid": "geospatial-id",
                    "name": "Geospatial Coordinates",
                    "alias": "geospatial_coordinates",
                    "datatype": "geojson-feature-collection",
                    "nodegroup_id": "child-ng",
                    "graph_id": "test-graph"
                }
            ],
            "nodegroups": [
                {
                    "nodegroupid": "parent-ng",
                    "cardinality": "1",
                    "grouping_node_id": "location-data-id"
                },
                {
                    "nodegroupid": "child-ng",
                    "cardinality": "1",
                    "parentnodegroup_id": "parent-ng",
                    "grouping_node_id": "geometry-id"
                }
            ],
            "edges": [
                {"edgeid": "edge-1", "domainnode_id": "root-id", "rangenode_id": "location-data-id"},
                {"edgeid": "edge-2", "domainnode_id": "location-data-id", "rangenode_id": "geometry-id"},
                {"edgeid": "edge-3", "domainnode_id": "geometry-id", "rangenode_id": "geospatial-id"}
            ]
        });

        let mut graph: StaticGraph =
            serde_json::from_value(graph_json).expect("Failed to deserialize graph");
        graph.build_indices();

        // Create a tile ONLY for the child nodegroup (child-ng), not for parent-ng
        let mut tile = StaticTile::new_empty("child-ng".to_string());
        tile.resourceinstance_id = "test-resource".to_string();
        tile.tileid = Some("tile-1".to_string());
        tile.data.insert(
            "geospatial-id".to_string(),
            serde_json::json!({
                "type": "Feature",
                "geometry": {
                    "type": "Point",
                    "coordinates": [151.84, -26.54]
                }
            }),
        );

        let business_data = serde_json::json!({
            "business_data": {
                "resources": [{
                    "resourceinstance": {
                        "resourceinstanceid": "test-resource",
                        "graph_id": "test-graph",
                        "name": "Test Resource",
                        "descriptors": {}
                    },
                    "tiles": [tile]
                }]
            }
        });

        // Debug: check what nodes are in the child nodegroup
        let nodes_in_child_ng = graph.get_nodes_in_nodegroup("child-ng");
        println!(
            "Nodes in child-ng: {:?}",
            nodes_in_child_ng
                .iter()
                .map(|n| &n.alias)
                .collect::<Vec<_>>()
        );

        // Debug: check edges
        let edges = graph.edges_map().unwrap();
        println!("Edges: {:?}", edges);

        // Debug: check nodes_by_alias
        let nodes_by_alias = graph.nodes_by_alias_arc().unwrap();
        println!(
            "Nodes by alias: {:?}",
            nodes_by_alias.keys().collect::<Vec<_>>()
        );

        let tree = tiles_to_tree(&business_data, &graph).expect("tiles_to_tree failed");

        println!(
            "Tree output:\n{}",
            serde_json::to_string_pretty(&tree).unwrap()
        );

        let resources = tree.as_array().expect("Should be array");
        assert_eq!(resources.len(), 1);

        let resource = &resources[0];

        // The key test: location_data should appear even though it has no tile
        assert!(
            resource.get("location_data").is_some(),
            "location_data should appear in output even without its own tile. Got: {}",
            serde_json::to_string_pretty(resource).unwrap()
        );

        // And geometry should be nested under it
        let location_data = resource.get("location_data").unwrap();
        assert!(
            location_data.get("geometry").is_some(),
            "geometry should be nested under location_data. Got: {}",
            serde_json::to_string_pretty(location_data).unwrap()
        );
    }

    /// A tile naming a parent tile the resource doesn't have can't be placed:
    /// strict, the conversion fails; otherwise the tree leaves it out.
    #[test]
    fn a_tile_with_a_missing_parent_tile_is_an_error_when_strict() {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../tests/data/nested-groups/"
        );
        let mut graph = serde_json::from_str::<crate::GraphWrapper>(
            &std::fs::read_to_string(format!("{path}graph.json")).unwrap(),
        )
        .unwrap()
        .graph
        .remove(0);
        graph.build_indices();
        let mut resource: Value =
            serde_json::from_str(&std::fs::read_to_string(format!("{path}resource.json")).unwrap())
                .unwrap();
        resource["tiles"][1]["parenttile_id"] =
            serde_json::json!("0f0f0f0f-0000-4000-8000-00000000dead");
        let batch = format!("[{resource}]");

        let tiles: Vec<StaticTile> = serde_json::from_value(resource["tiles"].clone()).unwrap();
        assert_eq!(orphaned_tiles(&tiles).len(), 1);

        let err = batch_tiles_to_trees_from_json(&batch, Some(&graph), true).unwrap_err();
        assert!(err.contains("isn't in the resource"), "{err}");

        let lenient = batch_tiles_to_trees_from_json(&batch, Some(&graph), false).unwrap();
        let tree = &lenient.results[0];
        assert_eq!(tree["title"]["en"]["value"], "Fort");
        assert!(tree.get("location").is_none(), "nothing to show: {tree}");
    }

    #[test]
    fn test_tree_to_tiles_with_id_key_deterministic() {
        let graph = load_group_graph();

        // Tree without resourceinstanceid
        let tree = serde_json::json!({
            "basic_info": [{
                "name": {"en": "Test"},
                "description": "Test description"
            }]
        });

        // Same id_key should produce same resourceinstanceid
        let result1 = tree_to_tiles(&tree, &graph, false, Some("my-unique-key"))
            .expect("First conversion failed");
        let result2 = tree_to_tiles(&tree, &graph, false, Some("my-unique-key"))
            .expect("Second conversion failed");

        let id1 = &result1.business_data.resources[0]
            .resourceinstance
            .resourceinstanceid;
        let id2 = &result2.business_data.resources[0]
            .resourceinstance
            .resourceinstanceid;

        assert_eq!(
            id1, id2,
            "Same id_key should produce same resourceinstanceid"
        );

        // Different id_key should produce different resourceinstanceid
        let result3 = tree_to_tiles(&tree, &graph, false, Some("different-key"))
            .expect("Third conversion failed");
        let id3 = &result3.business_data.resources[0]
            .resourceinstance
            .resourceinstanceid;

        assert_ne!(
            id1, id3,
            "Different id_key should produce different resourceinstanceid"
        );

        // No id_key should produce random UUID (different each time is probabilistic)
        let result4 = tree_to_tiles(&tree, &graph, false, None).expect("Fourth conversion failed");
        let id4 = &result4.business_data.resources[0]
            .resourceinstance
            .resourceinstanceid;

        // Just verify it's a valid UUID format
        assert!(uuid::Uuid::parse_str(id4).is_ok(), "Should be valid UUID");
    }

    #[test]
    fn test_tree_to_tiles_explicit_id_takes_precedence() {
        let graph = load_group_graph();

        // Tree WITH explicit resourceinstanceid
        let tree = serde_json::json!({
            "resourceinstanceid": "explicit-id-123",
            "basic_info": [{
                "name": {"en": "Test"},
                "description": "Test description"
            }]
        });

        // id_key should be ignored when resourceinstanceid is present
        let result =
            tree_to_tiles(&tree, &graph, false, Some("ignored-key")).expect("Conversion failed");
        let id = &result.business_data.resources[0]
            .resourceinstance
            .resourceinstanceid;

        assert_eq!(
            id, "explicit-id-123",
            "Explicit resourceinstanceid should take precedence"
        );
    }

    /// Test that nested semantic nodes with data children work correctly.
    /// Mimics the Heritage Item structure: system_reference_numbers -> uuid -> resourceid
    #[test]
    fn test_nested_semantic_with_data_child() {
        // Create a graph that mimics: root -> system_ref_numbers (semantic) -> uuid (semantic) -> resourceid (string)
        // All in the same nodegroup (as in Heritage Item)
        let graph_json = serde_json::json!({
            "graphid": "test-nested-graph",
            "name": {"en": "Test Nested Graph"},
            "root": {
                "nodeid": "root-id",
                "name": "Heritage Item",
                "alias": "heritage_item",
                "datatype": "semantic",
                "graph_id": "test-nested-graph",
                "istopnode": true
            },
            "nodes": [
                {
                    "nodeid": "root-id",
                    "name": "Heritage Item",
                    "alias": "heritage_item",
                    "datatype": "semantic",
                    "graph_id": "test-nested-graph",
                    "istopnode": true
                },
                {
                    "nodeid": "sys-ref-id",
                    "name": "System Reference Numbers",
                    "alias": "system_reference_numbers",
                    "datatype": "semantic",
                    "nodegroup_id": "sys-ref-ng",
                    "graph_id": "test-nested-graph",
                    "is_collector": true
                },
                {
                    "nodeid": "uuid-id",
                    "name": "UUID",
                    "alias": "uuid",
                    "datatype": "semantic",
                    "nodegroup_id": "sys-ref-ng",
                    "graph_id": "test-nested-graph"
                },
                {
                    "nodeid": "resourceid-id",
                    "name": "ResourceID",
                    "alias": "resourceid",
                    "datatype": "string",
                    "nodegroup_id": "sys-ref-ng",
                    "graph_id": "test-nested-graph"
                }
            ],
            "nodegroups": [
                {
                    "nodegroupid": "sys-ref-ng",
                    "cardinality": "n",
                    "grouping_node_id": "sys-ref-id"
                }
            ],
            "edges": [
                {"edgeid": "edge-1", "domainnode_id": "root-id", "rangenode_id": "sys-ref-id"},
                {"edgeid": "edge-2", "domainnode_id": "sys-ref-id", "rangenode_id": "uuid-id"},
                {"edgeid": "edge-3", "domainnode_id": "uuid-id", "rangenode_id": "resourceid-id"}
            ]
        });

        let mut graph: StaticGraph =
            serde_json::from_value(graph_json).expect("Failed to deserialize graph");
        graph.build_indices();

        // Test input matching Heritage Item structure
        let tree = serde_json::json!({
            "system_reference_numbers": {
                "uuid": {
                    "resourceid": "650284"
                }
            }
        });

        println!(
            "Input tree:\n{}",
            serde_json::to_string_pretty(&tree).unwrap()
        );

        let result = tree_to_tiles(&tree, &graph, true, None).expect("tree_to_tiles failed");

        let resource = &result.business_data.resources[0];
        let tiles = resource.tiles.as_ref().expect("Should have tiles");

        println!("Output tiles:");
        for tile in tiles {
            println!("  Tile nodegroup_id: {}", tile.nodegroup_id);
            println!(
                "  Tile data: {}",
                serde_json::to_string_pretty(&tile.data).unwrap()
            );
        }

        // Find the tile for sys-ref-ng
        let sys_ref_tile = tiles
            .iter()
            .find(|t| t.nodegroup_id == "sys-ref-ng")
            .expect("Should have sys-ref-ng tile");

        // The resourceid value should be in the tile data under the resourceid node ID
        let resourceid_value = sys_ref_tile.data.get("resourceid-id");
        assert!(
            resourceid_value.is_some(),
            "Tile data should contain resourceid-id. Got: {}",
            serde_json::to_string_pretty(&sys_ref_tile.data).unwrap()
        );

        // String datatype coerces to i18n format {"en": {"value": "...", "direction": "ltr"}}
        let expected = serde_json::json!({"en": {"value": "650284", "direction": "ltr"}});
        assert_eq!(
            resourceid_value.unwrap(),
            &expected,
            "resourceid should be i18n formatted '650284'. Got: {:?}",
            resourceid_value
        );
    }

    /// Test with multiple levels of nesting - cardinality "n" with array wrapper
    #[test]
    fn test_nested_semantic_with_array_wrapper() {
        let graph_json = serde_json::json!({
            "graphid": "test-nested-graph",
            "name": {"en": "Test Nested Graph"},
            "root": {
                "nodeid": "root-id",
                "name": "Heritage Item",
                "alias": "heritage_item",
                "datatype": "semantic",
                "graph_id": "test-nested-graph",
                "istopnode": true
            },
            "nodes": [
                {
                    "nodeid": "root-id",
                    "name": "Heritage Item",
                    "alias": "heritage_item",
                    "datatype": "semantic",
                    "graph_id": "test-nested-graph",
                    "istopnode": true
                },
                {
                    "nodeid": "sys-ref-id",
                    "name": "System Reference Numbers",
                    "alias": "system_reference_numbers",
                    "datatype": "semantic",
                    "nodegroup_id": "sys-ref-ng",
                    "graph_id": "test-nested-graph",
                    "is_collector": true
                },
                {
                    "nodeid": "uuid-id",
                    "name": "UUID",
                    "alias": "uuid",
                    "datatype": "semantic",
                    "nodegroup_id": "sys-ref-ng",
                    "graph_id": "test-nested-graph"
                },
                {
                    "nodeid": "resourceid-id",
                    "name": "ResourceID",
                    "alias": "resourceid",
                    "datatype": "string",
                    "nodegroup_id": "sys-ref-ng",
                    "graph_id": "test-nested-graph"
                }
            ],
            "nodegroups": [
                {
                    "nodegroupid": "sys-ref-ng",
                    "cardinality": "n",
                    "grouping_node_id": "sys-ref-id"
                }
            ],
            "edges": [
                {"edgeid": "edge-1", "domainnode_id": "root-id", "rangenode_id": "sys-ref-id"},
                {"edgeid": "edge-2", "domainnode_id": "sys-ref-id", "rangenode_id": "uuid-id"},
                {"edgeid": "edge-3", "domainnode_id": "uuid-id", "rangenode_id": "resourceid-id"}
            ]
        });

        let mut graph: StaticGraph =
            serde_json::from_value(graph_json).expect("Failed to deserialize graph");
        graph.build_indices();

        // Test with array wrapper (how it would come from notebook with cardinality "n")
        let tree = serde_json::json!({
            "system_reference_numbers": [{
                "uuid": {
                    "resourceid": "650284"
                }
            }]
        });

        println!(
            "Input tree (array wrapper):\n{}",
            serde_json::to_string_pretty(&tree).unwrap()
        );

        let result = tree_to_tiles(&tree, &graph, true, None).expect("tree_to_tiles failed");

        let resource = &result.business_data.resources[0];
        let tiles = resource.tiles.as_ref().expect("Should have tiles");

        println!("Output tiles (array wrapper):");
        for tile in tiles {
            println!("  Tile nodegroup_id: {}", tile.nodegroup_id);
            println!(
                "  Tile data: {}",
                serde_json::to_string_pretty(&tile.data).unwrap()
            );
        }

        // Find the tile for sys-ref-ng
        let sys_ref_tile = tiles
            .iter()
            .find(|t| t.nodegroup_id == "sys-ref-ng")
            .expect("Should have sys-ref-ng tile");

        // The resourceid value should be in the tile data
        let resourceid_value = sys_ref_tile.data.get("resourceid-id");
        assert!(
            resourceid_value.is_some(),
            "Tile data should contain resourceid-id. Got: {}",
            serde_json::to_string_pretty(&sys_ref_tile.data).unwrap()
        );
    }

    /// Test using real Heritage Item graph structure (loaded from file if available)
    #[test]
    fn test_real_heritage_item_system_ref_numbers() {
        // Load the graph named by ALIZARIN_TEST_HERITAGE_ITEM_GRAPH - skip if unset
        let Some(heritage_item_path) =
            std::env::var_os("ALIZARIN_TEST_HERITAGE_ITEM_GRAPH").map(PathBuf::from)
        else {
            println!("ALIZARIN_TEST_HERITAGE_ITEM_GRAPH not set, skipping test");
            return;
        };
        let json_str = match fs::read_to_string(&heritage_item_path) {
            Ok(s) => s,
            Err(_) => {
                println!(
                    "Heritage Item.json not found at {:?}, skipping test",
                    heritage_item_path
                );
                return;
            }
        };

        let json: serde_json::Value =
            serde_json::from_str(&json_str).expect("Failed to parse Heritage Item.json");

        let graph_data = json["graph"][0].clone();

        let mut graph: StaticGraph =
            serde_json::from_value(graph_data).expect("Failed to deserialize StaticGraph");
        graph.build_indices();

        // Test input matching what the notebook would send - using INTEGER like the real case
        let tree = serde_json::json!({
            "system_reference_numbers": {
                "uuid": {
                    "resourceid": 650284  // Integer, not string!
                }
            }
        });

        println!(
            "Input tree:\n{}",
            serde_json::to_string_pretty(&tree).unwrap()
        );
        println!("Graph ID: {}", graph.graphid);

        // Debug: print the relevant node aliases
        let nodes_by_alias = graph.nodes_by_alias_arc().unwrap();
        println!(
            "system_reference_numbers node exists: {}",
            nodes_by_alias.contains_key("system_reference_numbers")
        );
        println!("uuid node exists: {}", nodes_by_alias.contains_key("uuid"));
        println!(
            "resourceid node exists: {}",
            nodes_by_alias.contains_key("resourceid")
        );

        if let Some(uuid_node) = nodes_by_alias.get("uuid") {
            println!("uuid node datatype: {}", uuid_node.datatype);
            println!("uuid node nodegroup_id: {:?}", uuid_node.nodegroup_id);
        }

        if let Some(resourceid_node) = nodes_by_alias.get("resourceid") {
            println!("resourceid node datatype: {}", resourceid_node.datatype);
            println!(
                "resourceid node nodegroup_id: {:?}",
                resourceid_node.nodegroup_id
            );
        }

        // Check edges
        let edges = graph.edges_map().unwrap();
        if let Some(sys_ref_node) = nodes_by_alias.get("system_reference_numbers") {
            println!(
                "system_reference_numbers -> children: {:?}",
                edges.get(&sys_ref_node.nodeid)
            );
        }
        if let Some(uuid_node) = nodes_by_alias.get("uuid") {
            println!("uuid -> children: {:?}", edges.get(&uuid_node.nodeid));
        }

        let result = tree_to_tiles(&tree, &graph, true, None).expect("tree_to_tiles failed");

        let resource = &result.business_data.resources[0];
        let tiles = resource.tiles.as_ref().expect("Should have tiles");

        println!("\nOutput tiles:");
        for tile in tiles {
            println!("  Tile nodegroup_id: {}", tile.nodegroup_id);
            println!(
                "  Tile data: {}",
                serde_json::to_string_pretty(&tile.data).unwrap()
            );
        }

        // Find the tile for System Reference Numbers nodegroup
        let sys_ref_ng = "325a2f2f-efe4-11eb-9b0c-a87eeabdefba";
        let sys_ref_tile = tiles.iter().find(|t| t.nodegroup_id == sys_ref_ng);

        assert!(
            sys_ref_tile.is_some(),
            "Should have System Reference Numbers tile. Got tiles: {:?}",
            tiles.iter().map(|t| &t.nodegroup_id).collect::<Vec<_>>()
        );

        let sys_ref_tile = sys_ref_tile.unwrap();
        let resourceid_node_id = "325a430a-efe4-11eb-810b-a87eeabdefba";

        let resourceid_value = sys_ref_tile.data.get(resourceid_node_id);
        assert!(
            resourceid_value.is_some(),
            "Tile data should contain resourceid node. Got: {}",
            serde_json::to_string_pretty(&sys_ref_tile.data).unwrap()
        );
    }

    /// Test that parenttile_id is set correctly for nested nodegroups
    #[test]
    fn test_parenttile_id_set_for_nested_nodegroups() {
        // Create a graph with nested nodegroups:
        // root -> parent_ng (location_data) -> child_ng (geometry -> coordinates)
        let graph_json = serde_json::json!({
            "graphid": "test-parenttile-graph",
            "name": {"en": "Test Parenttile Graph"},
            "root": {
                "nodeid": "root-id",
                "name": "Root",
                "alias": "root",
                "datatype": "semantic",
                "graph_id": "test-parenttile-graph",
                "istopnode": true
            },
            "nodes": [
                {
                    "nodeid": "root-id",
                    "name": "Root",
                    "alias": "root",
                    "datatype": "semantic",
                    "graph_id": "test-parenttile-graph",
                    "istopnode": true
                },
                {
                    "nodeid": "location-data-id",
                    "name": "Location Data",
                    "alias": "location_data",
                    "datatype": "semantic",
                    "nodegroup_id": "parent-ng",
                    "graph_id": "test-parenttile-graph",
                    "is_collector": true
                },
                {
                    "nodeid": "geometry-id",
                    "name": "Geometry",
                    "alias": "geometry",
                    "datatype": "semantic",
                    "nodegroup_id": "child-ng",
                    "graph_id": "test-parenttile-graph"
                },
                {
                    "nodeid": "coordinates-id",
                    "name": "Coordinates",
                    "alias": "coordinates",
                    "datatype": "geojson-feature-collection",
                    "nodegroup_id": "child-ng",
                    "graph_id": "test-parenttile-graph"
                }
            ],
            "nodegroups": [
                {
                    "nodegroupid": "parent-ng",
                    "cardinality": "1",
                    "grouping_node_id": "location-data-id"
                },
                {
                    "nodegroupid": "child-ng",
                    "cardinality": "1",
                    "parentnodegroup_id": "parent-ng",
                    "grouping_node_id": "geometry-id"
                }
            ],
            "edges": [
                {"edgeid": "edge-1", "domainnode_id": "root-id", "rangenode_id": "location-data-id"},
                {"edgeid": "edge-2", "domainnode_id": "location-data-id", "rangenode_id": "geometry-id"},
                {"edgeid": "edge-3", "domainnode_id": "geometry-id", "rangenode_id": "coordinates-id"}
            ]
        });

        let mut graph: StaticGraph =
            serde_json::from_value(graph_json).expect("Failed to deserialize graph");
        graph.build_indices();

        // Input tree with nested structure
        let tree = serde_json::json!({
            "location_data": {
                "geometry": {
                    "coordinates": {
                        "type": "FeatureCollection",
                        "features": [{
                            "type": "Feature",
                            "geometry": {
                                "type": "Point",
                                "coordinates": [-6.26, 53.35]
                            }
                        }]
                    }
                }
            }
        });

        let result = tree_to_tiles(&tree, &graph, true, None).expect("tree_to_tiles failed");

        let resource = &result.business_data.resources[0];
        let tiles = resource.tiles.as_ref().expect("Should have tiles");

        println!("Generated tiles:");
        for tile in tiles {
            println!(
                "  nodegroup: {}, tileid: {:?}, parenttile_id: {:?}",
                tile.nodegroup_id, tile.tileid, tile.parenttile_id
            );
        }

        // Find parent and child tiles
        let parent_tile = tiles
            .iter()
            .find(|t| t.nodegroup_id == "parent-ng")
            .expect("Should have parent-ng tile");
        let child_tile = tiles
            .iter()
            .find(|t| t.nodegroup_id == "child-ng")
            .expect("Should have child-ng tile");

        // Parent tile should have no parenttile_id (it's at the root level)
        assert!(
            parent_tile.parenttile_id.is_none(),
            "Parent tile should have no parenttile_id. Got: {:?}",
            parent_tile.parenttile_id
        );

        // Child tile should have parenttile_id pointing to parent tile
        assert_eq!(
            child_tile.parenttile_id.as_ref(),
            parent_tile.tileid.as_ref(),
            "Child tile's parenttile_id should match parent tile's tileid. \
             Child parenttile_id: {:?}, Parent tileid: {:?}",
            child_tile.parenttile_id,
            parent_tile.tileid
        );
    }

    /// Helper: build a graph with a name node and optionally a slug descriptor template.
    fn build_slug_test_graph(slug_template: Option<&str>) -> StaticGraph {
        use crate::graph::DESCRIPTOR_FUNCTION_ID;

        let mut descriptor_types = serde_json::json!({
            "name": {
                "nodegroup_id": "name-ng",
                "string_template": "<Name>"
            }
        });

        if let Some(tmpl) = slug_template {
            descriptor_types["slug"] = serde_json::json!({
                "nodegroup_id": "name-ng",
                "string_template": tmpl
            });
        }

        let graph_json = serde_json::json!({
            "graphid": "slug-test-graph",
            "name": {"en": "Slug Test Graph"},
            "root": {
                "nodeid": "root-id",
                "name": "Root",
                "alias": "root",
                "datatype": "semantic",
                "graph_id": "slug-test-graph",
                "istopnode": true
            },
            "nodes": [
                {
                    "nodeid": "root-id",
                    "name": "Root",
                    "alias": "root",
                    "datatype": "semantic",
                    "graph_id": "slug-test-graph",
                    "istopnode": true
                },
                {
                    "nodeid": "name-node-id",
                    "name": "Name",
                    "alias": "name",
                    "datatype": "string",
                    "nodegroup_id": "name-ng",
                    "graph_id": "slug-test-graph"
                }
            ],
            "nodegroups": [
                { "nodegroupid": "name-ng", "cardinality": "1" }
            ],
            "edges": [
                { "domainnode_id": "root-id", "rangenode_id": "name-node-id" }
            ],
            "functions_x_graphs": [
                {
                    "config": { "descriptor_types": descriptor_types },
                    "function_id": DESCRIPTOR_FUNCTION_ID,
                    "graph_id": "slug-test-graph",
                    "id": "fxg-1"
                }
            ]
        });

        let mut graph: StaticGraph =
            serde_json::from_value(graph_json).expect("slug test graph JSON");
        graph.build_indices();
        graph
    }

    #[test]
    fn test_slug_based_id_is_deterministic() {
        let graph = build_slug_test_graph(Some("<Name>"));

        let tree = serde_json::json!({
            "graph_id": "slug-test-graph",
            "name": {"en": {"value": "My Test Resource", "direction": "ltr"}}
        });

        // random_ids=false → slug-based UUID5
        let result1 = tree_to_tiles_with_options(
            &tree,
            &graph,
            false,
            None,
            false,
            false,
            false,
            None,
            ValidationMode::Off,
        )
        .expect("First conversion failed")
        .0;
        let result2 = tree_to_tiles_with_options(
            &tree,
            &graph,
            false,
            None,
            false,
            false,
            false,
            None,
            ValidationMode::Off,
        )
        .expect("Second conversion failed")
        .0;

        let id1 = &result1.business_data.resources[0]
            .resourceinstance
            .resourceinstanceid;
        let id2 = &result2.business_data.resources[0]
            .resourceinstance
            .resourceinstanceid;

        assert_eq!(id1, id2, "Same tree data should produce same resource ID");
        assert!(uuid::Uuid::parse_str(id1).is_ok(), "Should be valid UUID");
    }

    #[test]
    fn batch_convert_trees_reports_duplicate_slugs_and_applies_scopes() {
        let graph = build_slug_test_graph(Some("<Name>"));
        let same = serde_json::json!({
            "graph_id": "slug-test-graph",
            "name": {"en": {"value": "Same Name", "direction": "ltr"}}
        });
        let trees = vec![same.clone(), same];
        let scopes = serde_json::json!({"scope": "test"});

        let opts = BatchOptions {
            graph_id: "slug-test-graph",
            from_camel: false,
            strict: false,
            random_ids: false,
            resolve_markers: false,
            id_keys: None,
            scopes: Some(&scopes),
            tile_namespace: None,
        };
        let concepts = crate::label_resolution::ConceptSources::new(None, None);
        let outcome = batch_convert_trees(&trees, &graph, None, &concepts, &opts).unwrap();

        // Both convert; scopes applied to every resource.
        assert_eq!(outcome.resources.len(), 2);
        assert_eq!(outcome.resources[0].scopes.as_ref(), Some(&scopes));
        assert_eq!(outcome.resources[1].scopes.as_ref(), Some(&scopes));
        // The shared slug-uniqueness check reports the duplicate (non-strict).
        assert_eq!(outcome.errors.len(), 1, "{:?}", outcome.errors);
        assert!(
            outcome.errors[0].contains("Duplicate slug"),
            "{:?}",
            outcome.errors
        );

        // Strict mode turns the duplicate into a hard error.
        let strict_opts = BatchOptions {
            strict: true,
            graph_id: "slug-test-graph",
            from_camel: false,
            random_ids: false,
            resolve_markers: false,
            id_keys: None,
            scopes: None,
            tile_namespace: None,
        };
        let err = batch_convert_trees(&trees, &graph, None, &concepts, &strict_opts).unwrap_err();
        assert!(err.contains("Duplicate slug"), "{}", err);
    }

    /// Resolves `"x"` to `{"resolved": "x"}` (but `"plain"` to no change),
    /// counting its calls; refuses to coerce `"bad"`.
    struct CountingResolver(std::sync::atomic::AtomicUsize);

    impl crate::extension_type_registry::ExtensionTypeHandler for CountingResolver {
        fn capabilities(&self) -> crate::extension_type_registry::HandlerCapabilities {
            crate::extension_type_registry::HandlerCapabilities {
                can_coerce: true,
                can_render_display: false,
                can_render_search: false,
                can_resolve_markers: true,
                can_index: false,
                can_validate: false,
            }
        }

        fn coerce(
            &self,
            value: &Value,
            _config: Option<&Value>,
        ) -> Result<crate::CoercionResult, crate::extension_type_registry::ExtensionError> {
            if value == "bad" {
                return Err(crate::extension_type_registry::ExtensionError::new(
                    "not a tag",
                ));
            }
            Ok(crate::CoercionResult::success(value.clone(), value.clone()))
        }

        fn resolve_markers(
            &self,
            tile_data: &Value,
            _language: &str,
            _config: Option<&Value>,
            _concepts: &crate::label_resolution::ConceptSources,
        ) -> Result<Option<Value>, crate::extension_type_registry::ExtensionError> {
            self.0.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            Ok((tile_data != "plain").then(|| serde_json::json!({ "resolved": tile_data })))
        }
    }

    /// A root with one node, `tag`, of the test datatype `test-marker`.
    fn marker_graph() -> StaticGraph {
        let graph_json = serde_json::json!({
            "graphid": "marker-graph",
            "name": {"en": "Marker Graph"},
            "root": {
                "nodeid": "root-id", "name": "Root", "alias": "root",
                "datatype": "semantic", "graph_id": "marker-graph", "istopnode": true
            },
            "nodes": [
                {
                    "nodeid": "root-id", "name": "Root", "alias": "root",
                    "datatype": "semantic", "graph_id": "marker-graph", "istopnode": true
                },
                {
                    "nodeid": "tag-node-id", "name": "Tag", "alias": "tag",
                    "datatype": "test-marker", "nodegroup_id": "tag-ng",
                    "graph_id": "marker-graph"
                }
            ],
            "nodegroups": [{ "nodegroupid": "tag-ng", "cardinality": "1" }],
            "edges": [{ "domainnode_id": "root-id", "rangenode_id": "tag-node-id" }]
        });
        let mut graph: StaticGraph = serde_json::from_value(graph_json).unwrap();
        graph.build_indices();
        graph
    }

    fn marker_opts(strict: bool) -> BatchOptions<'static> {
        BatchOptions {
            graph_id: "marker-graph",
            from_camel: false,
            strict,
            random_ids: true,
            resolve_markers: true,
            id_keys: None,
            scopes: None,
            tile_namespace: None,
        }
    }

    #[test]
    fn batch_convert_trees_resolves_each_distinct_value_once() {
        let graph = marker_graph();
        let handler = Arc::new(CountingResolver(std::sync::atomic::AtomicUsize::new(0)));
        let mut registry = ExtensionTypeRegistry::new();
        registry.register("test-marker", handler.clone());

        let tags = ["a", "b", "a", "plain", "a", "b", "plain"];
        let trees: Vec<Value> = tags
            .iter()
            .map(|t| serde_json::json!({ "graph_id": "marker-graph", "tag": t }))
            .collect();
        let opts = marker_opts(false);
        let concepts = crate::label_resolution::ConceptSources::new(None, None);
        let outcome =
            batch_convert_trees(&trees, &graph, Some(&registry), &concepts, &opts).unwrap();

        // Every repeat has its own value's result, resolved or left alone.
        assert!(outcome.errors.is_empty(), "{:?}", outcome.errors);
        let got: Vec<Value> = outcome
            .resources
            .iter()
            .map(|r| r.tiles.as_ref().unwrap()[0].data["tag-node-id"].clone())
            .collect();
        let want: Vec<Value> = tags
            .iter()
            .map(|t| match *t {
                "plain" => serde_json::json!("plain"),
                t => serde_json::json!({ "resolved": t }),
            })
            .collect();
        assert_eq!(got, want);

        // Each distinct value resolved once: once per worker when parallel.
        let calls = handler.0.load(std::sync::atomic::Ordering::SeqCst);
        #[cfg(not(feature = "parallel"))]
        assert_eq!(calls, 3);
        #[cfg(feature = "parallel")]
        assert!((3..=tags.len()).contains(&calls), "{calls}");
    }

    #[test]
    fn non_strict_batch_reports_each_value_it_drops() {
        let graph = marker_graph();
        let mut registry = ExtensionTypeRegistry::new();
        registry.register(
            "test-marker",
            Arc::new(CountingResolver(std::sync::atomic::AtomicUsize::new(0))),
        );
        let concepts = crate::label_resolution::ConceptSources::new(None, None);
        let trees: Vec<Value> = ["a", "bad"]
            .iter()
            .map(|t| serde_json::json!({ "graph_id": "marker-graph", "tag": t }))
            .collect();

        // Converted without it, and the drop said where and why.
        let outcome = batch_convert_trees(
            &trees,
            &graph,
            Some(&registry),
            &concepts,
            &marker_opts(false),
        )
        .unwrap();
        assert!(outcome.errors.is_empty(), "{:?}", outcome.errors);
        assert_eq!(outcome.resources.len(), 2);
        let kept = outcome.resources[1]
            .tiles
            .iter()
            .flatten()
            .any(|t| t.data.contains_key("tag-node-id"));
        assert!(!kept, "the bad value was not stored");
        assert_eq!(
            outcome.warnings,
            vec![
                "Tree 1: tag: value not stored: it could not be coerced to test-marker: not a tag"
                    .to_string()
            ]
        );

        // Strict still refuses the tree instead.
        let err = batch_convert_trees(
            &trees,
            &graph,
            Some(&registry),
            &concepts,
            &marker_opts(true),
        )
        .unwrap_err();
        assert!(err.contains("not a tag"), "{err}");
    }

    #[test]
    fn test_slug_based_id_differs_for_different_data() {
        let graph = build_slug_test_graph(Some("<Name>"));

        let tree1 = serde_json::json!({
            "graph_id": "slug-test-graph",
            "name": {"en": {"value": "Resource Alpha", "direction": "ltr"}}
        });
        let tree2 = serde_json::json!({
            "graph_id": "slug-test-graph",
            "name": {"en": {"value": "Resource Beta", "direction": "ltr"}}
        });

        let result1 = tree_to_tiles_with_options(
            &tree1,
            &graph,
            false,
            None,
            false,
            false,
            false,
            None,
            ValidationMode::Off,
        )
        .expect("First conversion failed")
        .0;
        let result2 = tree_to_tiles_with_options(
            &tree2,
            &graph,
            false,
            None,
            false,
            false,
            false,
            None,
            ValidationMode::Off,
        )
        .expect("Second conversion failed")
        .0;

        let id1 = &result1.business_data.resources[0]
            .resourceinstance
            .resourceinstanceid;
        let id2 = &result2.business_data.resources[0]
            .resourceinstance
            .resourceinstanceid;

        assert_ne!(
            id1, id2,
            "Different data should produce different resource IDs"
        );
    }

    #[test]
    fn test_slug_based_id_errors_without_slug_configured() {
        // Graph with NO slug descriptor template
        let graph = build_slug_test_graph(None);

        let tree = serde_json::json!({
            "graph_id": "slug-test-graph",
            "name": {"en": {"value": "Test", "direction": "ltr"}}
        });

        // random_ids=false, no id_key, no slug configured → error
        let result = tree_to_tiles_with_options(
            &tree,
            &graph,
            false,
            None,
            false,
            false,
            false,
            None,
            ValidationMode::Off,
        );

        assert!(result.is_err(), "Should error without slug configured");
        let err = result.unwrap_err();
        assert!(
            err.contains("No slug descriptor configured"),
            "Error should mention slug not configured. Got: {}",
            err
        );
    }

    #[test]
    fn test_random_ids_bypasses_slug() {
        // Graph with NO slug descriptor template
        let graph = build_slug_test_graph(None);

        let tree = serde_json::json!({
            "graph_id": "slug-test-graph",
            "name": {"en": {"value": "Test", "direction": "ltr"}}
        });

        // random_ids=true → should succeed even without slug
        let result = tree_to_tiles_with_options(
            &tree,
            &graph,
            false,
            None,
            false,
            true,
            false,
            None,
            ValidationMode::Off,
        )
        .expect("random_ids=true should not require slug")
        .0;

        let id = &result.business_data.resources[0]
            .resourceinstance
            .resourceinstanceid;
        assert!(uuid::Uuid::parse_str(id).is_ok(), "Should be valid UUID");
    }

    #[test]
    fn test_explicit_id_takes_precedence_over_slug() {
        let graph = build_slug_test_graph(Some("<Name>"));

        let tree = serde_json::json!({
            "resourceinstanceid": "my-explicit-id",
            "graph_id": "slug-test-graph",
            "name": {"en": {"value": "Test", "direction": "ltr"}}
        });

        // Even with random_ids=false, explicit ID should win
        let result = tree_to_tiles_with_options(
            &tree,
            &graph,
            false,
            None,
            false,
            false,
            false,
            None,
            ValidationMode::Off,
        )
        .expect("Explicit ID should work")
        .0;

        let id = &result.business_data.resources[0]
            .resourceinstance
            .resourceinstanceid;
        assert_eq!(id, "my-explicit-id", "Explicit ID should take precedence");
    }

    #[test]
    fn test_id_key_takes_precedence_over_slug() {
        let graph = build_slug_test_graph(Some("<Name>"));

        let tree = serde_json::json!({
            "graph_id": "slug-test-graph",
            "name": {"en": {"value": "Test", "direction": "ltr"}}
        });

        // With id_key provided, slug should not be used
        let result = tree_to_tiles_with_options(
            &tree,
            &graph,
            false,
            Some("my-key"),
            false,
            false,
            false,
            None,
            ValidationMode::Off,
        )
        .expect("id_key should work")
        .0;

        let id = &result.business_data.resources[0]
            .resourceinstance
            .resourceinstanceid;

        // Should be a uuid5 from the id_key, not from the slug
        let expected_id = crate::generate_uuid_v5(("resource", Some("slug-test-graph")), "my-key");
        assert_eq!(id, &expected_id, "id_key should produce uuid5 from key");
    }

    #[test]
    fn test_slug_based_id_patches_all_tiles() {
        let graph = build_slug_test_graph(Some("<Name>"));

        let tree = serde_json::json!({
            "graph_id": "slug-test-graph",
            "name": {"en": {"value": "Tile Patch Test", "direction": "ltr"}}
        });

        let result = tree_to_tiles_with_options(
            &tree,
            &graph,
            false,
            None,
            false,
            false,
            false,
            None,
            ValidationMode::Off,
        )
        .expect("Conversion failed")
        .0;

        let resource = &result.business_data.resources[0];
        let resource_id = &resource.resourceinstance.resourceinstanceid;

        // Every tile should have the same resourceinstance_id as the resource
        if let Some(tiles) = &resource.tiles {
            assert!(!tiles.is_empty(), "Should have at least one tile");
            for tile in tiles {
                assert_eq!(
                    &tile.resourceinstance_id, resource_id,
                    "Tile resourceinstance_id should match resource ID"
                );
            }
        }
    }

    /// Helper: build a graph with two string nodes (name + code) in the same nodegroup,
    /// and a slug template that references only one of them.
    fn build_two_node_slug_graph(slug_template: &str) -> StaticGraph {
        use crate::graph::DESCRIPTOR_FUNCTION_ID;

        let descriptor_types = serde_json::json!({
            "name": {
                "nodegroup_id": "info-ng",
                "string_template": "<Name>"
            },
            "slug": {
                "nodegroup_id": "info-ng",
                "string_template": slug_template
            }
        });

        let graph_json = serde_json::json!({
            "graphid": "two-node-slug-graph",
            "name": {"en": "Two Node Slug Graph"},
            "root": {
                "nodeid": "root-id",
                "name": "Root",
                "alias": "root",
                "datatype": "semantic",
                "graph_id": "two-node-slug-graph",
                "istopnode": true
            },
            "nodes": [
                {
                    "nodeid": "root-id",
                    "name": "Root",
                    "alias": "root",
                    "datatype": "semantic",
                    "graph_id": "two-node-slug-graph",
                    "istopnode": true
                },
                {
                    "nodeid": "name-node-id",
                    "name": "Name",
                    "alias": "name",
                    "datatype": "string",
                    "nodegroup_id": "info-ng",
                    "graph_id": "two-node-slug-graph"
                },
                {
                    "nodeid": "code-node-id",
                    "name": "Code",
                    "alias": "code",
                    "datatype": "string",
                    "nodegroup_id": "info-ng",
                    "graph_id": "two-node-slug-graph"
                }
            ],
            "nodegroups": [
                { "nodegroupid": "info-ng", "cardinality": "1" }
            ],
            "edges": [
                { "domainnode_id": "root-id", "rangenode_id": "name-node-id" },
                { "domainnode_id": "root-id", "rangenode_id": "code-node-id" }
            ],
            "functions_x_graphs": [
                {
                    "config": { "descriptor_types": descriptor_types },
                    "function_id": DESCRIPTOR_FUNCTION_ID,
                    "graph_id": "two-node-slug-graph",
                    "id": "fxg-1"
                }
            ]
        });

        let mut graph: StaticGraph =
            serde_json::from_value(graph_json).expect("two-node slug test graph JSON");
        graph.build_indices();
        graph
    }

    #[test]
    fn test_slug_unresolved_placeholder_errors() {
        // Slug template references both <Name> and <Code>, but we only provide name data
        let graph = build_two_node_slug_graph("<Name>-<Code>");

        // Tree with name but no code — <Code> placeholder stays unresolved
        let tree = serde_json::json!({
            "graph_id": "two-node-slug-graph",
            "name": {"en": {"value": "Test", "direction": "ltr"}}
        });

        let result = tree_to_tiles_with_options(
            &tree,
            &graph,
            false,
            None,
            false,
            false,
            false,
            None,
            ValidationMode::Off,
        );

        assert!(result.is_err(), "Should error on unresolved placeholder");
        let err = result.unwrap_err();
        assert!(
            err.contains("unresolved placeholder"),
            "Error should mention unresolved placeholder. Got: {}",
            err
        );
    }

    // ========================================================================
    // Composable (canonical) tile ids
    //
    // The property under test is the one the whole cross-layer override story
    // rests on: an independently built layer, holding NO copy of the base data,
    // can COMPUTE the id of a cardinality-1 tile and thereby address it.
    // ========================================================================

    const CANON_RESOURCE_ID: &str = "11111111-2222-3333-4444-555555555555";

    /// Root -> `name` (cardinality 1)
    ///      -> `contacts` (cardinality N)
    ///           -> `phone` (cardinality 1)   <- sibling A, nested under a
    ///           -> `email` (cardinality 1)   <- sibling B, cardinality-N parent
    fn build_canonical_id_graph() -> StaticGraph {
        let graph_json = serde_json::json!({
            "graphid": "canon-graph",
            "name": {"en": "Canonical Id Graph"},
            "root": {
                "nodeid": "root-id", "name": "Root", "alias": "root",
                "datatype": "semantic", "graph_id": "canon-graph", "istopnode": true
            },
            "nodes": [
                {
                    "nodeid": "root-id", "name": "Root", "alias": "root",
                    "datatype": "semantic", "graph_id": "canon-graph", "istopnode": true
                },
                {
                    "nodeid": "name-ng", "name": "Name", "alias": "name",
                    "datatype": "string", "nodegroup_id": "name-ng", "graph_id": "canon-graph"
                },
                {
                    "nodeid": "contact-ng", "name": "Contacts", "alias": "contacts",
                    "datatype": "semantic", "nodegroup_id": "contact-ng", "graph_id": "canon-graph"
                },
                {
                    "nodeid": "phone-ng", "name": "Phone", "alias": "phone",
                    "datatype": "string", "nodegroup_id": "phone-ng", "graph_id": "canon-graph"
                },
                {
                    "nodeid": "email-ng", "name": "Email", "alias": "email",
                    "datatype": "string", "nodegroup_id": "email-ng", "graph_id": "canon-graph"
                }
            ],
            "nodegroups": [
                { "nodegroupid": "name-ng", "cardinality": "1" },
                { "nodegroupid": "contact-ng", "cardinality": "n" },
                { "nodegroupid": "phone-ng", "cardinality": "1",
                  "parentnodegroup_id": "contact-ng" },
                { "nodegroupid": "email-ng", "cardinality": "1",
                  "parentnodegroup_id": "contact-ng" }
            ],
            "edges": [
                { "domainnode_id": "root-id", "rangenode_id": "name-ng" },
                { "domainnode_id": "root-id", "rangenode_id": "contact-ng" },
                { "domainnode_id": "contact-ng", "rangenode_id": "phone-ng" },
                { "domainnode_id": "contact-ng", "rangenode_id": "email-ng" }
            ]
        });

        let mut graph: StaticGraph = serde_json::from_value(graph_json).expect("canon graph JSON");
        graph.build_indices();
        graph
    }

    fn canonical_tree() -> Value {
        serde_json::json!({
            "graph_id": "canon-graph",
            "resourceinstanceid": CANON_RESOURCE_ID,
            "name": "Alpha",
            "contacts": [
                { "phone": "111", "email": "a@example.com" },
                { "phone": "222", "email": "b@example.com" }
            ]
        })
    }

    fn convert_canonical_tree() -> Vec<StaticTile> {
        let graph = build_canonical_id_graph();
        let result = tree_to_tiles(&canonical_tree(), &graph, false, None)
            .expect("canonical tree conversion");
        result.business_data.resources[0]
            .tiles
            .clone()
            .expect("tiles")
    }

    fn convert_canonical_tree_in(namespace: &str) -> Vec<StaticTile> {
        let graph = build_canonical_id_graph();
        let (result, _) = tree_to_tiles_with_namespace(
            &canonical_tree(),
            &graph,
            false,
            None,
            false,
            true,
            false,
            None,
            ValidationMode::Off,
            Some(namespace),
            None,
        )
        .expect("canonical tree conversion");
        result.business_data.resources[0]
            .tiles
            .clone()
            .expect("tiles")
    }

    const LAYER_A: &str = "6ba7b810-9dad-11d1-80b4-00c04fd430c8";
    const LAYER_B: &str = "6ba7b811-9dad-11d1-80b4-00c04fd430c8";

    #[test]
    fn a_namespace_that_is_no_uuid_is_an_error_not_a_panic() {
        let graph = build_canonical_id_graph();
        let Err(err) = tree_to_tiles_with_namespace(
            &canonical_tree(),
            &graph,
            false,
            None,
            false,
            true,
            false,
            None,
            ValidationMode::Off,
            Some("layer-a"),
            None,
        ) else {
            panic!("a namespace that is no UUID was accepted");
        };
        assert!(err.contains("'layer-a' is not a UUID"), "{err}");
    }

    #[test]
    fn namespaced_tree_to_tiles_is_reproducible() {
        let first = convert_canonical_tree_in(LAYER_A);
        let second = convert_canonical_tree_in(LAYER_A);
        let ids = |tiles: &[StaticTile]| -> Vec<(Option<String>, Option<String>)> {
            tiles
                .iter()
                .map(|t| (t.tileid.clone(), t.parenttile_id.clone()))
                .collect()
        };
        assert_eq!(
            ids(&first),
            ids(&second),
            "same tree, same namespace: every id and parent link repeats, \
             including children of cardinality-n tiles"
        );

        let mut contacts: Vec<_> = tiles_for(&first, "contact-ng")
            .iter()
            .filter_map(|t| t.tileid.clone())
            .collect();
        contacts.sort();
        let mut expected = vec![
            crate::graph::multi_tile_id(Some(LAYER_A), CANON_RESOURCE_ID, "contact-ng", 0),
            crate::graph::multi_tile_id(Some(LAYER_A), CANON_RESOURCE_ID, "contact-ng", 1),
        ];
        expected.sort();
        assert_eq!(contacts, expected, "cardinality-n tiles take slots 0 and 1");
    }

    #[test]
    fn layer_namespaces_keep_new_multi_tiles_apart() {
        let a = convert_canonical_tree_in(LAYER_A);
        let b = convert_canonical_tree_in(LAYER_B);

        let ids = |tiles: &[StaticTile], ng: &str| -> Vec<String> {
            tiles_for(tiles, ng)
                .iter()
                .filter_map(|t| t.tileid.clone())
                .collect()
        };
        for id in ids(&a, "contact-ng") {
            assert!(
                !ids(&b, "contact-ng").contains(&id),
                "two layers adding contacts must not mint the same id"
            );
        }
        assert_eq!(
            ids(&a, "name-ng"),
            ids(&b, "name-ng"),
            "cardinality-1 ids stay canonical, so layers still meet on them"
        );
    }

    fn tiles_for<'a>(tiles: &'a [StaticTile], ng: &str) -> Vec<&'a StaticTile> {
        tiles.iter().filter(|t| t.nodegroup_id == ng).collect()
    }

    fn uuid_version(id: &str) -> usize {
        uuid::Uuid::parse_str(id)
            .expect("valid uuid")
            .get_version_num()
    }

    #[test]
    fn tree_to_tiles_gives_cardinality_one_tiles_canonical_ids() {
        let tiles = convert_canonical_tree();

        let name_tiles = tiles_for(&tiles, "name-ng");
        assert_eq!(name_tiles.len(), 1, "cardinality-1 nodegroup => one tile");

        let name_id = name_tiles[0].tileid.as_deref().expect("name tileid");
        assert_eq!(
            uuid_version(name_id),
            5,
            "cardinality-1 => uuid5, not random"
        );
        assert!(
            name_tiles[0].parenttile_id.is_none(),
            "name is a root tile, its scope is the resource"
        );
        assert_eq!(
            name_id,
            canonical_tile_id(CANON_RESOURCE_ID, "name-ng", None),
            "root cardinality-1 tile must be keyed on (resource, nodegroup)"
        );
    }

    #[test]
    fn tree_to_tiles_leaves_cardinality_n_tiles_random() {
        let tiles = convert_canonical_tree();

        let contacts = tiles_for(&tiles, "contact-ng");
        assert_eq!(contacts.len(), 2, "two contacts in the tree");

        for tile in &contacts {
            let id = tile.tileid.as_deref().expect("contact tileid");
            assert_eq!(
                uuid_version(id),
                4,
                "cardinality-n keeps a RANDOM id: a standalone layer must not be \
                 able to guess it, so it can only ADD to a multi-valued nodegroup"
            );
        }
        assert_ne!(
            contacts[0].tileid, contacts[1].tileid,
            "distinct cardinality-n tiles"
        );
    }

    #[test]
    fn cardinality_one_under_cardinality_n_parent_is_keyed_per_parent_instance() {
        let tiles = convert_canonical_tree();

        let phones = tiles_for(&tiles, "phone-ng");
        assert_eq!(
            phones.len(),
            2,
            "one phone tile per contact instance, NOT one per resource"
        );

        for phone in &phones {
            let parent = phone
                .parenttile_id
                .as_deref()
                .expect("nested tile must be parented");
            let id = phone.tileid.as_deref().expect("phone tileid");
            assert_eq!(uuid_version(id), 5, "still cardinality-1 => canonical");
            assert_eq!(
                id,
                canonical_tile_id(CANON_RESOURCE_ID, "phone-ng", Some(parent)),
                "nested cardinality-1 tile is keyed on its PARENT INSTANCE"
            );
        }

        assert_ne!(
            phones[0].tileid, phones[1].tileid,
            "one per parent instance, a (resource, nodegroup) key would have \
             collapsed these two onto one id"
        );
    }

    #[test]
    fn sibling_cardinality_one_nodegroups_get_distinct_ids() {
        let tiles = convert_canonical_tree();

        let phones = tiles_for(&tiles, "phone-ng");
        let emails = tiles_for(&tiles, "email-ng");
        assert_eq!(emails.len(), 2);

        for phone in &phones {
            let parent = phone.parenttile_id.as_deref().expect("parent");
            let sibling = emails
                .iter()
                .find(|e| e.parenttile_id.as_deref() == Some(parent))
                .expect("each contact has a phone AND an email");

            assert_ne!(
                phone.tileid, sibling.tileid,
                "sibling cardinality-1 nodegroups share a parent but are DISTINCT \
                 tiles, the nodegroup must stay in the key"
            );
        }
    }

    #[test]
    fn independently_generated_layers_agree_on_cardinality_one_tile_ids() {
        let head_a = convert_canonical_tree();
        let head_b = convert_canonical_tree();

        let a_name = tiles_for(&head_a, "name-ng")[0].tileid.clone().expect("id");
        let b_name = tiles_for(&head_b, "name-ng")[0].tileid.clone().expect("id");

        assert_eq!(
            a_name, b_name,
            "the SAME logical root cardinality-1 tile, generated twice \
             independently, must land on the SAME id"
        );

        assert_eq!(
            a_name,
            canonical_tile_id(CANON_RESOURCE_ID, "name-ng", None),
            "a layer with no access to the base must be able to COMPUTE the id \
             of the tile it wants to override"
        );

        let a_phone = tiles_for(&head_a, "phone-ng");
        let b_phone = tiles_for(&head_b, "phone-ng");
        let mut a_ids: Vec<_> = a_phone.iter().filter_map(|t| t.tileid.clone()).collect();
        let mut b_ids: Vec<_> = b_phone.iter().filter_map(|t| t.tileid.clone()).collect();
        a_ids.sort();
        b_ids.sort();

        // These nested ids are keyed on their cardinality-N parents, whose ids
        // are RANDOM and so differ between the two heads. The children therefore
        // differ too: correct and intended, not a defect.
        assert_ne!(
            a_ids, b_ids,
            "children of a RANDOM-id cardinality-N parent differ between heads: \
             addressable only by a holder of the parent tile"
        );

        // But given the parent, the derivation is exact.
        let parent = a_phone[0].parenttile_id.as_deref().expect("parent");
        assert_eq!(
            a_phone[0].tileid.as_deref().unwrap(),
            canonical_tile_id(CANON_RESOURCE_ID, "phone-ng", Some(parent)),
        );
    }
}
