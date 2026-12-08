//! Realigning a schema: graph mutations paired with the rule for the data
//! under them (`notes/realign-design.md`, phase 1).
//!
//! [`plan_realignment`] checks an ordered list of [`RealignStep`]s against a
//! model and gives the realigned model and a [`TileTransform`]: plain data,
//! every node by id, so it can be journalled and replayed without the model
//! that made it. [`undecided_values`] lists what the caller must decide before
//! applying it; [`apply_tile_transform`] applies it to one resource (one layer
//! of one) and decides nothing.

use crate::graph::{StaticGraph, StaticResource, StaticTile};
use crate::graph_mutator::{
    apply_mutations_with_extensions, Cardinality, ExtensionMutationRegistry, GraphMutation,
    MutatorOptions,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, HashMap, HashSet};

/// One step: a graph mutation and the rule for the data under it
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum RealignStep {
    Graph {
        mutation: GraphMutation,
        #[serde(default)]
        data: Option<DataRule>,
    },
}

/// What happens to the values under a step's nodes. Nodes by alias or id.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum DataRule {
    /// Nothing moves
    Keep,
    /// The node's values, and its subtree's, are discarded (counted)
    Drop { node: String },
    /// Categorical: every value the node holds is in the table; one that
    /// isn't is undecided, and an error when applied
    Map { node: String, table: Vec<MapEntry> },
    /// Cardinality `n` to `1`: which tile of the node's group survives under
    /// each parent tile
    Collapse { node: String, keep: CollapseKeep },
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct MapEntry {
    pub from: Value,
    pub to: Value,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum CollapseKeep {
    /// The lowest sortorder (unordered last; ties by position)
    First,
    /// The highest sortorder
    Last,
    /// An error if there is more than one
    Refuse,
}

/// A realignment's data rules, resolved to ids, for the model version
/// `from_publication` to `to_publication`
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct TileTransform {
    pub from_publication: Option<String>,
    pub to_publication: Option<String>,
    pub rules: Vec<TileRule>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum TileRule {
    /// Remove these nodes' values, and every tile of these nodegroups
    Drop {
        nodes: Vec<String>,
        nodegroups: Vec<String>,
    },
    Map {
        node: String,
        table: Vec<MapEntry>,
    },
    Collapse {
        nodegroup: String,
        keep: CollapseKeep,
    },
}

/// The realigned model and the transform for its data
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Realignment {
    pub graph: StaticGraph,
    pub transform: TileTransform,
}

/// Why a realignment didn't plan
#[derive(Debug, Clone)]
pub enum RealignError {
    /// A step's mutation failed
    Mutation { step: usize, error: String },
    /// A step that may leave values behind has no rule for them
    MissingDataRule {
        step: usize,
        node: String,
        needs: &'static str,
    },
    /// A rule names a node the graph doesn't have
    UnknownNode { step: usize, node: String },
    /// A `Map` table lists one value twice
    DuplicateMapEntry { step: usize, value: Value },
}

impl std::fmt::Display for RealignError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            RealignError::Mutation { step, error } => write!(f, "step {step}: {error}"),
            RealignError::MissingDataRule { step, node, needs } => write!(
                f,
                "step {step}: node {node} may hold values; the step needs a {needs} rule for them"
            ),
            RealignError::UnknownNode { step, node } => {
                write!(f, "step {step}: no node {node} in the graph")
            }
            RealignError::DuplicateMapEntry { step, value } => {
                write!(f, "step {step}: the Map table lists {value} twice")
            }
        }
    }
}

impl std::error::Error for RealignError {}

fn publication_id(graph: &StaticGraph) -> Option<String> {
    graph
        .publication
        .as_ref()?
        .get("publicationid")?
        .as_str()
        .map(str::to_string)
}

fn find_node<'a>(
    graph: &'a StaticGraph,
    alias_or_id: &str,
) -> Option<&'a crate::graph::StaticNode> {
    graph
        .nodes
        .iter()
        .find(|n| n.alias.as_deref() == Some(alias_or_id) || n.nodeid == alias_or_id)
}

/// The node and everything under it, by id
fn subtree(graph: &StaticGraph, root: &str) -> Vec<String> {
    let mut out = vec![root.to_string()];
    let mut i = 0;
    while i < out.len() {
        let parent = out[i].clone();
        out.extend(
            graph
                .edges
                .iter()
                .filter(|e| e.domainnode_id == parent)
                .map(|e| e.rangenode_id.clone()),
        );
        i += 1;
    }
    out
}

/// A canonical key for a value (serde_json's maps are sorted)
fn key(value: &Value) -> String {
    value.to_string()
}

/// Check `steps` against `graph`, apply them, and give the realigned model and
/// the transform for its data. A step that may leave values behind must say
/// what happens to them: `DeleteNode` of a node with values under it needs
/// `Drop`; `ChangeNodeType` of a value node needs `Map` or `Drop`;
/// `ChangeCardinality` to `1` needs `Collapse`. Nothing is returned unless
/// every step plans.
pub fn plan_realignment(
    graph: &StaticGraph,
    steps: &[RealignStep],
    options: &MutatorOptions,
    registry: Option<&ExtensionMutationRegistry>,
) -> Result<Realignment, RealignError> {
    let from_publication = publication_id(graph);
    let mut current = graph.clone();
    let mut rules = Vec::new();

    for (step, RealignStep::Graph { mutation, data }) in steps.iter().enumerate() {
        let resolve = |alias_or_id: &str| {
            find_node(&current, alias_or_id).ok_or_else(|| RealignError::UnknownNode {
                step,
                node: alias_or_id.to_string(),
            })
        };
        let rule_node = |rule: &DataRule| match rule {
            DataRule::Keep => None,
            DataRule::Drop { node }
            | DataRule::Map { node, .. }
            | DataRule::Collapse { node, .. } => Some(node.clone()),
        };
        // The rule a mutation needs, if it may leave values behind, and the
        // node it's about
        let needed: Option<(&str, &'static str)> = match mutation {
            GraphMutation::DeleteNode(p) => {
                let node = resolve(&p.node_id)?;
                let holds_values = subtree(&current, &node.nodeid)
                    .iter()
                    .any(|id| find_node(&current, id).is_some_and(|n| n.datatype != "semantic"));
                holds_values.then_some((p.node_id.as_str(), "Drop"))
            }
            GraphMutation::ChangeNodeType(p) => {
                let node = resolve(&p.node_id)?;
                (node.datatype != "semantic" && node.datatype != p.datatype)
                    .then_some((p.node_id.as_str(), "Map or Drop"))
            }
            GraphMutation::ChangeCardinality(p) if p.cardinality == Cardinality::One => {
                Some((p.node_id.as_str(), "Collapse"))
            }
            _ => None,
        };
        if let Some((node, needs)) = needed {
            let target = resolve(node)?.nodeid.clone();
            let satisfied = data.as_ref().is_some_and(|rule| {
                let kind_fits = match needs {
                    "Drop" => matches!(rule, DataRule::Drop { .. }),
                    "Map or Drop" => matches!(rule, DataRule::Map { .. } | DataRule::Drop { .. }),
                    _ => matches!(rule, DataRule::Collapse { .. }),
                };
                kind_fits
                    && rule_node(rule)
                        .and_then(|n| find_node(&current, &n).map(|n| n.nodeid.clone()))
                        .as_deref()
                        == Some(target.as_str())
            });
            if !satisfied {
                return Err(RealignError::MissingDataRule {
                    step,
                    node: node.to_string(),
                    needs,
                });
            }
        }

        // Resolve the rule against the graph as the step finds it
        match data {
            None | Some(DataRule::Keep) => {}
            Some(DataRule::Drop { node }) => {
                let root = resolve(node)?.nodeid.clone();
                let nodes = subtree(&current, &root);
                let nodegroups = nodes
                    .iter()
                    .filter(|id| current.nodegroups.iter().any(|ng| &ng.nodegroupid == *id))
                    .cloned()
                    .collect();
                rules.push(TileRule::Drop { nodes, nodegroups });
            }
            Some(DataRule::Map { node, table }) => {
                let mut seen = HashSet::new();
                for entry in table {
                    if !seen.insert(key(&entry.from)) {
                        return Err(RealignError::DuplicateMapEntry {
                            step,
                            value: entry.from.clone(),
                        });
                    }
                }
                rules.push(TileRule::Map {
                    node: resolve(node)?.nodeid.clone(),
                    table: table.clone(),
                });
            }
            Some(DataRule::Collapse { node, keep }) => {
                let node = resolve(node)?;
                rules.push(TileRule::Collapse {
                    nodegroup: node
                        .nodegroup_id
                        .clone()
                        .unwrap_or_else(|| node.nodeid.clone()),
                    keep: *keep,
                });
            }
        }

        current = apply_mutations_with_extensions(
            &current,
            vec![mutation.clone()],
            options.clone(),
            registry,
        )
        .map_err(|error| RealignError::Mutation { step, error })?;
    }

    Ok(Realignment {
        transform: TileTransform {
            from_publication,
            to_publication: publication_id(&current),
            rules,
        },
        graph: current,
    })
}

/// A realignment request as the bindings take it: the steps, and the options a
/// mutation request takes (`strict_ontology`, `alias_clash`, ...)
#[derive(Debug, Clone, Deserialize)]
pub struct RealignRequest {
    pub steps: Vec<RealignStep>,
    #[serde(default)]
    pub options: crate::graph_mutator::MutationRequestOptions,
}

/// [`plan_realignment`] at the JSON boundary: `request_json` is a
/// [`RealignRequest`]; the result is the serialised [`Realignment`]
/// (`{graph, transform}`). Each binding's `planRealignment` is this.
pub fn plan_realignment_json(
    graph: &StaticGraph,
    request_json: &str,
    validator: Option<std::sync::Arc<crate::ontology::OntologyValidator>>,
    registry: Option<&ExtensionMutationRegistry>,
) -> Result<Realignment, String> {
    let request: RealignRequest = serde_json::from_str(request_json)
        .map_err(|e| format!("Invalid realignment request: {e}"))?;
    let options = MutatorOptions {
        ontology_validator: validator,
        ..request.options.into()
    };
    plan_realignment(graph, &request.steps, &options, registry).map_err(|e| e.to_string())
}

/// The resource after a transform, and what it did: the result of
/// [`apply_tile_transform_from_json`]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Transformed {
    pub resource: StaticResource,
    pub report: TransformReport,
}

/// [`apply_tile_transform`] at the JSON boundary (a resource and a transform)
pub fn apply_tile_transform_from_json(
    resource_json: &str,
    transform_json: &str,
) -> Result<Transformed, String> {
    let (resource, transform) = parse_resource_and_transform(resource_json, transform_json)?;
    apply_tile_transform(&resource, &transform)
        .map(|(resource, report)| Transformed { resource, report })
}

/// [`undecided_values`] at the JSON boundary (a resource and a transform)
pub fn undecided_values_from_json(
    resource_json: &str,
    transform_json: &str,
) -> Result<BTreeMap<String, Vec<Value>>, String> {
    let (resource, transform) = parse_resource_and_transform(resource_json, transform_json)?;
    undecided_values(&resource, &transform)
}

fn parse_resource_and_transform(
    resource_json: &str,
    transform_json: &str,
) -> Result<(StaticResource, TileTransform), String> {
    let resource =
        serde_json::from_str(resource_json).map_err(|e| format!("Invalid resource: {e}"))?;
    let transform =
        serde_json::from_str(transform_json).map_err(|e| format!("Invalid transform: {e}"))?;
    Ok((resource, transform))
}

/// What applying a transform to one resource did, by rule (in order)
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct TransformReport {
    /// The resource named no model version, so it was taken to be on the
    /// transform's
    pub unversioned: bool,
    pub rules: Vec<RuleReport>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct RuleReport {
    pub values_dropped: usize,
    pub tiles_dropped: usize,
    pub values_mapped: usize,
}

/// A realignment acts on all of a resource's tiles or none: one whose tiles
/// are fetched on demand (`tiles_loaded: false`) would be transformed in part
/// and stamped with the new model version all the same.
fn require_all_tiles(resource: &StaticResource) -> Result<(), String> {
    if resource.tiles_loaded == Some(false) {
        return Err(format!(
            "resource {} has tiles not loaded (tiles_loaded: false): load all its tiles before realigning it",
            resource.resourceinstance.resourceinstanceid
        ));
    }
    Ok(())
}

/// Per node, the distinct values `transform`'s rules don't settle for this
/// resource: what the caller decides (into the rules) before applying. An
/// error for a resource whose tiles aren't all loaded, as for applying.
pub fn undecided_values(
    resource: &StaticResource,
    transform: &TileTransform,
) -> Result<BTreeMap<String, Vec<Value>>, String> {
    require_all_tiles(resource)?;
    let mut undecided: BTreeMap<String, BTreeMap<String, Value>> = BTreeMap::new();
    let tiles = resource.tiles.clone().unwrap_or_default();
    // Undecided values are collected, not errors; a Collapse that would refuse
    // doesn't stop the listing
    let _ = run(tiles, transform, Some(&mut undecided));
    Ok(undecided
        .into_iter()
        .map(|(node, values)| (node, values.into_values().collect()))
        .collect())
}

/// Apply `transform` to one resource (or one layer of one): its tiles after,
/// and the report. All its tiles must be loaded (`tiles_loaded` not `false`):
/// a partly loaded resource is refused, not half transformed. Decides
/// nothing: a value a `Map` doesn't list, or a
/// `Collapse` that refuses, is an error. A resource written against another
/// version of the model (`graph_publication_id` not the transform's
/// `from_publication`) is refused. One that names no version, as in Arches'
/// exports, is taken to be on the version the caller chose the transform for,
/// and reported. The result names `to_publication`.
pub fn apply_tile_transform(
    resource: &StaticResource,
    transform: &TileTransform,
) -> Result<(StaticResource, TransformReport), String> {
    require_all_tiles(resource)?;
    let id = &resource.resourceinstance.resourceinstanceid;
    let unversioned = match (
        &resource.resourceinstance.graph_publication_id,
        &transform.from_publication,
    ) {
        (Some(have), Some(from)) if have != from => {
            return Err(format!(
                "resource {id} was written against model version {have}, not {from}: this transform is for another version"
            ))
        }
        (None, Some(_)) => true,
        _ => false,
    };
    let (tiles, mut report) = run(resource.tiles.clone().unwrap_or_default(), transform, None)?;
    report.unversioned = unversioned;
    let mut out = resource.clone();
    out.tiles = Some(tiles);
    if transform.to_publication.is_some() {
        out.resourceinstance.graph_publication_id = transform.to_publication.clone();
    }
    Ok((out, report))
}

/// Apply each rule in order. With `undecided`, a value a `Map` doesn't list is
/// collected there and left as it was; without, it is an error.
fn run(
    mut tiles: Vec<StaticTile>,
    transform: &TileTransform,
    mut undecided: Option<&mut BTreeMap<String, BTreeMap<String, Value>>>,
) -> Result<(Vec<StaticTile>, TransformReport), String> {
    let mut report = TransformReport::default();
    for rule in &transform.rules {
        let mut done = RuleReport::default();
        match rule {
            TileRule::Drop { nodes, nodegroups } => {
                let gone: HashSet<&str> = nodegroups.iter().map(String::as_str).collect();
                for tile in tiles
                    .iter()
                    .filter(|t| gone.contains(t.nodegroup_id.as_str()))
                {
                    done.values_dropped += tile.data.values().filter(|v| !v.is_null()).count();
                }
                done.tiles_dropped =
                    remove_with_subtrees(&mut tiles, |t| !gone.contains(t.nodegroup_id.as_str()));
                for tile in &mut tiles {
                    for node in nodes {
                        if let Some(value) = tile.data.remove(node) {
                            if !value.is_null() {
                                done.values_dropped += 1;
                            }
                        }
                    }
                }
            }
            TileRule::Map { node, table } => {
                let lookup: HashMap<String, &Value> =
                    table.iter().map(|e| (key(&e.from), &e.to)).collect();
                for tile in &mut tiles {
                    let Some(value) = tile.data.get_mut(node) else {
                        continue;
                    };
                    if value.is_null() {
                        continue;
                    }
                    match lookup.get(&key(value)) {
                        Some(to) => {
                            *value = (*to).clone();
                            done.values_mapped += 1;
                        }
                        None => match undecided.as_deref_mut() {
                            Some(undecided) => {
                                undecided
                                    .entry(node.clone())
                                    .or_default()
                                    .insert(key(value), value.clone());
                            }
                            None => {
                                return Err(format!(
                                    "node {node}: {value} is not in the Map table (undecided)"
                                ))
                            }
                        },
                    }
                }
            }
            TileRule::Collapse { nodegroup, keep } => {
                let mut groups: BTreeMap<Option<String>, Vec<usize>> = BTreeMap::new();
                for (i, tile) in tiles.iter().enumerate() {
                    if &tile.nodegroup_id == nodegroup {
                        groups
                            .entry(tile.parenttile_id.clone())
                            .or_default()
                            .push(i);
                    }
                }
                let mut remove = HashSet::new();
                for indices in groups.values().filter(|g| g.len() > 1) {
                    let order = |i: &usize| (tiles[*i].sortorder.unwrap_or(i32::MAX), *i);
                    let kept = match keep {
                        CollapseKeep::First => indices.iter().min_by_key(|i| order(i)),
                        CollapseKeep::Last => indices.iter().max_by_key(|i| order(i)),
                        CollapseKeep::Refuse => {
                            return Err(format!(
                                "nodegroup {nodegroup} has {} tiles under one parent; Collapse is set to refuse",
                                indices.len()
                            ))
                        }
                    }
                    .copied();
                    remove.extend(indices.iter().copied().filter(|i| Some(*i) != kept));
                }
                let removed: HashSet<String> = remove
                    .iter()
                    .filter_map(|i| tiles[*i].tileid.clone())
                    .collect();
                done.tiles_dropped = remove_with_subtrees(&mut tiles, |t| {
                    &t.nodegroup_id != nodegroup
                        || t.tileid.as_ref().is_none_or(|id| !removed.contains(id))
                });
            }
        }
        report.rules.push(done);
    }
    Ok((tiles, report))
}

/// Remove `tiles` not in `kept`, and every tile under one of them (a removed
/// tile takes its subtree): how many. Only tiles under a removed one go: a
/// tile whose parent is in another layer, or already missing, stays.
fn remove_with_subtrees(tiles: &mut Vec<StaticTile>, kept: impl Fn(&StaticTile) -> bool) -> usize {
    let mut gone: HashSet<String> = tiles
        .iter()
        .filter(|t| !kept(t))
        .filter_map(|t| t.tileid.clone())
        .collect();
    let before = tiles.len();
    tiles.retain(|t| kept(t));
    loop {
        let under: Vec<String> = tiles
            .iter()
            .filter(|t| t.parenttile_id.as_ref().is_some_and(|p| gone.contains(p)))
            .filter_map(|t| t.tileid.clone())
            .collect();
        let count = tiles.len();
        tiles.retain(|t| !t.parenttile_id.as_ref().is_some_and(|p| gone.contains(p)));
        if tiles.len() == count {
            return before - tiles.len();
        }
        gone.extend(under);
    }
}
