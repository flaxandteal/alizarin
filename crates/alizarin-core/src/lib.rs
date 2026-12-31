#![cfg_attr(target_arch = "wasm32", allow(irrefutable_let_patterns))]
//! Alizarin Core Library
//!
//! Platform-agnostic core functionality that can be used from:
//! - JavaScript/TypeScript via WASM bindings (alizarin-wasm)
//! - Python via PyO3 bindings (alizarin-python)
//! - Native Rust applications (alizarin-explorer)
//! - Other languages via C FFI

/// The version of alizarin-core (from Cargo.toml at compile time).
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

pub mod canonical;
pub mod card_traversal;
pub mod conversion;
pub mod csv_business_data_loader;
pub mod csv_model_loader;
pub mod datatype_fold;
pub mod datatype_index;
pub mod derive_abi;
pub mod exporter;
pub mod extension_abi;
pub mod extension_type_registry;
pub mod fold;
pub mod fold_aggregate;
pub mod graph;
pub mod graph_model_access;
pub mod graph_mutator;
pub mod instance_wrapper_core;
pub mod interner;
pub mod json_conversion;
pub mod label_resolution;
pub mod loader;
pub mod markdown;
pub mod mutation_abi;
pub mod node_config;
pub mod ontology;
pub mod path_resolution;
pub mod permissions;
pub mod pseudo_node_core;
pub mod pseudo_value_core;
pub mod quantize;
pub mod rdm_cache;
pub mod rdm_editing;
pub mod rdm_namespace;
pub mod realign;
pub mod registry;
pub mod rendered_text;
pub mod renderers;
pub mod resource_edit;
pub mod resource_links;
pub mod row_sink_abi;
pub use resource_edit::{EditOp, ResourceEdit, TileDelta, TileRef};
pub mod shared_mut;
pub mod skos;
pub mod slice_source;
pub use alizarin_extension_api::sorted_serde;
pub mod string_utils;
pub mod tile_positions;
pub mod tile_source;
pub mod type_coercion;
pub mod type_serialization;
pub mod value_cache;
pub use value_cache::{CacheLookups, ResourceLookup, ValueCache, ValueCacheBuild};

// Graph types
pub use graph::{
    aggregate_functions,
    allocate_multi_tile_id,
    apply_aggregate_additions,
    apply_aggregate_additions_in_registry,
    apply_aggregate_additions_to_resource,
    apply_aggregate_functions,
    apply_aggregate_functions_in_registry,
    apply_aggregate_functions_to_resource,
    apply_derive_functions,
    apply_stored_derive_functions,
    apply_stored_derive_functions_to_resources,
    batch_merge_resources,
    batch_merge_resources_from_json,
    build_backedges,
    canonical_tile_id,
    compare_nodes,
    compare_nodes_from_json,
    default_functions_registry,
    derive_functions,
    derived_tile_id,
    find_root_node,
    is_iterable_datatype,
    mark_aggregate_pending,
    mark_aggregate_pending_in_registry,
    merge_resources,
    merge_resources_from_json,
    model_class_name,
    multi_tile_id,
    new_tile_id,
    parse_resources_from_json_str,
    // Graph pruning
    prune_graph,
    resolve_derive_nodes,
    resource_reference_from_json,
    stored_derive_functions,
    streamed_merge_from_files,
    tile_namespace,
    // Aggregate functions
    AggregateConfig,
    AggregateContext,
    AggregateProvider,
    BatchMergeResult,
    // Derive (computed tiles)
    DeriveConfig,
    DeriveMode,
    DeriveProvider,
    DescriptorField,
    DescriptorProvider,
    FunctionsRegistry,
    GraphLookup,
    GraphWrapper,
    LanguageDescriptors,
    LayeredGraph,
    // Resource merging
    MergeAccumulator,
    MergeResult,
    NodeComparison,
    NodeValueWrite,
    PendingNode,
    // Resource registry for relationship resolution
    PopulateCachesOutput,
    PopulateCachesResult,
    PruneError,
    RegisteredFunction,
    RegisteredGraph,
    RelatedResourceEntry,
    ResolvedNode,
    ResourceEntry,
    StaticCard,
    StaticCardsXNodesXWidgets,
    // Additional Static* types
    StaticConstraint,
    StaticEdge,
    StaticFunctionsXGraphs,
    StaticGraph,
    StaticGraphMeta,
    StaticNode,
    StaticNodegroup,
    StaticPublication,
    StaticResource,
    StaticResourceDescriptors,
    StaticResourceMetadata,
    StaticResourceReference,
    StaticResourceRegistry,
    StaticResourceSummary,
    StaticTile,
    StaticTranslatableString,
    StoredDeriveChanges,
    StreamedMerge,
    StreamedMergeError,
    UnknownReference,
    AGGREGATE_FUNCTION_ID,
    COMPUTE_TILES_FUNCTION_ID,
    ITERABLE_DATATYPES,
    TILE_NAMESPACE_URI,
};

pub use canonical::{
    canonical_static, construct_static, construct_static_resource,
    resources_from_business_data_json, summaries_from_business_data_json,
};

// Loader
pub use loader::{
    import_prebuild, load_collections_from_dir, load_collections_from_dir_reporting,
    load_ontology_xml_from_dir, parse_business_data_bytes, parse_business_data_resource_bytes,
    stream_business_data_resources, BusinessDataRef, CollectionLoad, ImportPrebuildResult,
    LoaderError, PrebuildInfo, PrebuildLoader, DEFAULT_PREBUILD_BASE_URI,
};

// Exporter
pub use exporter::{
    build_prebuild_export, export_all_graphs, export_collections, export_graphs,
    export_single_collection, ExportError, ExportFile, PrebuildExportData,
};

#[cfg(not(target_arch = "wasm32"))]
pub use exporter::fs_writer::{
    export_collections_to_directory, export_prebuild_to_directory, write_to_directory,
};

// Interner types
#[cfg(feature = "multi-threaded")]
pub use interner::ThreadSafeInterner;
pub use interner::{InternedId, Interner, InternerExt};

// Node config types
pub use node_config::{
    NodeConfig, NodeConfigBoolean, NodeConfigConcept, NodeConfigDomain, NodeConfigManager,
    StaticDomainValue,
};

// Type coercion
pub use type_coercion::{
    // Phase 3: Config-dependent types
    coerce_boolean,
    coerce_concept_list,
    // Phase 4: RDM-dependent types
    coerce_concept_value,
    // Phase 1: Simple scalars
    coerce_date,
    coerce_domain_value,
    coerce_domain_value_list,
    coerce_edtf,
    // Phase 2: Dict types
    coerce_geojson,
    coerce_non_localized_string,
    coerce_number,
    // Phase 5: Format normalization
    coerce_resource_instance,
    coerce_resource_instance_list,
    coerce_string,
    coerce_url,
    // Dispatcher and result
    coerce_value,
    coerce_value_with_concepts,
    coerce_value_with_registry,
    // Language configuration
    get_current_language,
    get_descriptor_languages,
    set_current_language,
    set_descriptor_languages,
    CoercionResult,
    DEFAULT_LANGUAGE,
};

// Type serialization (output formatting)
pub use type_serialization::{
    // Individual serializers
    serialize_boolean,
    serialize_concept,
    serialize_concept_list,
    serialize_date,
    serialize_display,
    serialize_domain_value,
    serialize_domain_value_list,
    serialize_edtf,
    serialize_geojson,
    serialize_non_localized_string,
    serialize_number,
    serialize_resource_instance,
    serialize_resource_instance_list,
    serialize_string,
    serialize_tile_data,
    serialize_url,
    // Dispatcher functions
    serialize_value,
    // Context and resolvers
    ExternalResolver,
    ResourceDisplayResolver,
    SerializationContext,
    // Options and result
    SerializationMode,
    SerializationOptions,
    SerializationResult,
};

// Label resolution
pub use label_resolution::{
    alias_to_collection_for_graph, alias_to_collection_map_from_json,
    build_alias_to_collection_map, collections_for_tree_json, find_needed_collections,
    is_valid_uuid, node_collection_id, resolve_concept_value, validate_concept_values,
    validate_concept_values_from_json, ConceptDiagnostic, ConceptIdKind, ConceptLookup,
    ConceptSources, ConceptValidation, LabelResolutionConfig, DEFAULT_CONFIG_KEYS,
    DEFAULT_RESOLVABLE_DATATYPES,
};

// Card-based traversal (card hierarchy instead of node hierarchy)
pub use card_traversal::{
    cards_to_tree, cards_to_tree_from_json, cards_to_tree_from_json_registered, serialize_card,
    serialize_root_cards, CardSerializationParams,
};

// JSON conversion (tiles <-> tree)
pub use json_conversion::{
    batch_convert_trees, batch_tiles_to_trees_from_json, batch_trees_to_tiles_from_json,
    batch_trees_to_tiles_registered, build_tree_from_tiles, conversion_defaults,
    convert_single_tree, create_static_resource, resolve_extension_markers, resource_for_tree,
    resource_graph_id, resource_id_for_key, resource_tiles_to_tree,
    resource_tiles_to_tree_with_context, tiles_to_tree, tiles_to_tree_from_json,
    tiles_to_tree_from_json_registered, tree_to_tiles, tree_to_tiles_from_json,
    tree_to_tiles_registered, tree_to_tiles_with_namespace, tree_to_tiles_with_options,
    validate_business_data, BatchOptions, BatchOutcome, BatchTreesOutcome, BatchTreesToTiles,
    BusinessData, BusinessDataWrapper, IntoSharedTile, TreeToTilesOptions, ValidationDiagnostic,
    ValidationMode,
};

// Pseudo value core types (for JSON conversion)
pub use pseudo_node_core::PseudoNodeCore;
pub use pseudo_value_core::{
    matches_tile_filter, PseudoListCore, PseudoValueCore, TileBuilder, TileBuilderContext,
    TileBuilderMap, VisitorContext,
};

// Re-exported so bindings name the same ordered map type core uses (`TileStore`,
// `TileBuilderMap`) without each taking their own `indexmap` dependency.
pub use indexmap;

// Instance wrapper core types (for populate, semantic traversal)
pub use instance_wrapper_core::{
    create_pseudo_list_from_tiles, ensure_nodegroup, is_node_single_cardinality,
    is_node_single_cardinality_with, matches_semantic_child, resolve_and_filter_tiles,
    values_from_resource_nodegroup, ChildNodes, EnsureNodegroupResult, LoadState, ModelAccess,
    PopulateResult, ResourceInstanceWrapperCore, SemanticChildError, SemanticChildResult,
    TileStore, TreeSelector, ValuesFromNodegroupResult,
};

// Platform-agnostic ModelAccess from StaticGraph (used by Python, NAPI, etc.)
pub use graph_model_access::{describe_field, describe_field_group, GraphModelAccess};

// Path resolution (dot-separated path → nodegroup tiles)
pub use path_resolution::{
    resolve_path_in_graph, resolve_path_segments, PathError, PathResolutionInfo, ResolvedPath,
};

// Tile source trait (pluggable tile backends)
pub use tile_source::{TileSource, TileSourceError};

// The built-in fold Aggregate provider
pub use fold_aggregate::{FoldAggregate, FOLD_AGGREGATE_PROVIDER_ID};

// Slices for Aggregate functions (visited once, possibly streamed)
#[cfg(not(target_arch = "wasm32"))]
pub use slice_source::BusinessDataFileSlice;
pub use slice_source::{GraphSource, RegisteredGraphs, SliceMember, SliceSource};

// RDM cache types
pub use rdm_cache::{
    rdm_to_skos_collection, rdm_to_skos_collection_excluding, skos_to_rdm_collection, RdmCache,
    RdmCollection, RdmConcept, RdmValueInfo,
};
pub use rdm_editing::{
    add_to_global_rdm_cache_from_skos_json, compose_collections_from_csv_in_global_rdm_cache,
    compose_collections_in_global_rdm_cache, global_rdm_concept_pref_label,
    global_rdm_lookup_value, read_skos_collections_json, skos_collections_from_json,
    update_collection_in_global_rdm_cache, update_collection_nested_in_global_rdm_cache,
    NestedLabels, RdmLabel, SkosJsonRead,
};

// RDM namespace utilities (deterministic UUID generation)
pub use rdm_namespace::{
    clear_rdm_namespace, generate_collection_uuid, generate_concept_uuid,
    generate_concept_uuid_from_str, generate_value_uuid, get_rdm_namespace, get_rdm_namespace_raw,
    has_rdm_namespace, labels_to_deterministic_string, parse_rdm_namespace, set_rdm_namespace,
};

// Graph mutator types (builder pattern for graph construction)
pub use graph_mutator::{
    added_node_id,
    apply_instructions,
    apply_mutations,
    apply_mutations_create_from_json,
    apply_mutations_from_json,
    apply_mutations_from_json_validated,
    apply_mutations_from_json_with_extensions,
    // Extension-aware mutation API
    apply_mutations_with_extensions,
    build_graph_from_instructions,
    build_graph_from_instructions_csv,
    build_graph_from_instructions_json,
    build_graph_from_instructions_with_extensions,
    default_card_component,
    generate_uuid_v5,
    get_default_widget_for_datatype,
    get_mutation_schema,
    grafted_id,
    mutations_to_json,
    parse_instructions_from_csv,
    slugify,
    AddCardParams,
    AddEdgeParams,
    AddNodeParams,
    AddNodegroupParams,
    AddWidgetParams,
    // Grafting
    AliasClash,
    CardComponent,
    CardOptions,
    // Utilities
    Cardinality,
    CreateGraphParams,
    ExtensionMutationHandler,
    // Extension mutations
    ExtensionMutationParams,
    ExtensionMutationRegistry,
    GraftedItem,
    // Instruction-based API
    GraphInstruction,
    // Mutation types (Command pattern)
    GraphMutation,
    // Builder and options
    GraphMutator,
    MutationConformance,
    MutationError,
    // JSON-based mutation API
    MutationRequest,
    MutationRequestOptions,
    MutatorOptions,
    NodeDefinition,
    NodeOptions,
    RenameGraphParams,
    RenameNodeParams,
    // Widget types
    Widget,
    DEFAULT_CARD_COMPONENT_ID,
    WIDGETS,
};

// Ontology validation
pub use ontology::{OntologyConfig, OntologyError, OntologyValidationDetail, OntologyValidator};

// Graph registry (for looking up graphs by graph_id)
pub use registry::{
    clear_registry, get_graph, get_registered_graph_ids, is_graph_registered,
    layered_graph_warnings, override_registered_graph_descriptor_template, register_graph,
    register_graph_from_json, register_graph_owned, register_layered_graph,
    register_layered_graph_from_json, register_layered_graph_with, registered_graph,
    registered_graph_json, registered_graph_meta, registered_graph_schema, registered_static_graph,
    registry_size, unregister_graph,
};

// Model registry: a model per model wrapper, by id; a graph id names its latest
pub use registry::{
    clear_model_registry, get_model, register_model, register_model_with_id,
    registered_model_count, release_model, set_model_default_allow, set_model_permissions,
    unregister_model, update_model,
};

// List datatype registry (for datatypes where array IS the value)
pub use registry::{
    is_list_datatype, list_datatypes, register_list_datatype, unregister_list_datatype,
};

// Widget mapping registry (for extension datatype -> widget mappings)
pub use registry::{
    get_widget_for_datatype, register_widget_for_datatype, unregister_widget_for_datatype,
    widget_mappings,
};

// Widget registry (for extension widget definitions)
pub use registry::{
    apply_handler_declarations, get_registered_widget, register_widget, registered_widgets,
    unregister_widget, HandlerDeclarations, RegisteredWidget,
};

// Global RDM cache (for concept lookups across FFI targets)
pub use registry::{
    add_collection_to_global_rdm_cache, add_to_global_rdm_cache_from_skos,
    add_to_global_rdm_cache_from_skos_xml, clear_global_rdm_cache, ensure_global_rdm_cache,
    get_global_rdm_cache, get_global_rdm_cache_arc, global_rdm_get_collection_ids,
    global_rdm_get_parent_id, global_rdm_has_collection, global_rdm_lookup_label,
    has_global_rdm_cache, remove_from_global_rdm_cache, set_global_rdm_cache,
    with_global_rdm_cache, with_global_rdm_cache_mut,
};

// Global extension type registry (for extension crates like alizarin-pg)
pub use registry::{
    clear_global_extension_registry, get_global_extension_registry, has_global_extension_registry,
    set_global_extension_registry,
};

// Global graph-attached function registry (Derive / Descriptor providers).
pub use registry::{
    clear_global_functions_registry, get_global_functions_registry,
    with_global_functions_registry_mut,
};

// Shared C-ABI extension-handler machinery (used by Python + NAPI bindings).
pub use extension_abi::{
    build_extension_registry_from_registered, has_registered_handler, register_handler_from_ptr,
    registered_handler_types, unregister_handler,
};

// Permission rules (for conditional tile filtering)
pub use permissions::{evaluate_tile_path, PermissionRule};

// String utilities
pub use string_utils::{camel_to_snake, snake_to_camel, sort_json_keys, transform_keys_to_snake};

// Extension type registry (unified handler infrastructure for WASM/Python)
pub use datatype_index::datatype_index_spec;
pub use extension_type_registry::{
    ExtensionCoercion, ExtensionError, ExtensionTypeHandler, ExtensionTypeRegistry,
    HandlerCapabilities, IndexClass, IndexSpec, ValidationResult,
};

// CSV model loader (3-CSV format: graph.csv, nodes.csv, collections.csv)
pub use csv_model_loader::{
    build_graph_from_model_csvs, model_csvs_to_collections, model_csvs_to_instructions,
    parse_model_csvs, validate_model_csvs, validate_model_csvs_from_strings, CollectionRow,
    CsvModelDiagnostic, CsvModelError, DiagnosticLevel, GraphFromCsvs, GraphRow, ModelCsvBundle,
    NodeRow,
};

// CSV business data loader
pub use csv_business_data_loader::{
    build_resources_from_business_csv, build_resources_from_business_csv_with_context,
    build_resources_from_business_csv_with_warnings, wrap_business_data, BusinessDataCsvOptions,
    BusinessDataCsvResult,
};
