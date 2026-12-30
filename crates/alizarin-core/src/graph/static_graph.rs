//! StaticGraph and its lazy self-indexing.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::Arc;

use super::card_index::CardIndex;
use super::cards::{StaticCard, StaticCardsXNodesXWidgets, StaticFunctionsXGraphs};
use super::descriptors::{
    DescriptorConfig, DescriptorField, DescriptorTypeConfig, StaticResourceDescriptors,
    DESCRIPTOR_FUNCTION_ID,
};
use super::graph_lookup::GraphLookup;
use super::lifecycle::LifecycleIndex;
use super::nodes::{StaticEdge, StaticNode, StaticNodegroup};
use super::tile::StaticTile;
use super::translatable::StaticTranslatableString;

/// Wrapper for loading from JSON files with {graph: [...]} structure
#[derive(Debug, Deserialize)]
pub struct GraphWrapper {
    pub graph: Vec<StaticGraph>,
}

/// The main graph structure containing nodes, edges, and metadata
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct StaticGraph {
    pub graphid: String,
    pub name: StaticTranslatableString,
    #[serde(default)]
    pub author: Option<String>,
    #[serde(default)]
    pub subtitle: Option<StaticTranslatableString>,
    #[serde(default)]
    pub description: Option<StaticTranslatableString>,
    pub nodes: Vec<StaticNode>,
    #[serde(default)]
    pub nodegroups: Vec<StaticNodegroup>,
    #[serde(default)]
    pub edges: Vec<StaticEdge>,
    pub root: StaticNode,
    #[serde(default)]
    pub version: Option<String>,
    #[serde(default)]
    pub iconclass: Option<String>,
    #[serde(default)]
    pub color: Option<String>,
    #[serde(default)]
    pub isresource: Option<bool>,
    #[serde(default)]
    pub slug: Option<String>,
    #[serde(default)]
    pub is_editable: Option<bool>,
    /// Ontology IDs used by this graph. Accepts a single string or an array
    /// of strings on the wire; a single-element list is serialised as a plain
    /// string for round-trip compatibility with upstream Arches.
    #[serde(default, with = "super::serde_helpers::optional_string_or_vec")]
    pub ontology_id: Option<Vec<String>>,
    #[serde(default)]
    pub template_id: Option<String>,
    #[serde(default)]
    pub deploymentdate: Option<String>,
    #[serde(default)]
    pub deploymentfile: Option<String>,
    #[serde(default)]
    pub jsonldcontext: Option<String>,
    #[serde(default)]
    pub config: serde_json::Value,
    #[serde(default)]
    pub relatable_resource_model_ids: Vec<String>,
    #[serde(default)]
    pub publication: Option<serde_json::Value>,
    #[serde(default)]
    pub resource_2_resource_constraints: Option<Vec<serde_json::Value>>,

    // Arches-HER 2.0+ fields (backwards-compatible with older formats)
    /// Source identifier for import/export tracking
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_identifier_id: Option<String>,
    /// Whether graph is active
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub is_active: Option<bool>,
    /// Whether graph has unpublished changes
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub has_unpublished_changes: Option<bool>,
    /// Whether copy is immutable
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub is_copy_immutable: Option<bool>,
    /// Resource instance lifecycle configuration
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resource_instance_lifecycle: Option<serde_json::Value>,
    /// Spatial views configuration
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spatial_views: Option<serde_json::Value>,
    /// Group permissions
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group_permissions: Option<serde_json::Value>,
    /// User permissions
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub user_permissions: Option<serde_json::Value>,

    // UI-specific fields
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cards: Option<Vec<StaticCard>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cards_x_nodes_x_widgets: Option<Vec<StaticCardsXNodesXWidgets>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub functions_x_graphs: Option<Vec<StaticFunctionsXGraphs>>,

    /// Internal lookup tables. Built lazily on first use, never serialized.
    #[serde(skip)]
    indices: std::sync::OnceLock<Indices>,

    /// `resource_instance_lifecycle` compiled on first use. Kept apart from
    /// `indices` so a malformed lifecycle only fails lifecycle calls.
    #[serde(skip)]
    lifecycle_index: std::sync::OnceLock<Result<LifecycleIndex, String>>,
}

#[derive(Clone, Debug, Default)]
struct Indices {
    node_by_id: HashMap<String, usize>,
    node_by_alias: HashMap<String, usize>,
    edges_map: HashMap<String, Vec<String>>,
    nodes_by_nodegroup: HashMap<String, Vec<usize>>,
    nodegroup_by_id: HashMap<String, usize>,
    nodes_by_alias_arc: HashMap<String, Arc<StaticNode>>,
    card_index: Option<super::card_index::CardIndex>,
    node_config_values: HashMap<String, serde_json::Value>,
}

/// Each node's non-empty `config` as one `serde_json::Value`, by node id: built
/// once with a graph's indices, so a handler can be lent a node's config per
/// value (extension marker resolution) without building it per value.
pub(crate) fn node_config_values(nodes: &[StaticNode]) -> HashMap<String, serde_json::Value> {
    nodes
        .iter()
        .filter(|n| !n.config.is_empty())
        .map(|n| {
            let config = n.config.iter().map(|(k, v)| (k.clone(), v.clone()));
            (
                n.nodeid.clone(),
                serde_json::Value::Object(config.collect()),
            )
        })
        .collect()
}

/// A model's class name: its `slug`, else its `name` (else `Unnamed`), in
/// studly case. Split at whitespace, `-` and `_`, each word's first letter
/// upper-cased and the rest kept: `heritage_asset` and `Heritage asset` give
/// `HeritageAsset`, `iPhone app` `IPhoneApp`. The one rule for every
/// binding's WKRM and for a related resource entry's `type`.
pub fn model_class_name(slug: Option<&str>, name: &str) -> String {
    let source = match slug.filter(|s| !s.is_empty()) {
        Some(slug) => slug,
        None if !name.is_empty() => name,
        None => "Unnamed",
    };
    source
        .split(|c: char| c.is_whitespace() || c == '-' || c == '_')
        .filter(|word| !word.is_empty())
        .map(|word| {
            let mut chars = word.chars();
            chars
                .next()
                .map(|first| first.to_uppercase().chain(chars).collect::<String>())
                .unwrap_or_default()
        })
        .collect()
}

impl StaticGraph {
    /// This version of the model: its publication's id, which a resource
    /// written against it carries as `graph_publication_id`
    pub fn publication_id(&self) -> Option<String> {
        self.publication
            .as_ref()?
            .get("publicationid")?
            .as_str()
            .map(str::to_string)
    }

    /// Load a graph from a JSON string
    /// Handles both direct graph objects and wrapped format: {"graph": [...]}
    pub fn from_json_string(json_str: &str) -> Result<StaticGraph, String> {
        // Try parsing as a direct StaticGraph first
        let direct_error = match serde_json::from_str::<StaticGraph>(json_str) {
            Ok(mut graph) => {
                graph.build_indices();
                return Ok(graph);
            }
            Err(e) => e,
        };

        // Fall back to wrapped format {graph: [...]}; if that fails too, the
        // direct parse's error is the one that says what's wrong with a graph.
        let wrapper: GraphWrapper = serde_json::from_str(json_str)
            .map_err(|_| format!("Failed to parse graph JSON: {direct_error}"))?;
        let mut graph = wrapper
            .graph
            .into_iter()
            .next()
            .ok_or_else(|| "No graphs found in JSON".to_string())?;
        graph.build_indices();
        Ok(graph)
    }

    fn indices(&self) -> &Indices {
        self.indices.get_or_init(|| self.compute_indices())
    }

    pub fn build_indices(&mut self) {
        self.invalidate_indices();
    }

    fn compute_indices(&self) -> Indices {
        let mut node_by_id = HashMap::new();
        let mut node_by_alias = HashMap::new();
        let mut nodes_by_nodegroup: HashMap<String, Vec<usize>> = HashMap::new();

        for (idx, node) in self.nodes.iter().enumerate() {
            node_by_id.insert(node.nodeid.clone(), idx);
            if let Some(ref alias) = node.alias {
                if !alias.is_empty() {
                    node_by_alias.insert(alias.clone(), idx);
                }
            }
            if let Some(ref ng_id) = node.nodegroup_id {
                if !ng_id.is_empty() {
                    nodes_by_nodegroup
                        .entry(ng_id.clone())
                        .or_default()
                        .push(idx);
                }
            }
        }

        let mut edges_map: HashMap<String, Vec<String>> = HashMap::new();
        for edge in &self.edges {
            edges_map
                .entry(edge.domainnode_id.clone())
                .or_default()
                .push(edge.rangenode_id.clone());
        }

        let mut nodegroup_by_id = HashMap::new();
        for (idx, ng) in self.nodegroups.iter().enumerate() {
            nodegroup_by_id.insert(ng.nodegroupid.clone(), idx);
        }

        let nodes_by_alias_arc: HashMap<String, Arc<StaticNode>> = self
            .nodes
            .iter()
            .filter_map(|n| {
                n.alias
                    .as_ref()
                    .filter(|a| !a.is_empty())
                    .map(|a| (a.clone(), Arc::new(n.clone())))
            })
            .collect();

        let card_index = self.cards.is_some().then(|| {
            super::card_index::build_card_index(
                self.cards_slice(),
                self.cards_x_nodes_x_widgets_slice(),
                &self.nodegroups,
                &self.nodes,
                crate::graph_mutator::get_widget_name_by_id,
            )
        });

        Indices {
            node_by_id,
            node_by_alias,
            edges_map,
            nodes_by_nodegroup,
            nodegroup_by_id,
            nodes_by_alias_arc,
            card_index,
            node_config_values: node_config_values(&self.nodes),
        }
    }

    /// A node's `config` as one `serde_json::Value` (none if empty), from the
    /// graph's indices
    pub fn node_config_value(&self, node_id: &str) -> Option<&serde_json::Value> {
        self.indices().node_config_values.get(node_id)
    }

    pub fn invalidate_indices(&mut self) {
        self.indices = std::sync::OnceLock::new();
        self.lifecycle_index = std::sync::OnceLock::new();
    }

    /// This graph's lifecycle, compiled once. A graph without one gets the
    /// synthetic Perpetual; a malformed one is an error here, not at load.
    pub fn lifecycle(&self) -> Result<&LifecycleIndex, String> {
        self.lifecycle_index
            .get_or_init(|| LifecycleIndex::from_value(self.resource_instance_lifecycle.as_ref()))
            .as_ref()
            .map_err(Clone::clone)
    }

    /// Get the root node
    pub fn get_root(&self) -> &StaticNode {
        &self.root
    }

    /// Whether the graph can be registered: every node but the root has an
    /// alias, as Arches gives every node it saves. A tree is keyed by alias,
    /// so an unaliased node's data would be dropped without a word; the
    /// root's alias keys nothing and Arches exports often leave it null.
    pub fn check_aliases(&self) -> Result<(), String> {
        let unaliased: Vec<String> = self
            .nodes
            .iter()
            .filter(|node| node.nodeid != self.root.nodeid)
            .filter(|node| node.alias.as_deref().is_none_or(str::is_empty))
            .map(|node| format!("'{}' ({})", node.name, node.nodeid))
            .collect();
        if unaliased.is_empty() {
            return Ok(());
        }
        Err(format!(
            "Graph '{}' has {} node(s) with no alias, which Arches gives every node it saves: {}",
            self.graphid,
            unaliased.len(),
            unaliased.join(", ")
        ))
    }

    /// Get node by index
    pub fn get_node_by_index(&self, idx: usize) -> Option<&StaticNode> {
        self.nodes.get(idx)
    }

    pub fn get_node_by_id(&self, id: &str) -> Option<&StaticNode> {
        self.indices()
            .node_by_id
            .get(id)
            .and_then(|&idx| self.nodes.get(idx))
    }

    pub fn get_node_by_alias(&self, alias: &str) -> Option<&StaticNode> {
        self.indices()
            .node_by_alias
            .get(alias)
            .and_then(|&idx| self.nodes.get(idx))
    }

    /// Get display name
    pub fn display_name(&self) -> String {
        self.name.to_string_default()
    }

    /// Get subtitle
    pub fn display_subtitle(&self) -> String {
        self.subtitle
            .as_ref()
            .map(|s| s.to_string_default())
            .unwrap_or_default()
    }

    /// Get author
    pub fn display_author(&self) -> String {
        self.author.clone().unwrap_or_default()
    }

    /// Get nodes slice
    pub fn nodes_slice(&self) -> &[StaticNode] {
        &self.nodes
    }

    /// Get nodegroups slice
    pub fn nodegroups_slice(&self) -> &[StaticNodegroup] {
        &self.nodegroups
    }

    /// Get edges slice
    pub fn edges_slice(&self) -> &[StaticEdge] {
        &self.edges
    }

    /// Get root node
    pub fn root_node(&self) -> &StaticNode {
        &self.root
    }

    /// Get graph ID
    pub fn graph_id(&self) -> &str {
        &self.graphid
    }

    /// This graph's model class name ([`model_class_name`] of its slug and
    /// default-language name): the ORM's class for its resources, and a
    /// related resource entry's `type`.
    pub fn get_model_class_name(&self) -> Option<String> {
        Some(model_class_name(
            self.slug.as_deref(),
            &self.name.to_string_default(),
        ))
    }

    pub fn edges_map(&self) -> Option<&HashMap<String, Vec<String>>> {
        Some(&self.indices().edges_map)
    }

    pub fn get_child_ids(&self, node_id: &str) -> Option<&Vec<String>> {
        self.indices().edges_map.get(node_id)
    }

    /// The child nodes of `node_id` (resolved through the lazy node index).
    pub fn get_children(&self, node_id: &str) -> Vec<&StaticNode> {
        self.get_child_ids(node_id)
            .map(|ids| {
                ids.iter()
                    .filter_map(|id| self.get_node_by_id(id))
                    .collect()
            })
            .unwrap_or_default()
    }

    /// Whether `node_id` has any child nodes.
    pub fn has_children(&self, node_id: &str) -> bool {
        self.get_child_ids(node_id)
            .is_some_and(|ids| !ids.is_empty())
    }

    pub fn nodes_by_nodegroup(&self) -> Option<&HashMap<String, Vec<usize>>> {
        Some(&self.indices().nodes_by_nodegroup)
    }

    pub fn get_nodes_in_nodegroup(&self, nodegroup_id: &str) -> Vec<&StaticNode> {
        self.indices()
            .nodes_by_nodegroup
            .get(nodegroup_id)
            .map(|indices| {
                indices
                    .iter()
                    .filter_map(|&idx| self.nodes.get(idx))
                    .collect()
            })
            .unwrap_or_default()
    }

    pub fn get_nodegroup_by_id(&self, nodegroup_id: &str) -> Option<&StaticNodegroup> {
        self.indices()
            .nodegroup_by_id
            .get(nodegroup_id)
            .and_then(|&idx| self.nodegroups.get(idx))
    }

    pub fn nodes_by_alias_arc(&self) -> Option<&HashMap<String, Arc<StaticNode>>> {
        Some(&self.indices().nodes_by_alias_arc)
    }

    pub fn get_node_arc_by_alias(&self, alias: &str) -> Option<Arc<StaticNode>> {
        self.indices().nodes_by_alias_arc.get(alias).cloned()
    }

    // =========================================================================
    // Mutation Methods (for GraphMutator)
    // =========================================================================

    /// Create a deep clone of the graph with fresh indices
    pub fn deep_clone(&self) -> Self {
        let mut cloned = self.clone();
        cloned.build_indices();
        cloned
    }

    /// Push a new node to the graph
    ///
    /// Note: You must call `build_indices()` after all mutations to rebuild lookup tables.
    pub fn push_node(&mut self, node: StaticNode) {
        self.nodes.push(node);
        self.invalidate_indices();
    }

    /// Push a new edge to the graph
    pub fn push_edge(&mut self, edge: StaticEdge) {
        self.edges.push(edge);
        self.invalidate_indices();
    }

    /// Push a new nodegroup to the graph
    pub fn push_nodegroup(&mut self, nodegroup: StaticNodegroup) {
        self.nodegroups.push(nodegroup);
        self.invalidate_indices();
    }

    /// Push a new card to the graph
    pub fn push_card(&mut self, card: StaticCard) {
        if self.cards.is_none() {
            self.cards = Some(Vec::new());
        }
        if let Some(ref mut cards) = self.cards {
            cards.push(card);
        }
    }

    /// Push a new cards_x_nodes_x_widgets entry
    pub fn push_card_x_node_x_widget(&mut self, cxnxw: StaticCardsXNodesXWidgets) {
        if self.cards_x_nodes_x_widgets.is_none() {
            self.cards_x_nodes_x_widgets = Some(Vec::new());
        }
        if let Some(ref mut cxnxw_list) = self.cards_x_nodes_x_widgets {
            cxnxw_list.push(cxnxw);
        }
    }

    /// Get cards slice (for mutation checks)
    pub fn cards_slice(&self) -> &[StaticCard] {
        self.cards.as_deref().unwrap_or(&[])
    }

    pub fn card_index(&self) -> Option<&super::card_index::CardIndex> {
        self.indices().card_index.as_ref()
    }

    /// Get cards_x_nodes_x_widgets slice
    pub fn cards_x_nodes_x_widgets_slice(&self) -> &[StaticCardsXNodesXWidgets] {
        self.cards_x_nodes_x_widgets.as_deref().unwrap_or(&[])
    }

    /// Find a card by nodegroup_id
    pub fn find_card_by_nodegroup(&self, nodegroup_id: &str) -> Option<&StaticCard> {
        self.cards
            .as_ref()?
            .iter()
            .find(|c| c.nodegroup_id == nodegroup_id)
    }

    /// Find a node by alias (without requiring indices to be built)
    pub fn find_node_by_alias(&self, alias: &str) -> Option<&StaticNode> {
        // Try indexed lookup first
        if let Some(node) = self.get_node_by_alias(alias) {
            return Some(node);
        }
        // Fall back to linear search
        self.nodes
            .iter()
            .find(|n| n.alias.as_deref() == Some(alias))
    }

    /// Get a simplified schema view of the graph showing node aliases and structure.
    ///
    /// Returns a nested structure representing the tree with:
    /// - Keys are node aliases (or nodeid if no alias)
    /// - Values contain 'datatype', 'nodeid', optionally 'required', and 'children'
    ///
    /// Useful for understanding what keys are available in tree output.
    pub fn get_schema(&self) -> serde_json::Value {
        // Build a map from nodeid to node for quick lookup
        let node_map: HashMap<&str, &StaticNode> =
            self.nodes.iter().map(|n| (n.nodeid.as_str(), n)).collect();

        // Build parent -> children map based on edges
        let mut children_map: HashMap<&str, Vec<&str>> = HashMap::new();
        for edge in &self.edges {
            children_map
                .entry(edge.domainnode_id.as_str())
                .or_default()
                .push(&edge.rangenode_id);
        }

        // Recursive function to build node schema
        fn build_node_schema(
            nodeid: &str,
            node_map: &HashMap<&str, &StaticNode>,
            children_map: &HashMap<&str, Vec<&str>>,
        ) -> serde_json::Value {
            let node = match node_map.get(nodeid) {
                Some(n) => n,
                None => return serde_json::json!({}),
            };

            let mut schema = serde_json::json!({
                "datatype": node.datatype,
                "nodeid": node.nodeid,
            });

            if node.isrequired {
                schema["required"] = serde_json::json!(true);
            }

            // Add children recursively
            if let Some(child_ids) = children_map.get(nodeid) {
                let mut children = serde_json::Map::new();
                for child_id in child_ids {
                    if let Some(child_node) = node_map.get(child_id) {
                        let key = child_node.alias.as_deref().unwrap_or(&child_node.nodeid);
                        children.insert(
                            key.to_string(),
                            build_node_schema(child_id, node_map, children_map),
                        );
                    }
                }
                if !children.is_empty() {
                    schema["children"] = serde_json::Value::Object(children);
                }
            }

            schema
        }

        // Start from root node and build tree
        let root_id = &self.root.nodeid;
        let mut root_schema = serde_json::Map::new();

        if let Some(child_ids) = children_map.get(root_id.as_str()) {
            for child_id in child_ids {
                if let Some(child_node) = node_map.get(child_id) {
                    let key = child_node.alias.as_deref().unwrap_or(&child_node.nodeid);
                    root_schema.insert(
                        key.to_string(),
                        build_node_schema(child_id, &node_map, &children_map),
                    );
                }
            }
        }

        serde_json::Value::Object(root_schema)
    }

    /// Set a descriptor template for a given descriptor type (e.g. "slug", "name").
    ///
    /// The `nodegroup_id` is inferred from the `<Node Name>` placeholders in the
    /// template by looking up nodes in the graph. All placeholder nodes must belong
    /// to exactly one nodegroup — returns an error otherwise.
    ///
    /// Creates or updates the descriptor function entry in `functions_x_graphs`.
    pub fn set_descriptor_template(
        &mut self,
        descriptor_type: &str,
        string_template: &str,
    ) -> Result<(), String> {
        use crate::graph::descriptors::DESCRIPTOR_FUNCTION_ID;
        use crate::graph::StaticFunctionsXGraphs;

        let fxg = self.functions_x_graphs.get_or_insert_with(Vec::new);

        // Find existing descriptor function entry:
        // 1. Non-default function with empty/null config (just added via add_function,
        //    intended to replace the default descriptor — e.g. multicard descriptor)
        // 2. Non-default function that already has descriptor_types config
        // 3. Exact match on the default descriptor function ID
        let idx = fxg
            .iter()
            .position(|f| {
                f.function_id != DESCRIPTOR_FUNCTION_ID
                    && (f.config.is_null() || f.config == serde_json::json!({}))
            })
            .or_else(|| {
                fxg.iter().position(|f| {
                    f.function_id != DESCRIPTOR_FUNCTION_ID
                        && f.config
                            .as_object()
                            .is_some_and(|c| c.contains_key("descriptor_types"))
                })
            })
            .or_else(|| {
                fxg.iter()
                    .position(|f| f.function_id == DESCRIPTOR_FUNCTION_ID)
            });

        let is_default_function = idx
            .map(|i| fxg[i].function_id == DESCRIPTOR_FUNCTION_ID)
            .unwrap_or(true); // will create default if no match

        // Non-default functions (e.g. multicard descriptor) resolve templates
        // at runtime using node aliases — alizarin stores the template verbatim
        // with empty nodegroup_id. Default function requires name-based resolution
        // to a single nodegroup at build time.
        let entry = if is_default_function {
            let placeholders = Self::extract_placeholders(string_template);
            if placeholders.is_empty() {
                return Err(format!(
                    "Template '{}' has no <Node Name> placeholders",
                    string_template
                ));
            }

            // In template order, so a slug spanning nodegroups records its
            // first placeholder's, the same on every run.
            let mut nodegroup_ids: Vec<String> = Vec::new();
            for placeholder in &placeholders {
                let node_name = placeholder.trim_start_matches('<').trim_end_matches('>');
                let node = self
                    .nodes
                    .iter()
                    .find(|n| n.name == node_name)
                    .ok_or_else(|| {
                        format!("Node '{}' from template not found in graph", node_name)
                    })?;
                let ng_id = node
                    .nodegroup_id
                    .as_ref()
                    .ok_or_else(|| format!("Node '{}' has no nodegroup_id", node_name))?;
                if !nodegroup_ids.contains(ng_id) {
                    nodegroup_ids.push(ng_id.clone());
                }
            }

            if nodegroup_ids.len() != 1 && descriptor_type != "slug" {
                return Err(format!(
                    "Template placeholders span {} nodegroups ({:?}), expected exactly 1",
                    nodegroup_ids.len(),
                    nodegroup_ids
                ));
            }

            // Non-empty: each placeholder added its nodegroup or returned.
            let nodegroup_id = nodegroup_ids.swap_remove(0);
            serde_json::json!({
                "nodegroup_id": nodegroup_id,
                "string_template": string_template,
            })
        } else {
            // Non-default: store template as-is with empty nodegroup_id.
            // The function resolves aliases at runtime.
            serde_json::json!({
                "nodegroup_id": "",
                "string_template": string_template,
            })
        };

        let existing = idx.map(|i| &mut fxg[i]);

        if let Some(func) = existing {
            let needs_seed = !func.config.is_object()
                || !func
                    .config
                    .as_object()
                    .is_some_and(|c| c.contains_key("descriptor_types"));
            if needs_seed && !is_default_function {
                // Seed all descriptor types with empty defaults for non-default functions
                func.config = serde_json::json!({
                    "descriptor_types": {
                        "name": {"nodegroup_id": "", "string_template": ""},
                        "description": {"nodegroup_id": "", "string_template": ""},
                        "map_popup": {"nodegroup_id": "", "string_template": ""},
                    }
                });
            } else if !func.config.is_object() {
                func.config = serde_json::json!({"descriptor_types": {}});
            }
            let config = func.config.as_object_mut().unwrap();
            let dt = config
                .entry("descriptor_types")
                .or_insert_with(|| serde_json::json!({}));
            if let Some(dt_obj) = dt.as_object_mut() {
                dt_obj.insert(descriptor_type.to_string(), entry);
            }
        } else {
            let mut dt_map = serde_json::Map::new();
            dt_map.insert(descriptor_type.to_string(), entry);
            fxg.push(StaticFunctionsXGraphs {
                config: serde_json::json!({ "descriptor_types": dt_map }),
                function_id: DESCRIPTOR_FUNCTION_ID.to_string(),
                graph_id: self.graphid.clone(),
                id: crate::graph_mutator::generate_uuid_v5(
                    ("function", Some(&self.graphid)),
                    DESCRIPTOR_FUNCTION_ID,
                ),
            });
        }

        Ok(())
    }
}

// ---------------------------------------------------------------------------
// Descriptor building.
//
// A resource's descriptors (name/description/map_popup/slug) are the descriptor
// template rendered against its tiles. This needs only a name->node lookup (a
// linear scan) and the graph's descriptor config, neither of which needs a
// precomputed index, so it runs on `&StaticGraph` directly, allocating nothing.
// ---------------------------------------------------------------------------
impl StaticGraph {
    /// Build resource descriptors (name/description/map_popup/slug) from
    /// tiles, in the process's descriptor languages.
    pub fn build_descriptors(&self, tiles: &[StaticTile]) -> StaticResourceDescriptors {
        let languages = crate::type_coercion::get_descriptor_languages();
        self.build_descriptors_with_context(tiles, &mut Vec::new(), None, None, &languages)
    }

    /// Build descriptors, collecting diagnostic warnings for silent-failure cases.
    pub fn build_descriptors_with_diagnostics(
        &self,
        tiles: &[StaticTile],
        warnings: &mut Vec<String>,
        resources: Option<&dyn crate::value_cache::ResourceLookup>,
        languages: &[String],
    ) -> StaticResourceDescriptors {
        self.build_descriptors_with_context(tiles, warnings, resources, None, languages)
    }

    /// Build descriptors with full context (diagnostics, the resource store
    /// related resources' names come from, extension registry), name,
    /// description and map popup in each of `languages`
    /// ("en" if none). Warnings are the first language's. The slug is one
    /// for every language, rendered as "en", so a resource's id never depends
    /// on the languages computed.
    pub fn build_descriptors_with_context(
        &self,
        tiles: &[StaticTile],
        warnings: &mut Vec<String>,
        resources: Option<&dyn crate::value_cache::ResourceLookup>,
        extension_registry: Option<&crate::extension_type_registry::ExtensionTypeRegistry>,
        languages: &[String],
    ) -> StaticResourceDescriptors {
        let (config, primary) = match self.get_descriptor_config_with_diagnostics(warnings) {
            Some(c) => c,
            None => {
                return StaticResourceDescriptors::default();
            }
        };

        let default_language = [crate::type_coercion::DEFAULT_LANGUAGE.to_string()];
        let languages = if languages.is_empty() {
            &default_language[..]
        } else {
            languages
        };
        let rdm = crate::registry::get_global_rdm_cache_arc();
        let render_in = |language| DescriptorRender {
            language,
            resources,
            extension_registry,
            rdm: rdm.clone(),
        };

        let mut descriptors = StaticResourceDescriptors::default();
        for (descriptor_type, type_config) in &config.descriptor_types {
            if descriptor_type == "slug" {
                let render = render_in(crate::type_coercion::DEFAULT_LANGUAGE);
                if let Some(template) = self.render_descriptor(
                    descriptor_type,
                    type_config,
                    primary,
                    tiles,
                    &render,
                    warnings,
                ) {
                    descriptors.slug = Some(if template.contains('<') {
                        template
                    } else {
                        crate::graph_mutator::slugify(&template).replace('_', "-")
                    });
                }
                continue;
            }
            let Some(field) = DescriptorField::from_type(descriptor_type) else {
                continue;
            };
            for (i, language) in languages.iter().enumerate() {
                let mut later_warnings = Vec::new();
                let warnings = if i == 0 {
                    &mut *warnings
                } else {
                    &mut later_warnings
                };
                let render = render_in(language);
                if let Some(template) = self.render_descriptor(
                    descriptor_type,
                    type_config,
                    primary,
                    tiles,
                    &render,
                    warnings,
                ) {
                    descriptors.set(field, language, Some(template));
                }
            }
        }

        descriptors
    }

    /// One descriptor's template rendered against tiles in `render`'s
    /// language; `None` for a primary template with no placeholders.
    fn render_descriptor(
        &self,
        descriptor_type: &str,
        type_config: &DescriptorTypeConfig,
        primary: bool,
        tiles: &[StaticTile],
        render: &DescriptorRender,
        warnings: &mut Vec<String>,
    ) -> Option<String> {
        let mut template = type_config.string_template.clone();
        // Arches' primary descriptors (not the slug, alizarin's own, which
        // can make resource ids: "Undefined" would give many the same
        // one). A multicard function has no "Undefined": a blank result,
        // or an empty template, is "", as the export shows
        let arches_rule = primary && descriptor_type != "slug";

        let placeholders = Self::extract_placeholders(&template);
        if placeholders.is_empty() && primary {
            warnings.push(format!(
                "Descriptor '{}': No placeholders found in template '{}'",
                descriptor_type, template
            ));
            return None;
        }

        if arches_rule {
            template =
                self.primary_descriptor(descriptor_type, type_config, tiles, render, warnings);
        }

        for placeholder in placeholders.iter().filter(|_| !arches_rule) {
            let node_name = placeholder.trim_start_matches('<').trim_end_matches('>');

            if !primary {
                // Another descriptors function (a multicard one): the
                // placeholder is a node's alias, in any nodegroup; its
                // value is from the nodegroup's first tile by sortorder,
                // "" with none. Failing an alias, a name (alizarin's old
                // rule); neither keeps its placeholder.
                match self.alias_descriptor_value(node_name, tiles, render) {
                    Some(value) => template = template.replace(placeholder, &value),
                    None => warnings.push(format!(
                        "Descriptor '{}': No node aliased '{}' in graph",
                        descriptor_type, node_name
                    )),
                }
                continue;
            }

            // The slug, alizarin's own: a node of that name anywhere in
            // the graph, valued from the first of its nodegroup's tiles
            // (in descriptor order, not as they came) that has one
            if let Some(node) = self.find_node_by_name(node_name) {
                let node_ng = match node.nodegroup_id.as_ref() {
                    Some(ng) => ng,
                    None => {
                        warnings.push(format!(
                            "Descriptor '{}': Node '{}' has no nodegroup_id",
                            descriptor_type, node_name
                        ));
                        continue;
                    }
                };
                let mut node_tiles: Vec<&StaticTile> = tiles
                    .iter()
                    .filter(|t| &t.nodegroup_id == node_ng)
                    .collect();
                node_tiles.sort_by(|a, b| descriptor_tile_order(a, b));
                if let Some(value) = Self::extract_display_value_from_tiles(
                    &node_tiles,
                    node,
                    render.resources,
                    render.extension_registry,
                ) {
                    template = template.replace(placeholder, &value);
                } else {
                    let available_keys: Vec<_> =
                        node_tiles.iter().flat_map(|t| t.data.keys()).collect();
                    warnings.push(format!(
                        "Descriptor '{}': No value found for node '{}' (nodeid '{}') in tiles. Available data keys: {:?}",
                        descriptor_type, node_name, node.nodeid, available_keys
                    ));
                }
            } else {
                warnings.push(format!(
                    "Descriptor '{}': Node '{}' not found in graph",
                    descriptor_type, node_name
                ));
            }
        }

        // As Arches' primary descriptors function writes them: a blank
        // result is "Undefined". (Its "no tile gives \"\"" applies only on
        // a tile's deletion; exports keep the placeholder, B-14.)
        if arches_rule && template.trim().is_empty() {
            template = "Undefined".to_string();
        }
        Some(template)
    }

    /// The descriptor function's config, and whether it is Arches' primary
    /// descriptors function (else another with `descriptor_types`, such as a
    /// multicard one, whose templates name nodes by alias)
    fn get_descriptor_config_with_diagnostics(
        &self,
        warnings: &mut Vec<String>,
    ) -> Option<(DescriptorConfig, bool)> {
        let functions_x_graphs = match self.functions_x_graphs.as_ref() {
            Some(fxg) => fxg,
            None => {
                warnings.push("Graph has no functions_x_graphs array".to_string());
                return None;
            }
        };

        let descriptor_func = functions_x_graphs
            .iter()
            .find(|f| f.function_id == DESCRIPTOR_FUNCTION_ID)
            .or_else(|| {
                functions_x_graphs.iter().find(|f| {
                    f.config
                        .as_object()
                        .is_some_and(|c| c.contains_key("descriptor_types"))
                })
            });

        if let Some(func) = descriptor_func {
            match serde_json::from_value::<DescriptorConfig>(func.config.clone()) {
                Ok(config) => return Some((config, func.function_id == DESCRIPTOR_FUNCTION_ID)),
                Err(e) => {
                    warnings.push(format!(
                        "Failed to parse descriptor config: {}. Raw config: {}",
                        e,
                        serde_json::to_string(&func.config).unwrap_or_default()
                    ));
                    return None;
                }
            }
        }

        warnings.push(format!(
            "No descriptor function found in functions_x_graphs (looking for function_id {} or descriptor_types config). Available function_ids: {:?}",
            DESCRIPTOR_FUNCTION_ID,
            functions_x_graphs.iter().map(|f| &f.function_id).collect::<Vec<_>>()
        ));
        None
    }

    /// Extract placeholders like `<Node Name>` from a descriptor template.
    pub fn extract_placeholders(template: &str) -> Vec<String> {
        let mut placeholders = Vec::new();
        let mut in_placeholder = false;
        let mut current = String::new();

        for ch in template.chars() {
            if ch == '<' {
                in_placeholder = true;
                current.clear();
                current.push(ch);
            } else if ch == '>' && in_placeholder {
                current.push(ch);
                placeholders.push(current.clone());
                in_placeholder = false;
                current.clear();
            } else if in_placeholder {
                current.push(ch);
            }
        }

        placeholders
    }

    /// Find a node by NAME (linear scan over all nodes, since placeholders
    /// match on node name and there is no name index).
    fn find_node_by_name(&self, name: &str) -> Option<&StaticNode> {
        self.nodes.iter().find(|node| node.name == name)
    }

    /// A multicard descriptor's value for the node aliased `alias`: its
    /// display value in its nodegroup's first tile by sortorder (unordered
    /// last, ties by tile id: [`descriptor_tile_order`]), "" if the
    /// nodegroup has no tile or the tile no value. With no node of that
    /// alias, a node of that name (as alizarin matched every function's
    /// placeholders before; Arches would leave it as written). `None` if
    /// neither.
    fn alias_descriptor_value(
        &self,
        alias: &str,
        tiles: &[StaticTile],
        render: &DescriptorRender,
    ) -> Option<String> {
        let node = self
            .nodes
            .iter()
            .find(|node| node.alias.as_deref() == Some(alias))
            .or_else(|| self.find_node_by_name(alias))?;
        let first = node
            .nodegroup_id
            .as_deref()
            .and_then(|nodegroup| first_tile_by_sortorder(tiles, nodegroup));
        Some(
            first
                .map(|tile| render.display_value(node, tile))
                .unwrap_or_default(),
        )
    }

    /// One descriptor as Arches' primary descriptors function writes it: the
    /// template's `<Node Name>` for each node of the configured nodegroup is
    /// that node's display value in the nodegroup's first tile by sortorder
    /// (unordered last, ties by tile id: [`descriptor_tile_order`]). A node
    /// the tile has no key for, or one in another nodegroup, keeps its
    /// placeholder, as does every node when the nodegroup has no tile
    /// (Arches' "" for that is only on a tile's deletion; exports keep the
    /// placeholder, B-14). The caller makes a blank result "Undefined".
    fn primary_descriptor(
        &self,
        descriptor_type: &str,
        config: &DescriptorTypeConfig,
        tiles: &[StaticTile],
        render: &DescriptorRender,
        warnings: &mut Vec<String>,
    ) -> String {
        let mut result = config.string_template.clone();
        let Some(nodegroup) = config.nodegroup_id.as_deref().filter(|ng| !ng.is_empty()) else {
            warnings.push(format!(
                "Descriptor '{descriptor_type}': no nodegroup_id, so no placeholder is filled"
            ));
            return result;
        };
        let Some(tile) = first_tile_by_sortorder(tiles, nodegroup) else {
            warnings.push(format!(
                "Descriptor '{descriptor_type}': no tile of nodegroup '{nodegroup}'"
            ));
            return result;
        };
        for node in self
            .nodes
            .iter()
            .filter(|node| node.nodegroup_id.as_deref() == Some(nodegroup))
        {
            let placeholder = format!("<{}>", node.name);
            if tile.data.contains_key(&node.nodeid) && result.contains(&placeholder) {
                result = result.replace(&placeholder, &render.display_value(node, tile));
            }
        }
        for placeholder in Self::extract_placeholders(&result) {
            warnings.push(format!(
                "Descriptor '{descriptor_type}': {placeholder} is no node of nodegroup '{nodegroup}' with a key in its first tile"
            ));
        }
        result
    }

    /// Extract a display string from tiles for a given node, using cache lookup,
    /// extension render_display (with the node's config), built-in
    /// serialize_display, then a raw-JSON fallback.
    fn extract_display_value_from_tiles(
        tiles: &[&StaticTile],
        node: &StaticNode,
        resources: Option<&dyn crate::value_cache::ResourceLookup>,
        extension_registry: Option<&crate::extension_type_registry::ExtensionTypeRegistry>,
    ) -> Option<String> {
        let (node_id, datatype) = (node.nodeid.as_str(), node.datatype.as_str());
        // The node's config, built once for all its tiles, and only for an
        // extension's datatype (whose handler may need it to display).
        let config = extension_registry
            .filter(|r| r.get(datatype).is_some())
            .and_then(|_| {
                crate::node_config::NodeConfigManager::config_for_node(datatype, &node.config)
            });
        let ctx = crate::type_serialization::SerializationContext {
            node_config: config.as_ref(),
            ..crate::type_serialization::SerializationContext::empty()
        };
        if let Some(resources) = resources {
            if datatype == "resource-instance" || datatype == "resource-instance-list" {
                for tile in tiles {
                    if let Some(titles) = tile
                        .data
                        .get(node_id)
                        .and_then(|value| Self::related_titles(resources, value))
                    {
                        return Some(titles);
                    }
                }
            }
        }

        for tile in tiles {
            if let Some(value) = tile.data.get(node_id) {
                if let Some(registry) = extension_registry {
                    if let Ok(Some(display)) =
                        registry.render_display(datatype, value, "en", Some(&ctx))
                    {
                        return Some(display);
                    }
                }

                let result = crate::type_serialization::serialize_display(datatype, value, "en");
                if !result.is_error() {
                    match &result.value {
                        serde_json::Value::String(s) if !s.is_empty() => return Some(s.clone()),
                        serde_json::Value::Number(n) => return Some(n.to_string()),
                        serde_json::Value::Bool(b) => return Some(b.to_string()),
                        _ => {}
                    }
                }

                if let Some(extracted) = Self::extract_string_from_json(value) {
                    return Some(extracted);
                }
            }
        }
        None
    }

    /// The names of the related resources a resource-instance(-list) value
    /// refers to, from the store `resources`, ", "-joined: `None` if it holds
    /// none of them.
    fn related_titles(
        resources: &dyn crate::value_cache::ResourceLookup,
        value: &serde_json::Value,
    ) -> Option<String> {
        let entries: Vec<_> = crate::value_cache::resource_ids(value)
            .filter_map(|id| resources.related_entry(id))
            .collect();
        if entries.is_empty() {
            return None;
        }
        Some(
            entries
                .iter()
                .filter_map(|e| e.title.as_deref())
                .collect::<Vec<_>>()
                .join(", "),
        )
    }

    /// Extract string value from JSON, handling language-nested objects.
    fn extract_string_from_json(value: &serde_json::Value) -> Option<String> {
        match value {
            serde_json::Value::String(s) => Some(s.clone()),
            serde_json::Value::Number(n) => Some(n.to_string()),
            serde_json::Value::Bool(b) => Some(b.to_string()),
            serde_json::Value::Object(map) => Self::extract_lang_value(map, "en")
                .or_else(|| map.values().find_map(Self::extract_single_lang_value)),
            _ => None,
        }
    }

    fn extract_lang_value(
        map: &serde_json::Map<String, serde_json::Value>,
        lang: &str,
    ) -> Option<String> {
        map.get(lang).and_then(Self::extract_single_lang_value)
    }

    /// Extract string from a single language value (direct string or Arches
    /// `{"direction":..,"value":..}` format).
    fn extract_single_lang_value(value: &serde_json::Value) -> Option<String> {
        match value {
            serde_json::Value::String(s) => Some(s.clone()),
            serde_json::Value::Object(obj) => obj
                .get("value")
                .and_then(|v| v.as_str())
                .map(|s| s.to_string()),
            _ => None,
        }
    }
}

/// The order descriptors take a nodegroup's tiles in: by sortorder,
/// unordered last (as Postgres orders nulls), then by tile id, id-less last.
/// Arches leaves ties to the database; alizarin's descriptors don't depend
/// on the order tiles come in.
fn descriptor_tile_order(a: &StaticTile, b: &StaticTile) -> std::cmp::Ordering {
    let key = |t: &StaticTile| (t.sortorder.is_none(), t.sortorder, t.tileid.is_none());
    key(a).cmp(&key(b)).then_with(|| a.tileid.cmp(&b.tileid))
}

/// A nodegroup's first tile in [`descriptor_tile_order`], as Arches'
/// descriptor functions take the first by sortorder
fn first_tile_by_sortorder<'t>(tiles: &'t [StaticTile], nodegroup: &str) -> Option<&'t StaticTile> {
    tiles
        .iter()
        .filter(|t| t.nodegroup_id == nodegroup)
        .min_by(|a, b| descriptor_tile_order(a, b))
}

/// What a descriptor renders node values with: its language, and where
/// labels are looked up.
struct DescriptorRender<'a> {
    language: &'a str,
    resources: Option<&'a dyn crate::value_cache::ResourceLookup>,
    extension_registry: Option<&'a crate::extension_type_registry::ExtensionTypeRegistry>,
    rdm: Option<Arc<crate::rdm_cache::RdmCache>>,
}

impl DescriptorRender<'_> {
    /// A node's display value in a tile, as Arches' datatype gives it for a
    /// descriptor: a domain value's label, in the language (comma-joined for
    /// a list, an unknown option left out); file URLs joined by " | "; a
    /// related resource's name from the cache (", "-joined); "" for no
    /// value. Otherwise core's display serialisation, with the node's config
    /// and the RDM for labels (lists comma-joined, as Arches joins them). A
    /// url is its label, alizarin's own: Arches writes the url's JSON.
    fn display_value(&self, node: &StaticNode, tile: &StaticTile) -> String {
        let datatype = node.datatype.as_str();
        if let Some(resources) = self.resources {
            if datatype == "resource-instance" || datatype == "resource-instance-list" {
                if let Some(titles) = tile
                    .data
                    .get(&node.nodeid)
                    .and_then(|value| StaticGraph::related_titles(resources, value))
                {
                    return titles;
                }
            }
        }
        let Some(value) = tile.data.get(&node.nodeid).filter(|v| !v.is_null()) else {
            return String::new();
        };
        match datatype {
            // Its text in the language (`{"value": ...}`, or the bare
            // string some data has), else "": Arches doesn't fall back
            "string" => {
                let text = value.get(self.language);
                return text
                    .and_then(|text| text.get("value"))
                    .or(text)
                    .and_then(serde_json::Value::as_str)
                    .unwrap_or_default()
                    .to_string();
            }
            "domain-value" | "domain-value-list" => {
                let domain = crate::node_config::NodeConfigDomain::from_config(&node.config);
                let ids: Vec<&serde_json::Value> = match value {
                    serde_json::Value::Array(ids) => ids.iter().collect(),
                    id => vec![id],
                };
                return ids
                    .into_iter()
                    .filter_map(|id| domain.value_from_id(id.as_str()?)?.lang(self.language))
                    .collect::<Vec<_>>()
                    .join(",");
            }
            "file-list" => {
                return value
                    .as_array()
                    .map(|files| {
                        files
                            .iter()
                            .filter_map(|file| file.get("url")?.as_str())
                            .collect::<Vec<_>>()
                            .join(" | ")
                    })
                    .unwrap_or_default();
            }
            _ => {}
        }
        let node_config =
            crate::node_config::NodeConfigManager::config_for_node(datatype, &node.config);
        let ctx = crate::type_serialization::SerializationContext {
            node_config: node_config.as_ref(),
            external_resolver: self
                .rdm
                .as_deref()
                .map(|rdm| rdm as &dyn crate::type_serialization::ExternalResolver),
            concept_lookup: None,
            resource_resolver: None,
            extension_registry: self.extension_registry,
        };
        let result = crate::type_serialization::serialize_value(
            datatype,
            value,
            &crate::type_serialization::SerializationOptions::display(self.language),
            Some(&ctx),
        );
        if result.is_error() {
            return StaticGraph::extract_string_from_json(value).unwrap_or_default();
        }
        let separator = if datatype == "resource-instance-list" {
            ", "
        } else {
            ","
        };
        display_string(&result.value, separator)
    }
}

/// A display serialisation as one string: a list's items joined by
/// `separator`
fn display_string(value: &serde_json::Value, separator: &str) -> String {
    match value {
        serde_json::Value::Null => String::new(),
        serde_json::Value::String(s) => s.clone(),
        serde_json::Value::Array(items) => items
            .iter()
            .map(|item| display_string(item, separator))
            .collect::<Vec<_>>()
            .join(separator),
        other => StaticGraph::extract_string_from_json(other).unwrap_or_default(),
    }
}

// =========================================================================
// GraphLookup trait implementation — pure delegation
// =========================================================================

impl GraphLookup for StaticGraph {
    fn graph_id(&self) -> &str {
        StaticGraph::graph_id(self)
    }

    fn display_name(&self) -> String {
        StaticGraph::display_name(self)
    }

    fn get_model_class_name(&self) -> Option<String> {
        StaticGraph::get_model_class_name(self)
    }

    fn name(&self) -> &StaticTranslatableString {
        &self.name
    }

    fn get_root(&self) -> &StaticNode {
        StaticGraph::get_root(self)
    }

    fn get_node_by_id(&self, id: &str) -> Option<&StaticNode> {
        StaticGraph::get_node_by_id(self, id)
    }

    fn node_config_value(&self, node_id: &str) -> Option<&serde_json::Value> {
        StaticGraph::node_config_value(self, node_id)
    }

    fn get_node_by_alias(&self, alias: &str) -> Option<&StaticNode> {
        StaticGraph::get_node_by_alias(self, alias)
    }

    fn find_node_by_alias(&self, alias: &str) -> Option<&StaticNode> {
        StaticGraph::find_node_by_alias(self, alias)
    }

    fn get_node_arc_by_alias(&self, alias: &str) -> Option<Arc<StaticNode>> {
        StaticGraph::get_node_arc_by_alias(self, alias)
    }

    fn nodes_by_alias_arc(&self) -> Option<&HashMap<String, Arc<StaticNode>>> {
        StaticGraph::nodes_by_alias_arc(self)
    }

    fn get_nodegroup_by_id(&self, nodegroup_id: &str) -> Option<&StaticNodegroup> {
        StaticGraph::get_nodegroup_by_id(self, nodegroup_id)
    }

    fn get_nodes_in_nodegroup(&self, nodegroup_id: &str) -> Vec<&StaticNode> {
        StaticGraph::get_nodes_in_nodegroup(self, nodegroup_id)
    }

    fn edges_map(&self) -> Option<&HashMap<String, Vec<String>>> {
        StaticGraph::edges_map(self)
    }

    fn get_child_ids(&self, node_id: &str) -> Option<&Vec<String>> {
        StaticGraph::get_child_ids(self, node_id)
    }

    fn find_card_by_nodegroup(&self, nodegroup_id: &str) -> Option<&StaticCard> {
        StaticGraph::find_card_by_nodegroup(self, nodegroup_id)
    }

    fn cards_slice(&self) -> &[StaticCard] {
        StaticGraph::cards_slice(self)
    }

    fn card_index(&self) -> Option<&CardIndex> {
        StaticGraph::card_index(self)
    }

    fn cards_x_nodes_x_widgets_slice(&self) -> &[StaticCardsXNodesXWidgets] {
        StaticGraph::cards_x_nodes_x_widgets_slice(self)
    }

    fn nodes_slice(&self) -> &[StaticNode] {
        StaticGraph::nodes_slice(self)
    }

    fn nodegroups_slice(&self) -> &[StaticNodegroup] {
        StaticGraph::nodegroups_slice(self)
    }

    fn edges_slice(&self) -> &[StaticEdge] {
        StaticGraph::edges_slice(self)
    }

    fn nodes_by_nodegroup(&self) -> Option<&HashMap<String, Vec<usize>>> {
        StaticGraph::nodes_by_nodegroup(self)
    }

    fn functions_x_graphs(&self) -> Vec<&StaticFunctionsXGraphs> {
        self.functions_x_graphs
            .as_deref()
            .map(|v| v.iter().collect())
            .unwrap_or_default()
    }

    fn build_descriptors(&self, tiles: &[StaticTile]) -> StaticResourceDescriptors {
        StaticGraph::build_descriptors(self, tiles)
    }
}

#[cfg(test)]
mod model_class_name_tests {
    use super::model_class_name;

    #[test]
    fn studly_case_of_the_slug_else_the_name() {
        assert_eq!(
            model_class_name(Some("heritage_asset"), "Monument"),
            "HeritageAsset"
        );
        assert_eq!(model_class_name(None, "Heritage asset"), "HeritageAsset");
        assert_eq!(
            model_class_name(Some(""), "group-of  things"),
            "GroupOfThings"
        );
        // The rest of each word is kept, as the TypeScript WKRM's was.
        assert_eq!(model_class_name(None, "iPhone app"), "IPhoneApp");
        assert_eq!(model_class_name(None, "Duine ó Éirinn"), "DuineÓÉirinn");
        assert_eq!(model_class_name(None, ""), "Unnamed");
    }
}

#[cfg(test)]
mod descriptor_template_tests {
    use super::*;

    /// A graph with `Alpha` in nodegroup `ng-a` and `Zeta` in `ng-z`.
    fn two_nodegroups() -> StaticGraph {
        serde_json::from_value(serde_json::json!({
            "graphid": "g",
            "name": {"en": "G"},
            "root": {"nodeid": "root", "name": "Root", "datatype": "semantic", "graph_id": "g"},
            "nodes": [
                {"nodeid": "root", "name": "Root", "datatype": "semantic", "graph_id": "g"},
                {"nodeid": "a", "name": "Alpha", "alias": "alpha", "datatype": "string",
                 "nodegroup_id": "ng-a", "graph_id": "g"},
                {"nodeid": "z", "name": "Zeta", "alias": "zeta", "datatype": "string",
                 "nodegroup_id": "ng-z", "graph_id": "g"}
            ],
            "nodegroups": [{"nodegroupid": "ng-a", "cardinality": "1"},
                           {"nodegroupid": "ng-z", "cardinality": "1"}],
            "edges": []
        }))
        .expect("graph")
    }

    fn slug_nodegroup(template: &str) -> serde_json::Value {
        let mut graph = two_nodegroups();
        graph
            .set_descriptor_template("slug", template)
            .expect("a slug may span nodegroups");
        graph.functions_x_graphs.unwrap()[0].config["descriptor_types"]["slug"]["nodegroup_id"]
            .clone()
    }

    #[test]
    fn a_slug_spanning_nodegroups_records_its_first_placeholders() {
        // Either order, every run: not whichever a hash set yields first.
        for _ in 0..8 {
            assert_eq!(slug_nodegroup("<Zeta>-<Alpha>"), "ng-z");
            assert_eq!(slug_nodegroup("<Alpha>-<Zeta>"), "ng-a");
        }
    }

    #[test]
    fn a_name_spanning_nodegroups_is_refused_naming_them_in_order() {
        let mut graph = two_nodegroups();
        let err = graph
            .set_descriptor_template("name", "<Zeta> <Alpha>")
            .unwrap_err();
        assert_eq!(
            err,
            r#"Template placeholders span 2 nodegroups (["ng-z", "ng-a"]), expected exactly 1"#
        );
    }

    #[test]
    fn a_template_with_no_placeholders_is_refused_not_a_panic() {
        let mut graph = two_nodegroups();
        assert!(graph.set_descriptor_template("slug", "fixed").is_err());
    }
}

#[cfg(test)]
mod lazy_index_tests {
    use super::*;

    fn deserialized_graph() -> StaticGraph {
        serde_json::from_value(serde_json::json!({
            "graphid": "g",
            "name": {"en": "G"},
            "root": {"nodeid": "root", "name": "Root", "datatype": "semantic", "graph_id": "g"},
            "nodes": [
                {"nodeid": "root", "name": "Root", "datatype": "semantic", "graph_id": "g"},
                {"nodeid": "n1", "name": "N1", "alias": "n1", "datatype": "string",
                 "nodegroup_id": "ng1", "graph_id": "g"}
            ],
            "nodegroups": [{"nodegroupid": "ng1", "cardinality": "1"}],
            "edges": [{"edgeid": "e1", "domainnode_id": "root", "rangenode_id": "n1",
                       "graph_id": "g"}]
        }))
        .expect("graph")
    }

    #[test]
    fn a_graph_that_was_never_explicitly_indexed_answers_every_lookup() {
        let graph = deserialized_graph();

        assert!(graph.get_node_by_id("n1").is_some());
        assert!(graph.get_node_by_alias("n1").is_some());
        assert!(graph.get_nodegroup_by_id("ng1").is_some());
        assert!(graph.get_node_arc_by_alias("n1").is_some());
        assert_eq!(graph.get_child_ids("root"), Some(&vec!["n1".to_string()]));
        assert_eq!(graph.get_nodes_in_nodegroup("ng1").len(), 1);
        assert!(graph.edges_map().is_some());
        assert!(graph.nodes_by_nodegroup().is_some());
    }

    #[test]
    fn static_graph_remains_send_and_sync() {
        fn assert_send_sync<T: Send + Sync>() {}
        assert_send_sync::<StaticGraph>();
    }

    #[test]
    fn concurrent_first_lookups_agree() {
        let graph = std::sync::Arc::new(deserialized_graph());
        let handles: Vec<_> = (0..8)
            .map(|_| {
                let g = std::sync::Arc::clone(&graph);
                std::thread::spawn(move || g.get_nodegroup_by_id("ng1").is_some())
            })
            .collect();
        for h in handles {
            assert!(
                h.join().expect("thread"),
                "every racing reader must see the index"
            );
        }
    }

    #[test]
    fn a_lookup_that_misses_is_a_real_absence() {
        let graph = deserialized_graph();
        assert!(graph.get_node_by_id("nope").is_none());
        assert!(graph.get_nodegroup_by_id("nope").is_none());
    }

    #[test]
    fn a_mutation_is_visible_through_the_index() {
        let mut graph = deserialized_graph();
        assert!(graph.get_nodegroup_by_id("ng1").is_some());
        assert!(graph.get_nodegroup_by_id("ng2").is_none());

        graph.push_nodegroup(
            serde_json::from_value(serde_json::json!({
                "nodegroupid": "ng2", "cardinality": "n"
            }))
            .expect("nodegroup"),
        );

        assert!(
            graph.get_nodegroup_by_id("ng2").is_some(),
            "the pushed nodegroup must be visible: push_nodegroup invalidates"
        );
        assert!(
            graph.get_nodegroup_by_id("ng1").is_some(),
            "and the old one survives"
        );
    }

    #[test]
    fn removing_a_node_does_not_leave_the_index_pointing_at_the_wrong_one() {
        let mut graph = deserialized_graph();
        assert_eq!(
            graph.get_node_by_id("n1").map(|n| n.nodeid.as_str()),
            Some("n1")
        );

        graph.nodes.retain(|n| n.nodeid != "root");
        graph.invalidate_indices();

        assert_eq!(
            graph.get_node_by_id("n1").map(|n| n.nodeid.as_str()),
            Some("n1"),
            "n1 must still resolve to n1 after the vector shifted under the index"
        );
        assert!(graph.get_node_by_id("root").is_none());
    }
}
