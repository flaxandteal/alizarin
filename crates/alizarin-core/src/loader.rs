//! File system loader for prebuild directories
//!
//! This module handles loading graphs and other data from the prebuild
//! directory structure used by starches-builder.

use crate::graph::{
    StaticGraph, StaticResource, StaticResourceDescriptors, StaticResourceRegistry,
    StaticResourceSummary,
};
use crate::ontology::{OntologyConfig, OntologyValidator};
use crate::skos::{parse_skos_to_collections, SkosCollection};
#[cfg(feature = "parallel")]
use rayon::prelude::*;
use serde::Deserialize;
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::mpsc::Sender;

// ============================================================================
// Business Data File Deserialization Types
// ============================================================================

/// Top-level wrapper for business_data JSON files
#[derive(Debug, Deserialize)]
struct BusinessDataFile {
    business_data: BusinessDataContent,
}

/// Content of the business_data section
#[derive(Debug, Deserialize)]
struct BusinessDataContent {
    #[serde(default)]
    resources: Vec<BusinessDataResource>,
}

/// A single resource in the business_data file
#[derive(Debug, Deserialize)]
struct BusinessDataResource {
    resourceinstance: BusinessDataResourceInstance,
    #[serde(default)]
    metadata: Option<HashMap<String, String>>,
}

/// The resourceinstance object within a resource
#[derive(Debug, Deserialize)]
struct BusinessDataResourceInstance {
    resourceinstanceid: String,
    graph_id: String,
    name: String,
    #[serde(default)]
    descriptors: Option<StaticResourceDescriptors>,
    #[serde(default)]
    createdtime: Option<String>,
    #[serde(default)]
    lastmodified: Option<String>,
    #[serde(default)]
    publication_id: Option<String>,
    #[serde(default)]
    principaluser_id: Option<i32>,
    #[serde(default)]
    legacyid: Option<String>,
    #[serde(default)]
    graph_publication_id: Option<String>,
    #[serde(default, alias = "resource_instance_lifecycle_state")]
    resource_instance_lifecycle_state_id: Option<String>,
    #[serde(default)]
    lifecycle_state_conflict: Vec<String>,
}

impl BusinessDataResource {
    /// Convert to StaticResourceSummary
    fn to_summary(&self) -> StaticResourceSummary {
        let ri = &self.resourceinstance;
        StaticResourceSummary {
            resourceinstanceid: ri.resourceinstanceid.clone(),
            graph_id: ri.graph_id.clone(),
            name: ri.name.clone(),
            descriptors: ri.descriptors.clone().filter(|d| !d.is_empty()),
            metadata: self.metadata.clone().unwrap_or_default(),
            createdtime: ri.createdtime.clone(),
            lastmodified: ri.lastmodified.clone(),
            publication_id: ri.publication_id.clone(),
            principaluser_id: ri.principaluser_id,
            legacyid: ri.legacyid.clone(),
            graph_publication_id: ri.graph_publication_id.clone(),
            resource_instance_lifecycle_state_id: ri.resource_instance_lifecycle_state_id.clone(),
            lifecycle_state_conflict: ri.lifecycle_state_conflict.clone(),
        }
    }
}

// ============================================================================
// Fast Count Types (minimal deserialization for counting)
// ============================================================================

/// Minimal struct for fast counting - only deserializes what we need
#[derive(Debug, Deserialize)]
struct BusinessDataFileCount {
    business_data: BusinessDataContentCount,
}

/// Count content - resources as raw values we just count
#[derive(Debug, Deserialize)]
struct BusinessDataContentCount {
    #[serde(default)]
    resources: Vec<BusinessDataResourceCount>,
}

/// Minimal resource - only deserialize graph_id for filtering
#[derive(Debug, Deserialize)]
struct BusinessDataResourceCount {
    resourceinstance: BusinessDataResourceInstanceCount,
}

#[derive(Debug, Deserialize)]
struct BusinessDataResourceInstanceCount {
    graph_id: String,
}

// ============================================================================
// Full Resource Loading Types
// ============================================================================

/// Full business data file with complete resource data including tiles
#[derive(Debug, Deserialize)]
struct BusinessDataFileFull {
    business_data: BusinessDataContentFull,
}

#[derive(Debug, Deserialize)]
struct BusinessDataContentFull {
    #[serde(default)]
    resources: Vec<StaticResource>,
}

/// A resource as read from a business data file: the file holds all of its
/// tiles, so `tiles_loaded` is as declared, else true (even with no tiles).
fn business_data_resource(mut resource: StaticResource) -> StaticResource {
    resource.tiles_loaded.get_or_insert(true);
    resource
}

/// Error type for loader operations
#[derive(Debug)]
pub enum LoaderError {
    IoError(std::io::Error),
    JsonError(serde_json::Error),
    GraphError(String),
    NotFound(String),
    Other(String),
}

impl std::fmt::Display for LoaderError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            LoaderError::IoError(e) => write!(f, "IO error: {}", e),
            LoaderError::JsonError(e) => write!(f, "JSON error: {}", e),
            LoaderError::GraphError(s) => write!(f, "Graph error: {}", s),
            LoaderError::NotFound(s) => write!(f, "Not found: {}", s),
            LoaderError::Other(s) => write!(f, "{}", s),
        }
    }
}

impl std::error::Error for LoaderError {}

impl From<std::io::Error> for LoaderError {
    fn from(e: std::io::Error) -> Self {
        LoaderError::IoError(e)
    }
}

impl From<serde_json::Error> for LoaderError {
    fn from(e: serde_json::Error) -> Self {
        LoaderError::JsonError(e)
    }
}

/// Metadata about the prebuild directory
#[derive(Debug, Clone)]
pub struct PrebuildInfo {
    pub path: PathBuf,
    pub has_graphs: bool,
    pub has_business_data: bool,
    pub has_reference_data: bool,
    pub has_index_templates: bool,
    pub has_ontologies: bool,
    pub graph_files: Vec<PathBuf>,
}

/// Loader for prebuild directories
pub struct PrebuildLoader {
    root_path: PathBuf,
}

impl PrebuildLoader {
    /// Create a new loader for the given prebuild directory
    pub fn new<P: AsRef<Path>>(path: P) -> Result<Self, LoaderError> {
        let root_path = path.as_ref().to_path_buf();
        if !root_path.exists() {
            return Err(LoaderError::NotFound(format!(
                "Prebuild directory not found: {}",
                root_path.display()
            )));
        }
        Ok(PrebuildLoader { root_path })
    }

    /// Get information about what's in the prebuild directory
    pub fn get_info(&self) -> Result<PrebuildInfo, LoaderError> {
        let graphs_dir = self.root_path.join("graphs");
        let business_data_dir = self.root_path.join("business_data");
        let reference_data_dir = self.root_path.join("reference_data");
        let index_templates_dir = self.root_path.join("indexTemplates");
        let ontologies_dir = self.root_path.join("ontologies");

        let graph_files = if graphs_dir.exists() {
            self.find_graph_files(&graphs_dir)?
        } else {
            Vec::new()
        };

        Ok(PrebuildInfo {
            path: self.root_path.clone(),
            has_graphs: !graph_files.is_empty(),
            has_business_data: business_data_dir.exists(),
            has_reference_data: reference_data_dir.exists(),
            has_index_templates: index_templates_dir.exists(),
            has_ontologies: ontologies_dir.exists(),
            graph_files,
        })
    }

    /// Find all graph JSON files in the graphs directory
    fn find_graph_files(&self, graphs_dir: &Path) -> Result<Vec<PathBuf>, LoaderError> {
        let mut files = Vec::new();

        // Check resource_models subdirectory
        let resource_models = graphs_dir.join("resource_models");
        if resource_models.exists() {
            for entry in fs::read_dir(&resource_models)? {
                let entry = entry?;
                let path = entry.path();
                if path.extension().map(|e| e == "json").unwrap_or(false) {
                    files.push(path);
                }
            }
        }

        // Check branches subdirectory
        let branches = graphs_dir.join("branches");
        if branches.exists() {
            for entry in fs::read_dir(&branches)? {
                let entry = entry?;
                let path = entry.path();
                if path.extension().map(|e| e == "json").unwrap_or(false) {
                    files.push(path);
                }
            }
        }

        Ok(files)
    }

    /// Load a single graph from a JSON file
    pub fn load_graph<P: AsRef<Path>>(&self, path: P) -> Result<StaticGraph, LoaderError> {
        let content = fs::read_to_string(path.as_ref())?;
        StaticGraph::from_json_string(&content).map_err(LoaderError::GraphError)
    }

    /// Load all graphs from the graphs directory
    pub fn load_all_graphs(&self) -> Result<Vec<StaticGraph>, LoaderError> {
        let info = self.get_info()?;
        let mut graphs = Vec::new();

        for path in &info.graph_files {
            match self.load_graph(path) {
                Ok(graph) => graphs.push(graph),
                Err(e) => {
                    eprintln!("Warning: Failed to load graph {}: {}", path.display(), e);
                }
            }
        }

        Ok(graphs)
    }

    /// Load all graphs into a map keyed by graph ID.
    pub fn load_graphs_by_id(&self) -> Result<HashMap<String, StaticGraph>, LoaderError> {
        let graphs = self.load_all_graphs()?;
        Ok(graphs.into_iter().map(|g| (g.graphid.clone(), g)).collect())
    }

    /// Get the path to a specific subdirectory
    pub fn get_subdir(&self, name: &str) -> PathBuf {
        self.root_path.join(name)
    }

    /// Get the root path
    pub fn root_path(&self) -> &Path {
        &self.root_path
    }

    // =========================================================================
    // Collection (SKOS XML) Loading
    // =========================================================================

    /// Find all SKOS XML files across the reference_data subdirectories:
    /// concepts/, collections/, controlled_lists/, and staging/.
    ///
    /// `controlled_lists/` is the CLM extension's layout, kept in core for now;
    /// see the note on `exporter::export_collections` about moving it to CLM.
    pub fn find_collection_files(&self) -> Result<Vec<PathBuf>, LoaderError> {
        let reference_data = self.root_path.join("reference_data");
        if !reference_data.exists() {
            return Ok(Vec::new());
        }

        let mut files = Vec::new();
        for subdir in &["concepts", "collections", "controlled_lists", "staging"] {
            let dir = reference_data.join(subdir);
            if !dir.is_dir() {
                continue;
            }
            for entry in fs::read_dir(&dir)? {
                let entry = entry?;
                let path = entry.path();
                let ext = path.extension().and_then(|e| e.to_str());
                if ext == Some("xml") || ext == Some("json") {
                    files.push(path);
                }
            }
        }
        // Sort with XML before JSON so XML takes priority during dedup
        files.sort_by(|a, b| {
            let ext_order = |p: &PathBuf| -> u8 {
                match p.extension().and_then(|e| e.to_str()) {
                    Some("xml") => 0,
                    _ => 1,
                }
            };
            ext_order(a).cmp(&ext_order(b)).then_with(|| a.cmp(b))
        });
        Ok(files)
    }

    /// Load all SKOS collections from reference_data/ (XML and JSON).
    ///
    /// XML files are parsed via `parse_skos_to_collections`; JSON files
    /// are deserialized directly as `SkosCollection`. When a collection
    /// ID appears in both formats, the XML version takes priority.
    pub fn load_collections(&self, base_uri: &str) -> Result<Vec<SkosCollection>, LoaderError> {
        Ok(self.load_collections_reporting(base_uri)?.warned())
    }

    /// As [`load_collections`](Self::load_collections), with what it
    /// skipped and dropped returned rather than printed.
    pub fn load_collections_reporting(
        &self,
        base_uri: &str,
    ) -> Result<CollectionLoad, LoaderError> {
        load_collection_files(&self.find_collection_files()?, base_uri)
    }

    // =========================================================================
    // Ontology Loading
    // =========================================================================

    /// Find ontology subdirectories (those containing ontology_config.json)
    pub fn find_ontology_dirs(&self) -> Result<Vec<PathBuf>, LoaderError> {
        let ontologies_dir = self.root_path.join("ontologies");
        if !ontologies_dir.exists() {
            return Ok(Vec::new());
        }

        let mut dirs = Vec::new();
        for entry in fs::read_dir(&ontologies_dir)? {
            let entry = entry?;
            let path = entry.path();
            if path.is_dir() && path.join("ontology_config.json").exists() {
                dirs.push(path);
            }
        }
        Ok(dirs)
    }

    /// Load an ontology config from a directory containing ontology_config.json
    pub fn load_ontology_config(&self, ontology_dir: &Path) -> Result<OntologyConfig, LoaderError> {
        let config_path = ontology_dir.join("ontology_config.json");
        let content = fs::read_to_string(&config_path)?;
        serde_json::from_str(&content).map_err(LoaderError::from)
    }

    /// Collect ontology RDFS XML contents from a directory containing ontology_config.json.
    /// Returns the raw XML strings (base file + extensions in order) without building
    /// the validator, so they can be combined with extra ontology files.
    pub fn collect_ontology_xml_contents(
        &self,
        ontology_dir: &Path,
    ) -> Result<Vec<String>, LoaderError> {
        let config = self.load_ontology_config(ontology_dir)?;

        let mut xml_contents = Vec::new();
        let base_path = ontology_dir.join(&config.base);
        xml_contents.push(fs::read_to_string(&base_path).map_err(|e| {
            LoaderError::IoError(std::io::Error::new(
                e.kind(),
                format!(
                    "Failed to read ontology base file {}: {}",
                    base_path.display(),
                    e
                ),
            ))
        })?);

        for ext in &config.extensions {
            let ext_path = ontology_dir.join(ext);
            xml_contents.push(fs::read_to_string(&ext_path).map_err(|e| {
                LoaderError::IoError(std::io::Error::new(
                    e.kind(),
                    format!(
                        "Failed to read ontology extension {}: {}",
                        ext_path.display(),
                        e
                    ),
                ))
            })?);
        }

        Ok(xml_contents)
    }

    /// Load an OntologyValidator from a directory containing ontology_config.json
    /// and RDFS XML files. Reads the base file and all extensions listed in config.
    pub fn load_ontology_validator(
        &self,
        ontology_dir: &Path,
    ) -> Result<OntologyValidator, LoaderError> {
        let xml_contents = self.collect_ontology_xml_contents(ontology_dir)?;
        let refs: Vec<&str> = xml_contents.iter().map(|s| s.as_str()).collect();
        OntologyValidator::from_rdfs_xml(&refs).map_err(|e| LoaderError::GraphError(e.to_string()))
    }

    /// Find all business data JSON files (searches recursively)
    pub fn find_business_data_files(&self) -> Result<Vec<PathBuf>, LoaderError> {
        let business_data_dir = self.root_path.join("business_data");
        if !business_data_dir.exists() {
            return Ok(Vec::new());
        }

        let mut files = Vec::new();
        self.collect_json_files(&business_data_dir, &mut files)?;
        Ok(files)
    }

    /// Recursively collect all JSON files from a directory
    #[allow(clippy::only_used_in_recursion)]
    fn collect_json_files(&self, dir: &Path, files: &mut Vec<PathBuf>) -> Result<(), LoaderError> {
        for entry in fs::read_dir(dir)? {
            let entry = entry?;
            let path = entry.path();
            if path.is_dir() {
                self.collect_json_files(&path, files)?;
            } else if path.extension().map(|e| e == "json").unwrap_or(false) {
                files.push(path);
            }
        }
        Ok(())
    }

    /// Load resource summaries from a single business data file
    /// Uses typed deserialization for fast parsing
    pub fn load_resource_summaries_from_file(
        &self,
        path: &Path,
        graph_id: &str,
    ) -> Result<Vec<StaticResourceSummary>, LoaderError> {
        let content = fs::read_to_string(path)?;
        let file: BusinessDataFile = serde_json::from_str(&content)?;

        let summaries: Vec<StaticResourceSummary> = file
            .business_data
            .resources
            .into_iter()
            .filter(|r| r.resourceinstance.graph_id == graph_id)
            .map(|r| r.to_summary())
            .collect();

        Ok(summaries)
    }

    /// Load resource summaries for a graph, with optional limit
    /// Returns (summaries, has_more)
    pub fn load_resource_summaries(
        &self,
        graph_id: &str,
        offset: usize,
        limit: usize,
    ) -> Result<(Vec<StaticResourceSummary>, bool), LoaderError> {
        let files = self.find_business_data_files()?;
        let mut all_summaries = Vec::new();

        for file in &files {
            match self.load_resource_summaries_from_file(file, graph_id) {
                Ok(summaries) => all_summaries.extend(summaries),
                Err(e) => {
                    eprintln!(
                        "Warning: Failed to load resources from {}: {}",
                        file.display(),
                        e
                    );
                }
            }
        }

        // Apply offset and limit
        let total = all_summaries.len();
        let has_more = offset + limit < total;
        let summaries: Vec<_> = all_summaries.into_iter().skip(offset).take(limit).collect();

        Ok((summaries, has_more))
    }

    /// Get total count of resources for a graph (without loading all data)
    pub fn count_resources_for_graph(&self, graph_id: &str) -> Result<usize, LoaderError> {
        let files = self.find_business_data_files()?;
        let mut count = 0;

        for file in &files {
            count += self.fast_count_resources_in_file(file, graph_id)?;
        }

        Ok(count)
    }

    /// Fast count of resources in a single file (minimal deserialization)
    pub fn fast_count_resources_in_file(
        &self,
        path: &Path,
        graph_id: &str,
    ) -> Result<usize, LoaderError> {
        let content = fs::read_to_string(path)?;
        let file_data: BusinessDataFileCount = serde_json::from_str(&content)?;

        let count = file_data
            .business_data
            .resources
            .iter()
            .filter(|r| r.resourceinstance.graph_id == graph_id)
            .count();

        Ok(count)
    }

    /// Get file counts for per-file progress tracking
    /// Returns Vec of (file_path, resource_count) for each file
    pub fn get_business_data_file_counts(
        &self,
        graph_id: &str,
    ) -> Result<Vec<(PathBuf, usize)>, LoaderError> {
        let files = self.find_business_data_files()?;
        let mut result = Vec::with_capacity(files.len());

        for file in files {
            let count = self.fast_count_resources_in_file(&file, graph_id)?;
            if count > 0 {
                result.push((file, count));
            }
        }

        Ok(result)
    }

    /// Load all full resources (with tiles) from a single business_data file.
    ///
    /// Like `load_resource_summaries_from_file` but returns `StaticResource`
    /// with tiles and resolved descriptors. Useful for bulk index building.
    pub fn load_full_resources_from_file(
        &self,
        path: &Path,
        graph_id: &str,
    ) -> Result<Vec<StaticResource>, LoaderError> {
        let content = fs::read_to_string(path)?;
        let file_data: BusinessDataFileFull = serde_json::from_str(&content)?;

        let resources: Vec<StaticResource> = file_data
            .business_data
            .resources
            .into_iter()
            .filter(|r| r.resourceinstance.graph_id == graph_id)
            .map(business_data_resource)
            .collect();

        Ok(resources)
    }

    /// Load all full resources (with tiles) from a single business_data file,
    /// across all graphs. Reads and parses the file only once.
    ///
    /// Supports two formats:
    /// - Prebuild wrapper: `{ business_data: { resources: [...] } }`
    /// - Bare resource: `{ resourceinstance: {...}, tiles: [...], ... }`
    pub fn load_all_full_resources_from_file(
        &self,
        path: &Path,
    ) -> Result<Vec<StaticResource>, LoaderError> {
        parse_business_data_bytes(&fs::read(path)?)
    }

    /// Load a full StaticResource by its resourceinstanceid
    /// Searches through all business_data files to find the resource
    pub fn load_full_resource(
        &self,
        resource_id: &str,
        graph_id: &str,
    ) -> Result<StaticResource, LoaderError> {
        let files = self.find_business_data_files()?;

        for file in &files {
            let content = fs::read_to_string(file)?;
            let file_data: BusinessDataFileFull = serde_json::from_str(&content)?;

            for resource in file_data.business_data.resources {
                if resource.resourceinstance.resourceinstanceid == resource_id {
                    return Ok(business_data_resource(resource));
                }
            }
        }

        Err(LoaderError::NotFound(format!(
            "Resource {} not found in graph {}",
            resource_id, graph_id
        )))
    }

    // =========================================================================
    // Parallel Loading Methods (requires "parallel" feature)
    // =========================================================================

    /// Load resources from multiple files in parallel, sending batches via channel.
    /// Falls back to sequential loading if "parallel" feature is not enabled.
    ///
    /// The callback is called for each file's results as they complete.
    /// Returns total count of resources loaded.
    #[cfg(feature = "parallel")]
    pub fn load_resources_parallel(
        &self,
        files: &[(PathBuf, usize)],
        graph_id: &str,
        tx: &Sender<Vec<StaticResourceSummary>>,
    ) -> Result<usize, LoaderError> {
        use std::sync::atomic::{AtomicUsize, Ordering};

        let total_loaded = AtomicUsize::new(0);
        let graph_id = graph_id.to_string();

        // Process files in parallel using rayon
        files.par_iter().for_each(|(file_path, _count)| {
            if let Ok(summaries) = self.load_resource_summaries_from_file(file_path, &graph_id) {
                if !summaries.is_empty() {
                    total_loaded.fetch_add(summaries.len(), Ordering::Relaxed);
                    let _ = tx.send(summaries);
                }
            }
        });

        Ok(total_loaded.load(Ordering::Relaxed))
    }

    /// Sequential fallback when parallel feature is not enabled
    #[cfg(not(feature = "parallel"))]
    pub fn load_resources_parallel(
        &self,
        files: &[(PathBuf, usize)],
        graph_id: &str,
        tx: &Sender<Vec<StaticResourceSummary>>,
    ) -> Result<usize, LoaderError> {
        let mut total_loaded = 0;

        for (file_path, _count) in files {
            if let Ok(summaries) = self.load_resource_summaries_from_file(file_path, graph_id) {
                if !summaries.is_empty() {
                    total_loaded += summaries.len();
                    let _ = tx.send(summaries);
                }
            }
        }

        Ok(total_loaded)
    }

    /// Count resources in files in parallel (for initial count phase)
    #[cfg(feature = "parallel")]
    pub fn count_resources_parallel(
        &self,
        files: &[PathBuf],
        graph_id: &str,
    ) -> Vec<(PathBuf, usize)> {
        files
            .par_iter()
            .filter_map(
                |file| match self.fast_count_resources_in_file(file, graph_id) {
                    Ok(count) if count > 0 => Some((file.clone(), count)),
                    _ => None,
                },
            )
            .collect()
    }

    /// Sequential fallback for counting
    #[cfg(not(feature = "parallel"))]
    pub fn count_resources_parallel(
        &self,
        files: &[PathBuf],
        graph_id: &str,
    ) -> Vec<(PathBuf, usize)> {
        files
            .iter()
            .filter_map(
                |file| match self.fast_count_resources_in_file(file, graph_id) {
                    Ok(count) if count > 0 => Some((file.clone(), count)),
                    _ => None,
                },
            )
            .collect()
    }

    // =========================================================================
    // Preindex Loading Methods
    // =========================================================================

    /// Find all preindex .pi files (searches recursively)
    pub fn find_preindex_files(&self, _graph_id: &str) -> Result<Vec<PathBuf>, LoaderError> {
        let preindex_dir = self.root_path.join("preindex");
        if !preindex_dir.exists() {
            return Ok(Vec::new());
        }

        let mut files = Vec::new();
        self.collect_pi_files(&preindex_dir, &mut files)?;
        Ok(files)
    }

    /// Recursively collect all .pi files from a directory
    #[allow(clippy::only_used_in_recursion)]
    fn collect_pi_files(&self, dir: &Path, files: &mut Vec<PathBuf>) -> Result<(), LoaderError> {
        for entry in fs::read_dir(dir)? {
            let entry = entry?;
            let path = entry.path();
            if path.is_dir() {
                self.collect_pi_files(&path, files)?;
            } else if path.extension().map(|e| e == "pi").unwrap_or(false) {
                files.push(path);
            }
        }
        Ok(())
    }

    /// Load resource summaries from preindex .pi files
    /// .pi files contain StaticResourceSummary objects directly (one per line or as JSON array)
    pub fn load_preindex_summaries(
        &self,
        graph_id: &str,
        offset: usize,
        limit: usize,
    ) -> Result<(Vec<StaticResourceSummary>, bool), LoaderError> {
        let files = self.find_preindex_files(graph_id)?;
        let mut all_summaries = Vec::new();

        for file in &files {
            match self.load_preindex_file(file, graph_id) {
                Ok(summaries) => all_summaries.extend(summaries),
                Err(e) => {
                    eprintln!(
                        "Warning: Failed to load preindex from {}: {}",
                        file.display(),
                        e
                    );
                }
            }
        }

        // Apply offset and limit
        let total = all_summaries.len();
        let has_more = offset + limit < total;
        let summaries: Vec<_> = all_summaries.into_iter().skip(offset).take(limit).collect();

        Ok((summaries, has_more))
    }

    /// Load a single preindex file
    fn load_preindex_file(
        &self,
        path: &Path,
        graph_id: &str,
    ) -> Result<Vec<StaticResourceSummary>, LoaderError> {
        let content = fs::read_to_string(path)?;
        let mut summaries = Vec::new();

        // Try parsing as JSON array first
        if let Ok(array) = serde_json::from_str::<Vec<StaticResourceSummary>>(&content) {
            for summary in array {
                if summary.graph_id == graph_id {
                    summaries.push(summary);
                }
            }
            return Ok(summaries);
        }

        // Try parsing as newline-delimited JSON (NDJSON)
        for line in content.lines() {
            let line = line.trim();
            if line.is_empty() {
                continue;
            }
            if let Ok(summary) = serde_json::from_str::<StaticResourceSummary>(line) {
                if summary.graph_id == graph_id {
                    summaries.push(summary);
                }
            }
        }

        Ok(summaries)
    }

    /// Count resources in preindex files for a graph
    pub fn count_preindex_resources_for_graph(&self, graph_id: &str) -> Result<usize, LoaderError> {
        let files = self.find_preindex_files(graph_id)?;
        let mut count = 0;

        for file in &files {
            if let Ok(summaries) = self.load_preindex_file(file, graph_id) {
                count += summaries.len();
            }
        }

        Ok(count)
    }
}

// =============================================================================
// Standalone helpers for WASM / napi callers
// =============================================================================

/// Parse a business data JSON blob (as raw bytes) into `StaticResource`s:
/// core's one reader of business data, behind `PrebuildLoader`, the
/// registries' `loadFromBusinessDataBytes` and every binding's
/// `parseStaticResources`. Each resource's `tiles_loaded` is as declared,
/// else true: the file holds all of its tiles.
///
/// Supports two formats:
/// - Prebuild wrapper: `{ business_data: { resources: [...] } }`
/// - Bare resource: `{ resourceinstance: {...}, tiles: [...], ... }`
pub fn parse_business_data_bytes(bytes: &[u8]) -> Result<Vec<StaticResource>, LoaderError> {
    match serde_json::from_slice::<BusinessDataFileFull>(bytes) {
        Ok(file_data) => Ok(file_data
            .business_data
            .resources
            .into_iter()
            .map(business_data_resource)
            .collect()),
        // A wrapper that fails to parse is reported as one, not as a bare
        // resource missing its `resourceinstance`.
        Err(e) if bytes.windows(15).any(|w| w == b"\"business_data\"") => Err(e.into()),
        Err(_) => Ok(vec![parse_business_data_resource_bytes(bytes)?]),
    }
}

/// A resource loaded by [`StaticResourceRegistry::load_from_business_data_bytes`]:
/// its id, its graph, and whether its `__scopes` include `"public"`.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct BusinessDataRef {
    pub resourceinstanceid: String,
    pub graph_id: String,
    #[serde(rename = "isPublic")]
    pub is_public: bool,
}

impl From<&StaticResource> for BusinessDataRef {
    fn from(resource: &StaticResource) -> Self {
        BusinessDataRef {
            resourceinstanceid: resource.resourceinstance.resourceinstanceid.clone(),
            graph_id: resource.resourceinstance.graph_id.clone(),
            is_public: resource.has_scope("public"),
        }
    }
}

impl StaticResourceRegistry {
    /// Parse a business data file (as [`parse_business_data_bytes`] does),
    /// merge its resources, and return a [`BusinessDataRef`] for each, in
    /// file order.
    pub fn load_from_business_data_bytes(
        &mut self,
        bytes: &[u8],
        store_full: bool,
        include_caches: bool,
    ) -> Result<Vec<BusinessDataRef>, LoaderError> {
        let resources = parse_business_data_bytes(bytes)?;
        let refs = resources.iter().map(BusinessDataRef::from).collect();
        self.merge_from_resources(&resources, store_full, include_caches);
        Ok(refs)
    }

    /// Every business data file under a prebuild's `business_data/`
    /// (recursively, in path order), each loaded as
    /// [`Self::load_from_business_data_bytes`] loads one. The refs of all of
    /// them, in that order.
    pub fn load_prebuild_business_data(
        &mut self,
        prebuild_dir: &str,
        store_full: bool,
        include_caches: bool,
    ) -> Result<Vec<BusinessDataRef>, LoaderError> {
        let mut files = PrebuildLoader::new(prebuild_dir)?.find_business_data_files()?;
        files.sort();
        let mut refs = Vec::new();
        for file in files {
            let bytes = fs::read(&file)?;
            refs.extend(self.load_from_business_data_bytes(&bytes, store_full, include_caches)?);
        }
        Ok(refs)
    }
}

/// Parse ONE resource element (a bare `{ resourceinstance, tiles, ... }` object,
/// as produced by [`stream_business_data_resources`]) into a `StaticResource`.
/// Unlike [`parse_business_data_bytes`] this skips the wrapper-first attempt — the
/// input is known to be a single resource, so it is the exact per-element parse a
/// seek-back second pass wants.
pub fn parse_business_data_resource_bytes(bytes: &[u8]) -> Result<StaticResource, LoaderError> {
    Ok(business_data_resource(serde_json::from_slice(bytes)?))
}

/// Stream the resources of a `{ business_data: { resources: [...] } }` file from a
/// reader WITHOUT materialising the whole file, invoking `on_elem(offset, bytes)`
/// once per resource element. `offset` is the element's start byte from the
/// reader's origin; `bytes` is that element's exact JSON (a single `{...}`), valid
/// only for the duration of the call. Memory is bounded to one element at a time.
///
/// Because `offset` is stable for a given file, a caller can record offsets in a
/// first streaming pass and `File::seek` back to those offsets to parse elements
/// in ANY order in a second pass (with [`parse_business_data_resource_bytes`]) —
/// the basis for memory-bounded emit over a single large prebuild file.
/// Concretely, this is what lets the emitter write resources in an order chosen
/// by a proximity function (index the offsets, sort, then seek+parse+emit)
/// without ever holding the whole file in memory.
///
/// NB: that per-element `offset` is *why* this is a hand-rolled byte scan.
/// `serde_json` can stream (a `SeqAccess` visitor, or `StreamDeserializer`), but
/// it exposes byte offsets only for TOP-LEVEL whitespace-separated values — not
/// for the comma-separated elements nested inside `resources: [...]`. A serde
/// visitor would therefore drop the offsets and break ordered writing, so do NOT
/// "simplify" this into one; the scan below is deliberate.
///
/// Handles ONLY the wrapper format (the shape every large prebuild is written in).
/// The bare single-resource format is not a stream and callers should keep using
/// [`parse_business_data_bytes`] for it (small overlays); this returns
/// `Ok(())` having yielded nothing if no `resources` array is found.
///
/// Structural scan: JSON string literals (with `\` escapes) are respected, so
/// braces/brackets/commas inside string values never affect element boundaries;
/// UTF-8 continuation bytes are all ≥ 0x80 and never collide with the ASCII
/// structural bytes, so byte-level scanning is safe.
pub fn stream_business_data_resources<R, F>(reader: R, mut on_elem: F) -> Result<(), LoaderError>
where
    R: std::io::Read,
    F: FnMut(u64, &[u8]) -> Result<(), LoaderError>,
{
    use std::io::Read as _;
    let mut reader = std::io::BufReader::with_capacity(1 << 20, reader);
    let mut chunk = [0u8; 1 << 16];

    let mut pos: u64 = 0;
    let mut in_string = false;
    let mut escaped = false;

    // Phase 1: seek the `resources` array. `key_buf` captures each string's
    // content (capped) so we can recognise the `resources` key; the next `[` after
    // it opens the array.
    let mut in_array = false;
    let mut seen_resources_key = false;
    let mut key_buf: Vec<u8> = Vec::with_capacity(16);

    // Phase 2: element extraction. `depth` is the brace/bracket nesting inside the
    // current element; `elem_buf` accumulates its bytes.
    let mut depth: i32 = 0;
    let mut elem_start: u64 = 0;
    let mut elem_buf: Vec<u8> = Vec::with_capacity(4096);

    loop {
        let n = reader.read(&mut chunk)?;
        if n == 0 {
            break;
        }
        for &b in &chunk[..n] {
            let cur = pos;
            pos += 1;

            if !in_array {
                if in_string {
                    if escaped {
                        escaped = false;
                    } else if b == b'\\' {
                        escaped = true;
                    } else if b == b'"' {
                        in_string = false;
                        if key_buf == b"resources" {
                            seen_resources_key = true;
                        }
                    } else if key_buf.len() < 16 {
                        key_buf.push(b);
                    }
                } else if b == b'"' {
                    in_string = true;
                    key_buf.clear();
                } else if b == b'[' && seen_resources_key {
                    in_array = true;
                }
                continue;
            }

            if depth == 0 {
                // Between elements: skip whitespace/commas; `{` opens an element;
                // `]` closes the array (done).
                match b {
                    b'{' => {
                        depth = 1;
                        elem_start = cur;
                        elem_buf.clear();
                        elem_buf.push(b);
                    }
                    b']' => return Ok(()),
                    _ => {}
                }
                continue;
            }

            // Inside an element.
            elem_buf.push(b);
            if in_string {
                if escaped {
                    escaped = false;
                } else if b == b'\\' {
                    escaped = true;
                } else if b == b'"' {
                    in_string = false;
                }
            } else {
                match b {
                    b'"' => in_string = true,
                    b'{' | b'[' => depth += 1,
                    b'}' | b']' => {
                        depth -= 1;
                        if depth == 0 {
                            on_elem(elem_start, &elem_buf)?;
                        }
                    }
                    _ => {}
                }
            }
        }
    }
    Ok(())
}

/// Result of importing a prebuild/pkg directory.
pub struct ImportPrebuildResult {
    pub graph_ids: Vec<String>,
    pub collection_ids: Vec<String>,
    pub collections: Vec<SkosCollection>,
    pub ontology_validators: Vec<OntologyValidator>,
    pub ontology_configs: Vec<OntologyConfig>,
}

/// What every binding's `importPrebuild` / `import_prebuild` returns: an
/// [`ImportPrebuildResult`] as JSON (its validators are objects, not data;
/// Python returns its first alongside, as `ontologyValidator`).
#[derive(Debug, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportPrebuildSummary<'a> {
    pub graph_ids: &'a [String],
    pub collection_ids: &'a [String],
    pub collections: &'a [SkosCollection],
    pub ontology_configs: &'a [OntologyConfig],
}

impl ImportPrebuildResult {
    /// The result as every binding returns it.
    pub fn summary(&self) -> ImportPrebuildSummary<'_> {
        ImportPrebuildSummary {
            graph_ids: &self.graph_ids,
            collection_ids: &self.collection_ids,
            collections: &self.collections,
            ontology_configs: &self.ontology_configs,
        }
    }
}

/// Load SKOS XML/JSON collections from an arbitrary directory.
///
/// Scans `dir` for `*.xml` and `*.json` files (non-recursive). XML files are
/// parsed as SKOS; JSON files as serialized `SkosCollection`. Useful for loading
/// extra reference data from directories outside the main pkg structure.
pub fn load_collections_from_dir(
    dir: &str,
    base_uri: &str,
) -> Result<Vec<SkosCollection>, LoaderError> {
    Ok(load_collections_from_dir_reporting(dir, base_uri)?.warned())
}

/// As [`load_collections_from_dir`], with what it skipped and dropped
/// returned rather than printed.
pub fn load_collections_from_dir_reporting(
    dir: &str,
    base_uri: &str,
) -> Result<CollectionLoad, LoaderError> {
    let dir_path = Path::new(dir);
    if !dir_path.is_dir() {
        return Ok(CollectionLoad::default());
    }

    let mut files: Vec<PathBuf> = Vec::new();
    for entry in fs::read_dir(dir_path)? {
        let entry = entry?;
        let path = entry.path();
        let ext = path.extension().and_then(|e| e.to_str());
        if ext == Some("xml") || ext == Some("json") {
            files.push(path);
        }
    }
    files.sort();
    load_collection_files(&files, base_uri)
}

/// What loading collection files gave: the collections, and what didn't
/// arrive whole.
#[derive(Debug, Default)]
pub struct CollectionLoad {
    /// The collections, each id once (the first file's).
    pub collections: Vec<SkosCollection>,
    /// The files that held no collection that could be read, and why
    /// (unparseable XML, or JSON that isn't a collection or a list of them).
    pub skipped: Vec<(PathBuf, String)>,
    /// A concept's field read in a shape no label or note takes, so dropped,
    /// by file: `concept <id>: <field>`, each once.
    pub dropped: Vec<(PathBuf, String)>,
}

impl CollectionLoad {
    /// The collections, what was skipped or dropped printed as warnings.
    fn warned(self) -> Vec<SkosCollection> {
        for (file, reason) in &self.skipped {
            eprintln!(
                "Warning: Failed to parse collection {}: {}",
                file.display(),
                reason
            );
        }
        for (file, field) in &self.dropped {
            eprintln!(
                "Warning: {}: {}, in a shape no label or note takes, dropped",
                file.display(),
                field
            );
        }
        self.collections
    }
}

/// Load `files` (XML as SKOS, JSON as `SkosCollection`s), in order, keeping
/// each collection id's first.
fn load_collection_files(files: &[PathBuf], base_uri: &str) -> Result<CollectionLoad, LoaderError> {
    let mut load = CollectionLoad::default();
    let mut seen_ids: std::collections::HashSet<String> = std::collections::HashSet::new();

    for file in files {
        let content = fs::read_to_string(file)?;
        let ext = file.extension().and_then(|e| e.to_str());

        let parsed: Vec<SkosCollection> = match ext {
            Some("xml") => match parse_skos_to_collections(&content, base_uri) {
                Ok(p) => p,
                Err(e) => {
                    load.skipped.push((file.clone(), e));
                    continue;
                }
            },
            Some("json") => {
                // A single collection, or a list of them: serde's reason for
                // the form the file has.
                match serde_json::from_str::<SkosCollection>(&content) {
                    Ok(coll) => vec![coll],
                    Err(single) => match serde_json::from_str::<Vec<SkosCollection>>(&content) {
                        Ok(colls) => colls,
                        Err(list) => {
                            let reason = if content.trim_start().starts_with('[') {
                                list
                            } else {
                                single
                            };
                            load.skipped.push((
                                file.clone(),
                                format!("not a SkosCollection or a list of them: {reason}"),
                            ));
                            continue;
                        }
                    },
                }
            }
            _ => continue,
        };

        let mut dropped = std::collections::BTreeSet::new();
        for coll in &parsed {
            for concept in coll.concepts.values().chain(coll.all_concepts.values()) {
                dropped_fields(concept, &mut dropped);
            }
        }
        load.dropped
            .extend(dropped.into_iter().map(|field| (file.clone(), field)));

        for coll in parsed {
            if seen_ids.insert(coll.id.clone()) {
                load.collections.push(coll);
            }
        }
    }

    Ok(load)
}

/// `concept <id>: <field>` for each field a concept, or a concept under it,
/// dropped.
fn dropped_fields(
    concept: &crate::skos::SkosConcept,
    out: &mut std::collections::BTreeSet<String>,
) {
    for field in &concept.dropped {
        out.insert(format!("concept {}: {}", concept.id, field));
    }
    for child in concept.children.iter().flatten() {
        dropped_fields(child, out);
    }
}

/// Load RDFS XML files from a directory (non-recursive, `*.xml` only).
///
/// Returns the file contents as strings, suitable for passing to
/// `OntologyValidator::from_rdfs_xml`.
pub fn load_ontology_xml_from_dir(dir: &str) -> Result<Vec<String>, LoaderError> {
    let dir_path = Path::new(dir);
    if !dir_path.is_dir() {
        return Ok(Vec::new());
    }

    let mut files: Vec<PathBuf> = Vec::new();
    for entry in fs::read_dir(dir_path)? {
        let entry = entry?;
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) == Some("xml") {
            files.push(path);
        }
    }
    files.sort();

    let mut contents = Vec::new();
    for file in &files {
        contents.push(fs::read_to_string(file).map_err(|e| {
            LoaderError::IoError(std::io::Error::new(
                e.kind(),
                format!("Failed to read ontology file {}: {}", file.display(), e),
            ))
        })?);
    }
    Ok(contents)
}

/// The base URI [`import_prebuild`] takes when a binding's caller gives none:
/// a local Arches' default.
pub const DEFAULT_PREBUILD_BASE_URI: &str = "http://localhost:8000/";

/// Import a prebuild/pkg directory: register graphs in the global graph registry,
/// load SKOS collections into the global RDM cache, and load ontology validators.
///
/// This is the inverse of `export_prebuild`. It reads the directory structure and:
/// 1. Loads and registers all graphs from `graphs/resource_models/` and `graphs/branches/`
/// 2. Parses SKOS XML from `reference_data/collections/` and adds to the global RDM cache
/// 3. Optionally loads extra reference data from additional directories
/// 4. Loads ontology RDFS files from `ontologies/` (if present), optionally merged with extras
pub fn import_prebuild(
    path: &str,
    base_uri: &str,
    extra_reference_data_dirs: Option<&[&str]>,
    extra_ontology_dirs: Option<&[&str]>,
) -> Result<ImportPrebuildResult, LoaderError> {
    // Set the RDM namespace from base_uri for deterministic UUID generation
    crate::set_rdm_namespace(base_uri)
        .map_err(|e| LoaderError::Other(format!("Failed to set RDM namespace: {}", e)))?;

    let loader = PrebuildLoader::new(path)?;

    // 1. Load and register graphs
    let graphs = loader.load_all_graphs()?;
    let graph_ids: Vec<String> = graphs
        .into_iter()
        .map(|g| {
            let id = g.graphid.clone();
            crate::register_graph_owned(g).map_err(LoaderError::Other)?;
            Ok(id)
        })
        .collect::<Result<_, LoaderError>>()?;

    // 2. Load SKOS collections into global RDM cache
    let collections = loader.load_collections(base_uri)?;
    let mut collection_ids = crate::add_to_global_rdm_cache_from_skos(&collections);

    // 2b. Load extra reference data directories
    if let Some(dirs) = extra_reference_data_dirs {
        for dir in dirs {
            let extra_collections = load_collections_from_dir(dir, base_uri)?;
            let extra_ids = crate::add_to_global_rdm_cache_from_skos(&extra_collections);
            collection_ids.extend(extra_ids);
        }
    }

    // 3. Collect ontology XML contents from base pkg
    let ontology_dirs = loader.find_ontology_dirs()?;
    let mut all_xml_contents = Vec::new();
    let mut ontology_configs = Vec::new();
    for dir in &ontology_dirs {
        ontology_configs.push(loader.load_ontology_config(dir)?);
        all_xml_contents.extend(loader.collect_ontology_xml_contents(dir)?);
    }

    // 3b. Load extra ontology XML files
    if let Some(extra_dirs) = extra_ontology_dirs {
        for dir in extra_dirs {
            all_xml_contents.extend(load_ontology_xml_from_dir(dir)?);
        }
    }

    // 3c. Build single validator from combined ontology files
    let mut ontology_validators = Vec::new();
    if !all_xml_contents.is_empty() {
        let refs: Vec<&str> = all_xml_contents.iter().map(|s| s.as_str()).collect();
        let validator = OntologyValidator::from_rdfs_xml(&refs)
            .map_err(|e| LoaderError::GraphError(e.to_string()))?;
        ontology_validators.push(validator);
    }

    Ok(ImportPrebuildResult {
        graph_ids,
        collection_ids,
        collections,
        ontology_validators,
        ontology_configs,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::graph::StaticGraph;
    use std::path::PathBuf;

    #[test]
    fn test_loader_not_found() {
        let result = PrebuildLoader::new("/nonexistent/path");
        assert!(matches!(result, Err(LoaderError::NotFound(_))));
    }

    /// Collect `(offset, element_bytes)` from the streaming scanner over an
    /// in-memory wrapper file.
    fn scan(json: &str) -> Vec<(u64, String)> {
        let mut out = Vec::new();
        stream_business_data_resources(json.as_bytes(), |off, bytes| {
            out.push((off, String::from_utf8(bytes.to_vec()).unwrap()));
            Ok(())
        })
        .unwrap();
        out
    }

    #[test]
    fn stream_offsets_roundtrip_and_are_seekable() {
        // Three resources; the middle one carries nested arrays/objects (tiles),
        // an escaped quote AND structural chars inside a string value, and a
        // multi-byte UTF-8 char — none of which may break element boundaries.
        let json = r#"{ "business_data" : { "resources" : [
            {"resourceinstance":{"resourceinstanceid":"a","graph_id":"g","name":"A"}},
            {"resourceinstance":{"resourceinstanceid":"b","graph_id":"g","name":"say \"}]{,\" ø fada"},"tiles":[{"nodegroup_id":"ng","resourceinstance_id":"b","data":{"n":[1,2,{"k":"v"}]}}]},
            {"resourceinstance":{"resourceinstanceid":"c","graph_id":"g","name":"C"}}
        ] } }"#;

        let elems = scan(json);
        assert_eq!(elems.len(), 3, "exactly three elements");

        // Each recorded offset+len must slice out that exact element from the
        // ORIGINAL bytes (the seek-back invariant the second emit pass relies on).
        let bytes = json.as_bytes();
        let ids = ["a", "b", "c"];
        for ((off, elem), want_id) in elems.iter().zip(ids) {
            let sliced = &bytes[*off as usize..*off as usize + elem.len()];
            assert_eq!(sliced, elem.as_bytes(), "offset/len slices the element");
            let r = parse_business_data_resource_bytes(sliced).unwrap();
            assert_eq!(r.resourceinstance.resourceinstanceid, want_id);
        }

        // The tricky middle name survives intact through a real parse.
        let mid = parse_business_data_resource_bytes(elems[1].1.as_bytes()).unwrap();
        assert_eq!(mid.resourceinstance.name, r#"say "}]{," ø fada"#);
        assert!(mid.tiles.is_some());
    }

    #[test]
    fn stream_handles_empty_and_missing_array() {
        assert_eq!(
            scan(r#"{"business_data":{"resources":[]}}"#).len(),
            0,
            "empty array yields nothing"
        );
        assert_eq!(
            scan(r#"{"business_data":{}}"#).len(),
            0,
            "absent resources array yields nothing, not an error"
        );
    }

    #[test]
    fn stream_matches_whole_file_parse() {
        // The streaming element set must equal the ids the whole-file parser
        // produces, in the same order.
        let json = r#"{"business_data":{"resources":[
            {"resourceinstance":{"resourceinstanceid":"x1","graph_id":"g","name":"n1"}},
            {"resourceinstance":{"resourceinstanceid":"x2","graph_id":"g","name":"n2"}}
        ]}}"#;
        let whole = parse_business_data_bytes(json.as_bytes()).unwrap();
        let streamed: Vec<String> = scan(json)
            .iter()
            .map(|(_, e)| {
                parse_business_data_resource_bytes(e.as_bytes())
                    .unwrap()
                    .resourceinstance
                    .resourceinstanceid
            })
            .collect();
        let whole_ids: Vec<String> = whole
            .iter()
            .map(|r| r.resourceinstance.resourceinstanceid.clone())
            .collect();
        assert_eq!(streamed, whole_ids);
    }

    #[test]
    fn test_parse_coral_format_json() {
        // Test parsing JSON without the new Arches-HER 2.0+ fields
        let manifest_dir = env!("CARGO_MANIFEST_DIR");
        let test_path = PathBuf::from(manifest_dir)
            .parent()
            .unwrap()
            .parent()
            .unwrap()
            .join("tests/data/models/Person.json");

        let content = std::fs::read_to_string(&test_path).expect("Failed to read test JSON file");

        let data: serde_json::Value = serde_json::from_str(&content).expect("Failed to parse JSON");

        let graph_json = &data["graph"][0];

        // Verify the old format doesn't have the new fields
        assert!(
            graph_json.get("source_identifier_id").is_none()
                || graph_json["source_identifier_id"].is_null()
        );

        // Parse as StaticGraph - this should succeed with defaults for missing fields
        let graph: StaticGraph = serde_json::from_value(graph_json.clone())
            .expect("Failed to parse StaticGraph from Coral format");

        assert!(!graph.graphid.is_empty());
        assert!(graph.source_identifier_id.is_none()); // Defaults to None
        assert!(graph.is_active.is_none()); // Defaults to None
        assert!(!graph.nodes.is_empty());
    }

    #[test]
    fn test_parse_arches_her_format_json() {
        // Test parsing JSON with the new Arches-HER 2.0+ fields
        let json = r#"{
            "graphid": "test-graph-id",
            "name": {"en": "Test Graph"},
            "nodes": [],
            "edges": [],
            "nodegroups": [],
            "cards": [],
            "cards_x_nodes_x_widgets": [],
            "functions_x_graphs": [],
            "root": {
                "nodeid": "root-node-id",
                "name": "Root Node",
                "datatype": "semantic",
                "graph_id": "test-graph-id"
            },
            "source_identifier_id": "some-source-id",
            "is_active": true,
            "has_unpublished_changes": false,
            "is_copy_immutable": false
        }"#;

        let graph: StaticGraph =
            serde_json::from_str(json).expect("Failed to parse StaticGraph with Arches-HER fields");

        assert_eq!(graph.graphid, "test-graph-id");
        assert_eq!(
            graph.source_identifier_id,
            Some("some-source-id".to_string())
        );
        assert_eq!(graph.is_active, Some(true));
        assert_eq!(graph.has_unpublished_changes, Some(false));
    }
}
