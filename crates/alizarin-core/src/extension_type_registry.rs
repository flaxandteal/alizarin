//! Unified extension type registry for custom datatype handlers.
//!
//! This module provides a platform-agnostic registry for extension type handlers
//! that can be used by both WASM and Python bindings. Extensions can register
//! handlers for custom datatypes. The trait exposes six capabilities:
//!
//! - **Coercion**: Transform input values during ETL (tree → tiles)
//! - **Display rendering**: Convert tile data to display strings
//! - **Search rendering**: Convert tile data to search-indexable JSON
//! - **Marker resolution**: Resolve references/lookups in tile data
//! - **Validation**: Check values against node constraints during tree → tiles
//! - **Index spec**: Report how the datatype's value is head-indexed
//!
//! # Architecture
//!
//! The registry stores handlers implementing the `ExtensionTypeHandler` trait.
//! Platform-specific bindings (WASM, Python) wrap their native callbacks
//! (JS functions, Python callables) to implement this trait.
//!
//! ```text
//! ┌─────────────────────────────────────────────────────────────┐
//! │                    ExtensionTypeRegistry                     │
//! │                    (alizarin-core)                          │
//! └─────────────────────────────────────────────────────────────┘
//!                              │
//!              ┌───────────────┼───────────────┐
//!              │               │               │
//!              ▼               ▼               ▼
//!     ┌─────────────┐  ┌─────────────┐  ┌─────────────┐
//!     │ WASM Handler │  │ Python Handler│  │ Future...  │
//!     │ (JS callback)│  │ (C ABI)       │  │            │
//!     └─────────────┘  └─────────────┘  └─────────────┘
//! ```
//!
//! # Example
//!
//! ```ignore
//! use alizarin_core::extension_type_registry::{
//!     ExtensionTypeRegistry, ExtensionTypeHandler, HandlerCapabilities,
//! };
//!
//! // Create registry
//! let mut registry = ExtensionTypeRegistry::new();
//!
//! // Register a handler
//! registry.register("my-custom-type", Arc::new(MyHandler));
//!
//! // Use in coercion/serialization
//! if let Some(handler) = registry.get("my-custom-type") {
//!     let result = handler.coerce(&value, None)?;
//! }
//! ```

use serde_json::Value;
use std::collections::HashMap;
use std::sync::Arc;

use crate::type_coercion::CoercionResult;

/// An extension handler's coercion as the bindings return it: the tile value,
/// the display value, and any warnings (always present, maybe empty).
#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExtensionCoercion {
    pub tile_data: Value,
    pub display_value: Value,
    pub warnings: Vec<String>,
}
use crate::type_serialization::SerializationContext;

/// Moves on whenever a datatype handler is registered or removed (by any
/// binding), so anything caching a handler's answers can tell they may be
/// stale; see `node_config::DisplayAsListCache`.
static HANDLERS_GENERATION: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// The current handlers generation.
pub fn handlers_generation() -> u64 {
    HANDLERS_GENERATION.load(std::sync::atomic::Ordering::Relaxed)
}

/// Record that the registered handlers changed (a registration or removal).
pub fn bump_handlers_generation() {
    HANDLERS_GENERATION.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
}

/// Describes what capabilities an extension handler provides.
///
/// Not all handlers need to implement all capabilities. For example,
/// a simple type might only need coercion, while a reference type
/// exercises most of them.
#[derive(Debug, Clone, Default)]
pub struct HandlerCapabilities {
    /// Can transform input values during ETL (tree → tiles)
    pub can_coerce: bool,
    /// Can render tile data to display strings
    pub can_render_display: bool,
    /// Can render tile data to search-indexable JSON
    pub can_render_search: bool,
    /// Can resolve markers (e.g., reference labels from RDM)
    pub can_resolve_markers: bool,
    /// Can produce an index spec (index class + keys) for head indexing.
    ///
    /// A handler that sets this owns the decision of how its datatype is
    /// head-indexed — the core emitter routes through `index_spec` instead
    /// of any hardcoded per-datatype logic.
    pub can_index: bool,
    /// Participates in value validation during tree→tiles. The validation pass
    /// only calls `validate` on handlers that set this, so a handler with no
    /// constraints need not be visited. Validation is Rust-native (the pass runs
    /// entirely on the core side — no per-value FFI round-trip to Python/JS).
    pub can_validate: bool,
}

impl HandlerCapabilities {
    /// Create capabilities for a coercion-only handler.
    pub fn coercion_only() -> Self {
        Self {
            can_coerce: true,
            can_render_display: false,
            can_render_search: false,
            can_resolve_markers: false,
            can_index: false,
            can_validate: false,
        }
    }

    /// Create capabilities for a display-only handler.
    pub fn display_only() -> Self {
        Self {
            can_coerce: false,
            can_render_display: true,
            can_render_search: false,
            can_resolve_markers: false,
            can_index: false,
            can_validate: false,
        }
    }

    /// Create capabilities for a full handler (all capabilities).
    pub fn full() -> Self {
        Self {
            can_coerce: true,
            can_render_display: true,
            can_render_search: false,
            can_resolve_markers: true,
            can_index: true,
            can_validate: true,
        }
    }
}

/// Defined in the extension API, so an extension needs no core to produce
/// them (see `notes/extension-interface-split.md`).
pub use alizarin_extension_api::{ExtensionError, IndexClass, IndexSpec, ValidationResult};

/// The result of removing values from a fold summary
/// ([`ExtensionTypeHandler::fold_remove`]).
#[derive(Debug, Clone, PartialEq)]
pub struct RemoveStep {
    /// The summary without the removed values.
    pub summary: Value,
    /// `false` if a removed value touched a bound that was kept, so the summary
    /// may now be a superset of the true one.
    pub exact: bool,
}

/// Trait for extension type handlers.
///
/// Implementations wrap platform-specific callbacks (JS functions, Python callables)
/// to provide a unified interface for custom datatype handling.
///
/// # Required Methods
///
/// Only `capabilities()` is strictly required. Other methods have default
/// implementations that return errors or pass-through values.
///
/// # Thread Safety
///
/// Handlers must be `Send + Sync` to allow use in multi-threaded contexts
/// (e.g., Rayon parallel iteration in batch processing).
pub trait ExtensionTypeHandler: Send + Sync {
    /// Returns what this handler can do.
    fn capabilities(&self) -> HandlerCapabilities;

    /// Coerce an input value during ETL.
    ///
    /// # Arguments
    /// * `value` - The input value to coerce
    /// * `config` - Optional node configuration (e.g., collection ID for concepts)
    ///
    /// # Returns
    /// `CoercionResult` with `tile_data` (for storage) and `display_value` (for display)
    fn coerce(
        &self,
        value: &Value,
        _config: Option<&Value>,
    ) -> Result<CoercionResult, ExtensionError> {
        // Default: pass through unchanged
        Ok(CoercionResult::success(value.clone(), value.clone()))
    }

    /// Render tile data to a display string.
    ///
    /// # Arguments
    /// * `tile_data` - The tile data (may be a resolved object, or a bare id /
    ///   `__needs_rdm_lookup` marker that this handler resolves via `ctx`)
    /// * `language` - The language code for localization
    /// * `ctx` - Optional serialization context, carrying the `ExternalResolver`
    ///   and per-node config. This is what lets an extension type resolve its own
    ///   ids to labels — symmetric with how built-in `concept` serialization reads
    ///   `ctx.external_resolver`. `None` in contexts that render pre-resolved data.
    ///
    /// # Returns
    /// `Some(String)` if rendered, `None` to use default rendering
    fn render_display(
        &self,
        _tile_data: &Value,
        _language: &str,
        _ctx: Option<&SerializationContext>,
    ) -> Result<Option<String>, ExtensionError> {
        // Default: no custom rendering
        Ok(None)
    }

    /// Render tile data to search-indexable JSON.
    ///
    /// Unlike `render_display` which returns a string, this returns a JSON Value
    /// suitable for search indexing. Falls back to `render_display` (wrapped as
    /// `Value::String`) if not implemented.
    ///
    /// # Arguments
    /// * `tile_data` - The resolved tile data
    /// * `language` - The language code for localization
    ///
    /// # Returns
    /// `Some(Value)` if rendered, `None` to fall back to display rendering
    fn render_search(
        &self,
        _tile_data: &Value,
        _language: &str,
    ) -> Result<Option<Value>, ExtensionError> {
        // Default: no custom search rendering (falls back to display)
        Ok(None)
    }

    /// Whether [`render_leaves`](Self::render_leaves) is implemented, so a
    /// render collects this datatype's values for it.
    fn can_render_leaves(&self) -> bool {
        false
    }

    /// Render a batch of one node's tile values as their render leaves
    /// (`{"@kind", ...}`, or a list of them), so core's renderers can link
    /// them: e.g. a reference as a `concept_value` with its item's id and URI.
    /// One entry per value, in order; `None` gives that value a `text` leaf
    /// from [`render_display`](Self::render_display). `config` is the node's
    /// raw config. A render asks once per node, each distinct value once, so
    /// a handler across a boundary (WASM's JS) is crossed once per node.
    fn render_leaves(
        &self,
        values: &[&Value],
        _language: &str,
        _config: Option<&Value>,
    ) -> Result<Vec<Option<Value>>, ExtensionError> {
        Ok(vec![None; values.len()])
    }

    /// Produce an index spec (index class + keys) for a tile value.
    ///
    /// The handler owns the mapping from its datatype's tile value to a
    /// domain-agnostic [`IndexSpec`] — including resolving which
    /// collection/vocabulary its concept keys belong to from `config`.
    /// This is why `config` is threaded here: collection resolution is the
    /// handler's job, not the core emitter's.
    ///
    /// # Arguments
    /// * `tile_data` - The tile value to extract index keys from
    /// * `config` - Optional node configuration (e.g., collection id)
    ///
    /// # Returns
    /// `Some(IndexSpec)` if this handler indexes the value, `None` to defer
    /// to the caller's built-in handling.
    fn index_spec(
        &self,
        _tile_data: &Value,
        _config: Option<&Value>,
    ) -> Result<Option<IndexSpec>, ExtensionError> {
        // Default: no index spec (handler does not participate in indexing)
        Ok(None)
    }

    /// Validate a single value for this datatype during tree→tiles.
    ///
    /// Mirrors [`coerce`](Self::coerce): `value` is the (coerced) tile value and
    /// `config` is the node configuration (required flags, regex, min/max,
    /// allowed collections, …). RDM/graph context is reached the same way
    /// `coerce` reaches it (the global RDM cache), so no extra params are needed.
    /// Runs entirely on the core side — no per-value FFI round-trip.
    ///
    /// # Returns
    /// A [`ValidationResult`]. The default accepts everything (a handler with no
    /// constraints); `Err` is reserved for a handler that could not run at all.
    fn validate(
        &self,
        _value: &Value,
        _config: Option<&Value>,
    ) -> Result<ValidationResult, ExtensionError> {
        Ok(ValidationResult::valid())
    }

    /// This datatype's node config, normalised from the node's raw `config`, or
    /// `None` (the default) if the handler doesn't expose one.
    ///
    /// Core models only its own datatypes' configs; an extension owns its own.
    /// The result is JSON the extension defines (e.g. CLM's `reference` gives
    /// its collection id and `multiValue`), returned as-is by every binding's
    /// `getExtensionConfig`.
    fn node_config(&self, _config: &Value) -> Option<Value> {
        None
    }

    /// Whether a node of this datatype may take config `new`: `Err` with the
    /// reason refuses it. `old` is the node's current raw config, or `None`
    /// for a new node or one changing to this datatype. Graph mutations ask
    /// before they add a node, replace its config or change its datatype.
    /// The default accepts any config.
    fn check_node_config(&self, _old: Option<&Value>, _new: &Value) -> Result<(), String> {
        Ok(())
    }

    /// One config from those a graph's layers give a node of this datatype
    /// (`configs`, topmost first, each set and no two the same); an error is
    /// why they can't be merged. `None` (the default): the datatype has no
    /// merge, and the layers conflict.
    fn merge_node_configs(&self, _configs: &[Value]) -> Option<Result<Value, String>> {
        None
    }

    /// The collection this datatype's values come from, given the node's raw
    /// `config`, or `None` if it has none. Label resolution uses it to map an
    /// extension node to the collection its labels resolve in; core reads only
    /// its own datatypes' config keys.
    ///
    /// The default reads `collectionId` from [`node_config`](Self::node_config),
    /// so handlers across the C ABI, wasm and Python need no separate hook.
    fn collection_id(&self, config: &Value) -> Option<String> {
        self.node_config(config)?
            .get("collectionId")?
            .as_str()
            .map(str::to_string)
    }

    /// Whether [`rewrite_concepts`](Self::rewrite_concepts) is implemented
    /// (default `false`): a realignment that deletes or relabels a concept of
    /// a collection this datatype draws from is refused without it.
    fn can_rewrite_concepts(&self) -> bool {
        false
    }

    /// Rewrite the concepts a value holds after a term list changes, or
    /// `None` if it holds none of them. `rewrite` is `{"replace": {concept id:
    /// concept id or null}, "concepts": {concept id: {id, uri, pref_label}}}`:
    /// each concept the value holds that `replace` names becomes that one
    /// (null: dropped), and each it then holds that `concepts` names takes
    /// that concept's labels and URI wherever the value keeps a copy (clm's
    /// references do). The default can't.
    fn rewrite_concepts(
        &self,
        _value: &Value,
        _config: Option<&Value>,
        _rewrite: &Value,
    ) -> Result<Option<Value>, ExtensionError> {
        Err(ExtensionError::new("this handler can't rewrite concepts"))
    }

    /// Whether a display of this datatype is a list of labels, one per item,
    /// rather than one string, given the node's raw `config` (default `false`).
    ///
    /// Gates on config, not on whether the value happens to be an array, so a
    /// single-valued node stays scalar however its value is stored.
    fn display_as_list(&self, _config: Option<&Value>) -> bool {
        false
    }

    /// The empty summary for folding values of this datatype, or `None` if the
    /// datatype has no summary (the default).
    ///
    /// Folding reduces many values of one datatype into one summary (a bbox, a
    /// `[min, max]`, …) — see [`crate::datatype_fold`]. A handler that returns `Some`
    /// here must also implement [`fold`](Self::fold) and
    /// [`fold_merge`](Self::fold_merge), and the three must form a monoid:
    /// merging is associative, and the identity changes nothing, so a fold gives
    /// the same summary whatever order values or partial folds arrive in.
    /// Summaries are JSON so they serialise identically on every backend.
    fn fold_identity(&self, _config: Option<&Value>) -> Option<Value> {
        None
    }

    /// Fold a batch of (non-null) values into `acc`.
    ///
    /// Takes a batch rather than one value so a foreign handler is called once
    /// per batch, not once per value. `Err` fails the whole fold: a value that
    /// can't be summarised is a data error, not something to skip.
    fn fold(
        &self,
        acc: Value,
        _values: &[&Value],
        _config: Option<&Value>,
    ) -> Result<Value, ExtensionError> {
        Ok(acc)
    }

    /// Merge two summaries (from folds over disjoint sets of values).
    fn fold_merge(
        &self,
        a: Value,
        _b: Value,
        _config: Option<&Value>,
    ) -> Result<Value, ExtensionError> {
        Ok(a)
    }

    /// Remove previously folded values from `acc`, or `Ok(None)` (the default)
    /// if this datatype can't, in which case the caller must re-fold.
    ///
    /// Return `exact: false` when a removed value touched a bound (e.g. it was
    /// the minimum): keep that bound, so the summary is a superset of the true
    /// one, and core marks it loose until a re-fold tightens it. Core records
    /// looseness as `"loose": true` on the summary, so a removable summary must
    /// be a JSON object and must not use the key `loose` itself; handlers never
    /// see or set it.
    fn fold_remove(
        &self,
        _acc: Value,
        _values: &[&Value],
        _config: Option<&Value>,
    ) -> Result<Option<RemoveStep>, ExtensionError> {
        Ok(None)
    }

    /// Whether any value folded into `summary` could match `predicate`. Must be
    /// **conservative**: `false` only when no such value can exist, so a caller
    /// can safely skip everything the summary covers (e.g. drop a layer whose
    /// extent misses a query). The default, and the answer for any predicate the
    /// handler doesn't recognise, is `true` ("maybe").
    ///
    /// `summary` never carries core's loose flag (it's stripped); a loose summary
    /// is still a superset, so answering from its bounds stays safe. Predicate
    /// shapes core defines: `{"range": {"min": v, "max": v}}` (inclusive, either
    /// end optional, values of this datatype) and `{"bbox": [minx, miny, maxx,
    /// maxy]}`.
    fn fold_may_match(
        &self,
        _summary: &Value,
        _predicate: &Value,
        _config: Option<&Value>,
    ) -> bool {
        true
    }

    /// Resolve markers in tile data (e.g., fetch reference labels).
    ///
    /// Some datatypes store IDs that need to be resolved to full objects
    /// with labels, etc. This method performs that resolution.
    ///
    /// # Arguments
    /// * `tile_data` - The tile data potentially containing markers
    /// * `language` - The language code for localization
    /// * `config` - The node's raw config (where a collection is named), if any
    /// * `concepts` - Where a collection's concepts are looked up
    ///   ([`ConceptSources::cache_for`](crate::label_resolution::ConceptSources::cache_for)):
    ///   the caller's cache, the global RDM cache, or a CSV build's collections
    ///
    /// The result must depend only on these arguments: a batch conversion
    /// resolves each distinct value of a node once and reuses the result for
    /// every repeat.
    ///
    /// # Returns
    /// The resolved tile data, or `None` if nothing changed (most values:
    /// nothing to copy or compare)
    fn resolve_markers(
        &self,
        _tile_data: &Value,
        _language: &str,
        _config: Option<&Value>,
        _concepts: &crate::label_resolution::ConceptSources,
    ) -> Result<Option<Value>, ExtensionError> {
        Ok(None)
    }

    /// What `tile_data` needs kept in a resource's value cache (`__cache`)
    /// for a reader to render it without fetching: entries by store and key
    /// (`{"geo.styles": {"<styleId>": {...}}}`), the key being what the tile
    /// data holds, so an entry is kept once however many values use it. A
    /// loader takes them into its store, where a renderer finds them with
    /// [`extension_cache_entry`](crate::value_cache::extension_cache_entry).
    /// Related resources and concepts looked up through `lookups` are cached
    /// with core's own (an id not held is reported as an unknown reference).
    ///
    /// `None` (the default): what [`index_spec`](Self::index_spec) names is
    /// cached instead, `Link` keys as related resources and concept keys as
    /// concepts.
    fn cache_entries(
        &self,
        _tile_data: &Value,
        _config: Option<&Value>,
        _lookups: &crate::value_cache::CacheLookups,
    ) -> Result<Option<crate::value_cache::ExtensionEntries>, ExtensionError> {
        Ok(None)
    }

    /// Get a description of this handler (for debugging/documentation).
    fn description(&self) -> &str {
        "Extension type handler"
    }
}

/// Registry for extension type handlers.
///
/// Stores handlers by datatype name. Thread-safe for concurrent access.
#[derive(Clone)]
pub struct ExtensionTypeRegistry {
    handlers: HashMap<String, Arc<dyn ExtensionTypeHandler>>,
}

impl Default for ExtensionTypeRegistry {
    fn default() -> Self {
        Self::new()
    }
}

impl ExtensionTypeRegistry {
    /// Create a new empty registry.
    pub fn new() -> Self {
        Self {
            handlers: HashMap::new(),
        }
    }

    /// Register a handler for a datatype.
    ///
    /// # Arguments
    /// * `datatype` - The datatype name (e.g., "reference", "custom-type")
    /// * `handler` - The handler implementation
    pub fn register(
        &mut self,
        datatype: impl Into<String>,
        handler: Arc<dyn ExtensionTypeHandler>,
    ) {
        self.handlers.insert(datatype.into(), handler);
    }

    /// Unregister a handler for a datatype.
    ///
    /// # Returns
    /// The removed handler, if any
    pub fn unregister(&mut self, datatype: &str) -> Option<Arc<dyn ExtensionTypeHandler>> {
        self.handlers.remove(datatype)
    }

    /// Get the handler for a datatype.
    pub fn get(&self, datatype: &str) -> Option<&Arc<dyn ExtensionTypeHandler>> {
        self.handlers.get(datatype)
    }

    /// Check if a handler is registered for a datatype.
    pub fn has(&self, datatype: &str) -> bool {
        self.handlers.contains_key(datatype)
    }

    /// Whether `datatype`'s handler renders display strings: what
    /// [`Self::render_display`] needs to give anything but `None`.
    pub fn has_display_renderer(&self, datatype: &str) -> bool {
        self.handlers
            .get(datatype)
            .is_some_and(|h| h.capabilities().can_render_display)
    }

    /// Whether `datatype`'s handler resolves markers: what
    /// [`Self::resolve_markers`] needs to give anything but `None`.
    pub fn has_marker_resolver(&self, datatype: &str) -> bool {
        self.handlers
            .get(datatype)
            .is_some_and(|h| h.capabilities().can_resolve_markers)
    }

    /// List all registered datatype names.
    pub fn list(&self) -> Vec<&str> {
        self.handlers.keys().map(|s| s.as_str()).collect()
    }

    /// Get the number of registered handlers.
    pub fn len(&self) -> usize {
        self.handlers.len()
    }

    /// Check if the registry is empty.
    pub fn is_empty(&self) -> bool {
        self.handlers.is_empty()
    }

    /// [`Self::coerce`] as every binding's `extensionCoerce` /
    /// `coerce_with_extension` returns it: `None` without a handler that can
    /// coerce.
    pub fn coerce_output(
        &self,
        datatype: &str,
        value: &Value,
        config: Option<&Value>,
    ) -> Result<Option<ExtensionCoercion>, ExtensionError> {
        Ok(self
            .coerce(datatype, value, config)?
            .map(|result| ExtensionCoercion {
                tile_data: result.tile_data,
                display_value: result.display_value,
                warnings: result.warnings,
            }))
    }

    /// Coerce a value using the registered handler, if any.
    ///
    /// # Returns
    /// - `Ok(Some(result))` if handler exists and coercion succeeded
    /// - `Ok(None)` if no handler registered for this datatype
    /// - `Err(e)` if handler exists but coercion failed
    pub fn coerce(
        &self,
        datatype: &str,
        value: &Value,
        config: Option<&Value>,
    ) -> Result<Option<CoercionResult>, ExtensionError> {
        match self.handlers.get(datatype) {
            Some(handler) if handler.capabilities().can_coerce => {
                Ok(Some(handler.coerce(value, config)?))
            }
            _ => Ok(None),
        }
    }

    /// Render a display value using the registered handler, if any.
    ///
    /// # Returns
    /// - `Ok(Some(string))` if handler rendered a display string
    /// - `Ok(None)` if no handler or handler returned None
    /// - `Err(e)` if handler failed
    pub fn render_display(
        &self,
        datatype: &str,
        tile_data: &Value,
        language: &str,
        ctx: Option<&SerializationContext>,
    ) -> Result<Option<String>, ExtensionError> {
        match self.handlers.get(datatype) {
            Some(handler) if handler.capabilities().can_render_display => {
                handler.render_display(tile_data, language, ctx)
            }
            _ => Ok(None),
        }
    }

    /// [`render_display`](Self::render_display), given the node's raw
    /// `config` (a node's `config` object), for a datatype whose display
    /// depends on it: every binding's `extension_render_display`.
    pub fn render_display_with_config(
        &self,
        datatype: &str,
        tile_data: &Value,
        language: &str,
        config: Option<&Value>,
    ) -> Result<Option<String>, ExtensionError> {
        let Some(config) = config else {
            return self.render_display(datatype, tile_data, language, None);
        };
        let raw: HashMap<String, Value> = match config {
            Value::Object(map) => map.iter().map(|(k, v)| (k.clone(), v.clone())).collect(),
            _ => HashMap::new(),
        };
        let node_config = crate::node_config::NodeConfigManager::config_for_node(datatype, &raw);
        let ctx = SerializationContext {
            node_config: node_config.as_ref(),
            ..SerializationContext::empty()
        };
        self.render_display(datatype, tile_data, language, Some(&ctx))
    }

    /// Render a search value using the registered handler, if any.
    ///
    /// # Returns
    /// - `Ok(Some(value))` if handler rendered a search value
    /// - `Ok(None)` if no handler or handler returned None
    /// - `Err(e)` if handler failed
    pub fn render_search(
        &self,
        datatype: &str,
        tile_data: &Value,
        language: &str,
    ) -> Result<Option<Value>, ExtensionError> {
        match self.handlers.get(datatype) {
            Some(handler) if handler.capabilities().can_render_search => {
                handler.render_search(tile_data, language)
            }
            _ => Ok(None),
        }
    }

    /// Produce an index spec using the registered handler, if any.
    ///
    /// Capability-gated on `can_index`. A handler that fails is treated as
    /// "no spec" (the caller falls back to its built-in handling) — index
    /// derivation must never abort an emit.
    ///
    /// # Returns
    /// - `Some(spec)` if a handler is registered, capable, and returned one
    /// - `None` if no handler, `!can_index`, the handler returned `None`,
    ///   or the handler errored
    pub fn index_spec(
        &self,
        datatype: &str,
        tile_data: &Value,
        config: Option<&Value>,
    ) -> Option<IndexSpec> {
        match self.handlers.get(datatype) {
            Some(handler) if handler.capabilities().can_index => {
                handler.index_spec(tile_data, config).ok().flatten()
            }
            _ => None,
        }
    }

    /// Whether a node of `datatype` may take config `new` (see
    /// [`ExtensionTypeHandler::check_node_config`]). `Ok` without a handler.
    pub fn check_node_config(
        &self,
        datatype: &str,
        old: Option<&Value>,
        new: &Value,
    ) -> Result<(), String> {
        match self.handlers.get(datatype) {
            Some(handler) => handler.check_node_config(old, new),
            None => Ok(()),
        }
    }

    /// One config from those a graph's layers give a node of `datatype` (see
    /// [`ExtensionTypeHandler::merge_node_configs`]). `None` without a handler
    /// or a merge.
    pub fn merge_node_configs(
        &self,
        datatype: &str,
        configs: &[Value],
    ) -> Option<Result<Value, String>> {
        self.handlers.get(datatype)?.merge_node_configs(configs)
    }

    /// Validate a value via the registered handler, if it participates.
    ///
    /// `Ok(None)` — no handler for `datatype`, or it does not set `can_validate`
    /// (nothing to check ⇒ implicitly valid). `Ok(Some(result))` — the handler
    /// ran; inspect [`ValidationResult::valid`]. `Err` — the handler could not
    /// run at all (distinct from an invalid value).
    pub fn validate(
        &self,
        datatype: &str,
        value: &Value,
        config: Option<&Value>,
    ) -> Result<Option<ValidationResult>, ExtensionError> {
        match self.handlers.get(datatype) {
            Some(handler) if handler.capabilities().can_validate => {
                Ok(Some(handler.validate(value, config)?))
            }
            _ => Ok(None),
        }
    }

    /// Resolve markers using the registered handler, if any.
    ///
    /// # Returns
    /// - `Ok(Some(resolved))` if the handler changed the value
    /// - `Ok(None)` if nothing changed, or no handler resolves markers
    /// - `Err(e)` if handler failed
    pub fn resolve_markers(
        &self,
        datatype: &str,
        tile_data: &Value,
        language: &str,
        config: Option<&Value>,
        concepts: &crate::label_resolution::ConceptSources,
    ) -> Result<Option<Value>, ExtensionError> {
        match self.handlers.get(datatype) {
            Some(handler) if handler.capabilities().can_resolve_markers => {
                handler.resolve_markers(tile_data, language, config, concepts)
            }
            _ => Ok(None),
        }
    }

    /// `datatype`'s value cache entries for `tile_data`, from its handler's
    /// [`ExtensionTypeHandler::cache_entries`]; `Ok(None)` without one.
    pub fn cache_entries(
        &self,
        datatype: &str,
        tile_data: &Value,
        config: Option<&Value>,
        lookups: &crate::value_cache::CacheLookups,
    ) -> Result<Option<crate::value_cache::ExtensionEntries>, ExtensionError> {
        match self.handlers.get(datatype) {
            Some(handler) => handler.cache_entries(tile_data, config, lookups),
            None => Ok(None),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct TestHandler {
        caps: HandlerCapabilities,
    }

    impl ExtensionTypeHandler for TestHandler {
        fn capabilities(&self) -> HandlerCapabilities {
            self.caps.clone()
        }

        fn coerce(
            &self,
            value: &Value,
            _config: Option<&Value>,
        ) -> Result<CoercionResult, ExtensionError> {
            // Test: wrap value in an object
            let tile_data = serde_json::json!({ "wrapped": value });
            let display_value = serde_json::json!({ "display": value });
            Ok(CoercionResult::success(tile_data, display_value))
        }

        fn render_display(
            &self,
            tile_data: &Value,
            _language: &str,
            _ctx: Option<&SerializationContext>,
        ) -> Result<Option<String>, ExtensionError> {
            Ok(Some(format!("Display: {}", tile_data)))
        }
    }

    #[test]
    fn test_registry_basic() {
        let mut registry = ExtensionTypeRegistry::new();
        assert!(registry.is_empty());

        registry.register(
            "test-type",
            Arc::new(TestHandler {
                caps: HandlerCapabilities::full(),
            }),
        );

        assert!(!registry.is_empty());
        assert_eq!(registry.len(), 1);
        assert!(registry.has("test-type"));
        assert!(!registry.has("other-type"));
    }

    #[test]
    fn test_coerce_with_handler() {
        let mut registry = ExtensionTypeRegistry::new();
        registry.register(
            "test-type",
            Arc::new(TestHandler {
                caps: HandlerCapabilities::coercion_only(),
            }),
        );

        let value = serde_json::json!("test-value");
        let result = registry.coerce("test-type", &value, None).unwrap();

        assert!(result.is_some());
        let coerced = result.unwrap();
        assert_eq!(coerced.tile_data["wrapped"], "test-value");
    }

    #[test]
    fn the_bindings_coercion_output_has_every_key() {
        let mut registry = ExtensionTypeRegistry::new();
        let caps = HandlerCapabilities::coercion_only();
        registry.register("test-type", Arc::new(TestHandler { caps }));

        let value = serde_json::json!("test-value");
        let output = registry.coerce_output("test-type", &value, None).unwrap();
        let json = serde_json::to_value(output).unwrap();
        let keys: Vec<_> = json.as_object().unwrap().keys().cloned().collect();
        assert_eq!(keys, ["displayValue", "tileData", "warnings"]);
        let unknown = registry.coerce_output("unknown", &value, None).unwrap();
        assert!(unknown.is_none());
    }

    #[test]
    fn test_coerce_no_handler() {
        let registry = ExtensionTypeRegistry::new();
        let value = serde_json::json!("test-value");
        let result = registry.coerce("unknown-type", &value, None).unwrap();
        assert!(result.is_none());
    }

    #[test]
    fn test_render_display() {
        let mut registry = ExtensionTypeRegistry::new();
        registry.register(
            "test-type",
            Arc::new(TestHandler {
                caps: HandlerCapabilities::display_only(),
            }),
        );

        let tile_data = serde_json::json!({"id": "123"});
        let result = registry
            .render_display("test-type", &tile_data, "en", None)
            .unwrap();

        assert!(result.is_some());
        assert!(result.unwrap().contains("Display:"));
    }

    #[test]
    fn test_capability_check() {
        let mut registry = ExtensionTypeRegistry::new();

        // Handler that only does display
        registry.register(
            "display-only",
            Arc::new(TestHandler {
                caps: HandlerCapabilities::display_only(),
            }),
        );

        let value = serde_json::json!("test");

        // Coercion should return None because handler doesn't support it
        let coerce_result = registry.coerce("display-only", &value, None).unwrap();
        assert!(coerce_result.is_none());

        // Display should work
        let display_result = registry
            .render_display("display-only", &value, "en", None)
            .unwrap();
        assert!(display_result.is_some());
    }

    #[test]
    fn test_unregister() {
        let mut registry = ExtensionTypeRegistry::new();
        registry.register(
            "test-type",
            Arc::new(TestHandler {
                caps: HandlerCapabilities::full(),
            }),
        );

        assert!(registry.has("test-type"));

        let removed = registry.unregister("test-type");
        assert!(removed.is_some());
        assert!(!registry.has("test-type"));
    }

    #[test]
    fn test_list() {
        let mut registry = ExtensionTypeRegistry::new();
        registry.register(
            "type-a",
            Arc::new(TestHandler {
                caps: HandlerCapabilities::full(),
            }),
        );
        registry.register(
            "type-b",
            Arc::new(TestHandler {
                caps: HandlerCapabilities::full(),
            }),
        );

        let list = registry.list();
        assert_eq!(list.len(), 2);
        assert!(list.contains(&"type-a"));
        assert!(list.contains(&"type-b"));
    }
}
