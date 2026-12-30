use serde_json::{Map, Value};
use std::collections::{BTreeMap, HashMap, HashSet};
/// Core PseudoValue types for JSON conversion
///
/// These types contain the platform-agnostic parts of pseudo values
/// that can be used from any binding (WASM, Python, etc.)
///
/// The WASM bindings extend these with JsValue fields for ViewModel integration.
use std::sync::Arc;

use crate::node_config::NodeConfigManager;
use crate::tile_positions::{merged, TilePositions};
use crate::type_serialization::{
    serialize_value, ExternalResolver, ResourceDisplayResolver, SerializationContext,
    SerializationMode, SerializationOptions,
};
use crate::{StaticNode, StaticTile};

// =============================================================================
// Traits for abstracting over PseudoValue and PseudoList implementations
// =============================================================================

/// Trait for PseudoValue-like types (core, WASM, Python)
/// Defines the operations needed for visitor pattern traversal
pub trait PseudoValueLike {
    /// Get the tile reference
    fn tile(&self) -> &Option<Arc<StaticTile>>;

    /// Get the node reference
    fn node(&self) -> &Arc<StaticNode>;

    /// Check if this is an inner value
    fn is_inner(&self) -> bool;

    /// Check if this is an outer value (has inner)
    fn is_outer(&self) -> bool;

    /// Get the effective datatype
    fn datatype(&self) -> &str;

    /// Serialize this value's own tile_data
    fn serialize_own_value(
        &self,
        serialization_options: &SerializationOptions,
        serialization_context: Option<&SerializationContext>,
    ) -> Value;

    /// Check if this node has children in the graph
    fn has_children(&self, edges: &HashMap<String, Vec<String>>) -> bool;

    /// Get the inner value (for outer/inner pattern)
    fn inner(&self) -> Option<&Self>;
}

/// Trait for PseudoList-like types (core, WASM, Python)
/// Defines the operations needed for visitor pattern traversal
pub trait PseudoListLike {
    /// The value type this list contains
    type Value: PseudoValueLike;

    /// The values matching the given parent ([`entry_matches`]), among those
    /// at `positions` (ascending) when a caller has narrowed the candidates
    /// ([`ChildMatchIndex`]), else among them all: the same rule and order
    /// either way, the list's (tile sortorder: lowest first = primary).
    fn matching_entries(
        &self,
        positions: Option<&[usize]>,
        parent_tile_id: Option<&String>,
        nodegroup_id: Option<&String>,
        parent_nodegroup_id: Option<&String>,
    ) -> Vec<&Self::Value> {
        let values = self.values();
        let matches = |v: &&Self::Value| {
            entry_matches(
                v.tile().as_ref(),
                parent_tile_id,
                nodegroup_id,
                parent_nodegroup_id,
            )
        };
        match positions {
            Some(positions) => positions
                .iter()
                .filter_map(|&p| values.get(p))
                .filter(matches)
                .collect(),
            None => values.iter().filter(matches).collect(),
        }
    }

    /// The values, in the list's order.
    fn values(&self) -> &[Self::Value];

    /// Check if this is a single-cardinality list (unwraps to single value)
    fn is_single(&self) -> bool;

    /// Get the number of values in this list (for debug logging)
    fn values_count(&self) -> usize;
}

/// Core pseudo value without platform-specific fields
///
/// Contains only the fields needed for:
/// - JSON conversion (tiles_to_tree, tree_to_tiles)
/// - Tree traversal
/// - Tile building
#[derive(Clone, Debug)]
pub struct PseudoValueCore {
    /// The graph node this value represents
    pub node: Arc<StaticNode>,

    /// Child node IDs (metadata) - NOT instantiated children. Shared: every
    /// value of a node can hold the one list.
    pub child_node_ids: Arc<[String]>,

    /// Whether this is a collector node (has multiple tiles)
    pub is_collector: bool,

    /// Inner value for outer/inner pattern (semantic nodes)
    pub inner: Option<Box<PseudoValueCore>>,

    /// Whether this IS the inner (datatype overridden to "semantic")
    pub is_inner: bool,

    /// Optional tile containing the data
    pub tile: Option<Arc<StaticTile>>,

    /// Raw tile data (unparsed, as serde_json::Value)
    pub tile_data: Option<Value>,

    /// Whether this tile is independent (not inherited from parent)
    pub independent: bool,

    /// Original tile reference (before any modifications)
    pub original_tile: Option<Arc<StaticTile>>,
}

/// Core pseudo list type
#[derive(Clone, Debug)]
pub struct PseudoListCore {
    /// The node alias this list represents
    pub node_alias: String,

    /// Values, in tile sortorder (unnumbered last, ties in load order). The
    /// constructors, `merge` and `push` keep that order; change `values`
    /// directly only if you keep it too.
    pub values: Vec<PseudoValueCore>,

    /// Whether this list has been fully loaded
    pub is_loaded: bool,

    /// Whether this should be unwrapped to a single value when returned
    pub is_single: bool,
}

/// Context passed to visitors during traversal
///
/// Generic over `L: PseudoListLike` to support both core and WASM types
pub struct VisitorContext<'a, L: PseudoListLike> {
    /// The pseudo_cache from the instance wrapper
    pub pseudo_cache: &'a HashMap<String, L>,
    /// Node alias to node mapping from the model
    pub nodes_by_alias: &'a HashMap<String, Arc<StaticNode>>,
    /// Node edges from the model (parent_nodeid -> child_nodeids)
    pub edges: &'a HashMap<String, Vec<String>>,
    /// Current traversal depth (for preventing infinite recursion)
    pub depth: usize,
    /// Maximum depth
    pub max_depth: usize,
    /// Serialization options (controls output format)
    pub serialization_options: SerializationOptions,
    /// Serialization context (shared external_resolver + extension_registry; node_config is None at tree level)
    pub serialization_context: SerializationContext<'a>,
    /// Node config manager for per-node config lookups at leaf serialization
    pub node_config_manager: Option<&'a NodeConfigManager>,
    /// The pseudo lists' entries by parent, built as the walk needs them, so
    /// a parent's children are looked up rather than every entry tested.
    pub matches: ChildMatchIndex,
    /// `nodes_by_alias` by node id, built as the walk needs it.
    pub nodes_by_id: NodesById<'a>,
    /// In Render mode, extension values' leaves asked before the walk, a
    /// node's together (`None`: each is asked as it is met).
    pub render_leaves: Option<&'a crate::type_serialization::render::RenderLeaves>,
}

/// Type alias for core VisitorContext (for backward compatibility)
pub type VisitorContextCore<'a> = VisitorContext<'a, PseudoListCore>;

impl<'a, L: PseudoListLike> VisitorContext<'a, L> {
    /// Create a new VisitorContext with default tile_data serialization
    pub fn new(
        pseudo_cache: &'a HashMap<String, L>,
        nodes_by_alias: &'a HashMap<String, Arc<StaticNode>>,
        edges: &'a HashMap<String, Vec<String>>,
    ) -> Self {
        VisitorContext {
            pseudo_cache,
            nodes_by_alias,
            edges,
            depth: 0,
            max_depth: 50,
            serialization_options: SerializationOptions::tile_data(),
            serialization_context: SerializationContext::empty(),
            node_config_manager: None,
            matches: ChildMatchIndex::default(),
            nodes_by_id: NodesById::default(),
            render_leaves: None,
        }
    }

    /// Create a VisitorContext for display mode
    pub fn display(
        pseudo_cache: &'a HashMap<String, L>,
        nodes_by_alias: &'a HashMap<String, Arc<StaticNode>>,
        edges: &'a HashMap<String, Vec<String>>,
        language: &str,
    ) -> Self {
        VisitorContext {
            pseudo_cache,
            nodes_by_alias,
            edges,
            depth: 0,
            max_depth: 50,
            serialization_options: SerializationOptions::display(language),
            serialization_context: SerializationContext::empty(),
            node_config_manager: None,
            matches: ChildMatchIndex::default(),
            nodes_by_id: NodesById::default(),
            render_leaves: None,
        }
    }

    /// Create a child context with incremented depth.
    ///
    /// Propagates external_resolver, extension_registry, and node_config_manager.
    /// node_config is reset to None (set per-node at leaf serialization).
    pub fn child(&self) -> Self {
        VisitorContext {
            pseudo_cache: self.pseudo_cache,
            nodes_by_alias: self.nodes_by_alias,
            edges: self.edges,
            depth: self.depth + 1,
            max_depth: self.max_depth,
            serialization_options: self.serialization_options.clone(),
            serialization_context: self.serialization_context.with_node_config(None),
            node_config_manager: self.node_config_manager,
            matches: self.matches.clone(),
            nodes_by_id: self.nodes_by_id.clone(),
            render_leaves: self.render_leaves,
        }
    }

    /// Check if we're in display mode
    pub fn is_display(&self) -> bool {
        self.serialization_options.mode == SerializationMode::Display
    }
}

/// A tile being built - accumulates data from multiple leaf nodes
#[derive(Debug, Clone)]
pub struct TileBuilder {
    pub tileid: Option<String>,
    pub nodegroup_id: String,
    pub parenttile_id: Option<String>,
    pub resourceinstance_id: String,
    pub sortorder: Option<i32>,
    pub data: BTreeMap<String, Value>,
}

/// Tiles being built, by tile key, in the order traversal first reached them,
/// so tiles built from a tree or pseudo cache come out in a stable order.
pub type TileBuilderMap = indexmap::IndexMap<String, TileBuilder>;

/// Context for tile building
pub struct TileBuilderContext<'a> {
    pub pseudo_cache: &'a HashMap<String, PseudoListCore>,
    pub nodes_by_alias: &'a HashMap<String, Arc<StaticNode>>,
    pub edges: &'a HashMap<String, Vec<String>>,
    pub resourceinstance_id: String,
    pub depth: usize,
    pub max_depth: usize,
    /// Track visited aliases to prevent O(n²) duplicate traversal
    pub visited_aliases: &'a std::cell::RefCell<HashSet<String>>,
    /// `nodes_by_alias` by node id, built as the walk needs it.
    pub nodes_by_id: NodesById<'a>,
}

impl PseudoValueCore {
    /// Create a new PseudoValueCore from a node and optional tile.
    ///
    /// Handles inner/outer split: if the node has children and is not semantic,
    /// an inner PseudoValueCore is created to hold the child traversal path.
    /// The outer gets the tile_data; the inner gets the child_node_ids.
    pub fn from_node_and_tile(
        node: Arc<StaticNode>,
        tile: Option<Arc<StaticTile>>,
        tile_data: Option<Value>,
        child_node_ids: impl Into<Arc<[String]>>,
    ) -> Self {
        let child_node_ids = child_node_ids.into();
        let independent = tile.is_none();

        let has_children = !child_node_ids.is_empty();
        let is_semantic = node.datatype == "semantic";
        let should_have_inner = has_children && !is_semantic;

        let inner = if should_have_inner {
            Some(Box::new(PseudoValueCore {
                node: node.clone(),
                child_node_ids: Arc::clone(&child_node_ids),
                is_collector: node.is_collector,
                inner: None,
                is_inner: true,
                tile: tile.clone(),
                tile_data: None, // Inner doesn't get tile_data
                independent,
                original_tile: tile.clone(),
            }))
        } else {
            None
        };

        PseudoValueCore {
            node,
            // Outer gets empty child_node_ids if it has inner
            // (children traverse through inner instead)
            child_node_ids: if inner.is_some() {
                Arc::default()
            } else {
                child_node_ids
            },
            is_collector: false,
            inner,
            is_inner: false,
            tile: tile.clone(),
            tile_data,
            independent,
            original_tile: tile,
        }
    }

    /// Check if this is an outer node (has inner)
    pub fn is_outer(&self) -> bool {
        self.inner.is_some()
    }

    /// Get effective datatype (overridden to "semantic" for inner nodes)
    pub fn datatype(&self) -> &str {
        if self.is_inner {
            "semantic"
        } else {
            &self.node.datatype
        }
    }

    /// Get the node alias
    pub fn node_alias(&self) -> Option<&str> {
        self.node.alias.as_deref()
    }

    /// Check if this value has a tile
    pub fn has_tile(&self) -> bool {
        self.tile.is_some()
    }

    /// Replace the tile, keeping `tile_data` (this node's value in it) in
    /// step, as `from_node_and_tile` derives it: an inner holds none. What
    /// every binding's `tile` setter calls, so a snapshot never goes stale.
    pub fn set_tile(&mut self, tile: Option<Arc<StaticTile>>) {
        self.tile_data = if self.is_inner {
            None
        } else {
            tile.as_ref()
                .and_then(|t| t.data.get(&self.node.nodeid).cloned())
        };
        self.tile = tile;
    }

    /// The structural state hosts read in one crossing (TS `getSnapshot`):
    /// the same on every binding, which adds only its runtime state
    /// (`accessed`, `valueLoaded`).
    pub fn snapshot(&self) -> serde_json::Map<String, Value> {
        let Value::Object(map) = serde_json::json!({
            "nodeId": self.node.nodeid,
            "name": self.node.name,
            "alias": self.node.alias,
            "datatype": self.datatype(),
            "nodegroupId": self.node.nodegroup_id,
            "sortorder": self.node.sortorder,
            "isOuter": self.is_outer(),
            "isInner": self.is_inner,
            "isCollector": self.is_collector,
            "independent": self.independent,
            "hasTile": self.has_tile(),
            "tileId": self.tile_id(),
            "tileData": self.tile_data,
            "childNodeIds": &*self.child_node_ids,
        }) else {
            unreachable!("a json! object literal is an object")
        };
        map
    }

    /// Get tile ID if present
    pub fn tile_id(&self) -> Option<String> {
        self.tile.as_ref().and_then(|t| t.tileid.clone())
    }

    /// Check if this node has children in the graph edges
    pub fn has_children(&self, edges: &HashMap<String, Vec<String>>) -> bool {
        edges
            .get(&self.node.nodeid)
            .map(|ids| !ids.is_empty())
            .unwrap_or(false)
    }

    /// Serialize this node's own value (tile_data) using type_serialization
    ///
    /// This is the common logic used by outer_to_json, non_semantic_with_children_to_json,
    /// and leaf node serialization. Extracted to allow delegation from WASM.
    ///
    /// Takes serialization options and context directly to allow use from different
    /// VisitorContext types (core vs WASM).
    pub fn serialize_own_value(
        &self,
        serialization_options: &SerializationOptions,
        serialization_context: Option<&SerializationContext>,
    ) -> Value {
        if let Some(ref data) = self.tile_data {
            let result = serialize_value(
                self.datatype(),
                data,
                serialization_options,
                serialization_context,
            );
            result.unwrap_or(Value::Null)
        } else {
            Value::Null
        }
    }

    /// Serialize this value in display mode without tree traversal.
    ///
    /// Resolves UUIDs to labels, extracts display strings, applies domain lookups
    /// for this node's own tile_data only (no children).
    pub fn serialize_display(
        &self,
        language: &str,
        node_config_manager: Option<&NodeConfigManager>,
        external_resolver: Option<&dyn ExternalResolver>,
        resource_resolver: Option<&dyn ResourceDisplayResolver>,
    ) -> Value {
        let opts = SerializationOptions::display(language);
        let node_config = node_config_manager.and_then(|ncm| ncm.get(&self.node.nodeid));
        let ser_ctx = SerializationContext {
            node_config,
            external_resolver,
            concept_lookup: None,
            resource_resolver,
            extension_registry: None,
        };
        self.serialize_own_value(&opts, Some(&ser_ctx))
    }

    /// Convert this pseudo value to JSON
    ///
    /// Uses the serialization options in the context to determine output format:
    /// - TileData mode: returns raw tile_data (UUIDs, language maps)
    /// - Display mode: resolves UUIDs to labels, extracts display strings
    ///
    /// Delegates to the generic to_json_generic function.
    pub fn to_json(&self, ctx: &VisitorContext<PseudoListCore>) -> Value {
        to_json_generic(self, ctx)
    }

    /// Collect tiles from this pseudo value
    pub fn collect_tiles(&self, ctx: &TileBuilderContext, tiles: &mut TileBuilderMap) {
        if ctx.depth > ctx.max_depth {
            return;
        }

        if let Some(ref tile) = self.tile {
            // A tile with no id is new. Nothing creates one in exported output
            // today (the ORM has no append/create API), but when it does: this
            // key merges two new tiles of one nodegroup that share a sortorder,
            // and the tile is emitted with no id and no parent link. Give new
            // tiles an id at creation instead, from `allocate_multi_tile_id`
            // (cardinality-n, under the model's layer namespace) or
            // `canonical_tile_id` (cardinality-1), then key them by that id.
            let tile_key = tile.tileid.clone().unwrap_or_else(|| {
                format!("new_{}_{}", tile.nodegroup_id, tile.sortorder.unwrap_or(0))
            });

            if !tiles.contains_key(&tile_key) {
                tiles.insert(tile_key.clone(), TileBuilder::from_tile(tile));
            }

            let datatype = self.datatype();
            if datatype != "semantic" && !self.is_inner {
                if let Some(ref data) = self.tile_data {
                    if let Some(tile_builder) = tiles.get_mut(&tile_key) {
                        tile_builder
                            .data
                            .insert(self.node.nodeid.clone(), data.clone());
                    }
                }
            }
        }

        // Collect children tiles for semantic nodes, inner nodes, or any node with children
        // This handles "outer" nodes (non-semantic with children like file-list with copyright)
        // Uses visited_aliases to prevent O(n²) duplicate traversal
        let has_children = ctx
            .edges
            .get(&self.node.nodeid)
            .map(|ids| !ids.is_empty())
            .unwrap_or(false);
        if self.datatype() == "semantic" || self.is_inner || has_children {
            self.collect_children_tiles(ctx, tiles);
        }

        if let Some(ref inner) = self.inner {
            let child_ctx = TileBuilderContext {
                pseudo_cache: ctx.pseudo_cache,
                nodes_by_alias: ctx.nodes_by_alias,
                edges: ctx.edges,
                resourceinstance_id: ctx.resourceinstance_id.clone(),
                depth: ctx.depth + 1,
                max_depth: ctx.max_depth,
                visited_aliases: ctx.visited_aliases,
                nodes_by_id: ctx.nodes_by_id.clone(),
            };
            inner.collect_tiles(&child_ctx, tiles);
        }
    }

    /// Collect tiles from children of a semantic node
    fn collect_children_tiles(&self, ctx: &TileBuilderContext, tiles: &mut TileBuilderMap) {
        let child_node_ids = match ctx.edges.get(&self.node.nodeid) {
            Some(ids) => ids,
            None => return,
        };

        for child_node_id in child_node_ids {
            let child_node = match ctx.nodes_by_id.get(ctx.nodes_by_alias, child_node_id) {
                Some(n) => n,
                None => continue,
            };

            let child_alias = match &child_node.alias {
                Some(alias) if !alias.is_empty() => alias,
                _ => continue,
            };

            // Skip if already visited (prevents O(n²) duplicate traversal)
            {
                let visited = ctx.visited_aliases.borrow();
                if visited.contains(child_alias) {
                    continue;
                }
            }
            // Mark as visited before processing
            ctx.visited_aliases.borrow_mut().insert(child_alias.clone());

            if let Some(pseudo_list) = ctx.pseudo_cache.get(child_alias) {
                let child_ctx = TileBuilderContext {
                    pseudo_cache: ctx.pseudo_cache,
                    nodes_by_alias: ctx.nodes_by_alias,
                    edges: ctx.edges,
                    resourceinstance_id: ctx.resourceinstance_id.clone(),
                    depth: ctx.depth + 1,
                    max_depth: ctx.max_depth,
                    visited_aliases: ctx.visited_aliases,
                    nodes_by_id: ctx.nodes_by_id.clone(),
                };
                pseudo_list.collect_tiles(&child_ctx, tiles);
            }
        }
    }
}

/// The key tiles are ordered by, with a stable sort: by `sortorder`, those
/// without one after the numbered ones; ties keep their load order.
pub(crate) fn sortorder_key(sortorder: Option<i32>) -> (bool, i32) {
    (sortorder.is_none(), sortorder.unwrap_or(0))
}

/// A value's key: its tile's (no tile counts as unnumbered).
fn value_sortorder_key(value: &PseudoValueCore) -> (bool, i32) {
    sortorder_key(value.tile.as_ref().and_then(|t| t.sortorder))
}

impl PseudoListCore {
    /// Create a new empty PseudoListCore
    pub fn new(node_alias: String) -> Self {
        PseudoListCore {
            node_alias,
            values: Vec::new(),
            is_loaded: false,
            is_single: false,
        }
    }

    /// Create a new empty PseudoListCore with explicit is_single flag
    pub fn new_with_cardinality(node_alias: String, is_single: bool) -> Self {
        PseudoListCore {
            node_alias,
            values: Vec::new(),
            is_loaded: false,
            is_single,
        }
    }

    /// Create from values, put in tile sortorder
    pub fn from_values(node_alias: String, values: Vec<PseudoValueCore>) -> Self {
        Self::from_values_with_cardinality(node_alias, values, false)
    }

    /// Create from values, put in tile sortorder, with explicit is_single flag
    pub fn from_values_with_cardinality(
        node_alias: String,
        mut values: Vec<PseudoValueCore>,
        is_single: bool,
    ) -> Self {
        values.sort_by_key(value_sortorder_key);
        PseudoListCore {
            node_alias,
            values,
            is_loaded: true,
            is_single,
        }
    }

    /// Merge another PseudoListCore into this one, keeping tile sortorder
    /// (on ties, this list's values first)
    pub fn merge(&mut self, mut other: PseudoListCore) {
        self.values.append(&mut other.values);
        self.values.sort_by_key(value_sortorder_key);
    }

    /// Add a value in tile sortorder, after any with the same key
    pub fn push(&mut self, value: PseudoValueCore) {
        let key = value_sortorder_key(&value);
        let at = self
            .values
            .partition_point(|v| value_sortorder_key(v) <= key);
        self.values.insert(at, value);
    }

    /// Convert to JSON
    pub fn to_json(&self, ctx: &VisitorContext<PseudoListCore>) -> Value {
        if self.values.is_empty() {
            return Value::Null;
        }

        // Values are already in tile sortorder.
        if self.is_single {
            if let Some(first) = self.values.first() {
                return to_json_generic(first, ctx);
            }
            return Value::Null;
        }

        let arr: Vec<Value> = self
            .values
            .iter()
            .map(|v| to_json_generic(v, ctx))
            .filter(|v| !v.is_null())
            .collect();

        if arr.is_empty() {
            Value::Null
        } else {
            Value::Array(arr)
        }
    }

    /// Collect tiles from all values
    pub fn collect_tiles(&self, ctx: &TileBuilderContext, tiles: &mut TileBuilderMap) {
        for value in &self.values {
            value.collect_tiles(ctx, tiles);
        }
    }
}

// =============================================================================
// Trait implementations for core types
// =============================================================================

impl PseudoValueLike for PseudoValueCore {
    fn tile(&self) -> &Option<Arc<StaticTile>> {
        &self.tile
    }

    fn node(&self) -> &Arc<StaticNode> {
        &self.node
    }

    fn is_inner(&self) -> bool {
        self.is_inner
    }

    fn is_outer(&self) -> bool {
        self.is_outer()
    }

    fn datatype(&self) -> &str {
        self.datatype()
    }

    fn serialize_own_value(
        &self,
        serialization_options: &SerializationOptions,
        serialization_context: Option<&SerializationContext>,
    ) -> Value {
        self.serialize_own_value(serialization_options, serialization_context)
    }

    fn has_children(&self, edges: &HashMap<String, Vec<String>>) -> bool {
        self.has_children(edges)
    }

    fn inner(&self) -> Option<&Self> {
        self.inner.as_ref().map(|b| b.as_ref())
    }
}

impl PseudoListLike for PseudoListCore {
    type Value = PseudoValueCore;

    fn values(&self) -> &[Self::Value] {
        &self.values
    }

    fn is_single(&self) -> bool {
        self.is_single
    }

    fn values_count(&self) -> usize {
        self.values.len()
    }
}

impl TileBuilder {
    /// Create from an existing StaticTile
    pub fn from_tile(tile: &StaticTile) -> Self {
        TileBuilder {
            tileid: tile.tileid.clone(),
            nodegroup_id: tile.nodegroup_id.clone(),
            parenttile_id: tile.parenttile_id.clone(),
            resourceinstance_id: tile.resourceinstance_id.clone(),
            sortorder: tile.sortorder,
            data: BTreeMap::new(),
        }
    }

    /// Convert to StaticTile
    pub fn to_static_tile(&self) -> StaticTile {
        let mut tile = StaticTile::new_empty(self.nodegroup_id.clone());
        tile.tileid = self.tileid.clone();
        tile.parenttile_id = self.parenttile_id.clone();
        tile.resourceinstance_id = self.resourceinstance_id.clone();
        tile.sortorder = self.sortorder;
        tile.data = self.data.clone();
        tile
    }
}

/// Whether a list entry with `tile` (`None`: a synthetic entry) matches: its
/// tile passes [`matches_tile_filter`], or, synthetic, the parent is the root.
/// The one rule every `matching_entries` applies.
pub fn entry_matches(
    tile: Option<&Arc<StaticTile>>,
    parent_tile_id: Option<&String>,
    nodegroup_id: Option<&String>,
    parent_nodegroup_id: Option<&String>,
) -> bool {
    match tile {
        Some(tile) => matches_tile_filter(tile, parent_tile_id, nodegroup_id, parent_nodegroup_id),
        // Synthetic entries (no tile) match when at root level: they are
        // made for parent semantic collectors that have no tile of their own.
        None => parent_tile_id.is_none(),
    }
}

/// The positions [`entry_matches`] can accept under `parent_tile_id`, from a
/// list's [`TilePositions`]: the entry's tile is the parent, or under it;
/// under the root, those under no tile, or with no tile or tile id. Tiles
/// under no tile also match a parent tile in another nodegroup
/// (`matches_tile_filter`'s fallback, which needs the parent's nodegroup
/// given and different), so they are candidates only then: in the parent's
/// own nodegroup they would make every read test them all.
fn entry_candidates(
    index: &TilePositions,
    parent_tile_id: Option<&String>,
    nodegroup_id: Option<&String>,
    parent_nodegroup_id: Option<&String>,
) -> Vec<usize> {
    let fallback = parent_nodegroup_id.is_some_and(|p| nodegroup_id != Some(p));
    match parent_tile_id {
        Some(parent) => merged(&[
            index.with_id(parent),
            index.under(Some(parent)),
            if fallback { index.under(None) } else { &[] },
        ]),
        None => merged(&[index.under(None), index.without_id()]),
    }
}

/// Each list's [`TilePositions`], by alias, for one tree conversion: built the
/// first time a list is matched, shared by a [`VisitorContext`] and its
/// children. The pseudo cache must not change while it is in use (it lives
/// as long as the context that reads it).
#[derive(Clone, Default)]
pub struct ChildMatchIndex(crate::shared_mut::SharedMut<HashMap<String, Arc<TilePositions>>>);

impl std::fmt::Debug for ChildMatchIndex {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("ChildMatchIndex")
    }
}

impl ChildMatchIndex {
    /// Lists up to this long are matched by testing every entry: indexing
    /// them costs more (~10% of a 200-tile resource's conversion, measured
    /// with `child_nodes_bench`).
    const SCAN_BELOW: usize = 32;

    /// `list`'s (alias `alias`) entries matching the given parent: its own
    /// `matching_entries`, over the indexed candidates if the list is long.
    pub fn matching<'l, L: PseudoListLike>(
        &self,
        alias: &str,
        list: &'l L,
        parent_tile_id: Option<&String>,
        nodegroup_id: Option<&String>,
        parent_nodegroup_id: Option<&String>,
    ) -> Vec<&'l L::Value> {
        if list.values().len() <= Self::SCAN_BELOW {
            return list.matching_entries(None, parent_tile_id, nodegroup_id, parent_nodegroup_id);
        }
        self.indexed(
            alias,
            list,
            parent_tile_id,
            nodegroup_id,
            parent_nodegroup_id,
        )
    }

    /// [`matching`](Self::matching) over the indexed candidates, whatever the
    /// list's length.
    pub fn indexed<'l, L: PseudoListLike>(
        &self,
        alias: &str,
        list: &'l L,
        parent_tile_id: Option<&String>,
        nodegroup_id: Option<&String>,
        parent_nodegroup_id: Option<&String>,
    ) -> Vec<&'l L::Value> {
        let cached = self.0.read().ok().and_then(|m| m.get(alias).cloned());
        let index = match cached {
            Some(index) => index,
            None => {
                let tiles = list.values().iter().map(|v| v.tile().as_deref());
                let index = Arc::new(TilePositions::of(tiles));
                if let Ok(mut by_alias) = self.0.write() {
                    by_alias.insert(alias.to_string(), Arc::clone(&index));
                }
                index
            }
        };
        let candidates =
            entry_candidates(&index, parent_tile_id, nodegroup_id, parent_nodegroup_id);
        list.matching_entries(
            Some(&candidates),
            parent_tile_id,
            nodegroup_id,
            parent_nodegroup_id,
        )
    }
}

/// A context's `nodes_by_alias` by node id, for finding each child the
/// model's edges name: built the first time a child is looked up, shared by a
/// [`VisitorContext`] and its children. Without it, every child lookup scanned
/// every node.
#[derive(Clone, Default)]
pub struct NodesById<'a>(crate::shared_mut::SharedMut<Option<Arc<NodeIdMap<'a>>>>);

type NodeIdMap<'a> = HashMap<&'a str, &'a Arc<StaticNode>>;

impl std::fmt::Debug for NodesById<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("NodesById")
    }
}

impl<'a> NodesById<'a> {
    /// The node with id `id` among `nodes` (the context's `nodes_by_alias`,
    /// the same every call).
    pub fn get(
        &self,
        nodes: &'a HashMap<String, Arc<StaticNode>>,
        id: &str,
    ) -> Option<&'a Arc<StaticNode>> {
        let cached = self.0.read().ok().and_then(|m| m.clone());
        let by_id = match cached {
            Some(by_id) => by_id,
            None => {
                let by_id: Arc<HashMap<_, _>> = Arc::new(
                    nodes
                        .values()
                        .map(|node| (node.nodeid.as_str(), node))
                        .collect(),
                );
                if let Ok(mut cached) = self.0.write() {
                    *cached = Some(Arc::clone(&by_id));
                }
                by_id
            }
        };
        by_id.get(id).copied()
    }
}

/// Check if a tile matches the parent tile filter for matching_entries
///
/// This predicate is used by `matching_entries` in both WASM and Core
/// to filter tiles based on their relationship to a parent tile.
///
/// Returns true if:
/// 1. Tile's nodegroup matches the expected nodegroup AND
/// 2. One of:
///    - Tile's tileid equals parent_tile_id (same tile)
///    - Tile's parenttile_id equals parent_tile_id (child tile)
///    - Both parent_tile_id and tile's parenttile_id are None (root level)
///    - Tile's parenttile_id is None and child is in different nodegroup than parent (fallback)
pub fn matches_tile_filter(
    tile: &StaticTile,
    parent_tile_id: Option<&String>,
    nodegroup_id: Option<&String>,
    parent_nodegroup_id: Option<&String>,
) -> bool {
    if let Some(ng) = nodegroup_id {
        if &tile.nodegroup_id == ng {
            // Tile's tileid equals parent_tile_id (same tile)
            if tile.tileid.as_ref() == parent_tile_id {
                return true;
            }
            // Tile's parenttile_id equals parent_tile_id (child tile)
            if tile.parenttile_id.is_some() && tile.parenttile_id.as_ref() == parent_tile_id {
                return true;
            }
            // Both are None (root level)
            if parent_tile_id.is_none() && tile.parenttile_id.is_none() {
                return true;
            }
            // Fallback: If tile has no parenttile_id but is in the correct nodegroup,
            // allow matching. This handles business data that doesn't set parenttile_id
            // on child tiles.
            // IMPORTANT: Only apply this fallback when child is in a DIFFERENT nodegroup
            // than the parent. When same nodegroup, we need exact tileid match (handled above).
            let is_different_nodegroup = match parent_nodegroup_id {
                Some(parent_ng) => ng != parent_ng,
                // When parent_nodegroup_id is not provided but parent_tile_id IS provided,
                // we can't confirm different nodegroup, so don't use fallback.
                // (Root level case where both are None is handled above)
                None => false,
            };
            if tile.parenttile_id.is_none() && parent_tile_id.is_some() && is_different_nodegroup {
                return true;
            }
        }
    }
    false
}

// =============================================================================
// Generic visitor functions - work with any PseudoValueLike/PseudoListLike
// =============================================================================

/// Generic semantic_to_json function that works with any PseudoValueLike type
///
/// This is the extracted traversal logic that was duplicated between core and WASM.
/// Now both can delegate to this single implementation.
pub fn semantic_to_json<V, L>(value: &V, ctx: &VisitorContext<L>) -> Value
where
    V: PseudoValueLike,
    L: PseudoListLike<Value = V>,
{
    let mut obj = Map::new();

    let parent_tile_id = value.tile().as_ref().and_then(|t| t.tileid.clone());
    let parent_nodegroup_id = value.node().nodegroup_id.clone();

    let child_node_ids = match ctx.edges.get(&value.node().nodeid) {
        Some(ids) => ids,
        None => {
            return Value::Object(obj);
        }
    };

    for child_node_id in child_node_ids {
        let child_node = match ctx.nodes_by_id.get(ctx.nodes_by_alias, child_node_id) {
            Some(n) => n,
            None => {
                continue;
            }
        };

        let child_alias = match &child_node.alias {
            Some(alias) if !alias.is_empty() => alias,
            _ => {
                continue;
            }
        };
        // A transient node is a display artifact: in display output only.
        if child_node.is_transient()
            && !(ctx.serialization_options.is_display() || ctx.serialization_options.is_render())
        {
            continue;
        }

        let pseudo_list = match ctx.pseudo_cache.get(child_alias) {
            Some(list) => list,
            None => {
                continue;
            }
        };

        let matching_values = ctx.matches.matching(
            child_alias,
            pseudo_list,
            parent_tile_id.as_ref(),
            child_node.nodegroup_id.as_ref(),
            parent_nodegroup_id.as_ref(),
        );

        if matching_values.is_empty() {
            continue;
        }

        let child_ctx = ctx.child();
        // A value to show: not null, and not an empty object that has no tile
        // of its own: a tile-less placeholder (for a nodegroup with no tiles),
        // or a semantic node in its parent's tile, with nothing under it.
        // Arches writes neither (label-based graph v2's
        // `is_valid_semantic_node`). A placeholder holding orphaned child
        // tiles is shown.
        let semantic_in_parent_tile = child_node.datatype == "semantic"
            && child_node.nodegroup_id.as_deref() != Some(child_node.nodeid.as_str());
        let shown = |v: &V| -> Option<Value> {
            let json = to_json_generic(v, &child_ctx);
            let empty_without_tile = (v.tile().is_none() || semantic_in_parent_tile)
                && json.as_object().is_some_and(Map::is_empty);
            (!json.is_null() && !empty_without_tile).then_some(json)
        };

        if pseudo_list.is_single() {
            // Single-cardinality node: serialize as a direct value
            if let Some(json_value) = matching_values.first().and_then(|v| shown(v)) {
                obj.insert(child_alias.clone(), json_value);
            }
        } else {
            // Multi-cardinality (collector) node: always serialize as array,
            // even with only 1 matching value. Consumers expect array access (e.g. [0]).
            let arr: Vec<Value> = matching_values.iter().filter_map(|v| shown(v)).collect();

            if !arr.is_empty() {
                obj.insert(child_alias.clone(), Value::Array(arr));
            }
        }
    }

    Value::Object(obj)
}

/// Build a per-node SerializationContext and serialize the value's own tile_data.
///
/// This looks up node config from the context's NodeConfigManager and creates
/// a SerializationContext with the node-specific config plus shared resolvers.
fn serialize_leaf_value<V, L>(value: &V, ctx: &VisitorContext<L>) -> Value
where
    V: PseudoValueLike,
    L: PseudoListLike<Value = V>,
{
    // Rendered text (a string with value parts) shows each part as its own
    // datatype, by its own node's config.
    if value.datatype() == "string" && ctx.serialization_options.is_display_like() {
        let shown = value
            .tile()
            .as_ref()
            .and_then(|tile| tile.data.get(&value.node().nodeid))
            .and_then(|data| {
                crate::rendered_text::show(
                    data,
                    &ctx.serialization_options,
                    &ctx.serialization_context,
                    ctx.node_config_manager,
                )
            });
        if let Some(text) = shown {
            return Value::String(text);
        }
    }
    // In the render tree, its leaf with each part's.
    if value.datatype() == "string" && ctx.serialization_options.is_render() {
        let rendered = value
            .tile()
            .as_ref()
            .and_then(|tile| tile.data.get(&value.node().nodeid))
            .and_then(|data| {
                crate::rendered_text::render(
                    data,
                    &ctx.serialization_options,
                    &ctx.serialization_context,
                    ctx.node_config_manager,
                )
            });
        if let Some(leaf) = rendered {
            return leaf;
        }
    }
    let node_config = ctx
        .node_config_manager
        .and_then(|ncm| ncm.get(&value.node().nodeid));
    let per_node_ctx = ctx.serialization_context.with_node_config(node_config);
    // An extension value whose leaf was asked for with its node's others.
    if let Some(render_leaves) = ctx.render_leaves.filter(|_| !value.is_inner()) {
        let node = &value.node().nodeid;
        let data = value.tile().as_ref().and_then(|tile| tile.data.get(node));
        if let Some((data, asked)) =
            data.and_then(|data| Some((data, render_leaves.get(node, data)?)))
        {
            return match asked {
                Some(leaf) => leaf.clone(),
                None => crate::type_serialization::render::render_value_unasked(
                    value.datatype(),
                    data,
                    &ctx.serialization_options,
                    &per_node_ctx,
                )
                .unwrap_or(Value::Null),
            };
        }
    }
    value.serialize_own_value(&ctx.serialization_options, Some(&per_node_ctx))
}

/// Generic outer_to_json function that works with any PseudoValueLike type
pub fn outer_to_json<V, L>(value: &V, ctx: &VisitorContext<L>) -> Value
where
    V: PseudoValueLike,
    L: PseudoListLike<Value = V>,
{
    let own_value = serialize_leaf_value(value, ctx);

    if let Some(inner) = value.inner() {
        let children_json = semantic_to_json(inner, ctx);
        return ctx
            .serialization_options
            .merge_outer_with_children(own_value, children_json);
    }

    own_value
}

/// Generic non_semantic_with_children_to_json function
pub fn non_semantic_with_children_to_json<V, L>(value: &V, ctx: &VisitorContext<L>) -> Value
where
    V: PseudoValueLike,
    L: PseudoListLike<Value = V>,
{
    let own_value = serialize_leaf_value(value, ctx);
    let children_json = semantic_to_json(value, ctx);
    ctx.serialization_options
        .merge_outer_with_children(own_value, children_json)
}

/// Generic to_json function that works with any PseudoValueLike type
///
/// This is the main entry point for converting a pseudo value to JSON.
/// Both core and WASM can delegate to this function.
pub fn to_json_generic<V, L>(value: &V, ctx: &VisitorContext<L>) -> Value
where
    V: PseudoValueLike,
    L: PseudoListLike<Value = V>,
{
    if ctx.depth > ctx.max_depth {
        return Value::Null;
    }

    // Handle outer nodes with inner (non-semantic with children)
    if value.is_outer() {
        return outer_to_json(value, ctx);
    }

    // Handle inner nodes (synthetic semantic)
    if value.is_inner() {
        return semantic_to_json(value, ctx);
    }

    let datatype = value.datatype();

    // Pure semantic nodes - traverse children
    if datatype == "semantic" {
        return semantic_to_json(value, ctx);
    }

    // Non-semantic nodes WITH children (outer pattern without explicit inner)
    if value.has_children(ctx.edges) {
        return non_semantic_with_children_to_json(value, ctx);
    }

    // Leaf nodes - build per-node context for display/search resolution
    serialize_leaf_value(value, ctx)
}
