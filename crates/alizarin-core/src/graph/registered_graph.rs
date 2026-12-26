//! What the graph registry holds under a graph id: a plain graph, or a
//! layered one (a base and its overlays, [`LayeredGraph`]) registered under
//! the base's id.
//!
//! Reading a model (wrapping, converting, rendering, cards) goes through
//! [`GraphLookup`], which both kinds implement, so a layered registration
//! reads as its merged graph. What needs one concrete graph (export, schema,
//! mutation, pruning) takes [`RegisteredGraph::require_static`], which a
//! layered registration refuses; graph-level metadata (publication,
//! lifecycle, descriptor templates) is the base's ([`RegisteredGraph::base`]).

use std::collections::HashMap;
use std::sync::Arc;

use super::card_index::CardIndex;
use super::cards::{StaticCard, StaticCardsXNodesXWidgets, StaticFunctionsXGraphs};
use super::descriptors::StaticResourceDescriptors;
use super::graph_lookup::GraphLookup;
use super::layered_graph::LayeredGraph;
use super::nodes::{StaticEdge, StaticNode, StaticNodegroup};
use super::static_graph::StaticGraph;
use super::tile::StaticTile;
use super::translatable::StaticTranslatableString;

/// A registered graph: plain, or layered. Cheap to clone (an `Arc`).
#[derive(Clone)]
pub enum RegisteredGraph {
    Plain(Arc<StaticGraph>),
    Layered(Arc<LayeredGraph>),
}

impl From<Arc<StaticGraph>> for RegisteredGraph {
    fn from(graph: Arc<StaticGraph>) -> Self {
        RegisteredGraph::Plain(graph)
    }
}

impl From<StaticGraph> for RegisteredGraph {
    fn from(graph: StaticGraph) -> Self {
        RegisteredGraph::Plain(Arc::new(graph))
    }
}

impl From<LayeredGraph> for RegisteredGraph {
    fn from(graph: LayeredGraph) -> Self {
        RegisteredGraph::Layered(Arc::new(graph))
    }
}

impl RegisteredGraph {
    /// The plain graph; `None` for a layered one.
    pub fn as_static(&self) -> Option<&Arc<StaticGraph>> {
        match self {
            RegisteredGraph::Plain(graph) => Some(graph),
            RegisteredGraph::Layered(_) => None,
        }
    }

    /// The plain graph, or the error for doing `what` to a layered one:
    /// what only one concrete graph can do (export, schema, mutation).
    pub fn require_static(&self, what: &str) -> Result<&Arc<StaticGraph>, String> {
        self.as_static().ok_or_else(|| {
            format!(
                "Graph '{}' is registered in layers: {what} needs a single graph (one of \
                 its layers, registered alone)",
                self.graph_id()
            )
        })
    }

    /// Whether this is a layered registration.
    pub fn is_layered(&self) -> bool {
        matches!(self, RegisteredGraph::Layered(_))
    }

    /// The base layer, the graph itself if plain: where graph-level metadata
    /// (publication, lifecycle, descriptor templates, `isresource`) comes from.
    pub fn base(&self) -> &StaticGraph {
        match self {
            RegisteredGraph::Plain(graph) => graph,
            RegisteredGraph::Layered(graph) => graph.base(),
        }
    }

    /// [`Self::base`], shared.
    pub fn base_arc(&self) -> &Arc<StaticGraph> {
        match self {
            RegisteredGraph::Plain(graph) => graph,
            RegisteredGraph::Layered(graph) => graph.base_arc(),
        }
    }

    /// Whether `self` and `other` are the same registration (the same `Arc`).
    pub fn ptr_eq(&self, other: &RegisteredGraph) -> bool {
        match (self, other) {
            (RegisteredGraph::Plain(a), RegisteredGraph::Plain(b)) => Arc::ptr_eq(a, b),
            (RegisteredGraph::Layered(a), RegisteredGraph::Layered(b)) => Arc::ptr_eq(a, b),
            _ => false,
        }
    }

    fn lookup(&self) -> &dyn GraphLookup {
        match self {
            RegisteredGraph::Plain(graph) => graph.as_ref(),
            RegisteredGraph::Layered(graph) => graph.as_ref(),
        }
    }
}

impl std::fmt::Debug for RegisteredGraph {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            RegisteredGraph::Plain(_) => write!(f, "RegisteredGraph::Plain({})", self.graph_id()),
            RegisteredGraph::Layered(graph) => write!(
                f,
                "RegisteredGraph::Layered({}, {} layers)",
                self.graph_id(),
                graph.layer_count()
            ),
        }
    }
}

impl GraphLookup for RegisteredGraph {
    fn graph_id(&self) -> &str {
        self.lookup().graph_id()
    }

    fn display_name(&self) -> String {
        self.lookup().display_name()
    }

    fn get_model_class_name(&self) -> Option<String> {
        self.lookup().get_model_class_name()
    }

    fn name(&self) -> &StaticTranslatableString {
        self.lookup().name()
    }

    fn get_root(&self) -> &StaticNode {
        self.lookup().get_root()
    }

    fn root_node(&self) -> &StaticNode {
        self.lookup().root_node()
    }

    fn get_node_by_id(&self, id: &str) -> Option<&StaticNode> {
        self.lookup().get_node_by_id(id)
    }

    fn node_config_value(&self, node_id: &str) -> Option<&serde_json::Value> {
        self.lookup().node_config_value(node_id)
    }

    fn get_node_by_alias(&self, alias: &str) -> Option<&StaticNode> {
        self.lookup().get_node_by_alias(alias)
    }

    fn find_node_by_alias(&self, alias: &str) -> Option<&StaticNode> {
        self.lookup().find_node_by_alias(alias)
    }

    fn get_node_arc_by_alias(&self, alias: &str) -> Option<Arc<StaticNode>> {
        self.lookup().get_node_arc_by_alias(alias)
    }

    fn nodes_by_alias_arc(&self) -> Option<&HashMap<String, Arc<StaticNode>>> {
        self.lookup().nodes_by_alias_arc()
    }

    fn get_nodegroup_by_id(&self, nodegroup_id: &str) -> Option<&StaticNodegroup> {
        self.lookup().get_nodegroup_by_id(nodegroup_id)
    }

    fn get_nodes_in_nodegroup(&self, nodegroup_id: &str) -> Vec<&StaticNode> {
        self.lookup().get_nodes_in_nodegroup(nodegroup_id)
    }

    fn edges_map(&self) -> Option<&HashMap<String, Vec<String>>> {
        self.lookup().edges_map()
    }

    fn get_child_ids(&self, node_id: &str) -> Option<&Vec<String>> {
        self.lookup().get_child_ids(node_id)
    }

    fn get_children(&self, node_id: &str) -> Vec<&StaticNode> {
        self.lookup().get_children(node_id)
    }

    fn has_children(&self, node_id: &str) -> bool {
        self.lookup().has_children(node_id)
    }

    fn find_card_by_nodegroup(&self, nodegroup_id: &str) -> Option<&StaticCard> {
        self.lookup().find_card_by_nodegroup(nodegroup_id)
    }

    fn cards_slice(&self) -> &[StaticCard] {
        self.lookup().cards_slice()
    }

    fn card_index(&self) -> Option<&CardIndex> {
        self.lookup().card_index()
    }

    fn cards_x_nodes_x_widgets_slice(&self) -> &[StaticCardsXNodesXWidgets] {
        self.lookup().cards_x_nodes_x_widgets_slice()
    }

    fn nodes_slice(&self) -> &[StaticNode] {
        self.lookup().nodes_slice()
    }

    fn nodegroups_slice(&self) -> &[StaticNodegroup] {
        self.lookup().nodegroups_slice()
    }

    fn edges_slice(&self) -> &[StaticEdge] {
        self.lookup().edges_slice()
    }

    fn nodes_by_nodegroup(&self) -> Option<&HashMap<String, Vec<usize>>> {
        self.lookup().nodes_by_nodegroup()
    }

    fn functions_x_graphs(&self) -> Vec<&StaticFunctionsXGraphs> {
        self.lookup().functions_x_graphs()
    }

    fn build_descriptors(&self, tiles: &[StaticTile]) -> StaticResourceDescriptors {
        self.lookup().build_descriptors(tiles)
    }
}
