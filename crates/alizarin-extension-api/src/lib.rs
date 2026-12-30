//! Alizarin Extension API
//!
//! This crate defines the C ABI types and function signatures for Alizarin extensions.
//! Extensions can implement custom datatype handlers and graph mutations that are called
//! directly from Rust without crossing the Python/WASM boundary at runtime.
//!
//! # Type Handlers
//!
//! Extensions register a [`TypeHandlerInfo`] via PyCapsule at import time. It
//! carries an [`AbiFingerprint`] (checked by the host at load) plus up to six
//! optional capabilities — coerce, display render, marker resolution, validate,
//! search render, and index spec, among others (render leaves, ABI 13; node
//! config merges across layers, ABI 14) — each
//! called directly from Rust. Validate, search render, render leaves, index
//! spec and resolve markers pass the tile value by pointer
//! (`*const serde_json::Value`); coerce and render_display marshal JSON bytes.
//!
//! # Custom Mutations
//!
//! Extensions can define custom graph mutations (e.g., `clm.reference_change_collection`)
//! that integrate with the graph mutator system. Use `MutationHandlerInfo` to register
//! mutation handlers that receive graph and params as JSON and return a mutated graph.

use std::ffi::c_void;

pub mod derive;
pub mod graph;
pub mod handler;
pub mod js_number;
pub mod mutation;
pub mod rendered;
pub mod serde_helpers;
pub mod sorted_serde;
pub use derive::{
    derive_provider_info, derive_provider_info_with_merge, derive_with, free_derive_result,
    merge_declarations_with, DeriveConfig, DeriveLookup, DeriveMode, ExtDeriveProvider,
    ResolvedNode,
};
pub use graph::{
    is_transient_alias, StaticEdge, StaticNode, StaticNodegroup, StaticTile,
    StaticTranslatableString,
};
pub use handler::{ExtensionError, IndexClass, IndexSpec, ValidationResult};
pub use mutation::{mutate_with, mutation_handler_info, ExtMutationHandler};

/// Cycle-safe JSON arguments from JavaScript, for WASM bindings (`wasm` feature).
#[cfg(feature = "wasm")]
pub mod js_json;

/// Version of the extension C ABI defined by this crate. Bump on any change to
/// the shared struct layouts or function signatures below. Extensions stamp
/// their compiled fingerprint into [`TypeHandlerInfo`]; the host refuses to load
/// an extension whose [`AbiFingerprint`] does not match its own.
pub const ABI_VERSION: u32 = 14;

/// A compatibility token an extension embeds so the host can confirm — once, at
/// load — that both sides share the same ABI before any raw pointers cross the
/// boundary. `value_size` guards against `serde_json::Value` layout drift even
/// if `ABI_VERSION` was not bumped.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AbiFingerprint {
    pub version: u32,
    pub value_size: usize,
    pub handler_info_size: usize,
    pub derive_info_size: usize,
    pub mutation_info_size: usize,
}

/// The ABI fingerprint of the crate the caller was compiled against.
pub fn abi_fingerprint() -> AbiFingerprint {
    AbiFingerprint {
        version: ABI_VERSION,
        value_size: std::mem::size_of::<serde_json::Value>(),
        handler_info_size: std::mem::size_of::<TypeHandlerInfo>(),
        derive_info_size: std::mem::size_of::<DeriveProviderInfo>(),
        mutation_info_size: std::mem::size_of::<MutationHandlerInfo>(),
    }
}

/// Result of a coercion operation
///
/// All pointers are owned by the extension and must be freed via `free_fn`.
#[repr(C)]
pub struct CoerceResult {
    /// JSON string output (null if error)
    pub json_ptr: *mut u8,
    pub json_len: usize,

    /// Resolved object JSON (for ViewModel constructor, may be same as json_ptr)
    pub resolved_ptr: *mut u8,
    pub resolved_len: usize,

    /// Error message (null if success)
    pub error_ptr: *mut u8,
    pub error_len: usize,
}

impl CoerceResult {
    /// Create a successful result with tile data and resolved object
    pub fn success(tile_json: Vec<u8>, resolved_json: Vec<u8>) -> Self {
        let json_len = tile_json.len();
        let resolved_len = resolved_json.len();

        let json_ptr = Box::into_raw(tile_json.into_boxed_slice()) as *mut u8;
        let resolved_ptr = Box::into_raw(resolved_json.into_boxed_slice()) as *mut u8;

        CoerceResult {
            json_ptr,
            json_len,
            resolved_ptr,
            resolved_len,
            error_ptr: std::ptr::null_mut(),
            error_len: 0,
        }
    }

    /// Create a successful result where tile data and resolved are the same
    pub fn success_same(json: Vec<u8>) -> Self {
        let len = json.len();
        let ptr = Box::into_raw(json.into_boxed_slice()) as *mut u8;

        CoerceResult {
            json_ptr: ptr,
            json_len: len,
            resolved_ptr: ptr,
            resolved_len: len,
            error_ptr: std::ptr::null_mut(),
            error_len: 0,
        }
    }

    /// Create an error result
    pub fn error(message: String) -> Self {
        let bytes = message.into_bytes();
        let len = bytes.len();
        let ptr = Box::into_raw(bytes.into_boxed_slice()) as *mut u8;

        CoerceResult {
            json_ptr: std::ptr::null_mut(),
            json_len: 0,
            resolved_ptr: std::ptr::null_mut(),
            resolved_len: 0,
            error_ptr: ptr,
            error_len: len,
        }
    }

    /// Check if this result is an error
    pub fn is_error(&self) -> bool {
        !self.error_ptr.is_null()
    }
}

/// Function signature for coercion handlers
///
/// # Arguments
/// * `value_ptr` - The value to coerce, as `*const serde_json::Value`
/// * `config_ptr` - The node's raw config as `*const serde_json::Value`, or
///   null for none
///
/// Both are the host's, borrowed for the call: nothing is serialized to
/// cross (ABI 12; before, both were JSON strings).
///
/// # Returns
/// * `CoerceResult` - The coerced value and/or error
pub type CoerceFn =
    unsafe extern "C" fn(value_ptr: *const c_void, config_ptr: *const c_void) -> CoerceResult;

/// Function signature for freeing CoerceResult
pub type FreeFn = unsafe extern "C" fn(result: CoerceResult);

// =============================================================================
// Display Rendering API
// =============================================================================

/// Result of a display render operation
///
/// Returns the human-readable display string for a resolved value.
/// All pointers are owned by the extension and must be freed via `free_display_fn`.
#[repr(C)]
pub struct RenderDisplayResult {
    /// Display string (null if error)
    pub display_ptr: *mut u8,
    pub display_len: usize,

    /// Error message (null if success)
    pub error_ptr: *mut u8,
    pub error_len: usize,
}

impl RenderDisplayResult {
    /// Create a successful result with display string
    pub fn success(display: String) -> Self {
        let bytes = display.into_bytes();
        let len = bytes.len();
        let ptr = Box::into_raw(bytes.into_boxed_slice()) as *mut u8;

        RenderDisplayResult {
            display_ptr: ptr,
            display_len: len,
            error_ptr: std::ptr::null_mut(),
            error_len: 0,
        }
    }

    /// Create an error result
    pub fn error(message: String) -> Self {
        let bytes = message.into_bytes();
        let len = bytes.len();
        let ptr = Box::into_raw(bytes.into_boxed_slice()) as *mut u8;

        RenderDisplayResult {
            display_ptr: std::ptr::null_mut(),
            display_len: 0,
            error_ptr: ptr,
            error_len: len,
        }
    }

    /// Check if this result is an error
    pub fn is_error(&self) -> bool {
        !self.error_ptr.is_null()
    }
}

/// Function signature for display rendering
///
/// Takes a resolved value (from CoerceResult.resolved_ptr) and returns
/// a human-readable display string.
///
/// # Arguments
/// * `value_ptr` - The tile value as `*const serde_json::Value`, borrowed
///   for the call (ABI 12; before, a JSON string)
/// * `lang_ptr` - Language code (e.g., "en")
/// * `lang_len` - Length of language code
/// * `config_ptr` - The node's raw config as `*const serde_json::Value`, or
///   null where the host has none (ABI 12)
///
/// # Returns
/// * `RenderDisplayResult` - The display string and/or error
pub type RenderDisplayFn = unsafe extern "C" fn(
    value_ptr: *const c_void,
    lang_ptr: *const u8,
    lang_len: usize,
    config_ptr: *const c_void,
) -> RenderDisplayResult;

/// Function signature for freeing RenderDisplayResult
pub type FreeDisplayFn = unsafe extern "C" fn(result: RenderDisplayResult);

// =============================================================================
// Marker Resolution API
// =============================================================================

/// Result of a marker resolution operation
///
/// Extensions use this to resolve `__needs_rdm_lookup` and similar markers
/// to full resolved values (e.g., StaticReference with embedded labels).
#[repr(C)]
pub struct ResolveMarkersResult {
    /// The resolved value, a `Box<serde_json::Value>` the extension owns
    /// (null if error or no change). The host reads it, then frees it with
    /// the extension's free function: no JSON either way.
    pub value_ptr: *mut c_void,

    /// Whether the value was modified (false if no markers found)
    pub modified: bool,

    /// Error message (null if success)
    pub error_ptr: *mut u8,
    pub error_len: usize,
}

impl ResolveMarkersResult {
    /// Create a successful result with resolved value
    pub fn success(value: serde_json::Value) -> Self {
        ResolveMarkersResult {
            value_ptr: Box::into_raw(Box::new(value)) as *mut c_void,
            modified: true,
            error_ptr: std::ptr::null_mut(),
            error_len: 0,
        }
    }

    /// Create a result indicating no modification was needed
    pub fn unchanged() -> Self {
        ResolveMarkersResult {
            value_ptr: std::ptr::null_mut(),
            modified: false,
            error_ptr: std::ptr::null_mut(),
            error_len: 0,
        }
    }

    /// Create an error result
    pub fn error(message: String) -> Self {
        let bytes = message.into_bytes();
        let len = bytes.len();
        let ptr = Box::into_raw(bytes.into_boxed_slice()) as *mut u8;

        ResolveMarkersResult {
            value_ptr: std::ptr::null_mut(),
            modified: false,
            error_ptr: ptr,
            error_len: len,
        }
    }

    /// Check if this result is an error
    pub fn is_error(&self) -> bool {
        !self.error_ptr.is_null()
    }
}

/// Result of a validation operation — a serialized `ValidationResult`
/// (`{valid, errors, warnings}`).
///
/// The value being validated is passed to the extension **by pointer**
/// (`*const serde_json::Value`), so nothing is serialized on the hot path — only
/// this small result crosses back. Owned by the extension; freed via the
/// handler's `free_validate_fn`.
#[repr(C)]
pub struct ValidateResult {
    /// Serialized `{valid, errors, warnings}` JSON (null on error).
    pub json_ptr: *mut u8,
    pub json_len: usize,
    /// Extension-error message (null on success).
    pub error_ptr: *mut u8,
    pub error_len: usize,
}

impl ValidateResult {
    /// A successful validation carrying the serialized `ValidationResult`.
    pub fn success(json: Vec<u8>) -> Self {
        let len = json.len();
        let ptr = Box::into_raw(json.into_boxed_slice()) as *mut u8;
        ValidateResult {
            json_ptr: ptr,
            json_len: len,
            error_ptr: std::ptr::null_mut(),
            error_len: 0,
        }
    }

    /// A handler-level error (distinct from a validation failure).
    pub fn error(message: String) -> Self {
        let bytes = message.into_bytes();
        let len = bytes.len();
        let ptr = Box::into_raw(bytes.into_boxed_slice()) as *mut u8;
        ValidateResult {
            json_ptr: std::ptr::null_mut(),
            json_len: 0,
            error_ptr: ptr,
            error_len: len,
        }
    }

    pub fn is_error(&self) -> bool {
        !self.error_ptr.is_null()
    }
}

/// Validate a tile value. `value_ptr` is `*const serde_json::Value` — cast it
/// back with `&*(value_ptr as *const serde_json::Value)`; sound because the host
/// confirmed the [`AbiFingerprint`] at load. `config_ptr` is the node config as
/// `*const serde_json::Value`, or null for no config.
pub type ValidateFn =
    unsafe extern "C" fn(value_ptr: *const c_void, config_ptr: *const c_void) -> ValidateResult;

/// Free a [`ValidateResult`] allocated by a [`ValidateFn`].
pub type FreeValidateFn = unsafe extern "C" fn(result: ValidateResult);

/// Result of `render_search`: serialized `Option<Value>` JSON (the
/// search-indexable rendering of a tile value), or a handler error. Same layout
/// as [`ValidateResult`]. Owned by the extension; freed via `free_render_search_fn`.
#[repr(C)]
pub struct RenderSearchResult {
    /// Serialized `Option<Value>` JSON (`null` for no custom rendering); null on error.
    pub json_ptr: *mut u8,
    pub json_len: usize,
    /// Handler-error message (null on success).
    pub error_ptr: *mut u8,
    pub error_len: usize,
}

impl RenderSearchResult {
    pub fn success(json: Vec<u8>) -> Self {
        let len = json.len();
        let ptr = Box::into_raw(json.into_boxed_slice()) as *mut u8;
        RenderSearchResult {
            json_ptr: ptr,
            json_len: len,
            error_ptr: std::ptr::null_mut(),
            error_len: 0,
        }
    }

    pub fn error(message: String) -> Self {
        let bytes = message.into_bytes();
        let len = bytes.len();
        let ptr = Box::into_raw(bytes.into_boxed_slice()) as *mut u8;
        RenderSearchResult {
            json_ptr: std::ptr::null_mut(),
            json_len: 0,
            error_ptr: ptr,
            error_len: len,
        }
    }

    pub fn is_error(&self) -> bool {
        !self.error_ptr.is_null()
    }
}

/// Render a tile value to search-indexable JSON. `value_ptr` is
/// `*const serde_json::Value` (cast it back — sound because the host confirmed
/// the [`AbiFingerprint`] at load); `lang_ptr`/`lang_len` is the UTF-8 language
/// code. Returns serialized `Option<Value>`.
pub type RenderSearchFn = unsafe extern "C" fn(
    value_ptr: *const c_void,
    lang_ptr: *const u8,
    lang_len: usize,
) -> RenderSearchResult;

/// Free a [`RenderSearchResult`] allocated by a [`RenderSearchFn`].
pub type FreeRenderSearchFn = unsafe extern "C" fn(result: RenderSearchResult);

/// Result of `render_leaves` (ABI 13): serialized `Vec<Option<Value>>` JSON,
/// one entry per value given, in order: the value's render leaf (or a list
/// of them; see [`rendered::KIND`]), or `null` for the host's text leaf from
/// `render_display`. Layout as [`RenderSearchResult`].
pub type RenderLeavesResult = RenderSearchResult;

/// Render a batch of one node's tile values as their render leaves: the
/// host asks once per node per render, with each distinct value once.
/// `values_ptr` is an array of `values_len` `*const serde_json::Value` (as
/// [`FoldFn`]'s); `config_ptr` is the node's config by pointer (null for
/// none); `lang_ptr`/`lang_len` is the UTF-8 language code.
pub type RenderLeavesFn = unsafe extern "C" fn(
    values_ptr: *const *const c_void,
    values_len: usize,
    config_ptr: *const c_void,
    lang_ptr: *const u8,
    lang_len: usize,
) -> RenderLeavesResult;

/// Free a [`RenderLeavesResult`] allocated by a [`RenderLeavesFn`].
pub type FreeRenderLeavesFn = unsafe extern "C" fn(result: RenderLeavesResult);

/// Result of `index_spec`: serialized `Option<IndexSpec>` JSON (the index class
/// plus **raw** keys — coarsening is the emitter's job, not the handler's), or a
/// handler error. Owned by the extension; freed via `free_index_spec_fn`.
#[repr(C)]
pub struct IndexSpecResult {
    /// Serialized `Option<IndexSpec>` JSON (`null` to defer to built-in
    /// handling); null on error.
    pub json_ptr: *mut u8,
    pub json_len: usize,
    /// Handler-error message (null on success).
    pub error_ptr: *mut u8,
    pub error_len: usize,
}

impl IndexSpecResult {
    pub fn success(json: Vec<u8>) -> Self {
        let len = json.len();
        let ptr = Box::into_raw(json.into_boxed_slice()) as *mut u8;
        IndexSpecResult {
            json_ptr: ptr,
            json_len: len,
            error_ptr: std::ptr::null_mut(),
            error_len: 0,
        }
    }

    pub fn error(message: String) -> Self {
        let bytes = message.into_bytes();
        let len = bytes.len();
        let ptr = Box::into_raw(bytes.into_boxed_slice()) as *mut u8;
        IndexSpecResult {
            json_ptr: std::ptr::null_mut(),
            json_len: 0,
            error_ptr: ptr,
            error_len: len,
        }
    }

    pub fn is_error(&self) -> bool {
        !self.error_ptr.is_null()
    }
}

/// Produce an index spec for a tile value. `value_ptr`/`config_ptr` are
/// `*const serde_json::Value` (config null for none). Returns serialized
/// `Option<IndexSpec>` — the semantic index **class** plus raw keys. The handler
/// declares *what kind* of index its datatype needs; it does **not** choose the
/// coarse grouping (that stays with the index emitter).
pub type IndexSpecFn =
    unsafe extern "C" fn(value_ptr: *const c_void, config_ptr: *const c_void) -> IndexSpecResult;

/// Free an [`IndexSpecResult`] allocated by an [`IndexSpecFn`].
pub type FreeIndexSpecFn = unsafe extern "C" fn(result: IndexSpecResult);

/// Result of `node_config`: serialized `Option<Value>` JSON (the datatype's
/// node config as the extension defines it, `null` for none), or an error.
/// Same layout as [`IndexSpecResult`].
pub type NodeConfigResult = IndexSpecResult;

/// Normalise a node's raw config for this datatype. `config_ptr` is a
/// `*const serde_json::Value`. Core models only its own datatypes' configs;
/// this is how an extension supplies its own at runtime.
pub type NodeConfigFn = unsafe extern "C" fn(config_ptr: *const c_void) -> NodeConfigResult;

/// Free a [`NodeConfigResult`] allocated by a [`NodeConfigFn`].
pub type FreeNodeConfigFn = unsafe extern "C" fn(result: NodeConfigResult);

/// Result of `check_node_config`: an error message refuses the config; success
/// carries no payload. Same layout as [`IndexSpecResult`].
pub type CheckNodeConfigResult = IndexSpecResult;

/// Whether a node of this datatype may take a new config (ABI 12). A graph
/// mutation that adds a node, replaces its config or changes it to this
/// datatype asks first, and fails with the message if refused. `old_ptr` is
/// the node's current raw config as `*const serde_json::Value`, or null when
/// the node is new or was another datatype; `new_ptr` is the config it would
/// take.
pub type CheckNodeConfigFn =
    unsafe extern "C" fn(old_ptr: *const c_void, new_ptr: *const c_void) -> CheckNodeConfigResult;

/// Free a [`CheckNodeConfigResult`] allocated by a [`CheckNodeConfigFn`].
pub type FreeCheckNodeConfigFn = unsafe extern "C" fn(result: CheckNodeConfigResult);

/// Result of `merge_node_configs`: the merged config as JSON, or an error
/// message refusing the merge. Same layout as [`IndexSpecResult`].
pub type MergeNodeConfigsResult = IndexSpecResult;

/// Merge the configs a graph's layers give one node of this datatype
/// (ABI 14). `configs_ptr` is a `*const serde_json::Value`, a JSON array of
/// the configs, topmost layer first, each set and no two the same: a layer
/// that leaves the config empty or null isn't among them. An error is why
/// they can't be merged, and the layered graph doesn't register.
pub type MergeNodeConfigsFn =
    unsafe extern "C" fn(configs_ptr: *const c_void) -> MergeNodeConfigsResult;

/// Free a [`MergeNodeConfigsResult`] allocated by a [`MergeNodeConfigsFn`].
pub type FreeMergeNodeConfigsFn = unsafe extern "C" fn(result: MergeNodeConfigsResult);

/// Whether a display of this datatype is a list of labels (one per item)
/// rather than one string, given the node's raw config (`config_ptr` is a
/// `*const serde_json::Value`, or null for none).
pub type DisplayAsListFn = unsafe extern "C" fn(config_ptr: *const c_void) -> bool;

/// Result of a fold call: serialized JSON, or an error. Same layout as
/// [`IndexSpecResult`]; freed via `free_fold_fn`.
pub type FoldResult = IndexSpecResult;

/// The empty summary for this datatype: a JSON summary, or `null` if the
/// datatype has no summary. `config_ptr` is a `*const serde_json::Value`, or null
/// for none. Folds reduce many values of one datatype into one summary; see
/// `alizarin_core::datatype_fold`.
pub type FoldIdentityFn = unsafe extern "C" fn(config_ptr: *const c_void) -> FoldResult;

/// Fold a batch of values into a summary, returning the new summary.
/// `acc_ptr` and `config_ptr` (null for none) are `*const serde_json::Value`;
/// `values_ptr` points to `values_len` `*const serde_json::Value`s, passed **by
/// pointer** so a batch of large values (e.g. geometries) is never copied.
pub type FoldFn = unsafe extern "C" fn(
    acc_ptr: *const c_void,
    values_ptr: *const *const c_void,
    values_len: usize,
    config_ptr: *const c_void,
) -> FoldResult;

/// Merge two summaries (folds over disjoint values), returning the merged one.
pub type FoldMergeFn = unsafe extern "C" fn(
    a_ptr: *const c_void,
    b_ptr: *const c_void,
    config_ptr: *const c_void,
) -> FoldResult;

/// Remove previously folded values from a summary. Arguments as [`FoldFn`].
/// Returns `null` if the datatype can't remove (the host re-folds), or
/// `{"summary": …, "exact": bool}`, where `exact` is false if a removed value
/// touched a bound that was kept.
pub type FoldRemoveFn = FoldFn;

/// Free a [`FoldResult`] allocated by any of the fold functions.
pub type FreeFoldFn = unsafe extern "C" fn(result: FoldResult);

/// Result of `rewrite_concepts`: the value's JSON, rewritten (`null` if it is
/// dropped) or as it was if it holds none of the concepts named (so `null`
/// never means "unchanged"), or an error. Same layout as [`IndexSpecResult`].
pub type RewriteConceptsResult = IndexSpecResult;

/// Rewrite the concepts a value of this datatype holds, after a realignment
/// changes a term list (ABI 10). `value_ptr`, `config_ptr` (null for none) and
/// `rewrite_ptr` are `*const serde_json::Value`; `rewrite` is `{"replace":
/// {concept id: concept id or null}, "concepts": {concept id: {id, uri,
/// pref_label}}}`: each concept the value holds that `replace` names becomes
/// that one (null: dropped), and each it then holds that `concepts` names
/// takes that concept's labels (and URI) wherever the value keeps a copy.
pub type RewriteConceptsFn = unsafe extern "C" fn(
    value_ptr: *const c_void,
    config_ptr: *const c_void,
    rewrite_ptr: *const c_void,
) -> RewriteConceptsResult;

/// Free a [`RewriteConceptsResult`] allocated by a [`RewriteConceptsFn`].
pub type FreeRewriteConceptsFn = unsafe extern "C" fn(result: RewriteConceptsResult);

/// Whether any value folded into a summary could match a predicate.
/// `summary_ptr`, `predicate_ptr` and `config_ptr` (null for none) are
/// `*const serde_json::Value`. Must be conservative: `false` only when no such
/// value can exist; `true` ("maybe") for anything it can't decide, including
/// errors. Returns a plain bool, so nothing to free.
pub type FoldMayMatchFn = unsafe extern "C" fn(
    summary_ptr: *const c_void,
    predicate_ptr: *const c_void,
    config_ptr: *const c_void,
) -> bool;

// =============================================================================
// Derive providers
// =============================================================================
//
// A Derive function (`alizarin_core::DeriveProvider`) compiled into an
// extension. The host calls it with the resource's tiles and its declaration
// (nodes already resolved), and hands it [`HostGraph`] for any further lookups
// into the host's own graph: nothing graph-sized crosses the boundary.

/// [`HostGraph::lookup`] kind: the graph's root node (`key` ignored).
pub const LOOKUP_ROOT: u32 = 0;
/// [`HostGraph::lookup`] kind: the node with alias `key`.
pub const LOOKUP_NODE_BY_ALIAS: u32 = 1;
/// [`HostGraph::lookup`] kind: the node with id `key`.
pub const LOOKUP_NODE_BY_ID: u32 = 2;
/// [`HostGraph::lookup`] kind: the nodegroup with id `key`.
pub const LOOKUP_NODEGROUP_BY_ID: u32 = 3;

/// Look one thing up in the host's graph: returns a `*const serde_json::Value`
/// of the node or nodegroup (owned by the host, valid until the derive call
/// returns, so nothing to free), or null if there is none.
pub type GraphLookupFn = unsafe extern "C" fn(
    ctx: *const c_void,
    kind: u32,
    key_ptr: *const u8,
    key_len: usize,
) -> *const c_void;

/// The host's graph, as lookups: `lookup(ctx, kind, key)`.
#[repr(C)]
pub struct HostGraph {
    pub ctx: *const c_void,
    pub lookup: GraphLookupFn,
}

/// Result of a derive call: the derived tiles as a JSON array, or an error.
/// Same layout as [`IndexSpecResult`]; freed via [`DeriveProviderInfo::free_fn`].
pub type DeriveResult = IndexSpecResult;

/// Derive tiles for a resource. `tiles_ptr` (the resource's tiles, a JSON
/// array) and `config_ptr` (its `DeriveConfig`, `resolved` filled in)
/// are `*const serde_json::Value`, live for the call; `graph` answers lookups.
pub type DeriveFn = unsafe extern "C" fn(
    resource_id_ptr: *const u8,
    resource_id_len: usize,
    tiles_ptr: *const c_void,
    config_ptr: *const c_void,
    graph: *const HostGraph,
) -> DeriveResult;

/// Free a [`DeriveResult`] allocated by a [`DeriveFn`] or a
/// [`MergeDeclarationsFn`].
pub type FreeDeriveFn = unsafe extern "C" fn(result: DeriveResult);

/// Merge the declarations several graph layers make of one function (the
/// same `functions_x_graphs` id) into the one that runs (ABI 13).
/// `configs_ptr` is a `*const serde_json::Value`, live for the call: a JSON
/// array of the declarations' configs, topmost layer first. The result's
/// JSON is the merged config, or its error is why they can't merge.
pub type MergeDeclarationsFn = unsafe extern "C" fn(configs_ptr: *const c_void) -> DeriveResult;

/// A derive provider an extension exports: registered with the host under
/// `provider_id` (the `provider` its declarations name).
#[repr(C)]
pub struct DeriveProviderInfo {
    pub abi: AbiFingerprint,
    pub provider_id_ptr: *const u8,
    pub provider_id_len: usize,
    pub derive_fn: DeriveFn,
    pub free_fn: FreeDeriveFn,
    /// Optional (ABI 13): merges layers' declarations of one function. `None`
    /// keeps the topmost layer's.
    pub merge_fn: Option<MergeDeclarationsFn>,
}

// Shared between threads only as fn pointers and 'static ids.
unsafe impl Send for DeriveProviderInfo {}
unsafe impl Sync for DeriveProviderInfo {}

// =============================================================================
// Row sinks
// =============================================================================
//
// A bulk output an extension writes (e.g. alizarin-pg's COPY text) from the
// host's own batch conversion: the host converts trees with its registries,
// then hands each tile and resource to the sink as a row of borrowed slices
// into its own memory. Nothing is copied or parsed at the boundary; the only
// encoding is a tile's data as JSON text, which the row carries.

/// A borrowed UTF-8 string, valid only for the call it is passed to. A null
/// `ptr` means absent.
#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct StrRef {
    pub ptr: *const u8,
    pub len: usize,
}

impl StrRef {
    /// Absent.
    pub const NONE: StrRef = StrRef {
        ptr: std::ptr::null(),
        len: 0,
    };

    /// Borrow `s`.
    pub fn new(s: &str) -> Self {
        StrRef {
            ptr: s.as_ptr(),
            len: s.len(),
        }
    }

    /// Borrow `s`, or absent.
    pub fn opt(s: Option<&str>) -> Self {
        s.map(StrRef::new).unwrap_or(StrRef::NONE)
    }

    /// The string, or `None` if absent.
    ///
    /// # Safety
    /// A non-null `ptr` must point to `len` bytes of UTF-8 that outlive `'a`.
    pub unsafe fn as_str<'a>(self) -> Option<&'a str> {
        (!self.ptr.is_null())
            .then(|| std::str::from_utf8_unchecked(std::slice::from_raw_parts(self.ptr, self.len)))
    }
}

/// One tile, as the host converted it. `data_json` is the tile's data and
/// `provisionaledits_json` its provisional edits (absent if none), as JSON.
#[repr(C)]
pub struct TileRow {
    pub tileid: StrRef,
    pub resourceinstance_id: StrRef,
    pub parenttile_id: StrRef,
    pub nodegroup_id: StrRef,
    pub data_json: StrRef,
    pub provisionaledits_json: StrRef,
    pub sortorder: i32,
    pub has_sortorder: bool,
}

/// One resource instance, as the host converted it. `language` is the host's
/// current language, which the descriptors are in. `descriptors_empty` is
/// true if it has no descriptors at all (a slug or point counts).
#[repr(C)]
pub struct ResourceRow {
    pub resourceinstanceid: StrRef,
    pub graph_id: StrRef,
    pub graph_publication_id: StrRef,
    pub name: StrRef,
    pub description: StrRef,
    pub map_popup: StrRef,
    pub descriptors_empty: bool,
    pub legacyid: StrRef,
    pub createdtime: StrRef,
    pub principaluser_id: i32,
    pub has_principaluser_id: bool,
    pub language: StrRef,
}

/// Take one tile row; `row` and its slices are valid only for the call.
pub type TileRowFn = unsafe extern "C" fn(ctx: *mut c_void, row: *const TileRow);

/// Take one resource row; `row` and its slices are valid only for the call.
pub type ResourceRowFn = unsafe extern "C" fn(ctx: *mut c_void, row: *const ResourceRow);

/// A row sink an extension passes to the host's batch conversion. The host
/// calls it from the calling thread, in order: each resource's tiles, then
/// the resource. `ctx` is the extension's, passed back on every call.
#[repr(C)]
pub struct RowSinkInfo {
    pub abi: AbiFingerprint,
    pub ctx: *mut c_void,
    pub tile_fn: TileRowFn,
    pub resource_fn: ResourceRowFn,
}

/// Callback to lookup a concept by ID in the RDM cache
///
/// Returns true if concept was found, false otherwise. If found, writes to
/// `concept_ptr` a `*const serde_json::Value` the host owns (`{id, uri,
/// pref_label, ...}`), valid until passed to the [`FreeConceptJsonFn`].
pub type ConceptLookupByIdFn = unsafe extern "C" fn(
    user_data: *mut c_void,
    collection_id_ptr: *const u8,
    collection_id_len: usize,
    concept_id_ptr: *const u8,
    concept_id_len: usize,
    // Output
    concept_ptr: *mut *const c_void,
) -> bool;

/// Callback to lookup a concept by label in the RDM cache
///
/// As [`ConceptLookupByIdFn`], by label.
pub type ConceptLookupByLabelFn = unsafe extern "C" fn(
    user_data: *mut c_void,
    collection_id_ptr: *const u8,
    collection_id_len: usize,
    label_ptr: *const u8,
    label_len: usize,
    // Output
    concept_ptr: *mut *const c_void,
) -> bool;

/// Callback to free a concept a lookup function returned
pub type FreeConceptJsonFn = unsafe extern "C" fn(concept_ptr: *const c_void);

/// Callback to check if a collection exists in the RDM cache
///
/// Returns true if the collection is in the cache, false otherwise.
/// Use this to check collection existence before attempting lookups,
/// enabling clear error messages for missing collections.
pub type HasCollectionFn = unsafe extern "C" fn(
    user_data: *mut c_void,
    collection_id_ptr: *const u8,
    collection_id_len: usize,
) -> bool;

/// Function signature for marker resolution
///
/// Extensions implement this to resolve markers (e.g., `__needs_rdm_lookup`)
/// in coerced values to fully resolved objects.
///
/// Everything goes by pointer: it runs once per value of the datatype on a
/// load, so nothing is serialised either way (the `AbiFingerprint` check at
/// load makes the shared `serde_json::Value` layout safe).
///
/// # Arguments
/// * `value_ptr` - `*const serde_json::Value`, the value (may contain markers)
/// * `config_ptr` - `*const serde_json::Value`, the node's config (where a
///   bare id's collection is), or null for none
/// * `lang_ptr`, `lang_len` - The language, UTF-8
/// * `has_collection` - Callback to check if collection is in cache
/// * `lookup_by_id` - Callback to lookup concept by ID
/// * `lookup_by_label` - Callback to lookup concept by label
/// * `free_concept_json` - Callback to free a concept from lookups
/// * `lookup_user_data` - Opaque pointer passed to lookup callbacks
///
/// # Returns
/// * `ResolveMarkersResult` - The resolved value, or unchanged (nothing to
///   copy or compare), or an error
pub type ResolveMarkersFn = unsafe extern "C" fn(
    value_ptr: *const c_void,
    config_ptr: *const c_void,
    lang_ptr: *const u8,
    lang_len: usize,
    has_collection: HasCollectionFn,
    lookup_by_id: ConceptLookupByIdFn,
    lookup_by_label: ConceptLookupByLabelFn,
    free_concept_json: FreeConceptJsonFn,
    lookup_user_data: *mut c_void,
) -> ResolveMarkersResult;

/// Function signature for freeing ResolveMarkersResult
pub type FreeResolveMarkersFn = unsafe extern "C" fn(result: ResolveMarkersResult);

/// Look up related resource `id` while caching: a `*const serde_json::Value`
/// of its cache entry (`{"datatype": "resource-instance", id, type, graphId,
/// title, descriptors, meta}`), owned by the host and valid until the
/// [`CacheEntriesFn`] call returns (nothing to free), or null if the host
/// doesn't hold it, which it then reports as an unknown reference of the
/// node. One found is cached with the resource, as core's own are.
pub type ResourceLookupFn =
    unsafe extern "C" fn(ctx: *const c_void, id_ptr: *const u8, id_len: usize) -> *const c_void;

/// What a [`CacheEntriesFn`] can look up in the host: related resources, and
/// concepts by the same callbacks as [`ResolveMarkersFn`]'s (with
/// `concepts_user_data` as their `user_data`).
#[repr(C)]
pub struct HostCacheLookups {
    pub ctx: *const c_void,
    pub resource: ResourceLookupFn,
    pub concepts_user_data: *mut c_void,
    pub has_collection: HasCollectionFn,
    pub lookup_by_id: ConceptLookupByIdFn,
    pub lookup_by_label: ConceptLookupByLabelFn,
    pub free_concept_json: FreeConceptJsonFn,
}

impl HostCacheLookups {
    /// Related resource `id`'s cache entry, or `None` if the host doesn't
    /// hold it (and reports it as unknown).
    ///
    /// # Safety
    /// Only during the [`CacheEntriesFn`] call `self` was passed to; the
    /// entry is the host's and lives until that call returns.
    pub unsafe fn resource(&self, id: &str) -> Option<&serde_json::Value> {
        let entry = (self.resource)(self.ctx, id.as_ptr(), id.len());
        (!entry.is_null()).then(|| &*(entry as *const serde_json::Value))
    }
}

/// Result of a [`CacheEntriesFn`]: serialized JSON of the entries, by store
/// and key (`{"<store>": {"<key>": <value>}}`), `null` for none, or an
/// error. Same layout as [`IndexSpecResult`].
pub type CacheEntriesResult = IndexSpecResult;

/// What a tile value needs kept in a resource's value cache for a reader to
/// render it without fetching (ABI 11): entries by store and key, the key
/// being what the tile value holds (`{"geo.styles": {"<styleId>": {...}}}`),
/// so an entry is kept once however many values use it. A loader takes them
/// into its store, where the extension finds them again with
/// [`host::extension_cache_entry`]. `value_ptr` and `config_ptr` (null for
/// none) are `*const serde_json::Value`; `lookups` lives for the call.
///
/// `null`: what the handler's `index_spec` names is cached instead, `Link`
/// keys as related resources and concept keys as concepts.
pub type CacheEntriesFn = unsafe extern "C" fn(
    value_ptr: *const c_void,
    config_ptr: *const c_void,
    lookups: *const HostCacheLookups,
) -> CacheEntriesResult;

/// Free a [`CacheEntriesResult`] allocated by a [`CacheEntriesFn`].
pub type FreeCacheEntriesFn = unsafe extern "C" fn(result: CacheEntriesResult);

/// Bytes the host allocated for an extension: freed by
/// [`HostServices::free_bytes`]. Null for none.
#[repr(C)]
pub struct HostBytes {
    pub ptr: *mut u8,
    pub len: usize,
}

/// What the host offers an extension at any time, not only within a
/// callback (ABI 11). Given once, at registration, to a handler's
/// [`SetHostFn`]; [`alizarin_set_host`] keeps it for the [`host`] helpers.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct HostServices {
    /// Extension entry `key` of `store` as value caches loaded it, as JSON;
    /// null if none.
    pub extension_cache_entry: unsafe extern "C" fn(
        store_ptr: *const u8,
        store_len: usize,
        key_ptr: *const u8,
        key_len: usize,
    ) -> HostBytes,
    /// Free bytes the host gave.
    pub free_bytes: unsafe extern "C" fn(bytes: HostBytes),
}

/// Receive the host's services, once, at registration.
pub type SetHostFn = unsafe extern "C" fn(host: *const HostServices);

static HOST: std::sync::OnceLock<HostServices> = std::sync::OnceLock::new();

/// The [`SetHostFn`] that keeps the host's services for [`host`]'s helpers:
/// put it in a handler's [`TypeHandlerInfo::set_host_fn`]. A second host
/// (another registration) is ignored: one process has one host.
///
/// # Safety
/// `host` points to a `HostServices` for the call.
pub unsafe extern "C" fn alizarin_set_host(host: *const HostServices) {
    if !host.is_null() {
        let _ = HOST.set(*host);
    }
}

/// What an extension asks of its host outside a callback's arguments.
pub mod host {
    /// Extension entry `key` of `store`, as value caches loaded it: what a
    /// handler's `cache_entries` gave for that key. `None` if none was
    /// loaded, or no host has been given (see [`super::alizarin_set_host`]).
    pub fn extension_cache_entry(store: &str, key: &str) -> Option<serde_json::Value> {
        let host = super::HOST.get()?;
        // SAFETY: the host's function, with pointers valid for the call; its
        // bytes are read, then given back to it to free.
        unsafe {
            let bytes =
                (host.extension_cache_entry)(store.as_ptr(), store.len(), key.as_ptr(), key.len());
            if bytes.ptr.is_null() {
                return None;
            }
            let value =
                serde_json::from_slice(std::slice::from_raw_parts(bytes.ptr, bytes.len)).ok();
            (host.free_bytes)(bytes);
            value
        }
    }
}

/// Standard free function for ResolveMarkersResult
///
/// # Safety
/// This function must only be called once for a given `ResolveMarkersResult`.
/// The pointers in the result must have been allocated by this library using
/// `Box::into_raw(slice.into_boxed_slice())`. Calling this function multiple
/// times with the same result or with results from other sources will cause
/// undefined behavior.
#[no_mangle]
pub unsafe extern "C" fn alizarin_free_resolve_markers_result(result: ResolveMarkersResult) {
    if !result.value_ptr.is_null() {
        let _ = Box::from_raw(result.value_ptr as *mut serde_json::Value);
    }
    if !result.error_ptr.is_null() {
        let _ = Box::from_raw(std::ptr::slice_from_raw_parts_mut(
            result.error_ptr,
            result.error_len,
        ));
    }
}

/// Standard free function for RenderDisplayResult
///
/// # Safety
/// This function must only be called once for a given `RenderDisplayResult`.
/// The pointers in the result must have been allocated by this library using
/// `Box::into_raw(slice.into_boxed_slice())`. Calling this function multiple
/// times with the same result or with results from other sources will cause
/// undefined behavior.
#[no_mangle]
pub unsafe extern "C" fn alizarin_free_render_display_result(result: RenderDisplayResult) {
    if !result.display_ptr.is_null() {
        let _ = Box::from_raw(std::ptr::slice_from_raw_parts_mut(
            result.display_ptr,
            result.display_len,
        ));
    }
    if !result.error_ptr.is_null() {
        let _ = Box::from_raw(std::ptr::slice_from_raw_parts_mut(
            result.error_ptr,
            result.error_len,
        ));
    }
}

// =============================================================================
// Handler Registration
// =============================================================================

/// Handler registration info passed via PyCapsule.
///
/// Carries the datatype name, an [`AbiFingerprint`] (checked by the host at
/// load), and optional capability fn-pointers, each with a `free_*` where it
/// returns owned data: coerce, display render, marker resolution, validate,
/// search render, index spec, node config, list display (no `free_`, it
/// returns a bool), and fold (four functions sharing one `free_fold_fn`). Each
/// pointer is `None` when unimplemented — a handler may provide any
/// subset (e.g. a validate-only handler leaves `coerce_fn` `None` and lets core
/// keep coercion). The host reports which are present as `HandlerCapabilities`.
#[repr(C)]
pub struct TypeHandlerInfo {
    /// Datatype name (e.g., "reference")
    pub type_name_ptr: *const u8,
    pub type_name_len: usize,

    /// Coercion function. `None` for a validate-only handler — the host then
    /// leaves coercion of this datatype to core.
    pub coerce_fn: Option<CoerceFn>,

    /// Free function for CoerceResult (`None` iff `coerce_fn` is `None`).
    pub free_fn: Option<FreeFn>,

    /// Display render function (optional - null if not implemented)
    /// Used by toDisplayJson() to get human-readable strings
    pub render_display_fn: Option<RenderDisplayFn>,

    /// Free function for RenderDisplayResult (optional - null if render_display_fn is null)
    pub free_display_fn: Option<FreeDisplayFn>,

    /// Marker resolution function (optional - null if not implemented)
    /// Called after coercion to resolve __needs_rdm_lookup and similar markers
    pub resolve_markers_fn: Option<ResolveMarkersFn>,

    /// Free function for ResolveMarkersResult (optional - null if resolve_markers_fn is null)
    pub free_resolve_markers_fn: Option<FreeResolveMarkersFn>,

    /// Validation function (optional). The value is passed **by pointer**, so no
    /// serialization happens on the hot path.
    pub validate_fn: Option<ValidateFn>,

    /// Free function for ValidateResult (optional - null if validate_fn is null)
    pub free_validate_fn: Option<FreeValidateFn>,

    /// Search-render function (optional). Renders a tile value to
    /// search-indexable JSON; the value is passed **by pointer**.
    pub render_search_fn: Option<RenderSearchFn>,

    /// Free function for RenderSearchResult (null iff render_search_fn is null)
    pub free_render_search_fn: Option<FreeRenderSearchFn>,

    /// Index-spec function (optional). Declares the semantic index class + raw
    /// keys for a tile value; the value is passed **by pointer**.
    pub index_spec_fn: Option<IndexSpecFn>,

    /// Free function for IndexSpecResult (null iff index_spec_fn is null)
    pub free_index_spec_fn: Option<FreeIndexSpecFn>,

    /// Node-config function (optional). Supplies this datatype's node config
    /// from the node's raw config; the config is passed **by pointer**.
    pub node_config_fn: Option<NodeConfigFn>,

    /// Free function for NodeConfigResult (null iff node_config_fn is null)
    pub free_node_config_fn: Option<FreeNodeConfigFn>,

    /// Node-config check (optional, ABI 12): may a node of this datatype take
    /// a new config? Both configs are passed **by pointer**.
    pub check_node_config_fn: Option<CheckNodeConfigFn>,

    /// Free function for CheckNodeConfigResult (null iff check_node_config_fn is null)
    pub free_check_node_config_fn: Option<FreeCheckNodeConfigFn>,

    /// List-display function (optional). Whether values display as a list of
    /// labels; the config is passed **by pointer**.
    pub display_as_list_fn: Option<DisplayAsListFn>,

    /// Fold functions (optional, ABI 4). `fold_identity_fn` returning a summary
    /// opts the datatype into folding; `fold_fn` and `fold_merge_fn` must then be
    /// present too. `fold_remove_fn` is optional on its own.
    pub fold_identity_fn: Option<FoldIdentityFn>,
    pub fold_fn: Option<FoldFn>,
    pub fold_merge_fn: Option<FoldMergeFn>,
    pub fold_remove_fn: Option<FoldRemoveFn>,
    /// Optional conservative match test on a summary (no free: returns a bool).
    pub fold_may_match_fn: Option<FoldMayMatchFn>,

    /// Free function for every fold function's result (null iff all are null)
    pub free_fold_fn: Option<FreeFoldFn>,

    /// Concept rewrite function (optional, ABI 10), for a datatype whose
    /// values hold concepts of a term list (and perhaps copies of their
    /// labels): what a realignment calls when it deletes or relabels one.
    pub rewrite_concepts_fn: Option<RewriteConceptsFn>,

    /// Free function for RewriteConceptsResult (null iff rewrite_concepts_fn is null)
    pub free_rewrite_concepts_fn: Option<FreeRewriteConceptsFn>,

    /// Value cache entries function (optional, ABI 11): what a value needs
    /// kept in a resource's `__cache`, by store and key, with host lookups
    /// for related resources and concepts.
    pub cache_entries_fn: Option<CacheEntriesFn>,

    /// Free function for CacheEntriesResult (null iff cache_entries_fn is null)
    pub free_cache_entries_fn: Option<FreeCacheEntriesFn>,

    /// Receives the host's services at registration (optional, ABI 11):
    /// [`alizarin_set_host`] for the [`host`] helpers.
    pub set_host_fn: Option<SetHostFn>,

    /// Render-leaves function (optional, ABI 13): a node's values as the
    /// host's render tree shows them, for core's renderers to link, asked in
    /// one batch per node per render. Values and config are passed **by
    /// pointer**.
    pub render_leaves_fn: Option<RenderLeavesFn>,

    /// Free function for RenderLeavesResult (null iff render_leaves_fn is null)
    pub free_render_leaves_fn: Option<FreeRenderLeavesFn>,

    /// Node-config merge (optional, ABI 14): one config from those a graph's
    /// layers give a node of this datatype. Without it, layers that set
    /// different configs conflict.
    pub merge_node_configs_fn: Option<MergeNodeConfigsFn>,

    /// Free function for MergeNodeConfigsResult (null iff merge_node_configs_fn is null)
    pub free_merge_node_configs_fn: Option<FreeMergeNodeConfigsFn>,

    /// What the datatype brings with it, as static JSON the host applies to its
    /// registries when it registers the handler (ABI 8; null for nothing):
    /// `{"list": bool, "widgets": [{"widget_id", "widget_name", "datatype",
    /// "default_config"}], "widget_for_datatype": {datatype: widget_name}}`,
    /// each key optional. `list` marks the datatype's tile value as a list (an
    /// array is the one value, not several), as core's own `concept-list`.
    /// The same JSON is what a WASM handler passes as `declarations`.
    pub declarations_ptr: *const u8,
    pub declarations_len: usize,

    /// ABI fingerprint of the crate the extension was built against. The host
    /// checks this at load and refuses a mismatch before any pointer crosses.
    pub abi: AbiFingerprint,

    /// Opaque data pointer (for extension use)
    pub user_data: *mut c_void,
}

/// Helper to create a TypeHandlerInfo
impl TypeHandlerInfo {
    /// The handler with `declarations` (static JSON; see the field) for the
    /// host to apply when it registers it.
    pub fn with_declarations(mut self, declarations: &'static str) -> Self {
        self.declarations_ptr = declarations.as_ptr();
        self.declarations_len = declarations.len();
        self
    }

    /// Create a handler without display rendering or marker resolution support
    pub fn new(type_name: &'static str, coerce_fn: CoerceFn, free_fn: FreeFn) -> Self {
        TypeHandlerInfo {
            type_name_ptr: type_name.as_ptr(),
            type_name_len: type_name.len(),
            coerce_fn: Some(coerce_fn),
            free_fn: Some(free_fn),
            render_display_fn: None,
            free_display_fn: None,
            resolve_markers_fn: None,
            free_resolve_markers_fn: None,
            validate_fn: None,
            free_validate_fn: None,
            render_search_fn: None,
            free_render_search_fn: None,
            index_spec_fn: None,
            free_index_spec_fn: None,
            node_config_fn: None,
            free_node_config_fn: None,
            check_node_config_fn: None,
            free_check_node_config_fn: None,
            display_as_list_fn: None,
            fold_identity_fn: None,
            fold_fn: None,
            fold_merge_fn: None,
            fold_remove_fn: None,
            fold_may_match_fn: None,
            free_fold_fn: None,
            rewrite_concepts_fn: None,
            free_rewrite_concepts_fn: None,
            cache_entries_fn: None,
            free_cache_entries_fn: None,
            set_host_fn: None,
            render_leaves_fn: None,
            free_render_leaves_fn: None,
            merge_node_configs_fn: None,
            free_merge_node_configs_fn: None,
            declarations_ptr: std::ptr::null(),
            declarations_len: 0,
            abi: abi_fingerprint(),
            user_data: std::ptr::null_mut(),
        }
    }

    /// Create a validate-only handler: no coercion (core keeps that), just a
    /// pointer-based validation function.
    pub fn new_validating(
        type_name: &'static str,
        validate_fn: ValidateFn,
        free_validate_fn: FreeValidateFn,
    ) -> Self {
        TypeHandlerInfo {
            type_name_ptr: type_name.as_ptr(),
            type_name_len: type_name.len(),
            coerce_fn: None,
            free_fn: None,
            render_display_fn: None,
            free_display_fn: None,
            resolve_markers_fn: None,
            free_resolve_markers_fn: None,
            validate_fn: Some(validate_fn),
            free_validate_fn: Some(free_validate_fn),
            render_search_fn: None,
            free_render_search_fn: None,
            index_spec_fn: None,
            free_index_spec_fn: None,
            node_config_fn: None,
            free_node_config_fn: None,
            check_node_config_fn: None,
            free_check_node_config_fn: None,
            display_as_list_fn: None,
            fold_identity_fn: None,
            fold_fn: None,
            fold_merge_fn: None,
            fold_remove_fn: None,
            fold_may_match_fn: None,
            free_fold_fn: None,
            rewrite_concepts_fn: None,
            free_rewrite_concepts_fn: None,
            cache_entries_fn: None,
            free_cache_entries_fn: None,
            set_host_fn: None,
            render_leaves_fn: None,
            free_render_leaves_fn: None,
            merge_node_configs_fn: None,
            free_merge_node_configs_fn: None,
            declarations_ptr: std::ptr::null(),
            declarations_len: 0,
            abi: abi_fingerprint(),
            user_data: std::ptr::null_mut(),
        }
    }

    /// Create a handler with display rendering support
    pub fn with_display_renderer(
        type_name: &'static str,
        coerce_fn: CoerceFn,
        free_fn: FreeFn,
        render_display_fn: RenderDisplayFn,
        free_display_fn: FreeDisplayFn,
    ) -> Self {
        TypeHandlerInfo {
            type_name_ptr: type_name.as_ptr(),
            type_name_len: type_name.len(),
            coerce_fn: Some(coerce_fn),
            free_fn: Some(free_fn),
            render_display_fn: Some(render_display_fn),
            free_display_fn: Some(free_display_fn),
            resolve_markers_fn: None,
            free_resolve_markers_fn: None,
            validate_fn: None,
            free_validate_fn: None,
            render_search_fn: None,
            free_render_search_fn: None,
            index_spec_fn: None,
            free_index_spec_fn: None,
            node_config_fn: None,
            free_node_config_fn: None,
            check_node_config_fn: None,
            free_check_node_config_fn: None,
            display_as_list_fn: None,
            fold_identity_fn: None,
            fold_fn: None,
            fold_merge_fn: None,
            fold_remove_fn: None,
            fold_may_match_fn: None,
            free_fold_fn: None,
            rewrite_concepts_fn: None,
            free_rewrite_concepts_fn: None,
            cache_entries_fn: None,
            free_cache_entries_fn: None,
            set_host_fn: None,
            render_leaves_fn: None,
            free_render_leaves_fn: None,
            merge_node_configs_fn: None,
            free_merge_node_configs_fn: None,
            declarations_ptr: std::ptr::null(),
            declarations_len: 0,
            abi: abi_fingerprint(),
            user_data: std::ptr::null_mut(),
        }
    }

    /// Create a handler with display rendering and marker resolution support
    pub fn with_display_and_markers(
        type_name: &'static str,
        coerce_fn: CoerceFn,
        free_fn: FreeFn,
        render_display_fn: RenderDisplayFn,
        free_display_fn: FreeDisplayFn,
        resolve_markers_fn: ResolveMarkersFn,
        free_resolve_markers_fn: FreeResolveMarkersFn,
    ) -> Self {
        TypeHandlerInfo {
            type_name_ptr: type_name.as_ptr(),
            type_name_len: type_name.len(),
            coerce_fn: Some(coerce_fn),
            free_fn: Some(free_fn),
            render_display_fn: Some(render_display_fn),
            free_display_fn: Some(free_display_fn),
            resolve_markers_fn: Some(resolve_markers_fn),
            free_resolve_markers_fn: Some(free_resolve_markers_fn),
            validate_fn: None,
            free_validate_fn: None,
            render_search_fn: None,
            free_render_search_fn: None,
            index_spec_fn: None,
            free_index_spec_fn: None,
            node_config_fn: None,
            free_node_config_fn: None,
            check_node_config_fn: None,
            free_check_node_config_fn: None,
            display_as_list_fn: None,
            fold_identity_fn: None,
            fold_fn: None,
            fold_merge_fn: None,
            fold_remove_fn: None,
            fold_may_match_fn: None,
            free_fold_fn: None,
            rewrite_concepts_fn: None,
            free_rewrite_concepts_fn: None,
            cache_entries_fn: None,
            free_cache_entries_fn: None,
            set_host_fn: None,
            render_leaves_fn: None,
            free_render_leaves_fn: None,
            merge_node_configs_fn: None,
            free_merge_node_configs_fn: None,
            declarations_ptr: std::ptr::null(),
            declarations_len: 0,
            abi: abi_fingerprint(),
            user_data: std::ptr::null_mut(),
        }
    }

    /// Check if this handler supports display rendering
    pub fn has_display_renderer(&self) -> bool {
        self.render_display_fn.is_some()
    }

    /// Check if this handler supports marker resolution
    pub fn has_marker_resolver(&self) -> bool {
        self.resolve_markers_fn.is_some()
    }
}

/// Standard free function for CoerceResult
///
/// Extensions can use this if they allocate results using the standard methods.
///
/// # Safety
/// This function must only be called once for a given `CoerceResult`.
/// The pointers in the result must have been allocated by this library using
/// `Box::into_raw(slice.into_boxed_slice())`. Calling this function multiple
/// times with the same result or with results from other sources will cause
/// undefined behavior.
#[no_mangle]
pub unsafe extern "C" fn alizarin_free_coerce_result(result: CoerceResult) {
    if !result.json_ptr.is_null() {
        let _ = Box::from_raw(std::ptr::slice_from_raw_parts_mut(
            result.json_ptr,
            result.json_len,
        ));
    }
    // Only free resolved if different from json
    if !result.resolved_ptr.is_null() && result.resolved_ptr != result.json_ptr {
        let _ = Box::from_raw(std::ptr::slice_from_raw_parts_mut(
            result.resolved_ptr,
            result.resolved_len,
        ));
    }
    if !result.error_ptr.is_null() {
        let _ = Box::from_raw(std::ptr::slice_from_raw_parts_mut(
            result.error_ptr,
            result.error_len,
        ));
    }
}

// =============================================================================
// Extension Mutation API
// =============================================================================

/// Result of a mutation operation
///
/// All pointers are owned by the extension and must be freed via `free_mutation_fn`.
#[repr(C)]
pub struct MutationResult {
    /// Success flag
    pub success: bool,

    /// Error message (null if success)
    pub error_ptr: *mut u8,
    pub error_len: usize,
}

impl MutationResult {
    /// Create a successful result
    pub fn success() -> Self {
        MutationResult {
            success: true,
            error_ptr: std::ptr::null_mut(),
            error_len: 0,
        }
    }

    /// Create an error result
    pub fn error(message: String) -> Self {
        let bytes = message.into_bytes();
        let len = bytes.len();
        let ptr = Box::into_raw(bytes.into_boxed_slice()) as *mut u8;

        MutationResult {
            success: false,
            error_ptr: ptr,
            error_len: len,
        }
    }

    /// Check if this result is an error
    pub fn is_error(&self) -> bool {
        !self.success
    }
}

/// Conformance level for mutations (must match alizarin-core's MutationConformance)
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MutationConformanceLevel {
    /// Valid for both branches and resource models
    AlwaysConformant = 0,
    /// Valid only for branches (isresource=false)
    BranchConformant = 1,
    /// Valid only for resource models (isresource=true)
    ModelConformant = 2,
    /// Not conformant with standard workflows
    NonConformant = 3,
}

/// Function signature for mutation handlers
///
/// # Arguments
/// * `graph_ptr` - JSON string of the graph to mutate
/// * `graph_len` - Length of graph JSON
/// * `params_ptr` - JSON string of mutation parameters
/// * `params_len` - Length of params JSON
/// * `output_ptr` - Output pointer for mutated graph JSON (caller allocates)
/// * `output_len` - Output pointer for mutated graph JSON length
///
/// # Returns
/// * `MutationResult` - Success or error
///
/// # Note
/// The handler receives the graph as JSON, applies the mutation, and writes
/// the mutated graph JSON back via output_ptr. The caller is responsible for
/// freeing the output.
pub type MutationHandlerFn = unsafe extern "C" fn(
    graph_ptr: *const u8,
    graph_len: usize,
    params_ptr: *const u8,
    params_len: usize,
    output_ptr: *mut *mut u8,
    output_len: *mut usize,
) -> MutationResult;

/// Function signature for freeing MutationResult
pub type FreeMutationResultFn = unsafe extern "C" fn(result: MutationResult);

/// Function signature for freeing mutation output
pub type FreeMutationOutputFn = unsafe extern "C" fn(ptr: *mut u8, len: usize);

/// Mutation handler registration info: what an extension hands the host (a
/// PyCapsule on Python, a BigInt pointer on NAPI); see [`mutation`].
#[repr(C)]
pub struct MutationHandlerInfo {
    /// ABI fingerprint the extension was compiled against; the host checks it
    /// before reading anything else.
    pub abi: AbiFingerprint,

    /// Mutation name (e.g., "clm.reference_change_collection")
    pub mutation_name_ptr: *const u8,
    pub mutation_name_len: usize,

    /// Handler function (required)
    pub handler_fn: MutationHandlerFn,

    /// Free function for MutationResult (required)
    pub free_result_fn: FreeMutationResultFn,

    /// Free function for mutation output (required)
    pub free_output_fn: FreeMutationOutputFn,

    /// Default conformance level for this mutation
    pub conformance: MutationConformanceLevel,

    /// Opaque data pointer (for extension use)
    pub user_data: *mut c_void,
}

impl MutationHandlerInfo {
    /// Create a new mutation handler info
    pub fn new(
        mutation_name: &'static str,
        handler_fn: MutationHandlerFn,
        free_result_fn: FreeMutationResultFn,
        free_output_fn: FreeMutationOutputFn,
        conformance: MutationConformanceLevel,
    ) -> Self {
        MutationHandlerInfo {
            abi: abi_fingerprint(),
            mutation_name_ptr: mutation_name.as_ptr(),
            mutation_name_len: mutation_name.len(),
            handler_fn,
            free_result_fn,
            free_output_fn,
            conformance,
            user_data: std::ptr::null_mut(),
        }
    }
}

// SAFETY: an extension's static info: its name points at `'static` bytes,
// its fns are plain fn pointers, and `user_data` is never dereferenced by the
// host.
unsafe impl Send for MutationHandlerInfo {}
unsafe impl Sync for MutationHandlerInfo {}

/// Standard free function for MutationResult
///
/// # Safety
/// This function must only be called once for a given `MutationResult`.
/// The error pointer in the result must have been allocated by this library using
/// `Box::into_raw(slice.into_boxed_slice())`. Calling this function multiple
/// times with the same result or with results from other sources will cause
/// undefined behavior.
#[no_mangle]
pub unsafe extern "C" fn alizarin_free_mutation_result(result: MutationResult) {
    if !result.error_ptr.is_null() {
        let _ = Box::from_raw(std::ptr::slice_from_raw_parts_mut(
            result.error_ptr,
            result.error_len,
        ));
    }
}

/// Standard free function for mutation output
///
/// # Safety
/// This function must only be called once for a given output pointer/length pair.
/// The pointer must have been allocated by this library using
/// `Box::into_raw(slice.into_boxed_slice())`. Calling this function multiple
/// times with the same pointer or with pointers from other sources will cause
/// undefined behavior.
#[no_mangle]
pub unsafe extern "C" fn alizarin_free_mutation_output(ptr: *mut u8, len: usize) {
    if !ptr.is_null() {
        let _ = Box::from_raw(std::ptr::slice_from_raw_parts_mut(ptr, len));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_coerce_result_success() {
        let result =
            CoerceResult::success(b"\"tile_data\"".to_vec(), b"{\"resolved\": true}".to_vec());
        assert!(!result.is_error());
        assert!(!result.json_ptr.is_null());
        assert!(!result.resolved_ptr.is_null());

        // Clean up
        unsafe { alizarin_free_coerce_result(result) };
    }

    #[test]
    fn test_coerce_result_error() {
        let result = CoerceResult::error("Test error".to_string());
        assert!(result.is_error());
        assert!(result.json_ptr.is_null());
        assert!(!result.error_ptr.is_null());

        // Clean up
        unsafe { alizarin_free_coerce_result(result) };
    }

    #[test]
    fn test_mutation_result_success() {
        let result = MutationResult::success();
        assert!(!result.is_error());
        assert!(result.success);
        assert!(result.error_ptr.is_null());
    }

    #[test]
    fn test_mutation_result_error() {
        let result = MutationResult::error("Mutation failed".to_string());
        assert!(result.is_error());
        assert!(!result.success);
        assert!(!result.error_ptr.is_null());

        // Clean up
        unsafe { alizarin_free_mutation_result(result) };
    }

    #[test]
    fn test_mutation_conformance_levels() {
        assert_eq!(MutationConformanceLevel::AlwaysConformant as u8, 0);
        assert_eq!(MutationConformanceLevel::BranchConformant as u8, 1);
        assert_eq!(MutationConformanceLevel::ModelConformant as u8, 2);
        assert_eq!(MutationConformanceLevel::NonConformant as u8, 3);
    }
}
