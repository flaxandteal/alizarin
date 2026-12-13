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
    apply_mutations_with_extensions, node_targets, Cardinality, ExtensionMutationRegistry,
    GraphMutation, MutatorOptions, Targets,
};
use crate::rdm_cache::{RdmCache, RdmCollection};
use crate::rdm_editing::CollectionMutation;
use crate::tile_positions::TilePositions;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, HashMap, HashSet};

/// One step: a graph mutation and the rule for the data under it, or a term
/// list mutation and the rule for the data that holds its concept
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum RealignStep {
    Graph {
        mutation: Box<GraphMutation>,
        #[serde(default)]
        data: Option<DataRule>,
    },
    Collection {
        mutation: CollectionMutation,
        #[serde(default)]
        data: Option<ConceptRule>,
    },
}

/// What happens to the values that hold a concept a collection step changes,
/// in every node drawing from its collection
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum ConceptRule {
    /// On `DeleteConcept`: they hold concept `to` (of the same collection)
    /// instead
    Map { to: String },
    /// On `DeleteConcept`: they are discarded (counted)
    Drop {},
    /// On `RelabelConcept`: values that keep a copy of its labels (clm's
    /// references) take the new ones
    RefreshLabels {},
}

impl ConceptRule {
    fn name(&self) -> &'static str {
        match self {
            ConceptRule::Map { .. } => "Map",
            ConceptRule::Drop {} => "Drop",
            ConceptRule::RefreshLabels {} => "RefreshLabels",
        }
    }
}

/// A field of an extension datatype that a [`TileRule::RewriteConcepts`]
/// rewrites: its node, datatype and node config, so the transform replays
/// without the graph
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ExtensionField {
    pub node: String,
    pub datatype: String,
    pub config: Value,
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
    /// `MoveNode` into another group (or of a group's root under another
    /// group): where the values, or the group's tiles, go, and fixed values
    /// for fields of each entry it moves (`fill`)
    Move {
        node: String,
        placement: Placement,
        #[serde(default)]
        fill: Vec<Fill>,
    },
    /// On `ChangeNodeType`: each value goes through the named conversion
    /// (`crate::conversion::CATALOGUE`), but a value in `exceptions`, decided
    /// by the caller, becomes its `to`. A value the conversion has no answer
    /// for, and not an exception, is undecided.
    Convert {
        node: String,
        via: Via,
        #[serde(default)]
        exceptions: Vec<MapEntry>,
    },
    /// On `DeleteNode` of `from`: its values join `into`'s first, by
    /// `conflict` where both hold one
    Merge {
        from: String,
        into: String,
        conflict: MergeConflict,
    },
}

/// A fixed value for a field of each entry a `Move` moves (RM's "the kind of
/// role"), as tile data holds it
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Fill {
    pub node: String,
    pub value: Value,
}

/// A conversion and its parameters, every one stated
/// (`{"name": "number-to-string@1", "params": {...}}`)
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Via {
    pub name: String,
    #[serde(default)]
    pub params: serde_json::Map<String, Value>,
}

/// Where a `Merge` meets a value already there
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum MergeConflict {
    /// `into`'s value stays; `from`'s is dropped (counted)
    PreferInto,
    /// `from`'s value replaces `into`'s (counted as dropped)
    PreferFrom,
    /// An error
    Refuse,
}

/// Where a moved value goes, in the new group (or which tile a moved group's
/// tile hangs from, in the new parent group)
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum Placement {
    /// The new group's tile in the same place: under the tile of its parent
    /// group that the old tile is under (or is). Made if there is none; an
    /// error if there are several.
    ParentTile,
    /// A new tile of the new group for each old tile, in the same place
    NewTile,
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
    Convert {
        node: String,
        via: Via,
        exceptions: Vec<MapEntry>,
    },
    /// The values of `nodes` leave their tiles of `from_nodegroup` for a
    /// tile of `to_nodegroup` (single-valued if `to_single`), whose parent
    /// group is `to_parent` (none: a top-level group)
    MoveValues {
        nodes: Vec<String>,
        from_nodegroup: String,
        to_nodegroup: String,
        to_single: bool,
        to_parent: Option<String>,
        placement: Placement,
        /// Set on each tile a value goes into
        #[serde(default)]
        fill: Vec<Fill>,
    },
    /// The values of `from` join `into`'s, as `MoveValues` moves them (into
    /// the same tile where the two share a group), by `conflict` where both
    /// hold one; then the tiles of `nodegroups`, the groups deleted with
    /// `from`, go
    Merge {
        from: String,
        into: String,
        from_nodegroup: String,
        into_nodegroup: String,
        into_single: bool,
        into_parent: Option<String>,
        conflict: MergeConflict,
        nodegroups: Vec<String>,
    },
    /// Each tile of `nodegroup` hangs from a tile of `to_parent` (none: the
    /// resource; single-valued if `to_parent_single`), whose own parent group
    /// is `to_grandparent`. A single-valued tile's id is keyed on its parent,
    /// so the moved tiles and those under them are renumbered as tree to
    /// tiles numbers them; `single_nodegroups` are the single-valued groups
    /// among them.
    Reparent {
        nodegroup: String,
        to_parent: Option<String>,
        to_parent_single: bool,
        to_grandparent: Option<String>,
        placement: Placement,
        single_nodegroups: Vec<String>,
        /// Set on each tile that moves
        #[serde(default)]
        fill: Vec<Fill>,
    },
    /// In `nodes` (concept fields), each label value id in `table` becomes
    /// its `to`, or goes where that is null; in a list, element by element
    ConceptValues {
        nodes: Vec<String>,
        table: Vec<MapEntry>,
    },
    /// In `fields` (an extension datatype's), each value goes through its
    /// handler's `rewrite_concepts` with `rewrite` (`{replace, concepts}`)
    RewriteConcepts {
        fields: Vec<ExtensionField>,
        rewrite: Value,
    },
}

/// The realigned model and the transform for its data, and the collections
/// after the steps, if the request gave collections
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Realignment {
    pub graph: StaticGraph,
    pub collections: Option<Vec<RdmCollection>>,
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
    /// A deleted or relabelled concept may be held by `nodes`, and the step
    /// has no rule
    MissingConceptRule {
        step: usize,
        concept: String,
        nodes: Vec<String>,
        needs: &'static str,
    },
    /// A rule names a node the graph doesn't have
    UnknownNode { step: usize, node: String },
    /// A `Map` table lists one value twice
    DuplicateMapEntry { step: usize, value: Value },
    /// A rule given with a mutation it doesn't go with (`Move` without
    /// `MoveNode`)
    MisplacedRule {
        step: usize,
        rule: &'static str,
        goes_with: &'static str,
    },
    /// A rule that can't do what it says (a `Merge` of two datatypes, a
    /// `Fill` of a node the move doesn't reach)
    InvalidRule {
        step: usize,
        rule: &'static str,
        reason: String,
    },
}

impl std::fmt::Display for RealignError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            RealignError::Mutation { step, error } => write!(f, "step {step}: {error}"),
            RealignError::MissingDataRule { step, node, needs } => write!(
                f,
                "step {step}: node {node} may hold values; the step needs a {needs} rule for them"
            ),
            RealignError::MissingConceptRule {
                step,
                concept,
                nodes,
                needs,
            } => write!(
                f,
                "step {step}: concept {concept} may be held by node(s) {}; the step needs a {needs} rule for it",
                nodes.join(", ")
            ),
            RealignError::UnknownNode { step, node } => {
                write!(f, "step {step}: no node {node} in the graph")
            }
            RealignError::DuplicateMapEntry { step, value } => {
                write!(f, "step {step}: the Map table lists {value} twice")
            }
            RealignError::MisplacedRule {
                step,
                rule,
                goes_with,
            } => write!(f, "step {step}: a {rule} rule goes with a {goes_with} step"),
            RealignError::InvalidRule { step, rule, reason } => {
                write!(f, "step {step}: the {rule} rule {reason}")
            }
        }
    }
}

impl std::error::Error for RealignError {}

fn find_node<'a>(
    graph: &'a StaticGraph,
    alias_or_id: &str,
) -> Option<&'a crate::graph::StaticNode> {
    graph
        .nodes
        .iter()
        .find(|n| n.alias.as_deref() == Some(alias_or_id) || n.nodeid == alias_or_id)
}

use crate::graph_mutator::subtree_ids as subtree;

/// A nodegroup's parent group (none: top-level, or no such group)
fn parent_group(graph: &StaticGraph, nodegroup: &str) -> Option<String> {
    graph
        .nodegroups
        .iter()
        .find(|ng| ng.nodegroupid == nodegroup)
        .and_then(|ng| ng.parentnodegroup_id.clone())
}

/// Whether a nodegroup is single-valued (cardinality not `n`), as the ORM
/// reads it
fn is_single(graph: &StaticGraph, nodegroup: &str) -> bool {
    graph
        .nodegroups
        .iter()
        .find(|ng| ng.nodegroupid == nodegroup)
        .and_then(|ng| ng.cardinality.as_deref())
        .is_none_or(|c| c != "n")
}

/// A `Merge` of `from` into `into`, before `from` is deleted. Two value nodes
/// of one datatype (else `Map` or `Convert` one first); `from` holds the only
/// values its subtree holds, so deleting it loses nothing else, and `into`
/// isn't in that subtree.
fn plan_merge(
    graph: &StaticGraph,
    step: usize,
    from: &str,
    into: &str,
    conflict: MergeConflict,
) -> Result<TileRule, RealignError> {
    let invalid = |reason: String| RealignError::InvalidRule {
        step,
        rule: "Merge",
        reason,
    };
    let resolve = |alias_or_id: &str| {
        find_node(graph, alias_or_id).ok_or_else(|| RealignError::UnknownNode {
            step,
            node: alias_or_id.to_string(),
        })
    };
    let (from, into) = (resolve(from)?, resolve(into)?);
    if from.datatype == "semantic" || into.datatype == "semantic" {
        return Err(invalid("merges value nodes, not semantic ones".into()));
    }
    if from.datatype != into.datatype {
        return Err(invalid(format!(
            "merges a {} node into a {} one: Map or Convert one first",
            from.datatype, into.datatype
        )));
    }
    let deleted = subtree(graph, &from.nodeid);
    if deleted.contains(&into.nodeid) {
        return Err(invalid(format!(
            "merges {} into {}, which is deleted with it",
            from.nodeid, into.nodeid
        )));
    }
    if let Some(other) = deleted.iter().find(|id| {
        *id != &from.nodeid && find_node(graph, id).is_some_and(|n| n.datatype != "semantic")
    }) {
        return Err(invalid(format!(
            "would delete {other}'s values with {}: Move, Merge or Drop them first",
            from.nodeid
        )));
    }
    let group = |node: &crate::graph::StaticNode| {
        node.nodegroup_id
            .clone()
            .unwrap_or_else(|| node.nodeid.clone())
    };
    let into_nodegroup = group(into);
    Ok(TileRule::Merge {
        from: from.nodeid.clone(),
        into: into.nodeid.clone(),
        from_nodegroup: group(from),
        into_single: is_single(graph, &into_nodegroup),
        into_parent: parent_group(graph, &into_nodegroup),
        into_nodegroup,
        conflict,
        nodegroups: deleted
            .into_iter()
            .filter(|id| graph.nodegroups.iter().any(|ng| &ng.nodegroupid == id))
            .collect(),
    })
}

/// A concept as an extension's handler is given it (`{id, uri, pref_label}`,
/// as clm's marker resolution has it)
fn concept_json(concept: &crate::rdm_cache::RdmConcept) -> Value {
    serde_json::json!({
        "id": concept.id,
        "uri": concept.uri,
        "pref_label": concept.pref_label,
    })
}

/// The nodes drawing from `collection`: concept fields, by id, and extension
/// fields, each of whose handler must be able to rewrite concepts
fn drawing_from(
    graph: &StaticGraph,
    step: usize,
    collection: &str,
) -> Result<(Vec<String>, Vec<ExtensionField>), RealignError> {
    let registry = crate::get_global_extension_registry();
    let (mut concepts, mut extensions) = (Vec::new(), Vec::new());
    for node in &graph.nodes {
        if !matches!(node_targets(node), Targets::Collection(id) if id == collection) {
            continue;
        }
        if matches!(node.datatype.as_str(), "concept" | "concept-list") {
            concepts.push(node.nodeid.clone());
            continue;
        }
        let rewrites = registry
            .as_ref()
            .and_then(|r| r.get(&node.datatype))
            .is_some_and(|h| h.can_rewrite_concepts());
        if !rewrites {
            return Err(RealignError::Mutation {
                step,
                error: format!(
                    "node {} ({}) draws from collection {collection}, and no handler for {} can rewrite the concepts its values hold",
                    node.nodeid, node.datatype, node.datatype
                ),
            });
        }
        extensions.push(ExtensionField {
            node: node.nodeid.clone(),
            datatype: node.datatype.clone(),
            config: Value::Object(node.config.clone().into_iter().collect()),
        });
    }
    Ok((concepts, extensions))
}

/// A collection step's rules for the data that holds its concept, against
/// the collections as the step leaves them (`gone`: the concept a
/// `DeleteConcept` removed). `DeleteConcept` needs `Map` or `Drop` when a
/// node draws from the collection; a concept field gets label value ids (it
/// holds one), a `Map` to the label of `to` in the same language (else its
/// English one, else its first). `RelabelConcept` needs `RefreshLabels` when
/// an extension field draws from it. An extension field goes through its
/// handler, given the concepts' new labels.
fn plan_concept_rules(
    graph: &StaticGraph,
    collections: &RdmCache,
    gone: Option<&crate::rdm_cache::RdmConcept>,
    step: usize,
    mutation: &CollectionMutation,
    rule: Option<&ConceptRule>,
) -> Result<Vec<TileRule>, RealignError> {
    let misplaced = |rule: &ConceptRule| RealignError::MisplacedRule {
        step,
        rule: rule.name(),
        goes_with: match rule {
            ConceptRule::RefreshLabels {} => "RelabelConcept",
            _ => "DeleteConcept",
        },
    };
    let missing = |concept: &str, nodes: Vec<String>, needs| RealignError::MissingConceptRule {
        step,
        concept: concept.to_string(),
        nodes,
        needs,
    };
    let rewrite =
        |fields: Vec<ExtensionField>, replace: Value, concepts: Value| TileRule::RewriteConcepts {
            fields,
            rewrite: serde_json::json!({"replace": replace, "concepts": concepts}),
        };
    match mutation {
        CollectionMutation::RelabelConcept {
            collection,
            concept,
            ..
        } => {
            let (_, extensions) = drawing_from(graph, step, collection)?;
            match rule {
                Some(ConceptRule::RefreshLabels {}) if extensions.is_empty() => Ok(vec![]),
                Some(ConceptRule::RefreshLabels {}) => {
                    let relabelled = collections
                        .lookup_concept(collection, concept)
                        .map(concept_json)
                        .unwrap_or(Value::Null);
                    Ok(vec![rewrite(
                        extensions,
                        serde_json::json!({}),
                        serde_json::json!({ concept: relabelled }),
                    )])
                }
                Some(rule) => Err(misplaced(rule)),
                None if extensions.is_empty() => Ok(vec![]),
                None => Err(missing(
                    concept,
                    extensions.into_iter().map(|f| f.node).collect(),
                    "RefreshLabels",
                )),
            }
        }
        CollectionMutation::DeleteConcept {
            collection,
            concept,
        } => {
            let (nodes, extensions) = drawing_from(graph, step, collection)?;
            let rule = match rule {
                Some(ConceptRule::RefreshLabels {}) => {
                    return Err(misplaced(&ConceptRule::RefreshLabels {}))
                }
                Some(rule) => rule,
                None if nodes.is_empty() && extensions.is_empty() => return Ok(vec![]),
                None => {
                    let held = nodes
                        .iter()
                        .cloned()
                        .chain(extensions.into_iter().map(|f| f.node))
                        .collect();
                    return Err(missing(concept, held, "Map or Drop"));
                }
            };
            let invalid = |reason: String| RealignError::InvalidRule {
                step,
                rule: rule.name(),
                reason,
            };
            let gone = gone.ok_or_else(|| RealignError::Mutation {
                step,
                error: format!("Concept '{concept}' not found in collection '{collection}'"),
            })?;
            let target = match rule {
                ConceptRule::Map { to } if to == concept => {
                    return Err(invalid("maps the concept to itself".into()))
                }
                ConceptRule::Map { to } => {
                    Some(collections.lookup_concept(collection, to).ok_or_else(|| {
                        invalid(format!("maps to {to}, not in collection {collection}"))
                    })?)
                }
                _ => None,
            };
            let mut rules = Vec::new();
            if !nodes.is_empty() {
                let table = gone
                    .pref_label
                    .iter()
                    .map(|(language, value)| {
                        let to = match target {
                            Some(target) => Value::String(
                                target
                                    .get_value(language)
                                    .ok_or_else(|| {
                                        invalid(format!(
                                            "maps to {}, which has no label",
                                            target.id
                                        ))
                                    })?
                                    .id
                                    .clone(),
                            ),
                            None => Value::Null,
                        };
                        Ok(MapEntry {
                            from: Value::String(value.id.clone()),
                            to,
                        })
                    })
                    .collect::<Result<_, RealignError>>()?;
                rules.push(TileRule::ConceptValues { nodes, table });
            }
            if !extensions.is_empty() {
                let (to, concepts) = match target {
                    Some(target) => (
                        Value::String(target.id.clone()),
                        serde_json::json!({ target.id.clone(): concept_json(target) }),
                    ),
                    None => (Value::Null, serde_json::json!({})),
                };
                rules.push(rewrite(
                    extensions,
                    serde_json::json!({ concept: to }),
                    concepts,
                ));
            }
            Ok(rules)
        }
        _ => match rule {
            None => Ok(vec![]),
            Some(rule) => Err(misplaced(rule)),
        },
    }
}

/// A canonical key for a value (serde_json's maps are sorted)
fn key(value: &Value) -> String {
    value.to_string()
}

/// Check `steps` against `graph`, apply them, and give the realigned model and
/// the transform for its data. A step that may leave values behind must say
/// what happens to them: `DeleteNode` of a node with values under it needs
/// `Drop` or `Merge`; `ChangeNodeType` of a value node needs `Map`, `Convert`
/// or `Drop`; `ChangeCardinality` to `1` needs `Collapse`; a `MoveNode` that
/// changes a node's group needs `Move`. Nothing is returned unless
/// every step plans. Graph steps only: [`plan_realignment_with_collections`]
/// takes collection steps too.
pub fn plan_realignment(
    graph: &StaticGraph,
    steps: &[RealignStep],
    options: &MutatorOptions,
    registry: Option<&ExtensionMutationRegistry>,
) -> Result<Realignment, RealignError> {
    plan_realignment_with_collections(graph, None, steps, options, registry)
}

/// [`plan_realignment`] with the term lists: collection steps apply to a
/// copy of `collections`, and graph steps check a term field against it
/// (before core's global RDM cache). `DeleteConcept` of a concept a node may
/// hold needs a [`ConceptRule`]. The result gives the collections after the
/// steps; without `collections`, a collection step is refused.
pub fn plan_realignment_with_collections(
    graph: &StaticGraph,
    collections: Option<&RdmCache>,
    steps: &[RealignStep],
    options: &MutatorOptions,
    registry: Option<&ExtensionMutationRegistry>,
) -> Result<Realignment, RealignError> {
    let from_publication = graph.publication_id();
    let mut current = graph.clone();
    // Shared with each graph step's options; a collection step writes in
    // place (no copy: the options of the step before have gone)
    let mut collections = collections.cloned().map(std::sync::Arc::new);
    let mut rules = Vec::new();

    for (step, realign_step) in steps.iter().enumerate() {
        let (mutation, data) = match realign_step {
            RealignStep::Graph { mutation, data } => (mutation.as_ref(), data),
            RealignStep::Collection { mutation, data } => {
                let cache = collections
                    .as_mut()
                    .map(std::sync::Arc::make_mut)
                    .ok_or_else(|| RealignError::Mutation {
                        step,
                        error: "a collection step needs the collections".into(),
                    })?;
                // The rules see the step's result (a relabel's new labels);
                // a deleted concept is kept to map from
                let gone = match mutation {
                    CollectionMutation::DeleteConcept {
                        collection,
                        concept,
                    } => cache.lookup_concept(collection, concept).cloned(),
                    _ => None,
                };
                cache
                    .apply_collection_mutation(mutation)
                    .map_err(|error| RealignError::Mutation { step, error })?;
                rules.extend(plan_concept_rules(
                    &current,
                    cache,
                    gone.as_ref(),
                    step,
                    mutation,
                    data.as_ref(),
                )?);
                continue;
            }
        };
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
            | DataRule::Convert { node, .. }
            | DataRule::Collapse { node, .. }
            | DataRule::Move { node, .. }
            | DataRule::Merge { from: node, .. } => Some(node.clone()),
        };
        // The rule a mutation needs, if it may leave values behind, and the
        // node it's about
        let needed: Option<(&str, &'static str)> = match mutation {
            GraphMutation::DeleteNode(p) => {
                let node = resolve(&p.node_id)?;
                let holds_values = subtree(&current, &node.nodeid)
                    .iter()
                    .any(|id| find_node(&current, id).is_some_and(|n| n.datatype != "semantic"));
                holds_values.then_some((p.node_id.as_str(), "Drop or Merge"))
            }
            GraphMutation::ChangeNodeType(p) => {
                let node = resolve(&p.node_id)?;
                (node.datatype != "semantic" && node.datatype != p.datatype)
                    .then_some((p.node_id.as_str(), "Map, Convert or Drop"))
            }
            GraphMutation::ChangeCardinality(p) if p.cardinality == Cardinality::One => {
                Some((p.node_id.as_str(), "Collapse"))
            }
            // A move within a group changes no tile; one that changes the
            // node's group (or a group root's parent group) moves data
            GraphMutation::MoveNode(p) => {
                let node = resolve(&p.node_id)?;
                let parent = resolve(&p.parent_id)?;
                let changes_group = if node.nodegroup_id.as_deref() == Some(node.nodeid.as_str()) {
                    parent_group(&current, &node.nodeid) != parent.nodegroup_id
                } else {
                    node.nodegroup_id != parent.nodegroup_id
                };
                changes_group.then_some((p.node_id.as_str(), "Move"))
            }
            _ => None,
        };
        if let Some((node, needs)) = needed {
            let target = resolve(node)?.nodeid.clone();
            let satisfied = data.as_ref().is_some_and(|rule| {
                let kind_fits = match needs {
                    "Drop or Merge" => {
                        matches!(rule, DataRule::Drop { .. } | DataRule::Merge { .. })
                    }
                    "Map, Convert or Drop" => matches!(
                        rule,
                        DataRule::Map { .. } | DataRule::Convert { .. } | DataRule::Drop { .. }
                    ),
                    "Move" => matches!(rule, DataRule::Move { .. }),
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

        // Resolve the rule against the graph as the step finds it (a Move,
        // against the graph as the step leaves it, below)
        let mut pending_move = None;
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
            Some(DataRule::Convert {
                node,
                via,
                exceptions,
            }) => {
                let target = resolve(node)?;
                let to = match mutation {
                    GraphMutation::ChangeNodeType(p)
                        if resolve(&p.node_id)?.nodeid == target.nodeid =>
                    {
                        p.datatype.as_str()
                    }
                    _ => {
                        return Err(RealignError::MisplacedRule {
                            step,
                            rule: "Convert",
                            goes_with: "ChangeNodeType of its node",
                        })
                    }
                };
                let invalid = |reason: String| RealignError::InvalidRule {
                    step,
                    rule: "Convert",
                    reason,
                };
                let spec = crate::conversion::check_conversion(&via.name, &via.params)
                    .map_err(|e| invalid(format!("names a conversion that doesn't check: {e}")))?;
                if spec.from != target.datatype || spec.to != to {
                    return Err(invalid(format!(
                        "converts {} to {}, and the step retypes {} from {} to {to}",
                        spec.from, spec.to, target.nodeid, target.datatype
                    )));
                }
                let mut seen = HashSet::new();
                for entry in exceptions {
                    if !seen.insert(key(&entry.from)) {
                        return Err(RealignError::DuplicateMapEntry {
                            step,
                            value: entry.from.clone(),
                        });
                    }
                }
                rules.push(TileRule::Convert {
                    node: target.nodeid.clone(),
                    via: via.clone(),
                    exceptions: exceptions.clone(),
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
            Some(DataRule::Move {
                node,
                placement,
                fill,
            }) => {
                if !matches!(mutation, GraphMutation::MoveNode(_)) {
                    return Err(RealignError::MisplacedRule {
                        step,
                        rule: "Move",
                        goes_with: "MoveNode",
                    });
                }
                let node = resolve(node)?;
                pending_move = Some((
                    node.nodeid.clone(),
                    node.nodegroup_id.clone(),
                    *placement,
                    fill,
                ));
            }
            Some(DataRule::Merge {
                from,
                into,
                conflict,
            }) => {
                let deletes_from = match mutation {
                    GraphMutation::DeleteNode(p) => {
                        resolve(&p.node_id)?.nodeid == resolve(from)?.nodeid
                    }
                    _ => false,
                };
                if !deletes_from {
                    return Err(RealignError::MisplacedRule {
                        step,
                        rule: "Merge",
                        goes_with: "DeleteNode of its from",
                    });
                }
                rules.push(plan_merge(&current, step, from, into, *conflict)?);
            }
        }

        // A term field may point at a collection an earlier step made
        let step_options = match &collections {
            Some(cache) => MutatorOptions {
                target_concepts: Some(cache.clone()),
                ..options.clone()
            },
            None => options.clone(),
        };
        current = apply_mutations_with_extensions(
            &current,
            vec![mutation.clone()],
            step_options,
            registry,
        )
        .map_err(|error| RealignError::Mutation { step, error })?;

        if let Some((node, before, placement, fill)) = pending_move {
            let after = find_node(&current, &node).and_then(|n| n.nodegroup_id.clone());
            // The tiles a move writes are of `group`: each fill is for one of
            // its fields, other than `moved`
            let fills = |group: &str, moved: &[String]| -> Result<Vec<Fill>, RealignError> {
                fill.iter()
                    .map(|f| {
                        let target = find_node(&current, &f.node).ok_or_else(|| {
                            RealignError::UnknownNode {
                                step,
                                node: f.node.clone(),
                            }
                        })?;
                        if target.datatype == "semantic"
                            || target.nodegroup_id.as_deref() != Some(group)
                            || moved.contains(&target.nodeid)
                        {
                            return Err(RealignError::InvalidRule {
                                step,
                                rule: "Move",
                                reason: format!(
                                    "fills {}, which is not a field of the entries it moves (a value node of nodegroup {group}, not one it moves)",
                                    f.node
                                ),
                            });
                        }
                        Ok(Fill {
                            node: target.nodeid.clone(),
                            value: f.value.clone(),
                        })
                    })
                    .collect()
            };
            let moves_tiles = before.as_deref() == Some(node.as_str())
                || (after.is_some() && before.is_some() && after != before);
            if !moves_tiles && !fill.is_empty() {
                return Err(RealignError::InvalidRule {
                    step,
                    rule: "Move",
                    reason: "fills, but the move changes no tile".into(),
                });
            }
            if before.as_deref() == Some(node.as_str()) {
                // A group's root: its tiles hang from the new parent group's
                let to_parent = parent_group(&current, &node);
                let to_grandparent = to_parent.as_deref().and_then(|p| parent_group(&current, p));
                let single_nodegroups = subtree(&current, &node)
                    .into_iter()
                    .filter(|id| {
                        current.nodegroups.iter().any(|ng| &ng.nodegroupid == id)
                            && is_single(&current, id)
                    })
                    .collect();
                let fill = fills(&node, &[])?;
                rules.push(TileRule::Reparent {
                    fill,
                    nodegroup: node,
                    to_parent_single: to_parent.as_deref().is_some_and(|p| is_single(&current, p)),
                    to_parent,
                    to_grandparent,
                    placement,
                    single_nodegroups,
                });
            } else if let (Some(from), Some(to)) = (before, after) {
                if from != to {
                    // The moved nodes now in the new group are the ones that
                    // were in the old (nested groups keep their own)
                    let nodes: Vec<String> = subtree(&current, &node)
                        .into_iter()
                        .filter(|id| {
                            find_node(&current, id)
                                .is_some_and(|n| n.nodegroup_id.as_deref() == Some(to.as_str()))
                        })
                        .collect();
                    let fill = fills(&to, &nodes)?;
                    rules.push(TileRule::MoveValues {
                        fill,
                        nodes,
                        from_nodegroup: from,
                        to_single: is_single(&current, &to),
                        to_parent: parent_group(&current, &to),
                        to_nodegroup: to,
                        placement,
                    });
                }
            }
        }
    }

    Ok(Realignment {
        transform: TileTransform {
            from_publication,
            to_publication: current.publication_id(),
            rules,
        },
        graph: current,
        collections: collections.map(|cache| {
            cache
                .get_collection_ids()
                .iter()
                .filter_map(|id| cache.get_collection(id).cloned())
                .collect()
        }),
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

/// [`plan_realignment_with_collections`] at the JSON boundary: `request_json`
/// is a [`RealignRequest`]; `collections_json`, if given, an array of
/// collections as an `RdmCollection` gives them (`{id, name, concepts}`). The
/// result is the serialised [`Realignment`] (`{graph, collections,
/// transform}`). Each binding's `planRealignment` is this.
pub fn plan_realignment_json(
    graph: &StaticGraph,
    request_json: &str,
    collections_json: Option<&str>,
    validator: Option<std::sync::Arc<crate::ontology::OntologyValidator>>,
    registry: Option<&ExtensionMutationRegistry>,
) -> Result<Realignment, String> {
    let request: RealignRequest = serde_json::from_str(request_json)
        .map_err(|e| format!("Invalid realignment request: {e}"))?;
    let collections = match collections_json {
        Some(json) => {
            let list: Vec<RdmCollection> =
                serde_json::from_str(json).map_err(|e| format!("Invalid collections: {e}"))?;
            let mut cache = RdmCache::new();
            for collection in list {
                cache.add_collection(collection);
            }
            Some(cache)
        }
        None => None,
    };
    let options = MutatorOptions {
        ontology_validator: validator,
        ..request.options.into()
    };
    plan_realignment_with_collections(
        graph,
        collections.as_ref(),
        &request.steps,
        &options,
        registry,
    )
    .map_err(|e| e.to_string())
}

/// The resource after a transform, and what it did: the result of
/// [`apply_tile_transform_from_json`]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Transformed {
    pub resource: StaticResource,
    pub report: TransformReport,
}

/// [`apply_tile_transform_in_context`] at the JSON boundary: a resource (or
/// one layer of it), a transform, and optionally the resource's other tiles
/// (a JSON array) as read-only context
pub fn apply_tile_transform_from_json(
    resource_json: &str,
    transform_json: &str,
    context_json: Option<&str>,
) -> Result<Transformed, String> {
    let (resource, transform) = parse_resource_and_transform(resource_json, transform_json)?;
    let context: Vec<StaticTile> = match context_json {
        Some(json) => {
            serde_json::from_str(json).map_err(|e| format!("Invalid context tiles: {e}"))?
        }
        None => Vec::new(),
    };
    apply_tile_transform_in_context(&resource, &transform, &context)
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

/// A proposed `Map` table into a collection (only a proposal: the caller
/// decides what goes into the rule)
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct MapProposal {
    /// Each value whose every term has one match, to the match's label value
    /// id (a list's, a list of them, one of each)
    pub table: Vec<MapEntry>,
    /// Values with a term nothing in the collection matches
    pub unmatched: Vec<Value>,
    /// Values with a term several concepts match (and none unmatched)
    pub ambiguous: Vec<AmbiguousValue>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct AmbiguousValue {
    pub from: Value,
    /// The term's text
    pub label: String,
    /// The concepts it matches, by id (sorted)
    pub candidates: Vec<String>,
}

/// One term's match: a label value id of `to`, or why there is none
enum TermMatch {
    One(String),
    None,
    Several(String, Vec<String>),
}

/// Propose a `Map` table taking `values` (as [`undecided_values`] lists
/// them) to concepts of `to`. A term is a label value id (of `from`, else of
/// `to`, which maps to itself), plain text, or localised text (its
/// `language` entry, else its only one); it matches the concepts of `to`
/// with that label, pref or alt, case and surrounding space ignored, and
/// maps to the match's label in the term's language (else its English one,
/// else its first). `language` is the language of plain text and of the label
/// chosen for it: stated, never taken from the environment. A list matches
/// element by element. Nothing is decided: a value with no match, or several,
/// is listed for the caller.
pub fn propose_concept_map(
    values: &[Value],
    to: &RdmCollection,
    from: Option<&RdmCollection>,
    language: &str,
) -> MapProposal {
    let label_id = |concept: &crate::rdm_cache::RdmConcept, lang: &str| {
        concept.get_value(lang).map(|v| v.id.clone())
    };
    let by_label = |text: &str, lang: &str| -> TermMatch {
        let candidates = to.find_all_by_label(text);
        match candidates.as_slice() {
            [] => TermMatch::None,
            [one] => label_id(one, lang).map_or(TermMatch::None, TermMatch::One),
            several => TermMatch::Several(
                text.trim().to_string(),
                several.iter().map(|c| c.id.clone()).collect(),
            ),
        }
    };
    let term = |value: &Value| -> TermMatch {
        match value {
            Value::String(s) if to.has_value(s) => TermMatch::One(s.clone()),
            Value::String(s) => match from.and_then(|f| {
                let concept = f.get_concept(f.get_concept_id_for_value(s)?)?;
                let (lang, label) = concept.pref_label.iter().find(|(_, v)| &v.id == s)?;
                Some((lang.clone(), label.value.clone()))
            }) {
                Some((lang, text)) => by_label(&text, &lang),
                None => by_label(s, language),
            },
            Value::Object(by_language) => {
                let entry = match by_language.get_key_value(language) {
                    Some(entry) => Some(entry),
                    None if by_language.len() == 1 => by_language.iter().next(),
                    None => None,
                };
                match entry.and_then(|(lang, e)| Some((lang, e.get("value")?.as_str()?))) {
                    Some((lang, text)) => by_label(text, lang),
                    None => TermMatch::None,
                }
            }
            _ => TermMatch::None,
        }
    };
    let mut proposal = MapProposal::default();
    for value in values {
        let matches: Vec<TermMatch> = match value {
            Value::Array(items) => items.iter().map(term).collect(),
            other => vec![term(other)],
        };
        if matches.iter().any(|m| matches!(m, TermMatch::None)) {
            proposal.unmatched.push(value.clone());
            continue;
        }
        if let Some(TermMatch::Several(label, candidates)) =
            matches.iter().find(|m| matches!(m, TermMatch::Several(..)))
        {
            proposal.ambiguous.push(AmbiguousValue {
                from: value.clone(),
                label: label.clone(),
                candidates: candidates.clone(),
            });
            continue;
        }
        let mut ids = matches.into_iter().filter_map(|m| match m {
            TermMatch::One(id) => Some(id),
            _ => None,
        });
        let to = match value {
            Value::Array(_) => {
                let mut seen = HashSet::new();
                Value::Array(
                    ids.filter(|id| seen.insert(id.clone()))
                        .map(Value::String)
                        .collect(),
                )
            }
            _ => ids.next().map(Value::String).unwrap_or(Value::Null),
        };
        proposal.table.push(MapEntry {
            from: value.clone(),
            to,
        });
    }
    proposal
}

/// [`propose_concept_map`] at the JSON boundary: `values_json` an array,
/// each collection `{id, name, concepts}` as `RdmCollection` gives it
pub fn propose_concept_map_from_json(
    values_json: &str,
    to_json: &str,
    from_json: Option<&str>,
    language: &str,
) -> Result<MapProposal, String> {
    let values: Vec<Value> =
        serde_json::from_str(values_json).map_err(|e| format!("Invalid values: {e}"))?;
    let to: RdmCollection =
        serde_json::from_str(to_json).map_err(|e| format!("Invalid collection: {e}"))?;
    let from: Option<RdmCollection> = from_json
        .map(|json| serde_json::from_str(json).map_err(|e| format!("Invalid collection: {e}")))
        .transpose()?;
    Ok(propose_concept_map(&values, &to, from.as_ref(), language))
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
    /// Values the caller decided: `Map` entries, `Convert` exceptions
    pub values_mapped: usize,
    /// Values a `Convert`'s conversion settled
    pub values_converted: usize,
    pub values_moved: usize,
    pub tiles_created: usize,
    pub tiles_reparented: usize,
    /// Fields a `Move`'s `fill` set
    pub values_filled: usize,
    /// Values an extension's handler rewrote for a collection step (a
    /// concept replaced, or its labels refreshed)
    pub values_rewritten: usize,
    /// Tiles given a new id by a `Move` (old id to new): a single-valued
    /// tile's id is keyed on its parent, so a moved one is renumbered, with
    /// the single-valued tiles under it
    pub tiles_renamed: BTreeMap<String, String>,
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
    let _ = run(tiles, &[], transform, Some(&mut undecided));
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
    apply_tile_transform_in_context(resource, transform, &[])
}

/// [`apply_tile_transform`] for one layer of a resource, with the resource's
/// tiles in other layers as `context`: read, never written. A `Move` finds
/// where a value goes among both, and refuses to write into a context tile
/// (that tile is another layer's).
pub fn apply_tile_transform_in_context(
    resource: &StaticResource,
    transform: &TileTransform,
    context: &[StaticTile],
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
    let (tiles, mut report) = run(
        resource.tiles.clone().unwrap_or_default(),
        context,
        transform,
        None,
    )?;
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
    context: &[StaticTile],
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
                replace_values(
                    &mut tiles,
                    node,
                    undecided.as_deref_mut(),
                    &mut done,
                    |value| {
                        lookup
                            .get(&key(value))
                            .map(|to| (Replaced::Mapped, (*to).clone()))
                            .ok_or_else(|| format!("{value} is not in the Map table"))
                    },
                )?;
            }
            TileRule::Convert {
                node,
                via,
                exceptions,
            } => {
                let lookup: HashMap<String, &Value> =
                    exceptions.iter().map(|e| (key(&e.from), &e.to)).collect();
                replace_values(
                    &mut tiles,
                    node,
                    undecided.as_deref_mut(),
                    &mut done,
                    |value| match lookup.get(&key(value)) {
                        Some(to) => Ok((Replaced::Mapped, (*to).clone())),
                        None => crate::conversion::convert(&via.name, &via.params, value)
                            .map(|to| (Replaced::Converted, to)),
                    },
                )?;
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
            TileRule::MoveValues {
                nodes,
                from_nodegroup,
                to_nodegroup,
                to_single,
                to_parent,
                placement,
                fill,
            } => {
                let moves: Vec<(String, String)> =
                    nodes.iter().map(|n| (n.clone(), n.clone())).collect();
                move_values(
                    &mut tiles,
                    context,
                    Values {
                        moves: &moves,
                        from: from_nodegroup,
                        conflict: None,
                        fill,
                    },
                    Destination {
                        nodegroup: to_nodegroup,
                        single: *to_single,
                        parent_group: to_parent.as_deref(),
                        placement: *placement,
                    },
                    &mut done,
                )?
            }
            TileRule::Merge {
                from,
                into,
                from_nodegroup,
                into_nodegroup,
                into_single,
                into_parent,
                conflict,
                nodegroups,
            } => {
                // `from`'s values join `into`'s: into its one tile where
                // `into` is single-valued, else each into a tile of its own
                let placement = if *into_single || from_nodegroup == into_nodegroup {
                    Placement::ParentTile
                } else {
                    Placement::NewTile
                };
                move_values(
                    &mut tiles,
                    context,
                    Values {
                        moves: &[(from.clone(), into.clone())],
                        from: from_nodegroup,
                        conflict: Some(*conflict),
                        fill: &[],
                    },
                    Destination {
                        nodegroup: into_nodegroup,
                        single: *into_single,
                        parent_group: into_parent.as_deref(),
                        placement,
                    },
                    &mut done,
                )?;
                // The groups deleted with `from` (its values have gone)
                let gone: HashSet<&str> = nodegroups.iter().map(String::as_str).collect();
                done.tiles_dropped =
                    remove_with_subtrees(&mut tiles, |t| !gone.contains(t.nodegroup_id.as_str()));
            }
            TileRule::Reparent {
                nodegroup,
                to_parent,
                to_parent_single,
                to_grandparent,
                placement,
                single_nodegroups,
                fill,
            } => {
                let destination = to_parent.as_deref().map(|to_parent| Destination {
                    nodegroup: to_parent,
                    single: *to_parent_single,
                    parent_group: to_grandparent.as_deref(),
                    placement: *placement,
                });
                let moved = reparent(&mut tiles, context, nodegroup, destination, fill, &mut done)?;
                done.tiles_renamed = renumber(&mut tiles, context, &moved, single_nodegroups)?;
            }
            TileRule::ConceptValues { nodes, table } => {
                let lookup: HashMap<&str, &Value> = table
                    .iter()
                    .filter_map(|e| Some((e.from.as_str()?, &e.to)))
                    .collect();
                for tile in &mut tiles {
                    for node in nodes {
                        if let Some(value) = tile.data.get_mut(node) {
                            replace_concept_values(value, &lookup, &mut done);
                        }
                    }
                }
            }
            TileRule::RewriteConcepts { fields, rewrite } => {
                let registry = crate::get_global_extension_registry();
                for field in fields {
                    let handler = registry
                        .as_ref()
                        .and_then(|r| r.get(&field.datatype))
                        .filter(|h| h.can_rewrite_concepts())
                        .ok_or_else(|| {
                            format!(
                                "node {}: no handler for {} that can rewrite concepts is registered",
                                field.node, field.datatype
                            )
                        })?;
                    for tile in &mut tiles {
                        let Some(value) = tile.data.get_mut(&field.node) else {
                            continue;
                        };
                        if value.is_null() {
                            continue;
                        }
                        let rewritten = handler
                            .rewrite_concepts(value, Some(&field.config), rewrite)
                            .map_err(|e| format!("node {}: {}", field.node, e.message))?;
                        if let Some(rewritten) = rewritten {
                            if rewritten.is_null() {
                                done.values_dropped += 1;
                            } else {
                                done.values_rewritten += 1;
                            }
                            *value = rewritten;
                        }
                    }
                }
            }
        }
        report.rules.push(done);
    }
    Ok((tiles, report))
}

/// [`TileRule::ConceptValues`] on one field: a value id in the table (or each
/// of a list's) becomes its `to`, or goes where that is null (counted as
/// mapped or dropped). A list it changes keeps one of each id; one left
/// empty is null.
fn replace_concept_values(
    value: &mut Value,
    lookup: &HashMap<&str, &Value>,
    done: &mut RuleReport,
) {
    let mut count = |to: &Value| {
        if to.is_null() {
            done.values_dropped += 1;
        } else {
            done.values_mapped += 1;
        }
    };
    match value {
        Value::String(id) => {
            if let Some(to) = lookup.get(id.as_str()).copied() {
                count(to);
                *value = to.clone();
            }
        }
        Value::Array(ids) => {
            let mut changed = false;
            let mut out: Vec<Value> = Vec::new();
            for id in ids.iter() {
                let next = match id.as_str().and_then(|id| lookup.get(id).copied()) {
                    Some(to) => {
                        count(to);
                        changed = true;
                        to.clone()
                    }
                    None => id.clone(),
                };
                if !next.is_null() && !out.contains(&next) {
                    out.push(next);
                }
            }
            if changed {
                *value = if out.is_empty() {
                    Value::Null
                } else {
                    Value::Array(out)
                };
            }
        }
        _ => {}
    }
}

/// How [`replace_values`] settled a value: by the caller's decision (a `Map`
/// entry, a `Convert` exception) or by a conversion
enum Replaced {
    Mapped,
    Converted,
}

/// [`TileRule::Map`] and [`TileRule::Convert`]: each non-null value of `node`
/// becomes what `decide` gives. One it has no answer for (`Err`, the reason)
/// is collected in `undecided` and left as it was; without `undecided`, it is
/// an error.
fn replace_values(
    tiles: &mut [StaticTile],
    node: &str,
    mut undecided: Option<&mut BTreeMap<String, BTreeMap<String, Value>>>,
    done: &mut RuleReport,
    decide: impl Fn(&Value) -> Result<(Replaced, Value), String>,
) -> Result<(), String> {
    for tile in tiles {
        let Some(value) = tile.data.get_mut(node) else {
            continue;
        };
        if value.is_null() {
            continue;
        }
        match decide(value) {
            Ok((how, to)) => {
                *value = to;
                match how {
                    Replaced::Mapped => done.values_mapped += 1,
                    Replaced::Converted => done.values_converted += 1,
                }
            }
            Err(reason) => match undecided.as_deref_mut() {
                Some(undecided) => {
                    undecided
                        .entry(node.to_string())
                        .or_default()
                        .insert(key(value), value.clone());
                }
                None => return Err(format!("node {node}: {reason} (undecided)")),
            },
        }
    }
    Ok(())
}

/// Where a `Move` puts a value (or hangs a moved group's tile): a tile of
/// `nodegroup`, whose parent group is `parent_group`, chosen by `placement`
struct Destination<'a> {
    nodegroup: &'a str,
    single: bool,
    parent_group: Option<&'a str>,
    placement: Placement,
}

/// The context's tiles then the layer's, as one list for [`TilePositions`]:
/// the context first, so tiles the layer gains don't move any position
struct View<'a> {
    context: &'a [StaticTile],
    layer: &'a [StaticTile],
}

impl<'a> View<'a> {
    fn new(context: &'a [StaticTile], layer: &'a [StaticTile]) -> Self {
        View { context, layer }
    }

    fn index(&self) -> TilePositions {
        TilePositions::of(self.context.iter().chain(self.layer).map(Some))
    }

    fn get(&self, position: usize) -> &StaticTile {
        match position.checked_sub(self.context.len()) {
            Some(layer) => &self.layer[layer],
            None => &self.context[position],
        }
    }

    /// The tile with id `start` and the tiles above it, nearest first
    fn chain(&self, index: &TilePositions, start: Option<&str>) -> Vec<usize> {
        let mut out: Vec<usize> = Vec::new();
        let mut at = start.and_then(|id| index.with_id(id).first().copied());
        while let Some(position) = at.filter(|p| !out.contains(p)) {
            out.push(position);
            at = self
                .get(position)
                .parenttile_id
                .as_deref()
                .and_then(|id| index.with_id(id).first().copied());
        }
        out
    }

    /// Every tile of `nodegroup`, by position
    fn of_nodegroup(&self, nodegroup: &str) -> Vec<usize> {
        (0..self.context.len() + self.layer.len())
            .filter(|p| self.get(*p).nodegroup_id == nodegroup)
            .collect()
    }

    /// The nearest tile of `nodegroup` in `chain`
    fn nearest(&self, chain: &[usize], nodegroup: &str) -> Option<usize> {
        chain
            .iter()
            .copied()
            .find(|p| self.get(*p).nodegroup_id == nodegroup)
    }
}

/// An existing tile (by position in the [`View`]), or one to make under a
/// parent tile
enum Target {
    Existing(usize),
    Make(Option<String>),
}

/// The destination tile for a tile whose chain above it is `above`: the
/// tile of the destination's parent group in that chain is the parent; under
/// it, `ParentTile` takes the one destination tile (an error if several) or
/// makes one, and `NewTile` makes one (not in a single-valued group)
fn target(
    view: &View,
    index: &TilePositions,
    above: &[usize],
    tile: &str,
    to: &Destination,
) -> Result<Target, String> {
    // The parent: the tile of the parent group above this one, else the
    // resource's one tile of that group (moving across branches)
    let parent = match to.parent_group {
        None => None,
        Some(pg) => {
            let found = match view.nearest(above, pg) {
                Some(found) => found,
                None => match view.of_nodegroup(pg).as_slice() {
                    [one] => *one,
                    others => {
                        return Err(format!(
                            "tile {tile} has no tile of nodegroup {pg} above it, and the resource has {} of them: nodegroup {}'s tile has no one place to hang from",
                            others.len(),
                            to.nodegroup
                        ))
                    }
                },
            };
            view.get(found).tileid.clone()
        }
    };
    match to.placement {
        Placement::NewTile if to.single => Err(format!(
            "nodegroup {} is single-valued, so it has one tile under each parent: use ParentTile",
            to.nodegroup
        )),
        Placement::NewTile => Ok(Target::Make(parent)),
        Placement::ParentTile => {
            let there: Vec<usize> = index
                .under(parent.as_ref())
                .iter()
                .copied()
                .filter(|p| view.get(*p).nodegroup_id == to.nodegroup)
                .collect();
            match there.as_slice() {
                [] => Ok(Target::Make(parent)),
                [one] => Ok(Target::Existing(*one)),
                many => Err(format!(
                    "tile {tile}: nodegroup {} has {} tiles where one is needed; use NewTile, or Collapse first",
                    to.nodegroup,
                    many.len()
                )),
            }
        }
    }
}

/// Make a tile of the destination group under `parent`, numbered as every
/// writer numbers tiles ([`crate::new_tile_id`]), so a replay makes the same
/// one. `ParentTile` makes one per parent and reuses it (`made`). Its
/// position in `layer`.
fn make_tile(
    layer: &mut Vec<StaticTile>,
    context: &[StaticTile],
    resource: &str,
    to: &Destination,
    parent: Option<String>,
    made: &mut HashMap<Option<String>, usize>,
    done: &mut RuleReport,
) -> usize {
    if to.placement == Placement::ParentTile {
        if let Some(at) = made.get(&parent) {
            return *at;
        }
    }
    let siblings = layer
        .iter()
        .filter(|t| t.nodegroup_id == to.nodegroup)
        .count() as u32;
    let taken = |id: &str| {
        layer
            .iter()
            .chain(context)
            .any(|t| t.tileid.as_deref() == Some(id))
    };
    let id = crate::new_tile_id(
        resource,
        to.nodegroup,
        parent.as_deref(),
        to.single,
        siblings,
        taken,
    );
    let mut tile = StaticTile::new_empty(to.nodegroup.to_string());
    tile.tileid = Some(id);
    tile.resourceinstance_id = resource.to_string();
    tile.parenttile_id = parent.clone();
    layer.push(tile);
    done.tiles_created += 1;
    made.insert(parent, layer.len() - 1);
    layer.len() - 1
}

/// Set each fill on `tile`: a field already holding another value is an
/// error (a fill states a value, it doesn't choose between two)
fn apply_fill(tile: &mut StaticTile, fill: &[Fill], done: &mut RuleReport) -> Result<(), String> {
    for f in fill {
        let slot = tile.data.entry(f.node.clone()).or_insert(Value::Null);
        if slot.is_null() {
            *slot = f.value.clone();
            done.values_filled += 1;
        } else if *slot != f.value {
            return Err(format!(
                "tile {}: node {} holds {slot}, not the fill's {}",
                tile.tileid.as_deref().unwrap_or_default(),
                f.node,
                f.value
            ));
        }
    }
    Ok(())
}

/// What [`move_values`] moves: for each `(source, destination)` node in
/// `moves`, the values in tiles of `from`. Where the destination holds
/// another value, `conflict` decides (none: an error). Each tile written gets
/// `fill`.
struct Values<'a> {
    moves: &'a [(String, String)],
    from: &'a str,
    conflict: Option<MergeConflict>,
    fill: &'a [Fill],
}

/// [`TileRule::MoveValues`] and [`TileRule::Merge`]: each value leaves its
/// tile for the destination node in the destination's tile: the same tile if
/// that is of the source's group; moving up, into a group the old tile is
/// under, that tile. Never written into a context tile.
fn move_values(
    tiles: &mut Vec<StaticTile>,
    context: &[StaticTile],
    values: Values,
    to: Destination,
    done: &mut RuleReport,
) -> Result<(), String> {
    let Values {
        moves,
        from,
        conflict,
        fill,
    } = values;
    let index = View::new(context, tiles).index();
    let sources: Vec<usize> = (0..tiles.len())
        .filter(|i| tiles[*i].nodegroup_id == from)
        .collect();
    let mut made = HashMap::new();
    for i in sources {
        // The moved nodes leave the old tile, null or not
        let values: Vec<(String, Value)> = moves
            .iter()
            .filter_map(|(source, dest)| tiles[i].data.remove(source).map(|v| (dest.clone(), v)))
            .filter(|(_, v)| !v.is_null())
            .collect();
        if values.is_empty() {
            continue;
        }
        let tileid = tiles[i].tileid.clone().ok_or_else(|| {
            format!("a tile of nodegroup {from} has no id: a Move needs to know where it is")
        })?;
        let found = if from == to.nodegroup {
            Target::Existing(context.len() + i)
        } else {
            let view = View::new(context, tiles);
            let chain = view.chain(&index, Some(&tileid));
            match view.nearest(&chain[1..], to.nodegroup) {
                Some(above) => Target::Existing(above),
                None => target(&view, &index, &chain, &tileid, &to)?,
            }
        };
        let at = match found {
            Target::Existing(position) => position.checked_sub(context.len()).ok_or_else(|| {
                format!(
                    "tile {tileid}'s values would go into tile {}, which is in another layer: realign the layers the two are in together",
                    context[position].tileid.as_deref().unwrap_or_default()
                )
            })?,
            Target::Make(parent) => {
                let resource = tiles[i].resourceinstance_id.clone();
                make_tile(tiles, context, &resource, &to, parent, &mut made, done)
            }
        };
        let at_id = tiles[at].tileid.clone().unwrap_or_default();
        for (node, value) in values {
            let slot = tiles[at].data.entry(node.clone()).or_insert(Value::Null);
            if *slot == value {
                // Already there: nothing moves, nothing is lost
                continue;
            }
            if !slot.is_null() {
                match conflict {
                    None => {
                        return Err(format!(
                            "node {node}: two values would go into one tile of nodegroup {}; use NewTile, or Collapse first",
                            to.nodegroup
                        ))
                    }
                    Some(MergeConflict::Refuse) => {
                        return Err(format!(
                            "tile {at_id}: node {node} holds {slot}, and the merge would put {value} there; Merge is set to refuse"
                        ))
                    }
                    Some(MergeConflict::PreferInto) => {
                        done.values_dropped += 1;
                        continue;
                    }
                    Some(MergeConflict::PreferFrom) => done.values_dropped += 1,
                }
            }
            *slot = value;
            done.values_moved += 1;
        }
        apply_fill(&mut tiles[at], fill, done)?;
    }
    Ok(())
}

/// [`TileRule::Reparent`]: each tile of `nodegroup` hangs from a tile of the
/// destination group (none: the resource): one it is already under, else the
/// destination's tile. A context tile may be the parent; it isn't written.
/// Each of the group's tiles gets `fill`. The positions of the tiles whose
/// parent changed.
fn reparent(
    tiles: &mut Vec<StaticTile>,
    context: &[StaticTile],
    nodegroup: &str,
    to: Option<Destination>,
    fill: &[Fill],
    done: &mut RuleReport,
) -> Result<Vec<usize>, String> {
    let index = View::new(context, tiles).index();
    let mut made = HashMap::new();
    let mut moved = Vec::new();
    for i in 0..tiles.len() {
        if tiles[i].nodegroup_id != nodegroup {
            continue;
        }
        apply_fill(&mut tiles[i], fill, done)?;
        let parent = match &to {
            None => None,
            Some(to) => {
                let tileid = tiles[i].tileid.clone().ok_or_else(|| {
                    format!("a tile of nodegroup {nodegroup} has no id: a Move needs to know where it is")
                })?;
                let found = {
                    let view = View::new(context, tiles);
                    let above = view.chain(&index, tiles[i].parenttile_id.as_deref());
                    match view.nearest(&above, to.nodegroup) {
                        Some(position) => Target::Existing(position),
                        None => target(&view, &index, &above, &tileid, to)?,
                    }
                };
                match found {
                    Target::Existing(position) => {
                        View::new(context, tiles).get(position).tileid.clone()
                    }
                    Target::Make(parent) => {
                        let resource = tiles[i].resourceinstance_id.clone();
                        let at = make_tile(tiles, context, &resource, to, parent, &mut made, done);
                        tiles[at].tileid.clone()
                    }
                }
            }
        };
        if tiles[i].parenttile_id != parent {
            tiles[i].parenttile_id = parent;
            done.tiles_reparented += 1;
            moved.push(i);
        }
    }
    Ok(moved)
}

/// Renumber the `moved` tiles and every tile under them, as tree to tiles
/// numbers them ([`crate::json_conversion::assign_canonical_tile_ids`]): a
/// single-valued tile's id is keyed on its parent's, so one with a new parent
/// gets a new id, and so do the single-valued tiles under it. Multi-valued
/// tiles keep theirs. The renames, old id to new. An error if a renamed tile
/// has a tile under it in another layer, which would be left pointing at the
/// old id.
fn renumber(
    tiles: &mut [StaticTile],
    context: &[StaticTile],
    moved: &[usize],
    single_nodegroups: &[String],
) -> Result<BTreeMap<String, String>, String> {
    let Some(first) = moved.first() else {
        return Ok(BTreeMap::new());
    };
    let resource = tiles[*first].resourceinstance_id.clone();
    // The moved tiles and the layer's tiles under them
    let mut subtree: Vec<usize> = moved.to_vec();
    let mut i = 0;
    while i < subtree.len() {
        let id = tiles[subtree[i]].tileid.clone();
        for (position, tile) in tiles.iter().enumerate() {
            if id.is_some() && tile.parenttile_id == id && !subtree.contains(&position) {
                subtree.push(position);
            }
        }
        i += 1;
    }
    let mut renumbered: Vec<StaticTile> = subtree.iter().map(|p| tiles[*p].clone()).collect();
    let renames = crate::json_conversion::assign_canonical_tile_ids(
        &mut renumbered,
        |ng| single_nodegroups.iter().any(|s| s == ng),
        &resource,
        crate::json_conversion::MultiTileIds::Keep,
    );
    if let Some(stranded) = context.iter().find(|t| {
        t.parenttile_id
            .as_ref()
            .is_some_and(|p| renames.contains_key(p))
    }) {
        return Err(format!(
            "tile {} is renumbered by the move, and tile {} in another layer is under it: realign the layers the two are in together",
            stranded.parenttile_id.as_deref().unwrap_or_default(),
            stranded.tileid.as_deref().unwrap_or_default()
        ));
    }
    for (position, tile) in subtree.into_iter().zip(renumbered) {
        tiles[position] = tile;
    }
    Ok(renames)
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
