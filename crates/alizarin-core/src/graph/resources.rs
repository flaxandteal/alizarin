//! Resource types for resource instances and metadata.

use super::descriptors::StaticResourceDescriptors;
use super::tile::StaticTile;
use indexmap::IndexMap;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};

/// Metadata about a resource instance
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct StaticResourceMetadata {
    /// Empty when absent, as in a business data file that has none.
    #[serde(default)]
    pub descriptors: StaticResourceDescriptors,
    pub graph_id: String,
    /// Empty when absent: exports from before Arches 7 have no name (or
    /// descriptors); Arches computes it when it saves the resource.
    #[serde(default)]
    pub name: String,
    pub resourceinstanceid: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub publication_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub principaluser_id: Option<i32>,
    #[serde(default)]
    pub legacyid: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub graph_publication_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub createdtime: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lastmodified: Option<String>,
    /// Stored lifecycle state; absent means the lifecycle's initial state.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        alias = "resource_instance_lifecycle_state"
    )]
    pub resource_instance_lifecycle_state_id: Option<String>,
    /// Distinct states that composed layers disagreed on; non-empty means Conflict.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub lifecycle_state_conflict: Vec<String>,
}

/// Summary info for a resource (used for lazy loading)
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct StaticResourceSummary {
    pub resourceinstanceid: String,
    pub graph_id: String,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub descriptors: Option<StaticResourceDescriptors>,
    #[serde(default, serialize_with = "crate::sorted_serde::sorted_map")]
    pub metadata: HashMap<String, String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub createdtime: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lastmodified: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub publication_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub principaluser_id: Option<i32>,
    #[serde(default)]
    pub legacyid: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub graph_publication_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resource_instance_lifecycle_state_id: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub lifecycle_state_conflict: Vec<String>,
}

impl StaticResourceSummary {
    /// Convert summary to metadata
    pub fn to_metadata(&self) -> StaticResourceMetadata {
        StaticResourceMetadata {
            descriptors: self.descriptors.clone().unwrap_or_default(),
            graph_id: self.graph_id.clone(),
            name: self.name.clone(),
            resourceinstanceid: self.resourceinstanceid.clone(),
            publication_id: self.publication_id.clone(),
            principaluser_id: self.principaluser_id,
            legacyid: self.legacyid.clone(),
            graph_publication_id: self.graph_publication_id.clone(),
            createdtime: self.createdtime.clone(),
            lastmodified: self.lastmodified.clone(),
            resource_instance_lifecycle_state_id: self.resource_instance_lifecycle_state_id.clone(),
            lifecycle_state_conflict: self.lifecycle_state_conflict.clone(),
        }
    }
}

/// A resource as the ORM gives it: `forJson`'s and `forDisplayJson`'s
/// result on every binding, its tree in `root` when cascaded. In one
/// language: `typeName` and `title` are the graph's and the resource's names
/// in it. Every field is written, an absent one `null`. Built by
/// [`Self::describe`] from a cache entry, a summary or a loaded resource's
/// metadata, so as not to be another record of a resource: those hold it.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct StaticResourceReference {
    /// Resource instance ID
    pub id: String,
    /// Graph ID for the resource model
    #[serde(rename = "graphId")]
    pub graph_id: String,
    /// The model class name ([`super::model_class_name`])
    #[serde(default, rename = "type")]
    pub resource_type: Option<String>,
    /// The graph's name, in the reference's language
    #[serde(default, rename = "typeName")]
    pub type_name: Option<String>,
    /// The resource's name, in the reference's language
    #[serde(default)]
    pub title: Option<String>,
    /// The resource's descriptors, core's, by language
    #[serde(default)]
    pub descriptors: Option<StaticResourceDescriptors>,
    /// Arches' legacy id, as its resource API gives it
    #[serde(default)]
    pub legacyid: Option<String>,
    /// Additional metadata
    #[serde(default, serialize_with = "crate::sorted_serde::sorted_opt_map")]
    pub meta: Option<HashMap<String, serde_json::Value>>,
    /// Full resource tree data (when cascaded)
    #[serde(default)]
    pub root: Option<serde_json::Value>,
}

impl StaticResourceReference {
    /// Create a minimal resource reference with just ID and graph ID
    pub fn new(id: String, graph_id: String) -> Self {
        StaticResourceReference {
            id,
            graph_id,
            resource_type: None,
            type_name: None,
            title: None,
            descriptors: None,
            legacyid: None,
            meta: None,
            root: None,
        }
    }

    /// Create a reference with type information
    pub fn with_type(id: String, graph_id: String, resource_type: String) -> Self {
        StaticResourceReference {
            resource_type: Some(resource_type),
            ..Self::new(id, graph_id)
        }
    }

    /// A resource's reference in `language` (else the current language),
    /// from its cache entry and legacy id. `type` is the registered graph's
    /// model class name, else the entry's; `typeName` the graph's name in
    /// `language` (as a translatable string falls back); `title` the
    /// descriptors' name in `language` (as descriptors fall back), else the
    /// entry's title. Empty strings, descriptors and meta are `null`; `root`
    /// is `null`, for the ORM to set.
    pub fn describe(
        entry: &RelatedResourceEntry,
        legacyid: Option<&str>,
        language: Option<&str>,
    ) -> Self {
        use super::descriptors::DescriptorField;
        use super::graph_lookup::GraphLookup;
        let language = language
            .map(str::to_string)
            .unwrap_or_else(crate::type_coercion::get_current_language);
        let graph = Some(entry.graph_id.as_str())
            .filter(|g| !g.is_empty())
            .and_then(crate::get_graph);
        let descriptors = entry.descriptors.clone().filter(|d| !d.is_empty());
        let nonempty = |s: &str| (!s.is_empty()).then(|| s.to_string());
        StaticResourceReference {
            id: entry.id.clone(),
            graph_id: entry.graph_id.clone(),
            resource_type: graph
                .as_ref()
                .and_then(|g| g.get_model_class_name())
                .or_else(|| nonempty(&entry.resource_type)),
            type_name: graph
                .as_ref()
                .and_then(|g| nonempty(&g.name().get(&language))),
            title: descriptors
                .as_ref()
                .and_then(|d| d.get(DescriptorField::Name, Some(&language)))
                .and_then(nonempty)
                .or_else(|| entry.title.as_deref().and_then(nonempty)),
            descriptors,
            legacyid: legacyid.and_then(nonempty),
            meta: entry.meta.clone().filter(|m| !m.is_empty()),
            root: None,
        }
    }

    /// [`Self::describe`] of a resource from its summary
    pub fn from_summary(summary: &StaticResourceSummary, language: Option<&str>) -> Self {
        // Its type is the graph's class name, never the graph id the entry
        // falls back to.
        let mut entry = RelatedResourceEntry::from_summary(summary, None);
        entry.resource_type.clear();
        Self::describe(&entry, summary.legacyid.as_deref(), language)
    }

    /// [`Self::describe`] of a loaded resource, from its metadata and its
    /// descriptors as it has them now
    pub fn from_metadata(
        metadata: &StaticResourceMetadata,
        descriptors: StaticResourceDescriptors,
        language: Option<&str>,
    ) -> Self {
        let entry = RelatedResourceEntry {
            datatype: "resource-instance".to_string(),
            id: metadata.resourceinstanceid.clone(),
            resource_type: String::new(),
            graph_id: metadata.graph_id.clone(),
            title: Some(metadata.name.clone()),
            descriptors: Some(descriptors),
            meta: None,
        };
        Self::describe(&entry, metadata.legacyid.as_deref(), language)
    }

    /// Add title to reference (builder pattern)
    pub fn with_title(mut self, title: String) -> Self {
        self.title = Some(title);
        self
    }

    /// Add metadata to reference (builder pattern)
    pub fn with_meta(mut self, meta: HashMap<String, serde_json::Value>) -> Self {
        self.meta = Some(meta);
        self
    }

    /// Add root data to reference for cascaded loading (builder pattern)
    pub fn with_root(mut self, root: serde_json::Value) -> Self {
        self.root = Some(root);
        self
    }
}

/// Complete resource data with tiles
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct StaticResource {
    pub resourceinstance: StaticResourceMetadata,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tiles: Option<Vec<StaticTile>>,
    /// Empty when absent or `null`.
    #[serde(
        default,
        serialize_with = "crate::sorted_serde::sorted_map",
        deserialize_with = "null_as_empty"
    )]
    pub metadata: HashMap<String, String>,

    // Optional cache and scopes - stored as JSON for platform independence
    #[serde(skip_serializing_if = "Option::is_none", default, rename = "__cache")]
    pub cache: Option<serde_json::Value>,
    #[serde(skip_serializing_if = "Option::is_none", default, rename = "__scopes")]
    pub scopes: Option<serde_json::Value>,

    // Tracking flag for lazy loading
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub tiles_loaded: Option<bool>,
}

fn null_as_empty<'de, D>(deserializer: D) -> Result<HashMap<String, String>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    Ok(Option::deserialize(deserializer)?.unwrap_or_default())
}

impl StaticResource {
    /// Whether the resource's `__scopes` include `scope` (e.g. `"public"`).
    pub fn has_scope(&self, scope: &str) -> bool {
        self.scopes
            .as_ref()
            .and_then(|s| s.as_array())
            .is_some_and(|arr| arr.iter().any(|v| v.as_str() == Some(scope)))
    }

    /// Settle `tiles_loaded` as a resource built from input has it: as
    /// declared, else whether it has any tiles.
    pub fn infer_tiles_loaded(&mut self) {
        let has_tiles = self.tiles.as_ref().is_some_and(|t| !t.is_empty());
        self.tiles_loaded = Some(self.tiles_loaded.unwrap_or(has_tiles));
    }

    /// Convert to a summary (for registry storage)
    pub fn to_summary(&self) -> StaticResourceSummary {
        StaticResourceSummary {
            resourceinstanceid: self.resourceinstance.resourceinstanceid.clone(),
            graph_id: self.resourceinstance.graph_id.clone(),
            name: self.resourceinstance.name.clone(),
            descriptors: Some(self.resourceinstance.descriptors.clone()),
            metadata: self.metadata.clone(),
            createdtime: self.resourceinstance.createdtime.clone(),
            lastmodified: self.resourceinstance.lastmodified.clone(),
            publication_id: self.resourceinstance.publication_id.clone(),
            principaluser_id: self.resourceinstance.principaluser_id,
            legacyid: self.resourceinstance.legacyid.clone(),
            graph_publication_id: self.resourceinstance.graph_publication_id.clone(),
            resource_instance_lifecycle_state_id: self
                .resourceinstance
                .resource_instance_lifecycle_state_id
                .clone(),
            lifecycle_state_conflict: self.resourceinstance.lifecycle_state_conflict.clone(),
        }
    }

    /// A lightweight resource from a registry summary: its metadata, no tiles,
    /// and `tiles_loaded: false`, so the tiles are fetched when first needed.
    pub fn from_summary(summary: &StaticResourceSummary) -> Self {
        StaticResource {
            resourceinstance: summary.to_metadata(),
            tiles: None,
            metadata: summary.metadata.clone(),
            cache: None,
            scopes: None,
            tiles_loaded: Some(false),
        }
    }
}

/// Cache entry for a related resource, matching ResourceInstanceCacheEntry from TypeScript.
///
/// A value cache's `resources` table holds these by id, and a registry gives
/// one for any resource it knows (`related_entry`), which is what a reader
/// renders a resource-instance value from.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RelatedResourceEntry {
    /// Datatype marker (always "resource-instance")
    pub datatype: String,
    /// Resource instance ID (UUID)
    pub id: String,
    /// Model class name (derived from graph name, e.g., "Person")
    #[serde(rename = "type")]
    pub resource_type: String,
    /// Graph ID
    #[serde(rename = "graphId")]
    pub graph_id: String,
    /// Display title (resource name)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    /// Resource descriptors (name, description, map_popup, slug)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub descriptors: Option<StaticResourceDescriptors>,
    /// Additional metadata
    #[serde(
        skip_serializing_if = "Option::is_none",
        serialize_with = "crate::sorted_serde::sorted_opt_map"
    )]
    pub meta: Option<HashMap<String, serde_json::Value>>,
}

impl RelatedResourceEntry {
    /// Create from a resource entry with optional model class name
    pub fn from_resource_entry(entry: &ResourceEntry, model_class_name: Option<&str>) -> Self {
        RelatedResourceEntry {
            datatype: "resource-instance".to_string(),
            id: entry.resourceinstanceid().to_string(),
            resource_type: model_class_name
                .map(|s| s.to_string())
                .unwrap_or_else(|| entry.graph_id().to_string()),
            graph_id: entry.graph_id().to_string(),
            title: Some(entry.name().to_string()),
            descriptors: entry.descriptors().cloned(),
            meta: None,
        }
    }

    /// Create from a resource summary with optional model class name
    pub fn from_summary(summary: &StaticResourceSummary, model_class_name: Option<&str>) -> Self {
        RelatedResourceEntry {
            datatype: "resource-instance".to_string(),
            id: summary.resourceinstanceid.clone(),
            resource_type: model_class_name
                .map(|s| s.to_string())
                .unwrap_or_else(|| summary.graph_id.clone()),
            graph_id: summary.graph_id.clone(),
            title: Some(summary.name.clone()),
            descriptors: summary.descriptors.clone(),
            meta: if summary.metadata.is_empty() {
                None
            } else {
                Some(
                    summary
                        .metadata
                        .iter()
                        .map(|(k, v)| (k.clone(), serde_json::Value::String(v.clone())))
                        .collect(),
                )
            },
        }
    }

    /// Get the resource instance ID
    pub fn resourceinstanceid(&self) -> &str {
        &self.id
    }
}

/// The reference ([`StaticResourceReference::describe`]) of the resource a
/// cache entry (core's JSON for a [`RelatedResourceEntry`]) is of, in
/// `language`, as JSON: from `registry`'s summary of it if that holds it
/// (with the entry's meta if the summary has none), else from the entry.
/// Every binding's `resource_reference`.
pub fn resource_reference_from_json(
    entry: serde_json::Value,
    language: Option<&str>,
    registry: Option<&StaticResourceRegistry>,
) -> Result<serde_json::Value, String> {
    let entry: RelatedResourceEntry =
        serde_json::from_value(entry).map_err(|e| format!("Invalid resource cache entry: {e}"))?;
    let reference = match registry.and_then(|r| r.get_summary(&entry.id)) {
        Some(summary) => {
            let mut reference = StaticResourceReference::from_summary(&summary, language);
            if reference.meta.is_none() {
                reference.meta = entry.meta.filter(|m| !m.is_empty());
            }
            reference
        }
        None => StaticResourceReference::describe(&entry, None, language),
    };
    serde_json::to_value(reference).map_err(|e| e.to_string())
}

impl From<&StaticResourceSummary> for RelatedResourceEntry {
    fn from(summary: &StaticResourceSummary) -> Self {
        RelatedResourceEntry::from_summary(summary, None)
    }
}

impl From<&StaticResource> for RelatedResourceEntry {
    fn from(resource: &StaticResource) -> Self {
        let descriptors = &resource.resourceinstance.descriptors;
        RelatedResourceEntry {
            datatype: "resource-instance".to_string(),
            id: resource.resourceinstance.resourceinstanceid.clone(),
            resource_type: resource.resourceinstance.graph_id.clone(),
            graph_id: resource.resourceinstance.graph_id.clone(),
            title: Some(resource.resourceinstance.name.clone()),
            descriptors: if descriptors.is_empty() {
                None
            } else {
                Some(descriptors.clone())
            },
            meta: None,
        }
    }
}

impl From<RelatedResourceEntry> for StaticResourceSummary {
    /// Hydrate a cache entry back to a full summary (with optional fields as None/empty)
    fn from(entry: RelatedResourceEntry) -> Self {
        StaticResourceSummary {
            resourceinstanceid: entry.id,
            graph_id: entry.graph_id,
            name: entry.title.unwrap_or_default(),
            descriptors: entry.descriptors,
            metadata: HashMap::new(),
            createdtime: None,
            lastmodified: None,
            publication_id: None,
            principaluser_id: None,
            legacyid: None,
            graph_publication_id: None,
            resource_instance_lifecycle_state_id: None,
            lifecycle_state_conflict: Vec::new(),
        }
    }
}

impl From<&ResourceEntry> for RelatedResourceEntry {
    fn from(entry: &ResourceEntry) -> Self {
        RelatedResourceEntry::from_resource_entry(entry, None)
    }
}

/// Reference to an unknown resource found during cache population
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct UnknownReference {
    /// Resource that contains the reference
    pub source_resource_id: String,
    /// Node ID where the reference was found
    pub node_id: String,
    /// Node alias (if any)
    pub node_alias: Option<String>,
    /// The unknown resource ID that was referenced
    pub referenced_id: String,
}

/// Result of populate_caches operation
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct PopulateCachesResult {
    /// References to resources not found in the registry
    pub unknown_references: Vec<UnknownReference>,
    /// Cache entries an extension's handler failed to build
    #[serde(default)]
    pub warnings: Vec<String>,
}

/// What every binding's `populateCachesFromJson` / `populate_caches` returns:
/// the resources with their `__cache` filled, the references not found, and
/// the cache entries an extension's handler failed to build.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PopulateCachesOutput {
    pub resources: Vec<StaticResource>,
    pub unknown_references: Vec<UnknownReference>,
    pub has_unknown: bool,
    pub warnings: Vec<String>,
}

impl PopulateCachesOutput {
    /// What every binding returns from a `populate_caches` that gave
    /// `result` over `resources`.
    pub fn new(result: PopulateCachesResult, resources: Vec<StaticResource>) -> Self {
        PopulateCachesOutput {
            has_unknown: result.has_unknown_references(),
            unknown_references: result.unknown_references,
            warnings: result.warnings,
            resources,
        }
    }
}

impl PopulateCachesResult {
    /// Check if there were any unknown references
    pub fn has_unknown_references(&self) -> bool {
        !self.unknown_references.is_empty()
    }

    /// Get error messages for unknown references
    pub fn error_messages(&self) -> Vec<String> {
        self.unknown_references
            .iter()
            .map(|r| {
                let node_desc = r
                    .node_alias
                    .as_ref()
                    .map(|a| format!("node '{}' ({})", a, r.node_id))
                    .unwrap_or_else(|| format!("node '{}'", r.node_id));
                format!(
                    "Resource '{}': {} references unknown resource '{}'",
                    r.source_resource_id, node_desc, r.referenced_id
                )
            })
            .collect()
    }
}

/// Entry in the resource registry - either full resource or summary only
///
/// This allows the registry to store minimal summaries (memory efficient) or
/// full resources with tiles (for traversal), similar to staticStore's cacheMetadataOnly pattern.
#[derive(Clone, Debug)]
pub enum ResourceEntry {
    /// Summary only - minimal memory, no tiles
    Summary(Box<StaticResourceSummary>),
    /// Full resource with tiles
    Full(Box<StaticResource>),
}

impl ResourceEntry {
    /// Get the resource instance ID
    pub fn resourceinstanceid(&self) -> &str {
        match self {
            ResourceEntry::Summary(s) => &s.resourceinstanceid,
            ResourceEntry::Full(r) => &r.resourceinstance.resourceinstanceid,
        }
    }

    /// Get the graph ID
    pub fn graph_id(&self) -> &str {
        match self {
            ResourceEntry::Summary(s) => &s.graph_id,
            ResourceEntry::Full(r) => &r.resourceinstance.graph_id,
        }
    }

    /// Get the resource name
    pub fn name(&self) -> &str {
        match self {
            ResourceEntry::Summary(s) => &s.name,
            ResourceEntry::Full(r) => &r.resourceinstance.name,
        }
    }

    /// Get the resource descriptors (if available)
    pub fn descriptors(&self) -> Option<&StaticResourceDescriptors> {
        match self {
            ResourceEntry::Summary(s) => s.descriptors.as_ref(),
            ResourceEntry::Full(r) => Some(&r.resourceinstance.descriptors),
        }
    }

    /// Check if this entry has tiles (is a full resource with tiles loaded)
    pub fn has_tiles(&self) -> bool {
        match self {
            ResourceEntry::Summary(_) => false,
            ResourceEntry::Full(r) => r.tiles.as_ref().map(|t| !t.is_empty()).unwrap_or(false),
        }
    }

    /// Check if this is a full resource entry
    pub fn is_full(&self) -> bool {
        matches!(self, ResourceEntry::Full(_))
    }

    /// Get as full resource reference (if available)
    pub fn as_full(&self) -> Option<&StaticResource> {
        match self {
            ResourceEntry::Full(r) => Some(r),
            ResourceEntry::Summary(_) => None,
        }
    }

    /// Get as full resource mutable reference (if available)
    pub fn as_full_mut(&mut self) -> Option<&mut StaticResource> {
        match self {
            ResourceEntry::Full(r) => Some(r),
            ResourceEntry::Summary(_) => None,
        }
    }

    /// Convert to summary (extracts summary from full resource if needed)
    pub fn to_summary(&self) -> StaticResourceSummary {
        match self {
            ResourceEntry::Summary(s) => *s.clone(),
            ResourceEntry::Full(r) => r.to_summary(),
        }
    }

    /// Convert to minimal cache entry
    pub fn to_cache_entry(&self) -> RelatedResourceEntry {
        match self {
            ResourceEntry::Summary(s) => RelatedResourceEntry::from(s.as_ref()),
            ResourceEntry::Full(r) => RelatedResourceEntry::from(r.as_ref()),
        }
    }
}

impl From<StaticResourceSummary> for ResourceEntry {
    fn from(summary: StaticResourceSummary) -> Self {
        ResourceEntry::Summary(Box::new(summary))
    }
}

impl From<StaticResource> for ResourceEntry {
    fn from(resource: StaticResource) -> Self {
        ResourceEntry::Full(Box::new(resource))
    }
}

/// Diagnostic stats for the resource registry
#[derive(Clone, Debug, Serialize)]
pub struct RegistryMemoryStats {
    pub total: usize,
    pub full_count: usize,
    pub summary_count: usize,
    pub total_tiles: usize,
    pub cache_entries: usize,
    /// Estimated bytes of __cache JSON across all full resources
    pub cache_bytes_est: usize,
    /// Estimated bytes of tile data JSON across all full resources
    pub tile_bytes_est: usize,
}

/// In-memory registry of resources for relationship resolution and caching
///
/// Stores either full resources or summaries, allowing memory-efficient storage
/// when only metadata is needed, with the ability to upgrade to full resources
/// when tiles are required.
///
/// Used to:
/// - Look up graph_id for referenced resources
/// - Populate __cache on resources with related resource summaries
/// - Enrich resource-instance tile data with ontologyProperty from node config
/// - Cache full resources for traversal (like staticStore)
#[derive(Clone, Debug, Default)]
pub struct StaticResourceRegistry {
    /// Insertion-ordered, so listing a graph's resources follows load order
    /// rather than hash order.
    resources: IndexMap<String, ResourceEntry>,
}

impl StaticResourceRegistry {
    /// Create an empty registry
    pub fn new() -> Self {
        Self {
            resources: IndexMap::new(),
        }
    }

    /// Get the graph_id for a resource
    pub fn get_graph_id(&self, resource_id: &str) -> Option<&str> {
        self.resources.get(resource_id).map(|e| e.graph_id())
    }

    /// Get the entry for a resource
    pub fn get(&self, resource_id: &str) -> Option<&ResourceEntry> {
        self.resources.get(resource_id)
    }

    /// Get a mutable entry for a resource
    pub fn get_mut(&mut self, resource_id: &str) -> Option<&mut ResourceEntry> {
        self.resources.get_mut(resource_id)
    }

    /// Get the full resource if available (returns None if only summary stored)
    pub fn get_full(&self, resource_id: &str) -> Option<&StaticResource> {
        self.resources.get(resource_id).and_then(|e| e.as_full())
    }

    /// Get a summary for a resource (works for both summary and full entries)
    pub fn get_summary(&self, resource_id: &str) -> Option<StaticResourceSummary> {
        self.resources.get(resource_id).map(|e| e.to_summary())
    }

    /// Check if a resource is known
    pub fn contains(&self, resource_id: &str) -> bool {
        self.resources.contains_key(resource_id)
    }

    /// Check if a resource has full data with tiles
    pub fn has_full(&self, resource_id: &str) -> bool {
        self.resources
            .get(resource_id)
            .map(|e| e.is_full())
            .unwrap_or(false)
    }

    /// Get a breakdown of registry contents for memory diagnostics.
    ///
    /// Counts only (entries, full/summary split, tiles, cached resources). The
    /// byte-size estimates are left at 0 here; use
    /// [`memory_stats_detailed`](Self::memory_stats_detailed) to populate them.
    pub fn memory_stats(&self) -> RegistryMemoryStats {
        let mut full_count: usize = 0;
        let mut summary_count: usize = 0;
        let mut total_tiles: usize = 0;
        let mut cache_entries: usize = 0;

        for entry in self.resources.values() {
            match entry {
                ResourceEntry::Full(r) => {
                    full_count += 1;
                    total_tiles += r.tiles.as_ref().map(|t| t.len()).unwrap_or(0);
                    if r.cache.is_some() {
                        cache_entries += 1;
                    }
                }
                ResourceEntry::Summary(_) => {
                    summary_count += 1;
                }
            }
        }

        RegistryMemoryStats {
            total: self.resources.len(),
            full_count,
            summary_count,
            total_tiles,
            cache_entries,
            cache_bytes_est: 0,
            tile_bytes_est: 0,
        }
    }

    /// Expensive version that estimates byte sizes by re-serializing.
    /// Call once, not in a loop.
    pub fn memory_stats_detailed(&self) -> RegistryMemoryStats {
        let mut stats = self.memory_stats();
        let mut cache_bytes_est: usize = 0;
        let mut tile_bytes_est: usize = 0;

        for entry in self.resources.values() {
            if let ResourceEntry::Full(r) = entry {
                if let Some(ref cache) = r.cache {
                    cache_bytes_est += serde_json::to_string(cache).map(|s| s.len()).unwrap_or(0);
                }
                if let Some(ref tiles) = r.tiles {
                    tile_bytes_est += serde_json::to_string(tiles).map(|s| s.len()).unwrap_or(0);
                }
            }
        }

        stats.cache_bytes_est = cache_bytes_est;
        stats.tile_bytes_est = tile_bytes_est;
        stats
    }

    /// Number of resources in the registry
    pub fn len(&self) -> usize {
        self.resources.len()
    }

    /// Check if registry is empty
    pub fn is_empty(&self) -> bool {
        self.resources.is_empty()
    }

    /// Add a single resource summary (won't overwrite full resources)
    pub fn insert_summary(&mut self, summary: StaticResourceSummary) {
        let id = summary.resourceinstanceid.clone();
        // Don't downgrade full → summary
        if !self.has_full(&id) {
            self.resources
                .insert(id, ResourceEntry::Summary(Box::new(summary)));
        }
    }

    /// Add a single resource summary (legacy alias for insert_summary)
    pub fn insert(&mut self, summary: StaticResourceSummary) {
        self.insert_summary(summary);
    }

    /// Add a full resource (always overwrites, as it's more complete)
    pub fn insert_full(&mut self, resource: StaticResource) {
        let id = resource.resourceinstance.resourceinstanceid.clone();
        self.resources
            .insert(id, ResourceEntry::Full(Box::new(resource)));
    }

    /// Upgrade a summary to a full resource (if the resource exists)
    pub fn upgrade_to_full(&mut self, resource: StaticResource) {
        let id = resource.resourceinstance.resourceinstanceid.clone();
        self.resources
            .insert(id, ResourceEntry::Full(Box::new(resource)));
    }

    /// Merge resources into registry
    ///
    /// - If store_full is true, stores full resources (for traversal)
    /// - If store_full is false, stores only summaries (memory efficient)
    /// - If include_caches is true, also loads each `__cache`
    ///   ([`crate::value_cache`]): its related resources as summaries (a
    ///   later one replacing an earlier, never a full resource held), its
    ///   concepts and extension entries into the loader's stores
    ///   ([`load_value_cache`](crate::value_cache::load_value_cache))
    pub fn merge_from_resources(
        &mut self,
        resources: &[StaticResource],
        store_full: bool,
        include_caches: bool,
    ) {
        for resource in resources {
            // Register the resource itself
            if store_full {
                self.insert_full(resource.clone());
            } else {
                self.insert_summary(resource.to_summary());
            }

            if include_caches {
                let cache = crate::value_cache::ValueCache::of(resource.cache.as_ref());
                for (id, entry) in &cache.resources {
                    if !matches!(self.resources.get(id), Some(ResourceEntry::Full(_))) {
                        self.resources.insert(
                            id.clone(),
                            ResourceEntry::Summary(Box::new(StaticResourceSummary::from(
                                entry.clone(),
                            ))),
                        );
                    }
                }
                crate::value_cache::load_value_cache(&cache);
            }
        }
    }

    /// Iterate over all entries
    pub fn iter(&self) -> impl Iterator<Item = (&String, &ResourceEntry)> {
        self.resources.iter()
    }

    /// Iterate over all full resources
    pub fn iter_full(&self) -> impl Iterator<Item = (&String, &StaticResource)> {
        self.resources
            .iter()
            .filter_map(|(id, entry)| entry.as_full().map(|r| (id, r)))
    }

    /// The full resources of graph `graph_id`, in registration order: what
    /// every binding's `get_all_full_for_graph` and `get_full_ids_for_graph`
    /// read.
    pub fn iter_full_for_graph<'a>(
        &'a self,
        graph_id: &'a str,
    ) -> impl Iterator<Item = (&'a String, &'a StaticResource)> {
        self.iter_full()
            .filter(move |(_, r)| r.resourceinstance.graph_id == graph_id)
    }

    /// Get all resource IDs
    pub fn ids(&self) -> impl Iterator<Item = &String> {
        self.resources.keys()
    }

    /// [`Self::populate_caches`] over a JSON array of resources: the bindings'
    /// one entry point, giving the [`PopulateCachesOutput`] each returns.
    pub fn populate_caches_from_json(
        &self,
        resources_json: &str,
        graph: &super::StaticGraph,
        enrich_relationships: bool,
        strict: bool,
        recompute_descriptors: bool,
    ) -> Result<PopulateCachesOutput, String> {
        let mut resources: Vec<StaticResource> = serde_json::from_str(resources_json)
            .map_err(|e| format!("Failed to parse resources: {e}"))?;
        let result = self.populate_caches(
            &mut resources,
            graph,
            enrich_relationships,
            strict,
            recompute_descriptors,
        )?;
        Ok(PopulateCachesOutput::new(result, resources))
    }

    /// Fill each resource's `__cache` ([`crate::value_cache`]): related
    /// resources from this registry, concepts from the global RDM cache, an
    /// extension datatype's entries from its handler. An entry built replaces
    /// the one for its tile and node; every other entry stays.
    ///
    /// If `enrich_relationships` is true, also adds ontologyProperty/inverseOntologyProperty
    /// to tile data based on node config and the target resource's graph.
    ///
    /// Returns the related resources not found (an error, if `strict`) and
    /// the entries an extension's handler failed to build.
    pub fn populate_caches(
        &self,
        resources: &mut [StaticResource],
        graph: &super::StaticGraph,
        enrich_relationships: bool,
        strict: bool,
        recompute_descriptors: bool,
    ) -> Result<PopulateCachesResult, String> {
        let mut result = PopulateCachesResult::default();
        let concepts = crate::label_resolution::ConceptSources::new(None, None);
        let extensions = crate::get_global_extension_registry();

        for resource in resources.iter_mut() {
            if enrich_relationships {
                self.enrich_relationships(resource, graph);
            }
            let build = crate::value_cache::build_value_cache(
                &resource.resourceinstance.resourceinstanceid,
                resource.tiles.iter().flatten(),
                graph,
                self,
                &concepts,
                extensions.as_ref(),
            );
            result.unknown_references.extend(build.unknown_references);
            result.warnings.extend(build.warnings);
            // Over the cache it had: an entry built replaces one with its key
            let mut cache = crate::value_cache::ValueCache::of(resource.cache.as_ref());
            cache.absorb(build.cache, true);
            resource.cache = cache.to_value();
        }

        // Recompute descriptors, related resources' names from this store
        // (which holds whatever the caches just built found)
        if recompute_descriptors {
            for resource in resources.iter_mut() {
                let tiles = resource.tiles.as_deref().unwrap_or(&[]);
                let languages = resource.resourceinstance.descriptors.languages_to_compute();
                let descriptors = graph.build_descriptors_with_diagnostics(
                    tiles,
                    &mut Vec::new(),
                    Some(self),
                    &languages,
                );
                if let Some(name) = descriptors.name().filter(|n| !n.is_empty()) {
                    resource.resourceinstance.name = name.to_string();
                }
                resource.resourceinstance.descriptors = descriptors;
            }
        }

        if strict && result.has_unknown_references() {
            let msgs = result.error_messages();
            return Err(format!("Unknown resource references:\n{}", msgs.join("\n")));
        }

        Ok(result)
    }

    /// Add each held related resource's relationship properties to the
    /// resource-instance(-list) values of `resource`'s tiles.
    fn enrich_relationships(&self, resource: &mut StaticResource, graph: &super::StaticGraph) {
        for tile in resource.tiles.iter_mut().flatten() {
            for node in graph.get_nodes_in_nodegroup(&tile.nodegroup_id) {
                if node.datatype != "resource-instance" && node.datatype != "resource-instance-list"
                {
                    continue;
                }
                let Some(references) = tile
                    .data
                    .get_mut(&node.nodeid)
                    .and_then(|data| data.as_array_mut())
                else {
                    continue;
                };
                for entry in references.iter_mut() {
                    let target = entry
                        .get("resourceId")
                        .and_then(|r| r.as_str())
                        .and_then(|id| self.resources.get(id));
                    if let Some(target) = target {
                        self.enrich_entry_with_relationship(entry, target, node);
                    }
                }
            }
        }
    }

    /// The cache entry for related resource `id`, if held: its model class
    /// name from the graph registry, if its graph is registered.
    pub fn related_entry(&self, id: &str) -> Option<RelatedResourceEntry> {
        let entry = self.resources.get(id)?;
        let model_class_name = crate::get_graph(entry.graph_id())
            .and_then(|g| super::graph_lookup::GraphLookup::get_model_class_name(&g));
        Some(RelatedResourceEntry::from_resource_entry(
            entry,
            model_class_name.as_deref(),
        ))
    }

    /// Add ontologyProperty/inverseOntologyProperty to a resource-instance entry
    /// based on node config and target resource's graph
    fn enrich_entry_with_relationship(
        &self,
        entry: &mut serde_json::Value,
        target_entry: &ResourceEntry,
        node: &super::StaticNode,
    ) {
        // Skip if already has ontologyProperty
        if entry.get("ontologyProperty").is_some() {
            return;
        }

        // Get node config graphs array
        let graphs = match node.config.get("graphs").and_then(|g| g.as_array()) {
            Some(g) => g,
            None => return,
        };

        // Find matching graph config for target resource's graph_id
        let target_graph_id = target_entry.graph_id();
        let graph_config = graphs.iter().find(|g| {
            g.get("graphid")
                .and_then(|id| id.as_str())
                .map(|id| id == target_graph_id)
                .unwrap_or(false)
        });

        let graph_config = match graph_config {
            Some(g) => g,
            None => return, // Target graph not configured for this node
        };

        // Determine which properties to use based on useOntologyRelationship
        let use_ontology = graph_config
            .get("useOntologyRelationship")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);

        let (ont_key, inv_key) = if use_ontology {
            ("ontologyProperty", "inverseOntologyProperty")
        } else {
            ("relationshipConcept", "inverseRelationshipConcept")
        };

        // Add properties to entry (using ontologyProperty key for Arches compatibility)
        if let Some(prop) = graph_config.get(ont_key).and_then(|v| v.as_str()) {
            if !prop.is_empty() {
                entry["ontologyProperty"] = serde_json::json!(prop);
            }
        }
        if let Some(prop) = graph_config.get(inv_key).and_then(|v| v.as_str()) {
            if !prop.is_empty() {
                entry["inverseOntologyProperty"] = serde_json::json!(prop);
            }
        }
    }

    /// Build an index from resource IDs to node values for a given node.
    ///
    /// Efficiently iterates through tiles, filtering by nodegroup and extracting
    /// values for the specified node.
    ///
    /// # Arguments
    /// * `graph` - The graph to use for node lookup
    /// * `node_identifier` - Node alias or node ID to extract values for
    ///
    /// # Returns
    /// * `Ok(HashMap<String, Vec<Value>>)` - Map from resource_id to list of values
    /// * `Err(String)` - Error if node not found
    pub fn get_node_values_index(
        &self,
        graph: &super::StaticGraph,
        node_identifier: &str,
    ) -> Result<HashMap<String, Vec<serde_json::Value>>, String> {
        // Find the node by alias or ID
        let node = graph
            .nodes
            .iter()
            .find(|n| n.alias.as_deref() == Some(node_identifier) || n.nodeid == node_identifier)
            .ok_or_else(|| {
                format!(
                    "Node '{}' not found in graph {}",
                    node_identifier, graph.graphid
                )
            })?;

        let node_id = &node.nodeid;
        let nodegroup_id = node
            .nodegroup_id
            .as_ref()
            .ok_or_else(|| format!("Node '{}' has no nodegroup_id", node_identifier))?;

        let mut index: HashMap<String, Vec<serde_json::Value>> = HashMap::new();

        for (_, resource) in self.iter_full() {
            // Filter by graph
            if resource.resourceinstance.graph_id != graph.graphid {
                continue;
            }

            let resource_id = &resource.resourceinstance.resourceinstanceid;

            // Find tiles matching the nodegroup
            if let Some(ref tiles) = resource.tiles {
                for tile in tiles {
                    if tile.nodegroup_id.as_str() == nodegroup_id {
                        if let Some(value) = tile.data.get(node_id) {
                            index
                                .entry(resource_id.clone())
                                .or_default()
                                .push(value.clone());
                        }
                    }
                }
            }
        }

        Ok(index)
    }

    /// Build an inverted index from node display values to resource IDs.
    ///
    /// Uses the type serialization infrastructure to extract display strings,
    /// which handles built-in types (string, concept, domain-value, etc.) and
    /// extension-registered types (reference, etc.) via the global registry.
    ///
    /// # Arguments
    /// * `graph` - The graph to use for node lookup
    /// * `node_identifier` - Node alias or node ID to extract values for
    /// * `flatten_localized` - If true, extract string from localized values {"en": "value"}
    ///
    /// # Returns
    /// * `Ok(HashMap<String, Vec<String>>)` - Map from display value to list of resource_ids
    /// * `Err(String)` - Error if node not found
    pub fn get_value_to_resources_index(
        &self,
        graph: &super::StaticGraph,
        node_identifier: &str,
        flatten_localized: bool,
    ) -> Result<HashMap<String, Vec<String>>, String> {
        self.get_value_to_resources_index_with_context(
            graph,
            node_identifier,
            flatten_localized,
            None,
        )
    }

    /// Build an inverted index from node display values to resource IDs,
    /// with an explicit serialization context for resolvers and extensions.
    ///
    /// # Arguments
    /// * `graph` - The graph to use for node lookup
    /// * `node_identifier` - Node alias or node ID to extract values for
    /// * `flatten_localized` - If true, extract string from localized values {"en": "value"}
    /// * `ctx` - Optional serialization context (resolvers, extension registry)
    ///
    /// # Returns
    /// * `Ok(HashMap<String, Vec<String>>)` - Map from display value to list of resource_ids
    /// * `Err(String)` - Error if node not found
    pub fn get_value_to_resources_index_with_context(
        &self,
        graph: &super::StaticGraph,
        node_identifier: &str,
        flatten_localized: bool,
        ctx: Option<&crate::type_serialization::SerializationContext>,
    ) -> Result<HashMap<String, Vec<String>>, String> {
        use crate::node_config::NodeConfigManager;
        use crate::type_serialization::{
            serialize_value, SerializationContext, SerializationOptions,
        };

        // Find the node by alias or ID
        let node = graph
            .nodes
            .iter()
            .find(|n| n.alias.as_deref() == Some(node_identifier) || n.nodeid == node_identifier)
            .ok_or_else(|| {
                format!(
                    "Node '{}' not found in graph {}",
                    node_identifier, graph.graphid
                )
            })?;

        let node_id = &node.nodeid;
        let datatype = &node.datatype;
        let nodegroup_id = node
            .nodegroup_id
            .as_ref()
            .ok_or_else(|| format!("Node '{}' has no nodegroup_id", node_identifier))?;

        // Build node config from graph for this node's datatype
        let mut ncm = NodeConfigManager::new();
        ncm.build_from_graph(graph);
        let node_config = ncm.get(node_id);

        let language = if flatten_localized { "en" } else { "" };
        let opts = SerializationOptions::display(language);

        let empty_ctx = SerializationContext::empty();
        let base_ctx = ctx.unwrap_or(&empty_ctx);
        let ser_ctx = SerializationContext {
            node_config,
            external_resolver: base_ctx.external_resolver,
            concept_lookup: base_ctx.concept_lookup,
            resource_resolver: base_ctx.resource_resolver,
            extension_registry: base_ctx.extension_registry,
        };

        let mut index: HashMap<String, Vec<String>> = HashMap::new();

        for (_, resource) in self.iter_full() {
            // Filter by graph
            if resource.resourceinstance.graph_id != graph.graphid {
                continue;
            }

            let resource_id = &resource.resourceinstance.resourceinstanceid;

            // Find tiles matching the nodegroup
            if let Some(ref tiles) = resource.tiles {
                for tile in tiles {
                    if tile.nodegroup_id.as_str() == nodegroup_id {
                        if let Some(value) = tile.data.get(node_id) {
                            let result = serialize_value(datatype, value, &opts, Some(&ser_ctx));
                            if result.is_error() {
                                continue;
                            }
                            let keys = extract_display_keys(&result.value);
                            for k in keys {
                                index.entry(k).or_default().push(resource_id.clone());
                            }
                        }
                    }
                }
            }
        }

        Ok(index)
    }

    /// Extract values from one node in tiles where another node matches a filter.
    ///
    /// Both nodes must be in the same nodegroup. For each tile in that nodegroup,
    /// the filter node's display value is checked against `filter_values`. If any
    /// filter value appears in the display string, the extract node's raw JSON
    /// value is included in the results.
    ///
    /// # Arguments
    /// * `graph` - The graph for node lookup
    /// * `filter_node` - Alias or ID of the node to filter on
    /// * `filter_values` - Display values that pass the filter (matched as substrings of comma-separated tags)
    /// * `extract_node` - Alias or ID of the node whose values to extract
    /// * `flatten_localized` - If true, flatten localized values for the filter node
    ///
    /// # Returns
    /// A `Vec<serde_json::Value>` of raw values from the extract node for matching tiles.
    #[allow(clippy::too_many_arguments)]
    pub fn get_filtered_tile_values(
        &self,
        graph: &super::StaticGraph,
        filter_node: &str,
        filter_values: &[&str],
        extract_node: &str,
        flatten_localized: bool,
        ctx: Option<&crate::type_serialization::SerializationContext>,
        required_scope: Option<&str>,
    ) -> Result<Vec<serde_json::Value>, String> {
        use crate::node_config::NodeConfigManager;
        use crate::type_serialization::{
            serialize_value, SerializationContext, SerializationOptions,
        };

        let find_node = |identifier: &str| {
            graph
                .nodes
                .iter()
                .find(|n| n.alias.as_deref() == Some(identifier) || n.nodeid == identifier)
                .ok_or_else(|| {
                    format!("Node '{}' not found in graph {}", identifier, graph.graphid)
                })
        };

        let filter = find_node(filter_node)?;
        let extract = find_node(extract_node)?;

        let filter_node_id = &filter.nodeid;
        let filter_datatype = &filter.datatype;
        let filter_nodegroup_id = filter
            .nodegroup_id
            .as_ref()
            .ok_or_else(|| format!("Node '{}' has no nodegroup_id", filter_node))?;

        let extract_node_id = &extract.nodeid;
        let extract_nodegroup_id = extract
            .nodegroup_id
            .as_ref()
            .ok_or_else(|| format!("Node '{}' has no nodegroup_id", extract_node))?;

        if filter_nodegroup_id != extract_nodegroup_id {
            return Err(format!(
                "Filter node '{}' (nodegroup {}) and extract node '{}' (nodegroup {}) are not in the same nodegroup",
                filter_node, filter_nodegroup_id, extract_node, extract_nodegroup_id
            ));
        }

        let mut ncm = NodeConfigManager::new();
        ncm.build_from_graph(graph);
        let node_config = ncm.get(filter_node_id);

        let language = if flatten_localized { "en" } else { "" };
        let opts = SerializationOptions::display(language);

        let empty_ctx = SerializationContext::empty();
        let base_ctx = ctx.unwrap_or(&empty_ctx);
        let ser_ctx = SerializationContext {
            node_config,
            external_resolver: base_ctx.external_resolver,
            concept_lookup: base_ctx.concept_lookup,
            resource_resolver: base_ctx.resource_resolver,
            extension_registry: base_ctx.extension_registry,
        };

        let mut results: Vec<serde_json::Value> = Vec::new();

        for (_, resource) in self.iter_full() {
            if resource.resourceinstance.graph_id != graph.graphid {
                continue;
            }

            // Check resource-level scope if required
            if let Some(scope) = required_scope {
                if !resource.has_scope(scope) {
                    continue;
                }
            }

            if let Some(ref tiles) = resource.tiles {
                for tile in tiles {
                    if tile.nodegroup_id.as_str() != filter_nodegroup_id.as_str() {
                        continue;
                    }

                    // Check filter node value
                    let matches = if let Some(filter_value) = tile.data.get(filter_node_id) {
                        let result =
                            serialize_value(filter_datatype, filter_value, &opts, Some(&ser_ctx));
                        if result.is_error() {
                            false
                        } else {
                            let keys = extract_display_keys(&result.value);
                            keys.iter().any(|display| {
                                let tags: Vec<&str> =
                                    display.split(',').map(|t| t.trim()).collect();
                                filter_values.iter().any(|fv| tags.contains(fv))
                            })
                        }
                    } else {
                        false
                    };

                    if matches {
                        if let Some(extract_value) = tile.data.get(extract_node_id) {
                            results.push(extract_value.clone());
                        }
                    }
                }
            }
        }

        Ok(results)
    }
}

/// A loaded registry is a tile source over its full resources, so anything that
/// reads through [`TileSource`](crate::tile_source::TileSource) (e.g. a fold) can
/// run over it in every binding. A resource held only as a summary has no tiles
/// here, so it is reported as not found.
impl crate::tile_source::TileSource for StaticResourceRegistry {
    fn load_tiles(
        &self,
        resource_id: &str,
        nodegroup_id: Option<&str>,
    ) -> Result<Vec<StaticTile>, crate::tile_source::TileSourceError> {
        let resource = self.get_full(resource_id).ok_or_else(|| {
            crate::tile_source::TileSourceError::ResourceNotFound {
                resource_id: resource_id.to_string(),
            }
        })?;
        Ok(resource
            .tiles
            .iter()
            .flatten()
            .filter(|t| nodegroup_id.is_none_or(|ng| t.nodegroup_id == ng))
            .cloned()
            .collect())
    }
}

/// Extract string keys from a serialized display value.
///
/// Handles:
/// - String: returns the single string
/// - Array of strings: returns each string element
/// - Array of objects: tries to extract string values from each
/// - Null: returns empty
/// - Other: uses JSON representation as key
fn extract_display_keys(value: &serde_json::Value) -> Vec<String> {
    match value {
        serde_json::Value::String(s) => vec![s.clone()],
        serde_json::Value::Array(arr) => arr
            .iter()
            .filter_map(|v| match v {
                serde_json::Value::String(s) => Some(s.clone()),
                serde_json::Value::Null => None,
                other => Some(other.to_string()),
            })
            .collect(),
        serde_json::Value::Null => vec![],
        other => vec![other.to_string()],
    }
}

impl crate::type_serialization::ResourceDisplayResolver for StaticResourceRegistry {
    fn resolve_resource_display(&self, resource_id: &str, language: &str) -> Option<String> {
        let summary = self.get_summary(resource_id)?;
        // Try descriptors.name first, fall back to summary.name
        if let Some(ref descriptors) = summary.descriptors {
            let name = descriptors.get(super::descriptors::DescriptorField::Name, Some(language));
            if let Some(name) = name.filter(|n| !n.is_empty()) {
                return Some(name.to_string());
            }
        }
        if !summary.name.is_empty() {
            Some(summary.name)
        } else {
            None
        }
    }

    fn resolve_resource_graph(&self, resource_id: &str) -> Option<String> {
        self.get_graph_id(resource_id)
            .filter(|id| !id.is_empty())
            .map(str::to_string)
    }
}

/// Result of merging multiple resources (single resourceinstanceid)
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct MergeResult {
    /// The merged resource with combined tiles
    pub resource: StaticResource,
    /// Warnings about duplicate tileids that were skipped
    pub warnings: Vec<String>,
}

/// Result of batch merging resources grouped by resourceinstanceid
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct BatchMergeResult {
    /// Merged resources, one per unique resourceinstanceid
    pub resources: Vec<StaticResource>,
    /// All warnings from merging (including which resource had issues)
    pub warnings: Vec<String>,
    /// Fatal error message if strict mode aborted early
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

/// Merge multiple StaticResources into one
///
/// All resources must have the same `resourceinstanceid`. Tiles are concatenated,
/// with duplicate `tileid` values detected and skipped (first occurrence kept).
///
/// # Arguments
/// * `resources` - Vector of StaticResources to merge
///
/// # Returns
/// * `Ok(MergeResult)` - Merged resource and any warnings about duplicates
/// * `Err(String)` - Error if resources is empty or IDs don't match
///
/// # Example
/// ```ignore
/// let result = merge_resources(vec![resource1, resource2])?;
/// if !result.warnings.is_empty() {
///     eprintln!("Merge warnings: {:?}", result.warnings);
/// }
/// let merged = result.resource;
/// ```
pub fn merge_resources(resources: Vec<StaticResource>) -> Result<MergeResult, String> {
    if resources.is_empty() {
        return Err("No resources to merge".to_string());
    }

    // Clone first resource's metadata before we consume the vector
    let mut first_instance = resources[0].resourceinstance.clone();
    let resource_id = first_instance.resourceinstanceid.clone();

    // Lifecycle state is folded across layers, not taken from the topmost
    // header: layers that disagree make a Conflict (see `fold_layer_states`).
    let layer_states: Vec<_> = resources
        .iter()
        .map(|r| {
            let has_tiles = r.tiles.as_ref().is_some_and(|t| !t.is_empty());
            (has_tiles, r.resourceinstance.stored_state())
        })
        .collect();
    let folded = super::lifecycle::fold_layer_states(&layer_states);
    drop(layer_states);

    // Verify all resources have the same resourceinstanceid
    for (i, r) in resources.iter().enumerate().skip(1) {
        if r.resourceinstance.resourceinstanceid != resource_id {
            return Err(format!(
                "Resource ID mismatch at index {}: expected '{}', found '{}'",
                i, resource_id, r.resourceinstance.resourceinstanceid
            ));
        }
    }

    let mut seen_tiles: HashMap<String, usize> = HashMap::new();
    let mut merged_tiles: Vec<StaticTile> = Vec::new();
    let mut warnings: Vec<String> = Vec::new();
    let mut merged_metadata: HashMap<String, String> = HashMap::new();
    let mut merged_cache = crate::value_cache::ValueCache::default();
    let mut merged_scopes: Option<serde_json::Value> = None;
    let mut first_scopes_index: Option<usize> = None;

    if !folded.conflict.is_empty() {
        warnings.push(format!(
            "Layers disagree on lifecycle state {:?}; marked as Conflict. \
             Resolve it with a transition record.",
            folded.conflict
        ));
    }
    first_instance.resource_instance_lifecycle_state_id = folded.state_id;
    first_instance.lifecycle_state_conflict = folded.conflict;

    for (i, resource) in resources.into_iter().enumerate() {
        // Merge tiles with duplicate detection
        if let Some(tiles) = resource.tiles {
            for tile in tiles {
                if let Some(ref tileid) = tile.tileid {
                    if let Some(&kept_idx) = seen_tiles.get(tileid) {
                        // A tile with no values hides nothing: one below with
                        // values takes its place (same id, so its children
                        // still hang from it).
                        if !has_values(&merged_tiles[kept_idx]) && has_values(&tile) {
                            merged_tiles[kept_idx] = tile;
                            continue;
                        }
                        // Duplicate tile id across layers: keep the first (topmost).
                        // Warn if the dropped tile carried DIFFERENT data — almost
                        // always a missing per-layer uuidNamespace, which would
                        // otherwise make a lower layer's members vanish silently.
                        //
                        // EXCEPT when the id is the canonical (cardinality-1) tile id:
                        // those are DERIVED from (resource, nodegroup, parent) and are
                        // SUPPOSED to collide across layers — that collision is exactly
                        // how a single-valued group is overridden (topmost wins). A
                        // uuidNamespace there would break the override, so differing
                        // data is expected, not a problem, and must not warn.
                        let is_canonical_override = tile.tileid.as_deref()
                            == Some(
                                super::canonical_tile_id(
                                    &tile.resourceinstance_id,
                                    &tile.nodegroup_id,
                                    tile.parenttile_id.as_deref(),
                                )
                                .as_str(),
                            );
                        if merged_tiles[kept_idx].data != tile.data && !is_canonical_override {
                            warnings.push(format!(
                                "Tile id '{}' (nodegroup '{}', resource '{}') appears in \
                                 multiple layers with different data; kept the topmost. \
                                 Give each layer its own uuidNamespace if these are \
                                 distinct per-layer values.",
                                tileid, tile.nodegroup_id, tile.resourceinstance_id
                            ));
                        } else if is_canonical_override {
                            // An override replaces values; one that leaves a
                            // node empty hides the value below it.
                            warnings.extend(hidden_values_warning(&merged_tiles[kept_idx], &tile));
                        }
                        continue;
                    }
                    seen_tiles.insert(tileid.clone(), merged_tiles.len());
                }
                merged_tiles.push(tile);
            }
        }

        // Merge metadata dicts (later values override earlier ones)
        for (key, value) in resource.metadata {
            if let Some(existing) = merged_metadata.get(&key) {
                if existing != &value {
                    warnings.push(format!(
                        "Metadata key '{}' has conflicting values: '{}' vs '{}' (using latter)",
                        key, existing, value
                    ));
                }
            }
            merged_metadata.insert(key, value);
        }

        // Handle scopes: warn if different, use first non-None value
        if let Some(scopes) = resource.scopes {
            match &merged_scopes {
                None => {
                    merged_scopes = Some(scopes);
                    first_scopes_index = Some(i);
                }
                Some(existing) if existing != &scopes => {
                    warnings.push(format!(
                        "Scopes mismatch: resource {} has different scopes than resource {} (using first)",
                        i, first_scopes_index.unwrap_or(0)
                    ));
                }
                _ => {}
            }
        }

        // Merge cache entries (first wins for conflicts)
        merged_cache.absorb(
            crate::value_cache::ValueCache::of(resource.cache.as_ref()),
            false,
        );
    }

    // Sort merged tiles by (nodegroup_id, sortorder) for consistent ordering
    merged_tiles.sort_by(|a, b| {
        let ng_cmp = a.nodegroup_id.cmp(&b.nodegroup_id);
        if ng_cmp != std::cmp::Ordering::Equal {
            return ng_cmp;
        }
        let a_sort = a.sortorder.unwrap_or(i32::MAX);
        let b_sort = b.sortorder.unwrap_or(i32::MAX);
        a_sort.cmp(&b_sort)
    });

    let final_cache = merged_cache.to_value();

    Ok(MergeResult {
        resource: StaticResource {
            resourceinstance: first_instance,
            tiles: Some(merged_tiles),
            metadata: merged_metadata,
            cache: final_cache,
            scopes: merged_scopes,
            tiles_loaded: Some(true),
        },
        warnings,
    })
}

/// Parse a JSON string into a Vec of StaticResources.
///
/// Accepts multiple formats:
/// - An array of resources: `[{resourceinstance: ...}, ...]`
/// - A BusinessDataWrapper: `{business_data: {resources: [...]}}`
/// - A single resource: `{resourceinstance: ..., tiles: [...]}`
///
/// Takes ownership of the parsed JSON value internally to avoid cloning.
pub fn parse_resources_from_json_str(json_str: &str) -> Result<Vec<StaticResource>, String> {
    let value: serde_json::Value =
        serde_json::from_str(json_str).map_err(|e| format!("Failed to parse JSON: {}", e))?;

    match value {
        serde_json::Value::Array(_) => serde_json::from_value(value)
            .map_err(|e| format!("Failed to parse resource array: {}", e)),
        serde_json::Value::Object(mut map) => {
            if let Some(bd) = map.remove("business_data") {
                if let serde_json::Value::Object(mut bd_map) = bd {
                    if let Some(resources) = bd_map.remove("resources") {
                        serde_json::from_value(resources)
                            .map_err(|e| format!("Failed to parse business_data.resources: {}", e))
                    } else {
                        Err("business_data missing 'resources' field".to_string())
                    }
                } else {
                    Err("business_data is not an object".to_string())
                }
            } else if map.contains_key("resourceinstance") {
                let resource: StaticResource =
                    serde_json::from_value(serde_json::Value::Object(map))
                        .map_err(|e| format!("Failed to parse as single resource: {}", e))?;
                Ok(vec![resource])
            } else {
                Err(
                    "Unrecognized format - expected array, BusinessDataWrapper, or StaticResource"
                        .to_string(),
                )
            }
        }
        _ => Err("Expected array or object".to_string()),
    }
}

/// [`merge_resources`] over a JSON array of resources: every binding's
/// `mergeResources` / `merge_resources`.
pub fn merge_resources_from_json(resources_json: &str) -> Result<MergeResult, String> {
    let resources: Vec<StaticResource> = serde_json::from_str(resources_json)
        .map_err(|e| format!("Failed to parse resources: {e}"))?;
    merge_resources(resources)
}

/// [`batch_merge_resources`] over batches each in any form
/// [`parse_resources_from_json_str`] reads: every binding's
/// `batchMergeResources` / `batch_merge_resources`. A strict abort is an error.
pub fn batch_merge_resources_from_json(
    batches: &[String],
    recompute_descriptors: bool,
    strict: bool,
) -> Result<BatchMergeResult, String> {
    let resource_batches = batches
        .iter()
        .enumerate()
        .map(|(i, batch)| {
            parse_resources_from_json_str(batch).map_err(|e| format!("Batch {i}: {e}"))
        })
        .collect::<Result<Vec<_>, _>>()?;
    let result = batch_merge_resources(resource_batches, recompute_descriptors, strict);
    match result.error {
        Some(error) => Err(error),
        None => Ok(result),
    }
}

/// Stateful accumulator for memory-efficient incremental resource merging.
///
/// Accepts resources in chunks (as JSON strings or pre-parsed), merges them
/// progressively, and produces a final `BatchMergeResult`. Only the accumulated
/// `StaticResource` structs persist between chunks — input JSON strings can be
/// dropped by the caller after each `add_json` call.
///
/// Platform-agnostic: the caller controls where data comes from (files, network, etc.).
pub struct MergeAccumulator {
    accumulated: Vec<StaticResource>,
    warnings: Vec<String>,
    chunk_size: usize,
    strict: bool,
    pending: Vec<Vec<StaticResource>>,
    error: Option<String>,
}

impl MergeAccumulator {
    pub fn new(chunk_size: usize, strict: bool) -> Self {
        Self {
            accumulated: Vec::new(),
            warnings: Vec::new(),
            chunk_size: if chunk_size == 0 { 10 } else { chunk_size },
            strict,
            pending: Vec::new(),
            error: None,
        }
    }

    /// Feed a JSON string. The string is parsed and can be dropped by the caller afterward.
    /// Returns Err if parsing fails or a previous error was recorded.
    pub fn add_json(&mut self, json_str: &str) -> Result<(), String> {
        if let Some(ref e) = self.error {
            return Err(format!("Accumulator already in error state: {}", e));
        }
        let resources = parse_resources_from_json_str(json_str)?;
        self.pending.push(resources);
        if self.pending.len() >= self.chunk_size {
            self.flush()?;
        }
        Ok(())
    }

    /// Feed pre-parsed resources directly.
    pub fn add_resources(&mut self, resources: Vec<StaticResource>) -> Result<(), String> {
        if let Some(ref e) = self.error {
            return Err(format!("Accumulator already in error state: {}", e));
        }
        self.pending.push(resources);
        if self.pending.len() >= self.chunk_size {
            self.flush()?;
        }
        Ok(())
    }

    /// Merge pending batches into the accumulated result.
    fn flush(&mut self) -> Result<(), String> {
        if self.pending.is_empty() {
            return Ok(());
        }

        let mut batches: Vec<Vec<StaticResource>> = Vec::new();
        if !self.accumulated.is_empty() {
            batches.push(std::mem::take(&mut self.accumulated));
        }
        batches.append(&mut self.pending);

        let result = batch_merge_resources(batches, false, self.strict);

        self.warnings.extend(result.warnings);
        if let Some(error) = result.error {
            self.error = Some(error.clone());
            self.accumulated = result.resources;
            return Err(error);
        }
        self.accumulated = result.resources;
        Ok(())
    }

    /// Flush remaining pending batches, optionally recompute descriptors, and return the result.
    pub fn finish(mut self, recompute_descriptors: bool) -> BatchMergeResult {
        if let Err(e) = self.flush() {
            return BatchMergeResult {
                resources: self.accumulated,
                warnings: self.warnings,
                error: Some(e),
            };
        }

        if recompute_descriptors && !self.accumulated.is_empty() {
            let result = batch_merge_resources(
                vec![std::mem::take(&mut self.accumulated)],
                true,
                self.strict,
            );
            self.warnings.extend(result.warnings);
            if let Some(ref error) = result.error {
                return BatchMergeResult {
                    resources: result.resources,
                    warnings: self.warnings,
                    error: Some(error.clone()),
                };
            }
            self.accumulated = result.resources;
        }

        BatchMergeResult {
            resources: self.accumulated,
            warnings: self.warnings,
            error: None,
        }
    }
}

/// What [`streamed_merge_from_files`] gives: the merged resources, or, when
/// they were written to a file, only the warnings and where.
#[derive(Debug, Serialize)]
#[serde(untagged)]
pub enum StreamedMerge {
    Merged(BatchMergeResult),
    Written {
        warnings: Vec<String>,
        output_path: String,
    },
}

/// Why [`streamed_merge_from_files`] stopped: reading or writing a file
/// (`io`), or merging what one held.
#[derive(Debug)]
pub struct StreamedMergeError {
    pub io: bool,
    pub message: String,
}

/// Merge the resources in JSON files, reading one at a time: each file's
/// text is freed before the next is read, and only the merged resources
/// persist between them. With `output_path`, the result goes straight to that
/// file as `{business_data: {resources}}`, and only the warnings come back.
/// Every binding's `streamed_merge_from_files`.
pub fn streamed_merge_from_files(
    file_paths: &[String],
    chunk_size: usize,
    recompute_descriptors: bool,
    strict: bool,
    output_path: Option<&str>,
) -> Result<StreamedMerge, StreamedMergeError> {
    let mut accumulator = MergeAccumulator::new(chunk_size, strict);
    for (i, path) in file_paths.iter().enumerate() {
        let content = std::fs::read_to_string(path).map_err(|e| StreamedMergeError {
            io: true,
            message: format!("Failed to read file '{path}' (index {i}): {e}"),
        })?;
        accumulator
            .add_json(&content)
            .map_err(|e| StreamedMergeError {
                io: false,
                message: format!("Failed to parse file '{path}' (index {i}): {e}"),
            })?;
    }

    let result = accumulator.finish(recompute_descriptors);
    if let Some(error) = result.error {
        return Err(StreamedMergeError {
            io: false,
            message: error,
        });
    }
    let Some(out_path) = output_path else {
        return Ok(StreamedMerge::Merged(result));
    };

    // Serialised straight from the structs to disk, with no intermediate
    // `Value` (or binding-side object) of the whole result.
    #[derive(Serialize)]
    struct BusinessData<'a> {
        business_data: Resources<'a>,
    }
    #[derive(Serialize)]
    struct Resources<'a> {
        resources: &'a [StaticResource],
    }
    let file = std::fs::File::create(out_path).map_err(|e| StreamedMergeError {
        io: true,
        message: format!("Failed to create output file '{out_path}': {e}"),
    })?;
    serde_json::to_writer_pretty(
        std::io::BufWriter::new(file),
        &BusinessData {
            business_data: Resources {
                resources: &result.resources,
            },
        },
    )
    .map_err(|e| StreamedMergeError {
        io: true,
        message: format!("Failed to write output file '{out_path}': {e}"),
    })?;
    Ok(StreamedMerge::Written {
        warnings: result.warnings,
        output_path: out_path.to_string(),
    })
}

/// Batch merge resources from multiple sources, grouping by resourceinstanceid
///
/// Takes multiple collections of resources (e.g., from different JSON files or API responses),
/// groups all resources by their `resourceinstanceid`, and merges each group.
///
/// # Arguments
/// * `resource_batches` - Vector of resource collections to merge
/// * `recompute_descriptors` - If true, recomputes descriptors from tiles after merging
///   using the graph from the registry (looked up by graph_id from the resource)
/// * `strict` - If true, a cardinality-1 tile-data conflict aborts with an error
///   (recorded in `BatchMergeResult::error`) instead of warning
///
/// # Returns
/// * `BatchMergeResult` - Contains merged resources (one per unique ID) and all warnings
///
/// # Example
/// ```ignore
/// // Process disjoint subgraphs from multiple files
/// let batch1: Vec<StaticResource> = parse_file("part1.json");
/// let batch2: Vec<StaticResource> = parse_file("part2.json");
/// let result = batch_merge_resources(vec![batch1, batch2], true, false);
/// // result.resources contains one entry per unique resourceinstanceid
/// ```
pub fn batch_merge_resources(
    resource_batches: Vec<Vec<StaticResource>>,
    recompute_descriptors: bool,
    strict: bool,
) -> BatchMergeResult {
    use crate::registry::get_graph;
    use std::collections::BTreeMap;

    // Group all resources by resourceinstanceid
    let mut grouped: BTreeMap<String, Vec<StaticResource>> = BTreeMap::new();

    for batch in resource_batches {
        for resource in batch {
            let id = resource.resourceinstance.resourceinstanceid.clone();
            grouped.entry(id).or_default().push(resource);
        }
    }

    let mut merged_resources = Vec::new();
    let mut all_warnings = Vec::new();

    // Cache each model's registered graph by graph_id, so a batch touching
    // many resources of one model fetches its graph once, not per resource.
    let mut graph_cache: BTreeMap<String, super::RegisteredGraph> = BTreeMap::new();

    // Merge each group
    for (resource_id, resources) in grouped {
        match merge_resources(resources) {
            Ok(result) => {
                // Prefix warnings with resource ID for clarity
                for warning in result.warnings {
                    all_warnings.push(format!("[{}] {}", resource_id, warning));
                }

                let mut resource = result.resource;
                let graph_id = resource.resourceinstance.graph_id.clone();

                if !graph_cache.contains_key(&graph_id) {
                    if let Some(graph) = get_graph(&graph_id) {
                        graph_cache.insert(graph_id.clone(), graph);
                    }
                }

                // Unify cardinality-1 tiles if we have the graph
                if let Some(cached_graph) = graph_cache.get(&graph_id) {
                    if let Some(ref mut tiles) = resource.tiles {
                        // Shard merge: PerNode, so two business-data files that each
                        // carry part of a nodegroup union into one tile.
                        match unify_cardinality_one_tiles(
                            tiles,
                            cached_graph,
                            strict,
                            TileMergeMode::PerNode,
                        ) {
                            Ok(unify_warnings) => {
                                for warning in unify_warnings {
                                    all_warnings.push(format!("[{}] {}", resource_id, warning));
                                }
                            }
                            Err(e) => {
                                all_warnings.push(format!("[{}] Unify error: {}", resource_id, e));
                                if strict {
                                    return BatchMergeResult {
                                        resources: merged_resources,
                                        warnings: all_warnings,
                                        error: Some(format!("[{}] {}", resource_id, e)),
                                    };
                                }
                            }
                        }
                    }
                }

                // Recompute descriptors if requested (graph already fetched above for unification)
                if recompute_descriptors {
                    if let Some(cached_graph) = graph_cache.get(&graph_id) {
                        let tiles = resource.tiles.as_deref().unwrap_or(&[]);
                        let mut descriptor_warnings = Vec::new();
                        // No store here: the resource's own cache stands in
                        let cache = crate::value_cache::ValueCache::of(resource.cache.as_ref());
                        let languages =
                            resource.resourceinstance.descriptors.languages_to_compute();
                        // A layered graph's descriptors are its base's.
                        let descriptors = cached_graph.base().build_descriptors_with_diagnostics(
                            tiles,
                            &mut descriptor_warnings,
                            Some(&cache),
                            &languages,
                        );

                        // Add descriptor warnings with resource context
                        for warning in descriptor_warnings {
                            all_warnings.push(format!("[{}] Descriptor: {}", resource_id, warning));
                        }

                        // Update name from descriptors if available
                        if let Some(name) = descriptors.name().filter(|n| !n.is_empty()) {
                            resource.resourceinstance.name = name.to_string();
                        }

                        // Update resource with computed descriptors
                        resource.resourceinstance.descriptors = descriptors;
                    } else {
                        all_warnings.push(format!(
                            "[{}] Graph not found in registry for descriptor computation: {}",
                            resource_id, graph_id
                        ));
                    }
                }

                merged_resources.push(resource);
            }
            Err(e) => {
                // This shouldn't happen since we grouped by ID, but handle gracefully
                all_warnings.push(format!("[{}] Merge error: {}", resource_id, e));
            }
        }
    }

    BatchMergeResult {
        resources: merged_resources,
        warnings: all_warnings,
        error: None,
    }
}

/// Whether a tile holds any value: a node's value that isn't null, `{}` or
/// `[]`. In layer composition a tile without one overrides nothing.
fn has_values(tile: &StaticTile) -> bool {
    tile.data.values().any(holds_value)
}

/// Whether a node's value is one: not null, `{}` or `[]`.
fn holds_value(value: &serde_json::Value) -> bool {
    match value {
        serde_json::Value::Null => false,
        serde_json::Value::Object(o) => !o.is_empty(),
        serde_json::Value::Array(a) => !a.is_empty(),
        _ => true,
    }
}

/// A warning if `hidden`, a lower layer's tile that `kept` overrides whole,
/// holds a value for a node `kept` leaves empty: a value lost from the
/// composed resource, not replaced. An override of each node it sets is
/// silent.
fn hidden_values_warning(kept: &StaticTile, hidden: &StaticTile) -> Option<String> {
    let lost: Vec<&str> = hidden
        .data
        .iter()
        .filter(|(node, value)| {
            holds_value(value) && !kept.data.get(*node).is_some_and(holds_value)
        })
        .map(|(node, _)| node.as_str())
        .collect();
    (!lost.is_empty()).then(|| {
        format!(
            "Tile '{}' (nodegroup '{}', resource '{}') hides a lower layer's values for \
             node(s) {} that it leaves empty: a layer replaces a single-valued nodegroup \
             whole. Put an overlay's own fields in their own nodegroup.",
            kept.tileid.as_deref().unwrap_or("(no id)"),
            kept.nodegroup_id,
            kept.resourceinstance_id,
            lost.join(", ")
        )
    })
}

/// Type alias for tile data merge mapping: canonical_idx -> Vec<(source_tile_id, data)>
type TileDataMergeMap = HashMap<usize, Vec<(String, BTreeMap<String, serde_json::Value>)>>;

/// How a cardinality-1 scope with more than one tile is collapsed.
///
/// The scope identification, canonical-tile selection, child re-parenting and
/// duplicate removal are IDENTICAL either way; only the treatment of the
/// non-canonical tiles' *data* differs, so this is a single branch rather than a
/// second function.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TileMergeMode {
    /// **Per key.** The canonical (first) tile wins each key it sets; keys it
    /// lacks are filled from the later tiles. This unions two *co-equal shards*
    /// of a resource (the business-data merge, where different files may each
    /// carry part of a nodegroup). Order decides conflicts, not completeness.
    PerNode,
    /// **Per nodegroup (whole-tile override).** The canonical tile, the first
    /// with any value (else the first), stands alone; the others are
    /// discarded entirely, keys and all. This is LAYER
    /// composition, where a nodegroup is the atomic unit a layer replaces: a
    /// partial overlay tile must NOT inherit the base's other fields, or query
    /// (which sees the overlay owning the nodegroup) and hydration would diverge.
    /// Pass the layers topmost-first so the canonical tile is the topmost one.
    PerNodegroup,
}

/// Unify tiles for cardinality-1 nodegroups and update parenttile_id references.
///
/// When merging resources from multiple sources, cardinality-1 nodegroups may end up
/// with multiple tiles (one from each source). This function:
/// 1. Identifies cardinality-1 nodegroups with multiple tiles
/// 2. Keeps the first tile as canonical, combines the duplicates per `mode`
/// 3. Updates parenttile_id references in child tiles to point to the canonical tile
/// 4. Warns if there are conflicting data values
///
/// # Arguments
/// * `tiles` - Mutable reference to the tiles vector
/// * `graph` - The graph, for looking up nodegroup cardinality
/// * `strict` - Return an error (rather than warn) on a data conflict
/// * `mode` - Per-key fill-in ([`TileMergeMode::PerNode`]) vs whole-tile override
///   ([`TileMergeMode::PerNodegroup`]); see that enum
///
/// # Returns
/// * Vector of warning messages about unified tiles and data conflicts
///
/// Nested cardinality-1 groups are unified too: re-parenting children onto a
/// surviving tile can put two children in one slot, so the pass repeats while
/// it re-parents anything. Tile order is kept, so each slot's survivor still
/// follows layer order.
pub fn unify_cardinality_one_tiles(
    tiles: &mut Vec<StaticTile>,
    graph: &impl super::graph_lookup::GraphLookup,
    strict: bool,
    mode: TileMergeMode,
) -> Result<Vec<String>, String> {
    let mut warnings = Vec::new();
    // Each repeat removes at least one tile, so this ends.
    while unify_cardinality_one_pass(tiles, graph, strict, mode, &mut warnings)? {}
    Ok(warnings)
}

/// One pass of [`unify_cardinality_one_tiles`]: returns whether it moved a
/// child onto a surviving tile, which can make a new duplicate below it.
fn unify_cardinality_one_pass(
    tiles: &mut Vec<StaticTile>,
    graph: &impl super::graph_lookup::GraphLookup,
    strict: bool,
    mode: TileMergeMode,
    warnings: &mut Vec<String>,
) -> Result<bool, String> {
    use std::collections::BTreeMap;

    // Group tile indices by (nodegroup_id, parenttile_id).
    // Cardinality-1 means one tile per parent context, not one tile total,
    // tiles under different parent tiles are separate instances and must not be unified.
    let mut tiles_by_context: BTreeMap<(String, Option<String>), Vec<usize>> = BTreeMap::new();
    for (idx, tile) in tiles.iter().enumerate() {
        tiles_by_context
            .entry((tile.nodegroup_id.clone(), tile.parenttile_id.clone()))
            .or_default()
            .push(idx);
    }

    // Build mapping of old_tile_id -> canonical_tile_id for cardinality-1 nodegroups
    let mut tile_redirect: HashMap<String, String> = HashMap::new();
    let mut tiles_to_remove: HashSet<usize> = HashSet::new();
    // Store data to merge: canonical_idx -> Vec<(source_tile_id, data)>
    let mut data_to_merge: TileDataMergeMap = HashMap::new();

    for ((nodegroup_id, _parent_tile_id), tile_indices) in &tiles_by_context {
        if tile_indices.len() <= 1 {
            continue; // No unification needed
        }

        // Check cardinality
        let nodegroup = match graph.get_nodegroup_by_id(nodegroup_id) {
            Some(ng) => ng,
            None => continue,
        };

        let is_single = nodegroup
            .cardinality
            .as_ref()
            .map(|c| c != "n")
            .unwrap_or(true);

        if !is_single {
            continue; // cardinality-n, multiple tiles are allowed
        }

        // Cardinality-1 with multiple tiles under the same parent - need to unify.
        // PerNodegroup: the topmost tile with values; one with none overrides
        // nothing (a layer that adds a node to the group and leaves it empty).
        let canonical_idx = match mode {
            TileMergeMode::PerNodegroup => tile_indices
                .iter()
                .copied()
                .find(|&i| has_values(&tiles[i]))
                .unwrap_or(tile_indices[0]),
            TileMergeMode::PerNode => tile_indices[0],
        };
        let canonical_tile_id = tiles[canonical_idx].tileid.clone();

        for &idx in tile_indices.iter().filter(|&&i| i != canonical_idx) {
            let tile = &tiles[idx];
            let tile_id = tile
                .tileid
                .clone()
                .unwrap_or_else(|| format!("(index {})", idx));

            // Record tile redirect
            if let Some(ref old_tile_id) = tile.tileid {
                if let Some(ref canon_id) = canonical_tile_id {
                    tile_redirect.insert(old_tile_id.clone(), canon_id.clone());
                }
            }

            // PerNodegroup drops this tile whole: say so if that loses a
            // value the canonical tile doesn't replace.
            if mode == TileMergeMode::PerNodegroup {
                warnings.extend(hidden_values_warning(&tiles[canonical_idx], tile));
            }

            // Collect data to merge
            if !tile.data.is_empty() {
                data_to_merge
                    .entry(canonical_idx)
                    .or_default()
                    .push((tile_id, tile.data.clone()));
            }

            tiles_to_remove.insert(idx);
        }

        // Conflict and error warnings are emitted during the data merge below.
        // Routine unification (no conflicts) is silent.
    }

    // Merge data into canonical tiles
    for (canonical_idx, sources) in data_to_merge {
        let canonical_tile = &mut tiles[canonical_idx];
        let canonical_tile_id = canonical_tile
            .tileid
            .clone()
            .unwrap_or_else(|| format!("(index {})", canonical_idx));

        for (source_tile_id, source_data) in sources {
            for (key, value) in source_data {
                if let Some(existing) = canonical_tile.data.get(&key) {
                    // Only PerNode treats a differing value as a conflict: it fills the
                    // canonical tile from shards, so two shards disagreeing on a key is
                    // a genuine clash. PerNodegroup is a whole-group override — a lower
                    // layer holding a different value is the *intended* override (the
                    // topmost wins), so it is silent, and `strict` does not reject it.
                    if existing != &value && mode == TileMergeMode::PerNode {
                        let msg = format!(
                            "Data conflict on node '{}' (nodegroup '{}', resource '{}'): tiles '{}' and '{}' disagree; keeping '{}'",
                            key,
                            canonical_tile.nodegroup_id,
                            canonical_tile.resourceinstance_id,
                            canonical_tile_id,
                            source_tile_id,
                            canonical_tile_id,
                        );
                        if strict {
                            return Err(msg);
                        }
                        warnings.push(msg);
                    }
                    // Keep existing value (topmost/first wins)
                } else if mode == TileMergeMode::PerNode {
                    // New key, add it. PerNode fills the canonical tile from the
                    // shards. PerNodegroup does NOT: a whole-tile override must not
                    // let the topmost overlay tile inherit fields it did not set.
                    canonical_tile.data.insert(key, value);
                }
            }
        }
    }

    // Update parenttile_id references
    let mut reparented = false;
    for tile in tiles.iter_mut() {
        if let Some(ref old_parent_id) = tile.parenttile_id {
            if let Some(new_parent_id) = tile_redirect.get(old_parent_id) {
                tile.parenttile_id = Some(new_parent_id.clone());
                reparented = true;
            }
        }
    }

    // Remove duplicate tiles (in reverse order to preserve indices)
    let mut indices: Vec<usize> = tiles_to_remove.into_iter().collect();
    indices.sort_by(|a, b| b.cmp(a)); // Reverse order
    for idx in indices {
        tiles.remove(idx);
    }

    Ok(reparented)
}

/// Compose one resource that appears across several layers into a single resource
/// — the in-memory/binding form of the substrate's `hydrate_layers`, minus the
/// storage read.
///
/// `layers` is the same resource as it exists in each layer, **topmost-first**
/// (highest-priority layer first). It runs the two composition primitives in the
/// same order `ros-madair-duck::hydrate_layers` does:
/// 1. [`merge_resources`] — concatenate tiles, dropping tiles duplicated by id
///    (first/topmost wins) and merging metadata/cache/scopes;
/// 2. [`unify_cardinality_one_tiles`] with [`TileMergeMode::PerNodegroup`] —
///    collapse each cardinality-1 nodegroup to the topmost layer that sets it
///    (whole-group override, no field-by-field inheritance from lower layers);
///    multi-valued nodegroups accumulate (append-only).
///
/// `strict` turns a cross-layer conflict on a single-valued group into an error,
/// and so layers that put the resource under different models (graph ids),
/// which otherwise compose under the topmost's model with a warning.
/// `graph` is any [`GraphLookup`](super::graph_lookup::GraphLookup) — pass a
/// [`LayeredGraph`](super::layered_graph::LayeredGraph) to compose against the
/// merged (overlaid) model. Returns the composed resource plus merge + unify
/// warnings.
pub fn compose_resource_across_layers(
    layers: Vec<StaticResource>,
    graph: &impl super::graph_lookup::GraphLookup,
    strict: bool,
) -> Result<(StaticResource, Vec<String>), String> {
    let models: Vec<&str> = layers
        .iter()
        .map(|r| r.resourceinstance.graph_id.as_str())
        .collect();
    let model_clash = models.iter().any(|m| *m != models[0]).then(|| {
        format!(
            "Layers put resource {} under different models ({}); composed under the topmost's, {}",
            layers[0].resourceinstance.resourceinstanceid,
            models.join(", "),
            models[0]
        )
    });
    if let (true, Some(clash)) = (strict, &model_clash) {
        return Err(clash.clone());
    }
    let MergeResult {
        resource: mut composed,
        mut warnings,
    } = merge_resources(layers)?;
    warnings.extend(model_clash);
    let mut tiles = composed.tiles.take().unwrap_or_default();
    warnings.extend(unify_cardinality_one_tiles(
        &mut tiles,
        graph,
        strict,
        TileMergeMode::PerNodegroup,
    )?);
    composed.tiles = Some(tiles);
    Ok((composed, warnings))
}

/// The composed resource plus any merge/unify warnings — the serializable result
/// of [`compose_resource_layers_from_json`].
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ComposedResource {
    pub resource: StaticResource,
    pub warnings: Vec<String>,
}

/// JSON-boundary form of [`compose_resource_across_layers`] for the language
/// bindings: parse the per-layer resources + the base/overlay graphs, build the
/// [`LayeredGraph`](super::layered_graph::LayeredGraph) (indices and all), compose,
/// and return a serializable `{ resource, warnings }`. The WASM/NAPI/Python
/// wrappers are then one-liners that only map the error and serialize — the parse
/// + build-layered-graph glue lives here once.
///
/// `resources_json` is `[StaticResource]` **topmost-first**; `overlay_graphs_json`
/// is `[StaticGraph]` **bottom-to-top** (may be `"[]"`).
pub fn compose_resource_layers_from_json(
    resources_json: &str,
    base_graph_json: &str,
    overlay_graphs_json: &str,
    strict: bool,
) -> Result<ComposedResource, String> {
    use std::sync::Arc;

    let resources: Vec<StaticResource> = serde_json::from_str(resources_json)
        .map_err(|e| format!("Failed to parse resources: {e}"))?;

    let mut base: crate::graph::StaticGraph = serde_json::from_str(base_graph_json)
        .map_err(|e| format!("Failed to parse base graph: {e}"))?;
    base.build_indices();

    let overlays: Vec<crate::graph::StaticGraph> = serde_json::from_str(overlay_graphs_json)
        .map_err(|e| format!("Failed to parse overlay graphs: {e}"))?;
    let overlays: Vec<Arc<crate::graph::StaticGraph>> = overlays
        .into_iter()
        .map(|mut g| {
            g.build_indices();
            Arc::new(g)
        })
        .collect();

    let layered = super::layered_graph::LayeredGraph::new(Arc::new(base), overlays);
    let (resource, warnings) = compose_resource_across_layers(resources, &layered, strict)?;
    Ok(ComposedResource { resource, warnings })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Exports from before Arches 7 (upstream Arches' own 2019 fixtures)
    /// have no name or descriptors on the resource instance.
    #[test]
    fn test_resource_metadata_without_name_reads() {
        let meta: StaticResourceMetadata = serde_json::from_str(
            r#"{"graph_id": "g", "legacyid": null, "resourceinstanceid": "r"}"#,
        )
        .unwrap();
        assert_eq!(meta.name, "");
    }

    #[test]
    fn test_static_resource_serialization() {
        let resource = StaticResource {
            resourceinstance: StaticResourceMetadata {
                descriptors: StaticResourceDescriptors::default(),
                graph_id: "test-graph".to_string(),
                name: "Test".to_string(),
                resourceinstanceid: "test-id".to_string(),
                publication_id: None,
                principaluser_id: None,
                legacyid: None,
                graph_publication_id: None,
                createdtime: None,
                lastmodified: None,
                resource_instance_lifecycle_state_id: None,
                lifecycle_state_conflict: Vec::new(),
            },
            tiles: Some(vec![]),
            metadata: HashMap::new(),
            cache: None,
            scopes: None,
            tiles_loaded: None,
        };

        let json = serde_json::to_string_pretty(&resource).unwrap();
        println!("StaticResource JSON:\n{}", json);

        // Check that resourceinstance is nested
        let value: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert!(
            value.get("resourceinstance").is_some(),
            "Should have nested resourceinstance"
        );
    }

    fn make_test_resource(resource_id: &str, tile_ids: &[&str]) -> StaticResource {
        let tiles: Vec<StaticTile> = tile_ids
            .iter()
            .map(|id| StaticTile {
                tileid: Some(id.to_string()),
                nodegroup_id: "ng1".to_string(),
                resourceinstance_id: resource_id.to_string(),
                parenttile_id: None,
                data: Default::default(),
                provisionaledits: None,
                sortorder: None,
            })
            .collect();

        StaticResource {
            resourceinstance: StaticResourceMetadata {
                descriptors: StaticResourceDescriptors::default(),
                graph_id: "test-graph".to_string(),
                name: "Test".to_string(),
                resourceinstanceid: resource_id.to_string(),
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
            tiles_loaded: None,
        }
    }

    #[test]
    fn test_merge_resources_basic() {
        let r1 = make_test_resource("res-1", &["tile-a", "tile-b"]);
        let r2 = make_test_resource("res-1", &["tile-c", "tile-d"]);

        let result = merge_resources(vec![r1, r2]).unwrap();

        assert_eq!(result.resource.resourceinstance.resourceinstanceid, "res-1");
        let tiles = result.resource.tiles.unwrap();
        assert_eq!(tiles.len(), 4);
        assert!(result.warnings.is_empty());
    }

    #[test]
    fn test_merge_resources_duplicate_detection() {
        let r1 = make_test_resource("res-1", &["tile-a", "tile-b"]);
        let r2 = make_test_resource("res-1", &["tile-b", "tile-c"]); // tile-b is duplicate

        let result = merge_resources(vec![r1, r2]).unwrap();

        let tiles = result.resource.tiles.unwrap();
        assert_eq!(tiles.len(), 3); // tile-b counted once
        assert!(result.warnings.is_empty()); // duplicate skipping is silent
    }

    #[test]
    fn test_merge_resources_id_mismatch() {
        let r1 = make_test_resource("res-1", &["tile-a"]);
        let r2 = make_test_resource("res-2", &["tile-b"]); // Different ID

        let result = merge_resources(vec![r1, r2]);

        assert!(result.is_err());
        assert!(result.unwrap_err().contains("mismatch"));
    }

    #[test]
    fn test_merge_resources_empty() {
        let result = merge_resources(vec![]);

        assert!(result.is_err());
        assert!(result.unwrap_err().contains("No resources"));
    }

    #[test]
    fn test_merge_resources_preserves_cache() {
        // Create resources with cache entries
        let mut r1 = make_test_resource("res-1", &["tile-a"]);
        let mut r2 = make_test_resource("res-1", &["tile-b"]);

        let entry = |id: &str, title: &str| RelatedResourceEntry {
            datatype: "resource-instance".to_string(),
            id: id.to_string(),
            resource_type: "TestModel".to_string(),
            graph_id: "graph-a".to_string(),
            title: Some(title.to_string()),
            descriptors: None,
            meta: None,
        };
        let cache = |entries: &[RelatedResourceEntry], styles: serde_json::Value| {
            let mut cache = crate::value_cache::ValueCache::default();
            for e in entries {
                cache.resources.insert(e.id.clone(), e.clone());
            }
            cache.extensions = serde_json::from_value(styles).unwrap();
            cache.to_value()
        };
        r1.cache = cache(
            &[
                entry("related-1", "Related 1"),
                entry("related-2", "Related 2"),
            ],
            serde_json::json!({"geo.styles": {"s1": {"basemap": "osm"}}}),
        );
        // An overlapping key (ignored: first wins) and new ones
        r2.cache = cache(
            &[
                entry("related-2", "Related 2 - Different Name"),
                entry("related-3", "Related 3"),
            ],
            serde_json::json!({"geo.styles": {"s1": {"basemap": "other"}, "s2": {}}}),
        );

        let result = merge_resources(vec![r1, r2]).unwrap();

        let merged = crate::value_cache::ValueCache::of(result.resource.cache.as_ref());
        assert_eq!(
            merged.resources.keys().collect::<Vec<_>>(),
            ["related-1", "related-2", "related-3"]
        );
        assert_eq!(
            merged.resources["related-2"].title.as_deref(),
            Some("Related 2")
        );
        assert_eq!(
            serde_json::to_value(&merged.extensions).unwrap(),
            serde_json::json!({"geo.styles": {"s1": {"basemap": "osm"}, "s2": {}}})
        );
    }

    // ---- unify_cardinality_one_tiles: the LAYER COMPOSITION contract ----
    //
    // These are not incidental tests of a helper. Multi-layer composition IS
    // this function: it gathers a resource from each layer TOPMOST-FIRST,
    // concatenates, and calls this. Every guarantee the layer format makes
    // about override-vs-merge is asserted here, and nowhere else.

    fn layer_graph() -> super::super::StaticGraph {
        let mut graph: super::super::StaticGraph = serde_json::from_value(serde_json::json!({
            "graphid": "g",
            "name": {"en": "G"},
            "root": {"nodeid": "root", "name": "Root", "datatype": "semantic", "graph_id": "g"},
            "nodes": [{"nodeid": "root", "name": "Root", "datatype": "semantic", "graph_id": "g"}],
            "nodegroups": [
                {"nodegroupid": "single", "cardinality": "1"},
                {"nodegroupid": "multi", "cardinality": "n"},
                {"nodegroupid": "nested", "cardinality": "1", "parentnodegroup_id": "multi"},
                {"nodegroupid": "childmulti", "cardinality": "n", "parentnodegroup_id": "single"},
                {"nodegroupid": "childsingle", "cardinality": "1", "parentnodegroup_id": "single"},
                {"nodegroupid": "grandsingle", "cardinality": "1", "parentnodegroup_id": "childsingle"}
            ],
            "edges": []
        }))
        .expect("layer test graph");
        graph.build_indices();
        graph
    }

    fn t(id: &str, ng: &str, parent: Option<&str>, data: &[(&str, i64)]) -> StaticTile {
        StaticTile {
            tileid: Some(id.to_string()),
            nodegroup_id: ng.to_string(),
            parenttile_id: parent.map(str::to_string),
            resourceinstance_id: "r1".to_string(),
            data: data
                .iter()
                .map(|(k, v)| (k.to_string(), serde_json::json!(v)))
                .collect(),
            provisionaledits: None,
            sortorder: None,
        }
    }

    /// `PerNode`: a cardinality-1 collapse is **field-level**. The canonical
    /// tile wins each key it sets, and keys it lacks are filled from the others.
    ///
    /// This is the SHARD-merge semantics (business-data files that each carry part
    /// of a nodegroup union into one). Layer composition does NOT want this (see
    /// `cardinality_one_pernodegroup_is_whole_tile_override`), which is exactly
    /// why the mode is a parameter.
    #[test]
    fn cardinality_one_pernode_fills_absent_keys_from_later_tiles() {
        let graph = layer_graph();
        let mut tiles = vec![
            t("first", "single", None, &[("a", 9)]),
            t("second", "single", None, &[("a", 1), ("b", 2)]),
        ];
        unify_cardinality_one_tiles(&mut tiles, &graph, false, TileMergeMode::PerNode)
            .expect("unify");

        assert_eq!(tiles.len(), 1, "cardinality-1 scope must hold one tile");
        let data = &tiles[0].data;
        assert_eq!(
            data["a"],
            serde_json::json!(9),
            "first wins the key it sets"
        );
        assert_eq!(
            data["b"],
            serde_json::json!(2),
            "the key the first tile lacks is filled from the second"
        );
    }

    /// `PerNodegroup`: a cardinality-1 collapse is **whole-tile override**. The
    /// canonical tile stands alone and the others are discarded, keys and all.
    ///
    /// This is LAYER composition: a nodegroup is the atomic unit a layer replaces.
    /// The overlay's tile REPLACES the base's; a field the base set but the overlay
    /// omitted is GONE, not inherited.
    #[test]
    fn cardinality_one_pernodegroup_is_whole_tile_override() {
        let graph = layer_graph();
        let mut tiles = vec![
            t("overlay", "single", None, &[("a", 9)]),
            t("base", "single", None, &[("a", 1), ("b", 2)]),
        ];
        unify_cardinality_one_tiles(&mut tiles, &graph, false, TileMergeMode::PerNodegroup)
            .expect("unify");

        assert_eq!(tiles.len(), 1, "cardinality-1 scope must hold one tile");
        let data = &tiles[0].data;
        assert_eq!(
            data["a"],
            serde_json::json!(9),
            "the overlay's value stands"
        );
        assert!(
            !data.contains_key("b"),
            "the base's `b` is DROPPED, a whole-nodegroup override does not \
             inherit fields the overlay omitted"
        );
    }

    /// A layer tile with no values (a layer that added a node to the group and
    /// left it empty) overrides nothing: the base's tile stands, silently, and
    /// the empty tile's children move under it.
    #[test]
    fn cardinality_one_pernodegroup_skips_a_tile_with_no_values() {
        let graph = layer_graph();
        let mut empty = t("overlay", "single", None, &[]);
        empty.data.insert("a".to_string(), serde_json::Value::Null);
        empty.data.insert("t".to_string(), serde_json::Value::Null);
        let mut tiles = vec![
            empty,
            t("base", "single", None, &[("a", 1)]),
            t("child", "childmulti", Some("overlay"), &[("c", 3)]),
        ];
        let warnings =
            unify_cardinality_one_tiles(&mut tiles, &graph, false, TileMergeMode::PerNodegroup)
                .expect("unify");
        assert!(warnings.is_empty(), "{warnings:?}");
        let single: Vec<&StaticTile> = tiles
            .iter()
            .filter(|t| t.nodegroup_id == "single")
            .collect();
        assert_eq!(single.len(), 1);
        assert_eq!(single[0].tileid.as_deref(), Some("base"));
        assert_eq!(single[0].data["a"], serde_json::json!(1));
        let child = tiles
            .iter()
            .find(|t| t.nodegroup_id == "childmulti")
            .unwrap();
        assert_eq!(child.parenttile_id.as_deref(), Some("base"));
    }

    /// Nested cardinality-1 groups under per-layer tile ids: once the parents
    /// are unified, the children they bring share one slot and are unified in
    /// turn, down every level, with the topmost layer's tile surviving each.
    #[test]
    fn cardinality_one_unifies_nested_single_groups_under_own_ids() {
        let graph = layer_graph();
        let mut tiles = vec![
            t("s-top", "single", None, &[("a", 1)]),
            t("c-top", "childsingle", Some("s-top"), &[("c", 1)]),
            t("s-mid", "single", None, &[("a", 2)]),
            t("c-mid", "childsingle", Some("s-mid"), &[("c", 2)]),
            t("g-mid", "grandsingle", Some("c-mid"), &[("g", 2)]),
            t("s-low", "single", None, &[("a", 3)]),
            t("c-low", "childsingle", Some("s-low"), &[("c", 3)]),
            t("g-low", "grandsingle", Some("c-low"), &[("g", 3)]),
        ];
        unify_cardinality_one_tiles(&mut tiles, &graph, true, TileMergeMode::PerNodegroup)
            .expect("unify");

        let ids: Vec<(&str, Option<&str>)> = tiles
            .iter()
            .map(|t| (t.tileid.as_deref().unwrap(), t.parenttile_id.as_deref()))
            .collect();
        assert_eq!(
            ids,
            vec![
                ("s-top", None),
                ("c-top", Some("s-top")),
                ("g-mid", Some("c-top")),
            ],
            "one tile per single slot, the topmost layer's at each level"
        );
    }

    /// Composing per-layer-id layers is the same whether they are composed at
    /// once or two at a time, nested single groups included.
    #[test]
    fn compose_nested_single_groups_does_not_depend_on_grouping() {
        let graph = layer_graph();
        let layer = |n: i64| {
            let s = format!("s{n}");
            let c = format!("c{n}");
            mk_resource(
                "r1",
                vec![
                    t(&s, "single", None, &[("a", n)]),
                    t(&c, "childsingle", Some(&s), &[("c", n)]),
                ],
            )
        };
        let (at_once, _) =
            compose_resource_across_layers(vec![layer(1), layer(2), layer(3)], &graph, false)
                .expect("compose");
        let (pair, _) = compose_resource_across_layers(vec![layer(2), layer(3)], &graph, false)
            .expect("compose");
        let (stepwise, _) =
            compose_resource_across_layers(vec![layer(1), pair], &graph, false).expect("compose");

        let at_once = at_once.tiles.unwrap();
        assert_eq!(at_once.len(), 2, "{at_once:?}");
        assert_eq!(
            serde_json::to_value(&at_once).unwrap(),
            serde_json::to_value(stepwise.tiles.unwrap()).unwrap()
        );
    }

    /// The same with derived (canonical) tile ids, where the layers' tiles
    /// collide by id: the lower tile with values takes the empty one's place.
    #[test]
    fn compose_an_empty_canonical_tile_gives_way_to_the_one_below() {
        let graph = layer_graph();
        let id = super::super::canonical_tile_id("r1", "single", None);
        let mut empty = t(&id, "single", None, &[]);
        empty.data.insert("a".to_string(), serde_json::Value::Null);
        let topmost = mk_resource("r1", vec![empty]);
        let base = mk_resource("r1", vec![t(&id, "single", None, &[("a", 1)])]);
        let (composed, warnings) =
            compose_resource_across_layers(vec![topmost, base], &graph, false).expect("compose");
        assert!(warnings.is_empty(), "{warnings:?}");
        let tiles = composed.tiles.unwrap();
        assert_eq!(tiles.len(), 1);
        assert_eq!(tiles[0].data["a"], serde_json::json!(1));
    }

    /// An override that sets every node the lower tile does loses nothing,
    /// so it is silent; one that leaves a node empty names it.
    #[test]
    fn compose_reports_only_values_an_override_hides() {
        let graph = layer_graph();
        let id = super::super::canonical_tile_id("r1", "single", None);
        let compose = |top: &[(&str, i64)]| {
            let topmost = mk_resource("r1", vec![t(&id, "single", None, top)]);
            let base = mk_resource("r1", vec![t(&id, "single", None, &[("a", 1), ("b", 2)])]);
            compose_resource_across_layers(vec![topmost, base], &graph, false)
                .expect("compose")
                .1
        };
        assert!(compose(&[("a", 9), ("b", 8)]).is_empty());
        let hidden = compose(&[("a", 9), ("t", 5)]);
        assert_eq!(hidden.len(), 1, "{hidden:?}");
        assert!(hidden[0].contains("node(s) b "), "{}", hidden[0]);
    }

    #[test]
    fn compose_resource_across_layers_overrides_single_and_accumulates_multi() {
        let graph = layer_graph();
        // The same resource in two layers, supplied topmost-first. The topmost
        // layer overrides the single-valued group; both contribute to the multi.
        let topmost = mk_resource(
            "r1",
            vec![
                t("c-single", "single", None, &[("a", 9)]),
                t("c-multi", "multi", None, &[("m", 1)]),
            ],
        );
        let base = mk_resource(
            "r1",
            vec![
                t("b-single", "single", None, &[("a", 1), ("b", 2)]),
                t("b-multi", "multi", None, &[("m", 2)]),
            ],
        );

        let (composed, warnings) =
            compose_resource_across_layers(vec![topmost, base], &graph, false).expect("compose");
        // Overriding `a` is NOT a conflict in PerNodegroup, but the topmost tile
        // leaves `b` empty, so the base's `b` is lost: that, alone, is reported.
        assert_eq!(warnings.len(), 1, "{warnings:?}");
        assert!(
            warnings[0].contains("node(s) b "),
            "names the hidden node: {}",
            warnings[0]
        );
        let tiles = composed.tiles.expect("composed tiles");

        // single (cardinality-1): collapses to the topmost tile, whole-group — the
        // base's `b` is NOT inherited.
        let single: Vec<&StaticTile> = tiles
            .iter()
            .filter(|t| t.nodegroup_id == "single")
            .collect();
        assert_eq!(single.len(), 1, "cardinality-1 group holds one tile");
        assert_eq!(
            single[0].data["a"],
            serde_json::json!(9),
            "topmost value wins"
        );
        assert!(
            !single[0].data.contains_key("b"),
            "whole-group override drops the base's omitted field"
        );

        // multi (cardinality-n): both layers' members survive (append-only).
        let multi = tiles.iter().filter(|t| t.nodegroup_id == "multi").count();
        assert_eq!(multi, 2, "multi-valued nodegroups accumulate across layers");
    }

    /// One resource id under two models composes under the topmost's, with a
    /// warning naming both; strict, it is an error.
    #[test]
    fn compose_warns_when_layers_disagree_on_the_model() {
        let graph = layer_graph();
        let topmost = mk_resource("r1", vec![t("c-multi", "multi", None, &[("m", 1)])]);
        let mut base = mk_resource("r1", vec![t("b-multi", "multi", None, &[("m", 2)])]);
        base.resourceinstance.graph_id = "other".to_string();

        let (composed, warnings) =
            compose_resource_across_layers(vec![topmost.clone(), base.clone()], &graph, false)
                .expect("compose");
        assert_eq!(composed.resourceinstance.graph_id, "g");
        assert!(
            warnings
                .iter()
                .any(|w| w.contains("different models (g, other)")),
            "{warnings:?}"
        );
        let err = compose_resource_across_layers(vec![topmost, base], &graph, true).unwrap_err();
        assert!(err.contains("different models"), "{err}");
    }

    #[test]
    fn cardinality_n_tiles_are_never_collapsed() {
        let graph = layer_graph();
        let mut tiles = vec![
            t("m1", "multi", None, &[("a", 1)]),
            t("m2", "multi", None, &[("a", 2)]),
        ];
        unify_cardinality_one_tiles(&mut tiles, &graph, false, TileMergeMode::PerNode)
            .expect("unify");
        assert_eq!(tiles.len(), 2, "cardinality-n must be an additive union");
    }

    /// Scope is `(nodegroup, parenttile)`, NOT nodegroup alone. A cardinality-1
    /// nodegroup nested under a cardinality-n parent legitimately has one tile
    /// PER PARENT.
    #[test]
    fn cardinality_one_is_scoped_per_parent_not_per_nodegroup() {
        let graph = layer_graph();
        let mut tiles = vec![
            t("m1", "multi", None, &[]),
            t("m2", "multi", None, &[]),
            t("n1", "nested", Some("m1"), &[("a", 1)]),
            t("n2", "nested", Some("m2"), &[("a", 2)]),
        ];
        unify_cardinality_one_tiles(&mut tiles, &graph, false, TileMergeMode::PerNode)
            .expect("unify");
        assert_eq!(
            tiles.len(),
            4,
            "one cardinality-1 tile per parent instance is legal; none may be dropped"
        );
    }

    /// Overriding a cardinality-1 PARENT must not orphan its cardinality-n
    /// children: they are re-parented onto the surviving tile.
    #[test]
    fn children_of_a_superseded_cardinality_one_tile_are_reparented() {
        let graph = layer_graph();
        let mut tiles = vec![
            t("overlay", "single", None, &[("a", 9)]),
            t("base", "single", None, &[("a", 1)]),
            t("child", "childmulti", Some("base"), &[("x", 1)]),
        ];
        unify_cardinality_one_tiles(&mut tiles, &graph, false, TileMergeMode::PerNode)
            .expect("unify");

        assert_eq!(tiles.len(), 2, "the base's cardinality-1 tile is absorbed");
        let child = tiles
            .iter()
            .find(|t| t.nodegroup_id == "childmulti")
            .expect("the child survives the override of its parent");
        assert_eq!(
            child.parenttile_id.as_deref(),
            Some("overlay"),
            "the child is re-parented onto the surviving tile, not orphaned"
        );
    }

    #[test]
    fn a_cross_layer_conflict_warns_but_is_an_error_under_strict() {
        let graph = layer_graph();
        let pair = || {
            vec![
                t("overlay", "single", None, &[("a", 9)]),
                t("base", "single", None, &[("a", 1)]),
            ]
        };

        let mut lenient = pair();
        let warnings =
            unify_cardinality_one_tiles(&mut lenient, &graph, false, TileMergeMode::PerNode)
                .expect("lenient");
        assert_eq!(warnings.len(), 1, "the override is reported, not silent");
        assert_eq!(lenient[0].data["a"], serde_json::json!(9));

        let mut strict = pair();
        assert!(
            unify_cardinality_one_tiles(&mut strict, &graph, true, TileMergeMode::PerNode).is_err(),
            "strict must refuse to guess between two asserted values"
        );
    }

    // A resource carrying exactly the given tiles (resourceinstanceid = tiles' own).
    fn mk_resource(id: &str, tiles: Vec<StaticTile>) -> StaticResource {
        StaticResource {
            resourceinstance: StaticResourceMetadata {
                descriptors: StaticResourceDescriptors::default(),
                graph_id: "g".to_string(),
                name: "R".to_string(),
                resourceinstanceid: id.to_string(),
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
            tiles_loaded: None,
        }
    }

    #[test]
    fn pernodegroup_override_is_not_a_conflict_even_under_strict() {
        // L2: in PerNodegroup, a differing lower value is the intended override, not
        // a conflict — so it never warns, and `strict` must NOT reject it. (Contrast
        // `a_cross_layer_conflict_warns_but_is_an_error_under_strict`, which is PerNode.)
        let graph = layer_graph();
        let pair = || {
            vec![
                t("overlay", "single", None, &[("a", 9)]),
                t("base", "single", None, &[("a", 1)]),
            ]
        };

        let mut lenient = pair();
        let warnings =
            unify_cardinality_one_tiles(&mut lenient, &graph, false, TileMergeMode::PerNodegroup)
                .expect("lenient");
        assert!(
            warnings.is_empty(),
            "an override must be silent, got {warnings:?}"
        );

        let mut strict = pair();
        let warnings =
            unify_cardinality_one_tiles(&mut strict, &graph, true, TileMergeMode::PerNodegroup)
                .expect("strict must accept an override, not error on it");
        assert!(warnings.is_empty());
        assert_eq!(strict[0].data["a"], serde_json::json!(9), "topmost wins");
    }

    #[test]
    fn merge_resources_warns_on_divergent_duplicate_tile_id() {
        // L1: the same tile id in two layers with DIFFERENT data would silently drop
        // the lower one — warn instead (the "give each layer a uuidNamespace" signal).
        let topmost = mk_resource("r1", vec![t("dup", "multi", None, &[("m", 2)])]);
        let lower = mk_resource("r1", vec![t("dup", "multi", None, &[("m", 1)])]);
        let result = merge_resources(vec![topmost, lower]).expect("merge");
        assert_eq!(
            result.warnings.len(),
            1,
            "a divergent duplicate tile id must warn, not vanish"
        );

        // Identical duplicate (same id AND data) is deduped silently.
        let a = mk_resource("r1", vec![t("dup", "multi", None, &[("m", 7)])]);
        let b = mk_resource("r1", vec![t("dup", "multi", None, &[("m", 7)])]);
        assert!(merge_resources(vec![a, b])
            .expect("merge")
            .warnings
            .is_empty());
    }

    fn with_state(mut r: StaticResource, state: &str) -> StaticResource {
        r.resourceinstance.resource_instance_lifecycle_state_id = Some(state.to_string());
        r
    }

    #[test]
    fn merge_resources_marks_disagreeing_lifecycle_states_as_conflict() {
        let overlay = with_state(mk_resource("r1", vec![t("a", "ng", None, &[])]), "draft");
        let base = with_state(mk_resource("r1", vec![t("b", "ng", None, &[])]), "active");
        let result = merge_resources(vec![overlay, base]).expect("merge");
        let ri = &result.resource.resourceinstance;
        assert_eq!(ri.resource_instance_lifecycle_state_id, None);
        assert_eq!(ri.lifecycle_state_conflict, vec!["active", "draft"]);
        assert!(result.warnings.iter().any(|w| w.contains("Conflict")));

        // A silent overlay keeps the base state, without warning.
        let overlay = mk_resource("r1", vec![t("a", "ng", None, &[])]);
        let base = with_state(mk_resource("r1", vec![t("b", "ng", None, &[])]), "active");
        let result = merge_resources(vec![overlay, base]).expect("merge");
        assert_eq!(
            result
                .resource
                .resourceinstance
                .resource_instance_lifecycle_state_id
                .as_deref(),
            Some("active")
        );
        assert!(result.warnings.is_empty());
    }

    #[test]
    fn merge_resources_lets_a_transition_record_resolve_a_conflict() {
        let record = with_state(mk_resource("r1", vec![]), "retired");
        let overlay = with_state(mk_resource("r1", vec![t("a", "ng", None, &[])]), "draft");
        let base = with_state(mk_resource("r1", vec![t("b", "ng", None, &[])]), "active");
        let result = merge_resources(vec![record, overlay, base]).expect("merge");
        let ri = &result.resource.resourceinstance;
        assert_eq!(
            ri.resource_instance_lifecycle_state_id.as_deref(),
            Some("retired")
        );
        assert!(ri.lifecycle_state_conflict.is_empty());
        assert_eq!(result.resource.tiles.as_ref().map(Vec::len), Some(2));
    }

    #[test]
    fn lifecycle_state_survives_parse_and_summary() {
        let json = r#"{"resourceinstance": {"descriptors": {}, "graph_id": "g", "name": "n",
            "resourceinstanceid": "r1", "resource_instance_lifecycle_state_id": "active"},
            "tiles": []}"#;
        let parsed = parse_resources_from_json_str(json).expect("parse");
        let ri = &parsed[0].resourceinstance;
        assert_eq!(
            ri.resource_instance_lifecycle_state_id.as_deref(),
            Some("active")
        );
        let out = serde_json::to_value(&parsed[0]).unwrap();
        assert_eq!(
            out["resourceinstance"]["resource_instance_lifecycle_state_id"],
            "active"
        );
        assert!(out["resourceinstance"]
            .get("lifecycle_state_conflict")
            .is_none());
        assert_eq!(
            parsed[0]
                .to_summary()
                .resource_instance_lifecycle_state_id
                .as_deref(),
            Some("active")
        );
    }
}
