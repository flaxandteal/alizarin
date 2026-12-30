"""
Alizarin Python Bindings

This package provides Python bindings for Alizarin, matching the TypeScript/JavaScript
API for working with Arches cultural heritage data.

The architecture implements a three-layer caching system:
1. Rust pseudo_cache - authoritative source of truth for tile data
2. Python _pseudo_cache - cached wrapped Python objects (avoids repeated Rust calls)
3. Python value_cache - JSON-serializable cache for performance
"""

from __future__ import annotations

import json
from typing import Any, Dict, List, Optional, TYPE_CHECKING

# =============================================================================
# Rust Extension Import
# =============================================================================

# The native module is required (the rest of the package imports it too).
from . import alizarin as _alizarin_rust
register_graph = _alizarin_rust.register_graph
register_layered_graph = _alizarin_rust.register_layered_graph
layered_graph_warnings = _alizarin_rust.layered_graph_warnings
get_graph_meta = _alizarin_rust.get_graph_meta
apply_aggregate_functions_from_file = _alizarin_rust.apply_aggregate_functions_from_file
fold_may_match = _alizarin_rust.fold_may_match
get_graph_json = _alizarin_rust.get_graph_json
get_graph_schema = _alizarin_rust.get_graph_schema
tiles_to_tree = _alizarin_rust.tiles_to_tree
cards_to_tree = _alizarin_rust.cards_to_tree
build_tree_from_tiles = _alizarin_rust.build_tree_from_tiles
tree_to_tiles = _alizarin_rust.tree_to_tiles
collection_to_skos_xml = _alizarin_rust.collection_to_skos_xml
collections_to_skos_xml = _alizarin_rust.collections_to_skos_xml
batch_trees_to_tiles = _alizarin_rust.batch_trees_to_tiles
batch_trees_to_row_sink = _alizarin_rust.batch_trees_to_row_sink
batch_tiles_to_trees = _alizarin_rust.batch_tiles_to_trees
compose_resource_layers = _alizarin_rust.compose_resource_layers
resource_lifecycle_state = _alizarin_rust.resource_lifecycle_state
transition_resource_lifecycle = _alizarin_rust.transition_resource_lifecycle
build_resources_from_business_csv = _alizarin_rust.build_resources_from_business_csv
build_graph_from_model_csvs = _alizarin_rust.build_graph_from_model_csvs
validate_model_csvs = _alizarin_rust.validate_model_csvs
merge_resources = _alizarin_rust.merge_resources
batch_merge_resources = _alizarin_rust.batch_merge_resources
streamed_merge_from_files = _alizarin_rust.streamed_merge_from_files
TreeToTilesIterator = _alizarin_rust.TreeToTilesIterator
# The registry handle, named as on WASM and NAPI; Python's public name for it
# is ResourceRegistry, as JS's wrapper over it (notes/static-wrapper-design.md).
RegistryHandle = _alizarin_rust.RegistryHandle
ResourceRegistry = RegistryHandle
validate_concept_values = _alizarin_rust.validate_concept_values
override_descriptor_template = _alizarin_rust.override_descriptor_template
PyResourceModelWrapper = _alizarin_rust.PyResourceModelWrapper
import_prebuild = _alizarin_rust.import_prebuild
export_prebuild = _alizarin_rust.export_prebuild
build_prebuild_export = _alizarin_rust.build_prebuild_export
export_graphs = _alizarin_rust.export_graphs
export_all_graphs = _alizarin_rust.export_all_graphs
export_graphs_to_dir = _alizarin_rust.export_graphs_to_dir
export_all_graphs_to_dir = _alizarin_rust.export_all_graphs_to_dir
export_collections_to_dir = _alizarin_rust.export_collections_to_dir
get_registered_graph_ids = _alizarin_rust.get_registered_graph_ids


# =============================================================================
# Chunked Merge (memory-efficient batch merging)
# =============================================================================

def chunked_merge_resources(
    json_strings: List[str],
    chunk_size: int = 10,
    recompute_descriptors: bool = True,
    strict: bool = True,
    on_chunk_complete: Optional[Any] = None,
) -> Dict[str, Any]:
    """
    Memory-efficient alternative to batch_merge_resources for large datasets.

    Processes json_strings in chunks of chunk_size, merging progressively.
    Optional on_chunk_complete(chunk_index, total_chunks) callback for progress.

    If strict=True (default), raises ValueError on conflicting data when unifying
    cardinality-1 tiles. Identical data and gap-filling are always allowed.
    """
    if not json_strings:
        return {"resources": [], "merge_stats": {"total_input": 0, "duplicates_removed": 0}}

    total_chunks = (len(json_strings) + chunk_size - 1) // chunk_size
    merged = None

    for chunk_idx in range(0, len(json_strings), chunk_size):
        chunk_strings = json_strings[chunk_idx:chunk_idx + chunk_size]

        chunk_result = batch_merge_resources(
            chunk_strings,
            recompute_descriptors=False,
            strict=strict,
        )

        if merged is None:
            merged = chunk_result
        else:
            merged_json = json.dumps({"business_data": {"resources": merged["resources"]}})
            chunk_json = json.dumps({"business_data": {"resources": chunk_result["resources"]}})
            merged = batch_merge_resources(
                [merged_json, chunk_json],
                recompute_descriptors=False,
                strict=strict,
            )

        if on_chunk_complete is not None:
            on_chunk_complete(chunk_idx // chunk_size + 1, total_chunks)

    if recompute_descriptors and merged and merged["resources"]:
        final_json = json.dumps({"business_data": {"resources": merged["resources"]}})
        merged = batch_merge_resources([final_json], recompute_descriptors=True, strict=strict)

    return merged or {"resources": [], "merge_stats": {"total_input": 0, "duplicates_removed": 0}}


# =============================================================================
# Static Types (pure Python, matching TypeScript static-types.ts)
# =============================================================================

from .static_types import (
    # Translatable strings
    StaticTranslatableString,
    DescriptorString,
    # Nodes
    StaticNode,
    StaticEdge,
    StaticNodegroup,
    StaticConstraint,
    StaticCard,
    # Tiles
    StaticTile,
    # Publication
    StaticPublication,
    # Graph metadata
    StaticGraphMeta,
    StaticFunctionsXGraphs,
    StaticCardsXNodesXWidgets,
    # Graph
    StaticGraph,
    # Resources
    StaticResourceDescriptors,
    StaticResourceMetadata,
    StaticResourceSummary,
    StaticResourceReference,
    StaticResource,
    # RDM (Concepts/Collections)
    StaticValue,
    StaticConcept,
    StaticCollection,
    StaticDomainValue,
)

# =============================================================================
# Pseudo Values (matching TypeScript pseudos.ts)
# =============================================================================

from .pseudos import (
    # Protocol
    IPseudo,
    # Classes
    PseudoValue,
    PseudoList,
    # Factory functions
    wrap_rust_pseudo,
    create_pseudo_value,
    create_pseudo_list,
)

# =============================================================================
# Semantic ViewModel (matching TypeScript semantic.ts)
# =============================================================================

from .semantic import SemanticViewModel

# =============================================================================
# View Models (matching TypeScript viewModels.ts)
# =============================================================================

from .view_models import (
    # Protocol
    IViewModel,
    # Factory function
    get_view_model,
    # Constants
    DEFAULT_LANGUAGE,
    CUSTOM_DATATYPES,
    # ViewContext
    ViewContext,
    view_context,
    # List ViewModels
    ResourceInstanceListViewModel,
    ConceptListViewModel,
    DomainValueListViewModel,
    # Value ViewModels
    StringViewModel,
    DateViewModel,
    EDTFViewModel,
    NumberViewModel,
    BooleanViewModel,
    UrlViewModel,
    NonLocalizedStringViewModel,
    GeoJSONViewModel,
    # Reference ViewModels
    ResourceInstanceViewModel,
    ConceptValueViewModel,
    DomainValueViewModel,
    # Cache entries
    ConceptListCacheEntry,
    ConceptValueCacheEntry,
    ResourceInstanceCacheEntry,
    ResourceInstanceListCacheEntry,
)

# =============================================================================
# Graph Manager Protocols (matching TypeScript interfaces.ts)
# =============================================================================

from .graph_manager import (
    # Protocols
    IRIVM,
    IWKRM,
    IModelWrapper,
    IInstanceWrapper,
    IReferenceDataManager,
    # Classes
    WKRM,
)

# =============================================================================
# Model Wrapper (matching TypeScript graphManager.ts)
# =============================================================================

from .model_wrapper import ResourceModelWrapper
from .graph_mutator import GraphMutator


def load_model(graph_id: str, default_allow: bool) -> ResourceModelWrapper:
    """
    Load a ResourceModelWrapper from a registered graph ID.

    Convenience function that handles all the boilerplate of loading a graph
    from the Rust registry and setting up the model wrapper.

    Args:
        graph_id: The graph ID returned by register_graph()
        default_allow: Required. Whether nodegroups without a permission rule
            are readable (False: each denied until granted).

    Returns:
        A fully initialized ResourceModelWrapper with nodes built

    Example:
        >>> import alizarin
        >>> graph_id = alizarin.register_graph(graph_json)
        >>> model = alizarin.load_model(graph_id, True)
        >>> # model is ready to use
    """
    return ResourceModelWrapper.from_graph_id(graph_id, default_allow)

# =============================================================================
# Instance Wrapper (matching TypeScript graphManager.ts)
# =============================================================================

from .instance_wrapper import (
    ResourceInstanceWrapper,
    GetMeta,
)

# =============================================================================
# Node Config (matching TypeScript nodeConfig.ts)
# =============================================================================

from .node_config import (
    INodeConfig,
    StaticNodeConfigBoolean,
    StaticNodeConfigConcept,
    StaticNodeConfigDomain,
    NodeConfigManager,
    nodeConfigManager,
    register_node_config_adapter,
)

# =============================================================================
# Extension Registration (for CLM and other extensions)
# =============================================================================

from . import alizarin as _alizarin_rust
register_extension_handler = _alizarin_rust.register_extension_handler
has_extension_handler = _alizarin_rust.has_extension_handler
# Derive providers from extensions (a capsule over their DeriveProviderInfo),
# as TypeScript's registerDeriveProvider / hasDeriveProvider.
register_derive_provider = _alizarin_rust.register_derive_provider
has_derive_provider = _alizarin_rust.has_derive_provider
extension_coerce = _alizarin_rust.extension_coerce
has_display_renderer = _alizarin_rust.has_display_renderer
unregister_extension_handler = _alizarin_rust.unregister_extension_handler
extension_resolve_markers = _alizarin_rust.extension_resolve_markers
extension_render_display = _alizarin_rust.extension_render_display
get_registered_extension_handlers = _alizarin_rust.get_registered_extension_handlers

# =============================================================================
# Graph Mutation API (JSON-based mutations)
# =============================================================================

from . import alizarin as _alizarin_rust
apply_mutations_from_json = _alizarin_rust.apply_mutations_from_json
apply_mutations_create = _alizarin_rust.apply_mutations_create
apply_mutations_with_extensions = _alizarin_rust.apply_mutations_with_extensions
register_extension_mutation = _alizarin_rust.register_extension_mutation
unregister_extension_mutation = _alizarin_rust.unregister_extension_mutation
has_extension_mutation = _alizarin_rust.has_extension_mutation
get_registered_extension_mutations = _alizarin_rust.get_registered_extension_mutations
generate_uuid_v5 = _alizarin_rust.generate_uuid_v5
# The id a record gets from its key (id_key, slug), before converting it.
resource_id_for_key = _alizarin_rust.resource_id_for_key
# A model's class name (studly case of its slug, else its name), as the WKRM's.
model_class_name = _alizarin_rust.model_class_name
# A resource's reference (StaticResourceReference) from its cache entry.
resource_reference = _alizarin_rust.resource_reference
# A resource's links to other resources, each with its property.
resource_links = _alizarin_rust.resource_links
# Release a replaced model (a graph manager does), and how many are registered.
release_model = _alizarin_rust.release_model
registered_model_count = _alizarin_rust.registered_model_count
# What a plain string is taken as (coercion, edits): core's, as TypeScript's
# setCurrentLanguage / getCurrentLanguage are.
get_current_language = _alizarin_rust.get_current_language
set_current_language = _alizarin_rust.set_current_language
# The languages descriptors are computed in (Arches' LANGUAGES), as TypeScript's.
get_descriptor_languages = _alizarin_rust.get_descriptor_languages
set_descriptor_languages = _alizarin_rust.set_descriptor_languages
get_mutation_schema = _alizarin_rust.get_mutation_schema
build_graph_from_instructions = _alizarin_rust.build_graph_from_instructions
build_graph_from_csv = _alizarin_rust.build_graph_from_csv
OntologyValidator = _alizarin_rust.OntologyValidator

# =============================================================================
# List Datatype Registry (for datatypes where array IS the value)
# =============================================================================

from . import alizarin as _alizarin_rust
register_list_datatype = _alizarin_rust.register_list_datatype
is_list_datatype = _alizarin_rust.is_list_datatype
list_datatypes = _alizarin_rust.list_datatypes

# =============================================================================
# Widget Registry (for extension datatype -> widget mappings)
# =============================================================================

register_widget_for_datatype = _alizarin_rust.register_widget_for_datatype
get_widget_for_datatype = _alizarin_rust.get_widget_for_datatype
register_widget = _alizarin_rust.register_widget
registered_widgets = _alizarin_rust.registered_widgets
widget_mappings = _alizarin_rust.widget_mappings

# =============================================================================
# RDM (Reference Data Manager) Cache
# =============================================================================

RustRdmConcept = _alizarin_rust.RustRdmConcept
RustRdmCollection = _alizarin_rust.RustRdmCollection
RustRdmCache = _alizarin_rust.RustRdmCache
set_global_rdm_cache = _alizarin_rust.set_global_rdm_cache
get_global_rdm_cache = _alizarin_rust.get_global_rdm_cache
clear_global_rdm_cache = _alizarin_rust.clear_global_rdm_cache
has_global_rdm_cache = _alizarin_rust.has_global_rdm_cache
global_rdm_has_collection = _alizarin_rust.global_rdm_has_collection
global_rdm_lookup_label = _alizarin_rust.global_rdm_lookup_label
global_rdm_lookup_value = _alizarin_rust.global_rdm_lookup_value
global_rdm_concept_pref_label = _alizarin_rust.global_rdm_concept_pref_label
global_rdm_get_parent_id = _alizarin_rust.global_rdm_get_parent_id
global_rdm_get_collection_ids = _alizarin_rust.global_rdm_get_collection_ids
remove_from_global_rdm_cache = _alizarin_rust.remove_from_global_rdm_cache
add_collection_to_global_rdm_cache = _alizarin_rust.add_collection_to_global_rdm_cache
add_to_global_rdm_cache_from_skos_xml = _alizarin_rust.add_to_global_rdm_cache_from_skos_xml
add_to_global_rdm_cache_from_skos_json = _alizarin_rust.add_to_global_rdm_cache_from_skos_json
read_skos_collection_json = _alizarin_rust.read_skos_collection_json
update_collection_in_global_rdm_cache = _alizarin_rust.update_collection_in_global_rdm_cache
update_collection_nested_in_global_rdm_cache = _alizarin_rust.update_collection_nested_in_global_rdm_cache
compose_collections_in_global_rdm_cache = _alizarin_rust.compose_collections_in_global_rdm_cache
compose_collections_from_csv_in_global_rdm_cache = _alizarin_rust.compose_collections_from_csv_in_global_rdm_cache
# RDM namespace configuration for deterministic UUID generation
set_rdm_namespace = _alizarin_rust.set_rdm_namespace
get_rdm_namespace = _alizarin_rust.get_rdm_namespace
get_rdm_namespace_raw = _alizarin_rust.get_rdm_namespace_raw
parse_rdm_namespace = _alizarin_rust.parse_rdm_namespace
generate_collection_uuid = _alizarin_rust.generate_collection_uuid
generate_concept_uuid = _alizarin_rust.generate_concept_uuid
generate_value_uuid = _alizarin_rust.generate_value_uuid
labels_to_deterministic_string = _alizarin_rust.labels_to_deterministic_string
has_rdm_namespace = _alizarin_rust.has_rdm_namespace
clear_rdm_namespace = _alizarin_rust.clear_rdm_namespace
build_alias_to_collection_map = _alizarin_rust.build_alias_to_collection_map
get_default_resolvable_datatypes = _alizarin_rust.get_default_resolvable_datatypes
get_default_config_keys = _alizarin_rust.get_default_config_keys
find_needed_collections = _alizarin_rust.find_needed_collections
collections_for_tree = _alizarin_rust.collections_for_tree
is_valid_uuid = _alizarin_rust.is_valid_uuid
summary_to_metadata = _alizarin_rust.summary_to_metadata
static_resource_from_summary = _alizarin_rust.static_resource_from_summary
construct_static = _alizarin_rust.construct_static
compare_nodes = _alizarin_rust.compare_nodes
number_display = _alizarin_rust.number_display
resources_from_business_data_json = _alizarin_rust.resources_from_business_data_json
summaries_from_business_data_json = _alizarin_rust.summaries_from_business_data_json

# =============================================================================
# Build Pipeline Utilities
# =============================================================================

def process_mutation_csvs(
    directory=".",
    ontology_validator=None,
    pattern=r"\d+_.*\.csv",
    exclude_pattern=None,
):
    """Process numbered CSV mutation files from a directory.

    Globs files matching pattern, processes each through build_graph_from_csv,
    and registers the resulting graphs.

    Args:
        directory: Path to directory containing CSV files.
        ontology_validator: Optional OntologyValidator for validation.
        pattern: Regex pattern for CSV filenames (default: numbered files).
        exclude_pattern: Optional regex pattern to exclude matching files.

    Returns:
        List of registered graph IDs.
    """
    import os
    import re
    from pathlib import Path

    directory = Path(directory)
    csv_files = sorted(
        f for f in os.listdir(directory)
        if re.match(pattern, f)
        and (exclude_pattern is None or not re.match(exclude_pattern, f))
    )

    graph_ids = []
    for csv_file in csv_files:
        csv_text = (directory / csv_file).read_text()
        graph_json = build_graph_from_csv(csv_text, ontology_validator=ontology_validator)
        graph_id = register_graph(graph_json)
        graph_ids.append(graph_id)
    return graph_ids


# =============================================================================
# Version
# =============================================================================

__version__ = "2.0.0-alpha.168"

# =============================================================================
# Exports
# =============================================================================

__all__ = [
    # Version
    "__version__",
    # Graph registry
    "register_graph",
    "register_layered_graph",
    "layered_graph_warnings",
    "get_graph_json",
    "get_graph_meta",
    # Aggregate functions
    "apply_aggregate_functions_from_file",
    "fold_may_match",
    "get_graph_schema",
    # Core Rust functions
    "tiles_to_tree",
    "cards_to_tree",
    "build_tree_from_tiles",
    "tree_to_tiles",
    "collection_to_skos_xml",
    "collections_to_skos_xml",
    "batch_trees_to_tiles",
    "batch_trees_to_row_sink",
    "compose_resource_layers",
    "resource_lifecycle_state",
    "transition_resource_lifecycle",
    "build_resources_from_business_csv",
    "build_graph_from_model_csvs",
    "validate_model_csvs",
    "batch_tiles_to_trees",
    "merge_resources",
    "batch_merge_resources",
    "streamed_merge_from_files",
    "chunked_merge_resources",
    "TreeToTilesIterator",
    "RegistryHandle",
    "ResourceRegistry",
    "validate_concept_values",
    "override_descriptor_template",
    # Static Types
    "StaticTranslatableString",
    "DescriptorString",
    "StaticNode",
    "StaticEdge",
    "StaticNodegroup",
    "StaticConstraint",
    "StaticCard",
    "StaticTile",
    "StaticPublication",
    "StaticGraphMeta",
    "StaticFunctionsXGraphs",
    "StaticCardsXNodesXWidgets",
    "StaticGraph",
    "StaticResourceDescriptors",
    "StaticResourceMetadata",
    "StaticResourceSummary",
    "StaticResourceReference",
    "StaticResource",
    "StaticValue",
    "StaticConcept",
    "StaticCollection",
    "StaticDomainValue",
    # Pseudos
    "IPseudo",
    "PseudoValue",
    "PseudoList",
    "wrap_rust_pseudo",
    "create_pseudo_value",
    "create_pseudo_list",
    # Semantic
    "SemanticViewModel",
    # ViewModels
    "IViewModel",
    "get_view_model",
    "DEFAULT_LANGUAGE",
    "CUSTOM_DATATYPES",
    "ViewContext",
    "view_context",
    "ResourceInstanceListViewModel",
    "ConceptListViewModel",
    "DomainValueListViewModel",
    "StringViewModel",
    "DateViewModel",
    "EDTFViewModel",
    "NumberViewModel",
    "BooleanViewModel",
    "UrlViewModel",
    "NonLocalizedStringViewModel",
    "GeoJSONViewModel",
    "ResourceInstanceViewModel",
    "ConceptValueViewModel",
    "DomainValueViewModel",
    "ConceptListCacheEntry",
    "ConceptValueCacheEntry",
    "ResourceInstanceCacheEntry",
    "ResourceInstanceListCacheEntry",
    # Graph Manager Protocols
    "IRIVM",
    "IWKRM",
    "IModelWrapper",
    "IInstanceWrapper",
    "IReferenceDataManager",
    "WKRM",
    # Model Wrapper
    "ResourceModelWrapper",
    "GraphMutator",
    "load_model",
    # Instance Wrapper
    "ResourceInstanceWrapper",
    "GetMeta",
    # Node Config
    "INodeConfig",
    "StaticNodeConfigBoolean",
    "StaticNodeConfigConcept",
    "StaticNodeConfigDomain",
    "NodeConfigManager",
    "nodeConfigManager",
    "register_node_config_adapter",
    # Extension Registration
    "register_extension_handler",
    "has_extension_handler",
    "register_derive_provider",
    "has_derive_provider",
    "extension_coerce",
    "has_display_renderer",
    "unregister_extension_handler",
    "extension_resolve_markers",
    "extension_render_display",
    "get_registered_extension_handlers",
    # List Datatype Registry
    "register_list_datatype",
    "is_list_datatype",
    "list_datatypes",
    # Widget Registry
    "register_widget_for_datatype",
    "get_widget_for_datatype",
    "register_widget",
    "registered_widgets",
    "widget_mappings",
    # RDM Cache
    "RustRdmConcept",
    "RustRdmCollection",
    "RustRdmCache",
    "set_global_rdm_cache",
    "get_global_rdm_cache",
    "clear_global_rdm_cache",
    "has_global_rdm_cache",
    "global_rdm_has_collection",
    "global_rdm_lookup_label",
    "global_rdm_lookup_value",
    "global_rdm_concept_pref_label",
    "global_rdm_get_parent_id",
    "global_rdm_get_collection_ids",
    "remove_from_global_rdm_cache",
    "add_collection_to_global_rdm_cache",
    "add_to_global_rdm_cache_from_skos_xml",
    "add_to_global_rdm_cache_from_skos_json",
    "read_skos_collection_json",
    "update_collection_in_global_rdm_cache",
    "update_collection_nested_in_global_rdm_cache",
    "compose_collections_in_global_rdm_cache",
    "compose_collections_from_csv_in_global_rdm_cache",
    # RDM Namespace (for deterministic UUID generation)
    "set_rdm_namespace",
    "get_rdm_namespace",
    "get_rdm_namespace_raw",
    "parse_rdm_namespace",
    "generate_collection_uuid",
    "generate_concept_uuid",
    "generate_value_uuid",
    "labels_to_deterministic_string",
    "has_rdm_namespace",
    "clear_rdm_namespace",
    "build_alias_to_collection_map",
    "get_default_resolvable_datatypes",
    "get_default_config_keys",
    "find_needed_collections",
    "collections_for_tree",
    "is_valid_uuid",
    "summary_to_metadata",
    "static_resource_from_summary",
    "construct_static",
    "compare_nodes",
    "number_display",
    "resources_from_business_data_json",
    "summaries_from_business_data_json",
    # Graph Mutation API
    "apply_mutations_from_json",
    "apply_mutations_create",
    "apply_mutations_with_extensions",
    "register_extension_mutation",
    "unregister_extension_mutation",
    "has_extension_mutation",
    "get_registered_extension_mutations",
    "generate_uuid_v5",
    "resource_id_for_key",
    "model_class_name",
    "resource_reference",
    "resource_links",
    "release_model",
    "registered_model_count",
    "get_current_language",
    "set_current_language",
    "get_descriptor_languages",
    "set_descriptor_languages",
    "get_mutation_schema",
    "build_graph_from_instructions",
    "build_graph_from_csv",
    # Ontology Validation
    "OntologyValidator",
    # Prebuild import/export
    "import_prebuild",
    "export_prebuild",
    "build_prebuild_export",
    "export_graphs",
    "export_all_graphs",
    "export_graphs_to_dir",
    "export_all_graphs_to_dir",
    "export_collections_to_dir",
    "get_registered_graph_ids",
    # Build pipeline
    "process_mutation_csvs",
]

# Names renamed to the bindings' one name for each function (as WASM's and
# NAPI's), kept for one release: each warns, then gives the new function.
_DEPRECATED_NAMES = {
    "tiles_to_json_tree": "tiles_to_tree",
    "json_tree_to_tiles": "tree_to_tiles",
    "cards_to_json_tree": "cards_to_tree",
    "skos_collection_to_xml": "collection_to_skos_xml",
    "skos_collections_to_xml": "collections_to_skos_xml",
    "register_type_handler": "register_extension_handler",
    "has_type_handler": "has_extension_handler",
    "add_collection_to_global_cache": "add_collection_to_global_rdm_cache",
    "add_from_skos_xml_to_global_cache": "add_to_global_rdm_cache_from_skos_xml",
    "add_from_skos_json_to_global_cache": "add_to_global_rdm_cache_from_skos_json",
    "update_collection_in_global_cache": "update_collection_in_global_rdm_cache",
    "update_collection_nested_in_global_cache": "update_collection_nested_in_global_rdm_cache",
    "compose_collections_in_global_cache": "compose_collections_in_global_rdm_cache",
    "compose_collections_from_csv_in_global_cache": "compose_collections_from_csv_in_global_rdm_cache",
    "list_extension_mutations": "get_registered_extension_mutations",
    "coerce_with_extension": "extension_coerce",
    "render_display_with_extension": "extension_render_display",
}


# Hidden from type checkers: a module __getattr__ would make mypy resolve the
# stub-less native submodule (`from . import alizarin`) through it.
if not TYPE_CHECKING:

    def __getattr__(name: str) -> Any:
        if name in _DEPRECATED_NAMES:
            import warnings

            new_name = _DEPRECATED_NAMES[name]
            warnings.warn(
                f"alizarin.{name} is deprecated; use alizarin.{new_name}",
                DeprecationWarning,
                stacklevel=2,
            )
            return globals()[new_name]
        raise AttributeError(f"module {__name__!r} has no attribute {name!r}")
