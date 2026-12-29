//! Core RDM Cache for concept lookups
//!
//! This module provides a platform-agnostic cache for Reference Data Manager (RDM) collections,
//! enabling UUID -> label lookups for concept and concept-list datatypes.
//!
//! The WASM bindings (alizarin-wasm) wrap this with WasmRdmCache for JavaScript interop.

use serde::{Deserialize, Deserializer, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};

use crate::rdm_namespace::generate_value_uuid;

// =============================================================================
// RDM Value (label with its own ID)
// =============================================================================

/// A label value as the bindings return it from a value lookup: its id, text,
/// concept and language (the StaticValue view models read).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RdmValueInfo {
    pub id: String,
    pub value: String,
    pub concept_id: String,
    pub language: String,
}

impl From<&RdmValue> for RdmValueInfo {
    fn from(value: &RdmValue) -> Self {
        RdmValueInfo {
            id: value.id.clone(),
            value: value.value.clone(),
            concept_id: value.concept_id.clone(),
            language: value.language.clone(),
        }
    }
}

/// A label value with its own ID (for StaticValue compatibility)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RdmValue {
    /// Value ID (UUID) - unique identifier for this specific label
    pub id: String,
    /// The label text
    pub value: String,
    /// Back-reference to concept ID (not serialized, set during indexing)
    #[serde(skip)]
    pub concept_id: String,
    /// Language code (not serialized, set during indexing)
    #[serde(skip)]
    pub language: String,
}

impl RdmValue {
    /// Create a new RdmValue
    pub fn new(id: String, value: String) -> Self {
        Self {
            id,
            value,
            concept_id: String::new(),
            language: String::new(),
        }
    }

    /// Create a new RdmValue with back-references
    pub fn with_context(id: String, value: String, concept_id: String, language: String) -> Self {
        Self {
            id,
            value,
            concept_id,
            language,
        }
    }

    /// Generate a deterministic value ID from concept info
    /// Uses UUID5 with namespace "value" and path: "{concept_id}/prefLabel/{value}/{language}"
    ///
    /// Delegates to `rdm_namespace::generate_value_uuid` for the actual generation.
    pub fn generate_id(concept_id: &str, value: &str, language: &str) -> String {
        generate_value_uuid(concept_id, value, language).to_string()
    }
}

/// Intermediate type for deserializing pref_label that can be either:
/// - A simple string: "Label"
/// - A value object: { "id": "...", "value": "Label" }
#[derive(Debug, Clone, Deserialize)]
#[serde(untagged)]
enum PrefLabelEntry {
    Simple(String),
    WithId { id: String, value: String },
}

// =============================================================================
// RDM Concept
// =============================================================================

/// A concept from an RDM collection
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct RdmConcept {
    /// Concept ID (UUID)
    pub id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub uri: Option<String>,
    /// Preferred labels by language code (with value IDs)
    #[serde(
        default,
        alias = "prefLabel",
        alias = "prefLabels",
        deserialize_with = "deserialize_pref_labels"
    )]
    pub pref_label: BTreeMap<String, RdmValue>,
    /// Alternative labels by language code
    #[serde(
        default,
        rename = "altLabels",
        serialize_with = "crate::sorted_serde::sorted_map"
    )]
    pub alt_labels: HashMap<String, Vec<String>>,
    /// Hidden labels by language code (`skos:hiddenLabel`): found by, never
    /// displayed, and not indexed for label lookup, so never a way to write
    /// a value.
    #[serde(
        default,
        rename = "hiddenLabels",
        skip_serializing_if = "HashMap::is_empty",
        serialize_with = "crate::sorted_serde::sorted_map"
    )]
    pub hidden_labels: HashMap<String, Vec<String>>,
    /// Broader concepts (parent IDs)
    #[serde(default)]
    pub broader: Vec<String>,
    /// Narrower concepts (child IDs)
    #[serde(default)]
    pub narrower: Vec<String>,
    /// Each language's first scope note, as RDM JSON has always held them.
    #[serde(
        default,
        rename = "scopeNote",
        serialize_with = "crate::sorted_serde::sorted_map"
    )]
    pub scope_note: HashMap<String, String>,
    /// Every scope note by language (`skos:scopeNote`), in order: SKOS allows
    /// several in a language. A collection keeps it and `scope_note` in step
    /// (`add_concept` fills either from the other), and it's serialised only
    /// when a language has more than one, so RDM JSON with no more than one
    /// note per language reads and writes as it did.
    #[serde(
        default,
        rename = "scopeNotes",
        skip_serializing_if = "at_most_one_each",
        serialize_with = "crate::sorted_serde::sorted_map"
    )]
    pub scope_notes: HashMap<String, Vec<String>>,
    /// Definitions by language (`skos:definition`), in order: kept apart
    /// from scope notes, as SKOS keeps them. Absent when empty.
    #[serde(
        default,
        skip_serializing_if = "HashMap::is_empty",
        serialize_with = "crate::sorted_serde::sorted_map"
    )]
    pub definitions: HashMap<String, Vec<String>>,
    /// Explicit sort order from the source data. Respected on export when set;
    /// falls back to concept id so output is deterministic either way.
    #[serde(
        default,
        rename = "sortOrder",
        alias = "sort_order",
        skip_serializing_if = "Option::is_none"
    )]
    pub sort_order: Option<i32>,
}

/// Whether no language has more than one note, so `scopeNote` says it all.
fn at_most_one_each(notes: &HashMap<String, Vec<String>>) -> bool {
    notes.values().all(|notes| notes.len() <= 1)
}

/// Custom deserializer that handles both JSON formats for pref_label:
/// - Simple: { "en": "Label" }
/// - WithId: { "en": { "id": "...", "value": "Label" } }
fn deserialize_pref_labels<'de, D>(deserializer: D) -> Result<BTreeMap<String, RdmValue>, D::Error>
where
    D: Deserializer<'de>,
{
    let raw: HashMap<String, PrefLabelEntry> = HashMap::deserialize(deserializer)?;
    let mut result = BTreeMap::new();

    for (lang, entry) in raw {
        let value = match entry {
            PrefLabelEntry::Simple(text) => {
                // Generate a placeholder ID - will be replaced during indexing
                RdmValue::new("__pending__".to_string(), text)
            }
            PrefLabelEntry::WithId { id, value } => RdmValue::new(id, value),
        };
        result.insert(lang, value);
    }

    Ok(result)
}

impl RdmConcept {
    /// Get the preferred label for a language, with fallbacks
    pub fn get_label(&self, language: &str) -> Option<String> {
        self.pref_label
            .get(language)
            .or_else(|| self.pref_label.get("en"))
            .or_else(|| self.pref_label.values().next())
            .map(|v| v.value.clone())
    }

    /// Get the RdmValue for a language, with fallbacks
    pub fn get_value(&self, language: &str) -> Option<&RdmValue> {
        self.pref_label
            .get(language)
            .or_else(|| self.pref_label.get("en"))
            .or_else(|| self.pref_label.values().next())
    }
}

// =============================================================================
// RDM Collection
// =============================================================================

/// A collection of RDM concepts
#[derive(Debug, Clone, Default)]
pub struct RdmCollection {
    /// Collection ID
    pub id: String,
    /// Collection name (optional, for display). From a source with names by
    /// language, it's [`default_name`]'s pick of `pref_labels`.
    pub name: Option<String>,
    /// The collection's name in each language (`skos:prefLabel`), when its
    /// source gave them; empty otherwise, `name` then standing alone.
    pub pref_labels: BTreeMap<String, String>,
    /// Concepts indexed by their ID (BTreeMap so iteration/merge order is
    /// deterministic — HashMap's randomized order was making the SKOS export
    /// and last-writer-wins merge non-reproducible build-to-build).
    concepts: BTreeMap<String, RdmConcept>,
    /// Top-level concepts (no broader)
    top_concepts: Vec<String>,
    /// Index from VALUE ID to (concept_id, language) for fast lookup
    value_index: HashMap<String, (String, String)>,
    /// Index from a normalised (trimmed, lowercased) label to the concept ids
    /// carrying it, so `find_by_label` is O(1) rather than an O(concepts) scan.
    /// Both pref and alt labels are indexed; a label may map to several concepts.
    /// Built in `add_concept` alongside `value_index`.
    label_index: HashMap<String, Vec<String>>,
}

/// A collection as every binding gives and takes it: `{id, name, concepts}`,
/// the concepts as [`RdmConcept`] serialises them, in id order. Read back,
/// each concept is added as [`RdmCollection::add_concept`] adds it, so the
/// indexes are rebuilt (top concepts then come in id order).
#[derive(Serialize, Deserialize)]
struct RdmCollectionJson<C> {
    id: String,
    #[serde(default)]
    name: Option<String>,
    #[serde(
        default,
        rename = "prefLabels",
        skip_serializing_if = "BTreeMap::is_empty"
    )]
    pref_labels: BTreeMap<String, String>,
    #[serde(default = "Vec::new")]
    concepts: Vec<C>,
}

/// A collection's name from its names by language: English's, else the
/// first language's in code order (as a translatable string defaults).
pub fn default_name(pref_labels: &BTreeMap<String, String>) -> Option<String> {
    pref_labels
        .get("en")
        .or_else(|| pref_labels.values().next())
        .cloned()
}

impl Serialize for RdmCollection {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        RdmCollectionJson {
            id: self.id.clone(),
            name: self.name.clone(),
            pref_labels: self.pref_labels.clone(),
            concepts: self.concepts.values().collect(),
        }
        .serialize(serializer)
    }
}

impl<'de> Deserialize<'de> for RdmCollection {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let json = RdmCollectionJson::<RdmConcept>::deserialize(deserializer)?;
        let mut collection = RdmCollection::new(json.id);
        collection.name = json.name.or_else(|| default_name(&json.pref_labels));
        collection.pref_labels = json.pref_labels;
        for concept in json.concepts {
            collection.add_concept(concept);
        }
        Ok(collection)
    }
}

impl RdmCollection {
    pub fn new(id: String) -> Self {
        Self {
            id,
            name: None,
            pref_labels: BTreeMap::new(),
            concepts: BTreeMap::new(),
            top_concepts: vec![],
            value_index: HashMap::new(),
            label_index: HashMap::new(),
        }
    }

    /// Create a new collection with a name
    pub fn with_name(id: String, name: String) -> Self {
        Self {
            id,
            name: Some(name),
            pref_labels: BTreeMap::new(),
            concepts: BTreeMap::new(),
            top_concepts: vec![],
            value_index: HashMap::new(),
            label_index: HashMap::new(),
        }
    }

    /// Index a concept id under a normalised label, avoiding duplicate entries
    /// (a concept may repeat a label across languages).
    fn index_label(&mut self, label: &str, concept_id: &str) {
        let key = label.trim().to_lowercase();
        if key.is_empty() {
            return;
        }
        let ids = self.label_index.entry(key).or_default();
        if !ids.iter().any(|id| id == concept_id) {
            ids.push(concept_id.to_string());
        }
    }

    /// Rebuild the label index from scratch over the current concepts. Call after
    /// batch mutations that change labels outside `add_concept` — enrichment of
    /// bare concepts, or a merge that replaces a concept — where incremental
    /// updates would otherwise leave the index missing or stale entries.
    pub(crate) fn rebuild_label_index(&mut self) {
        self.label_index.clear();
        // Collect first: can't hold an immutable borrow of `concepts` while
        // `index_label` mutably borrows `self`.
        let entries: Vec<(String, String)> = self
            .concepts
            .iter()
            .flat_map(|(id, c)| {
                c.pref_label
                    .values()
                    .map(|v| v.value.clone())
                    .chain(c.alt_labels.values().flat_map(|a| a.iter().cloned()))
                    .map(move |label| (label, id.clone()))
            })
            .collect();
        for (label, id) in entries {
            self.index_label(&label, &id);
        }
    }

    /// Add a concept to the collection.
    ///
    /// Builds the value index from the concept's pref labels (generating a
    /// deterministic ID for any placeholder "__pending__" value) and the label
    /// index from its pref and alt labels.
    pub fn add_concept(&mut self, mut concept: RdmConcept) {
        let concept_id = concept.id.clone();

        // `scope_note` is each language's first of `scope_notes`: fill
        // whichever the concept came without (RDM JSON with one note per
        // language has no `scopeNotes`; a concept built with only
        // `scope_notes` has no `scopeNote`).
        for (lang, note) in &concept.scope_note {
            concept
                .scope_notes
                .entry(lang.clone())
                .or_insert_with(|| vec![note.clone()]);
        }
        for (lang, notes) in &concept.scope_notes {
            if let Some(first) = notes.first() {
                concept
                    .scope_note
                    .entry(lang.clone())
                    .or_insert_with(|| first.clone());
            }
        }

        // Process each label: set back-references and build value index
        for (lang, value) in concept.pref_label.iter_mut() {
            // Generate ID if it's a placeholder
            if value.id == "__pending__" {
                value.id = RdmValue::generate_id(&concept_id, &value.value, lang);
            }

            // Set back-references
            value.concept_id = concept_id.clone();
            value.language = lang.clone();

            // Add to value index
            self.value_index
                .insert(value.id.clone(), (concept_id.clone(), lang.clone()));
        }

        // Build the label index (pref + alt labels) so lookups don't scan.
        let pref_values: Vec<String> = concept
            .pref_label
            .values()
            .map(|v| v.value.clone())
            .collect();
        for label in pref_values {
            self.index_label(&label, &concept_id);
        }
        let alt_values: Vec<String> = concept
            .alt_labels
            .values()
            .flat_map(|alts| alts.iter().cloned())
            .collect();
        for label in alt_values {
            self.index_label(&label, &concept_id);
        }

        if concept.broader.is_empty() {
            self.top_concepts.push(concept_id.clone());
        }
        self.concepts.insert(concept_id, concept);
    }

    /// Get top-level concepts (no broader)
    pub fn get_top_concepts(&self) -> Vec<&RdmConcept> {
        self.top_concepts
            .iter()
            .filter_map(|id| self.concepts.get(id))
            .collect()
    }

    /// Get a concept by ID
    pub fn get_concept(&self, concept_id: &str) -> Option<&RdmConcept> {
        self.concepts.get(concept_id)
    }

    /// The collection in the simplified collection JSON format
    /// (`{id, prefLabels, concepts: {id: {id, prefLabels, source, sortOrder,
    /// children?}}}`), deterministically ordered: Python's
    /// `RustRdmCollection.to_simplified_json`.
    pub fn to_simplified_json(&self) -> serde_json::Value {
        let mut concepts_map = serde_json::Map::new();
        // Top-level concepts only, sorted by id for deterministic output.
        let mut top_concepts: Vec<_> = self.get_top_concepts();
        top_concepts.sort_by_key(|c| &c.id);
        for concept in top_concepts {
            concepts_map.insert(concept.id.clone(), self.concept_to_simplified_json(concept));
        }
        // Its names by language, else its one name under no language.
        let pref_labels: serde_json::Map<String, serde_json::Value> = if self.pref_labels.is_empty()
        {
            let name = self.name.clone().unwrap_or_else(|| self.id.clone());
            [(String::new(), serde_json::json!({ "value": name }))]
                .into_iter()
                .collect()
        } else {
            self.pref_labels
                .iter()
                .map(|(lang, name)| (lang.clone(), serde_json::json!({ "value": name })))
                .collect()
        };
        serde_json::json!({
            "id": self.id,
            "prefLabels": pref_labels,
            "concepts": concepts_map
        })
    }

    /// One concept, and its children recursively, for [`Self::to_simplified_json`].
    fn concept_to_simplified_json(&self, concept: &RdmConcept) -> serde_json::Value {
        let mut pref_labels = serde_json::Map::new();
        // Languages sorted for deterministic output.
        let mut sorted_labels: Vec<_> = concept.pref_label.iter().collect();
        sorted_labels.sort_by_key(|(lang, _)| *lang);
        for (lang, rdm_value) in sorted_labels {
            // The value's own id, or one generated if it has none yet.
            let value_id = if rdm_value.id.is_empty() || rdm_value.id == "__pending__" {
                crate::rdm_namespace::generate_value_uuid(&concept.id, &rdm_value.value, lang)
                    .to_string()
            } else {
                rdm_value.id.clone()
            };
            pref_labels.insert(
                lang.clone(),
                serde_json::json!({ "id": value_id, "value": rdm_value.value }),
            );
        }
        let mut concept_obj = serde_json::json!({
            "id": concept.id,
            "prefLabels": pref_labels,
            "source": serde_json::Value::Null,
            "sortOrder": serde_json::Value::Null
        });
        // Children sorted by id for deterministic output.
        let mut sorted_narrower: Vec<_> = concept.narrower.iter().collect();
        sorted_narrower.sort();
        let children: Vec<serde_json::Value> = sorted_narrower
            .iter()
            .filter_map(|child_id| self.get_concept(child_id))
            .map(|child| self.concept_to_simplified_json(child))
            .collect();
        if !children.is_empty() {
            concept_obj["children"] = serde_json::Value::Array(children);
        }
        concept_obj
    }

    /// Get a mutable concept by ID
    pub fn get_concept_mut(&mut self, concept_id: &str) -> Option<&mut RdmConcept> {
        self.concepts.get_mut(concept_id)
    }

    /// Relabel a concept in place: each language given gets its text and
    /// keeps its value id (as Arches edits a value); a language the concept
    /// had no label in gets a new value, its id derived as [`Self::add_concept`]
    /// derives one. Its other labels stay.
    pub fn relabel_concept(
        &mut self,
        concept_id: &str,
        labels: &BTreeMap<String, String>,
    ) -> Result<(), String> {
        let concept = self
            .concepts
            .get_mut(concept_id)
            .ok_or_else(|| format!("Concept '{concept_id}' not found in collection"))?;
        for (language, text) in labels {
            let text = text.trim().to_string();
            match concept.pref_label.get_mut(language) {
                Some(value) => value.value = text,
                None => {
                    let id = RdmValue::generate_id(concept_id, &text, language);
                    self.value_index
                        .insert(id.clone(), (concept_id.to_string(), language.clone()));
                    concept.pref_label.insert(
                        language.clone(),
                        RdmValue::with_context(id, text, concept_id.to_string(), language.clone()),
                    );
                }
            }
        }
        self.rebuild_label_index();
        Ok(())
    }

    /// A concept and every concept below it
    fn concept_and_below(&self, concept_id: &str) -> HashSet<String> {
        let mut found = HashSet::new();
        let mut next = vec![concept_id.to_string()];
        while let Some(id) = next.pop() {
            if found.insert(id.clone()) {
                if let Some(concept) = self.concepts.get(&id) {
                    next.extend(concept.narrower.iter().cloned());
                }
            }
        }
        found
    }

    /// Move a concept under `broader` (here, and not the concept or one below
    /// it), or to the top with none: its only broader concept from then on.
    pub fn move_concept(&mut self, concept_id: &str, broader: Option<&str>) -> Result<(), String> {
        if !self.concepts.contains_key(concept_id) {
            return Err(format!("Concept '{concept_id}' not found in collection"));
        }
        if let Some(parent) = broader {
            if !self.concepts.contains_key(parent) {
                return Err(format!("Concept '{parent}' not found in collection"));
            }
            if self.concept_and_below(concept_id).contains(parent) {
                return Err(format!(
                    "Concept '{concept_id}' can't move under '{parent}', which is it or below it"
                ));
            }
        }
        let old = self
            .concepts
            .get_mut(concept_id)
            .map(|c| std::mem::take(&mut c.broader))
            .unwrap_or_default();
        for parent in &old {
            if let Some(parent) = self.concepts.get_mut(parent) {
                parent.narrower.retain(|c| c != concept_id);
            }
        }
        self.top_concepts.retain(|c| c != concept_id);
        match broader {
            Some(parent) => {
                if let Some(parent) = self.concepts.get_mut(parent) {
                    parent.narrower.push(concept_id.to_string());
                }
                if let Some(concept) = self.concepts.get_mut(concept_id) {
                    concept.broader = vec![parent.to_string()];
                }
            }
            None => self.top_concepts.push(concept_id.to_string()),
        }
        Ok(())
    }

    /// Remove a concept with no narrower concepts, unlinking it from its
    /// broader ones: the concept removed.
    pub fn remove_concept(&mut self, concept_id: &str) -> Result<RdmConcept, String> {
        match self.concepts.get(concept_id) {
            None => return Err(format!("Concept '{concept_id}' not found in collection")),
            Some(concept) if !concept.narrower.is_empty() => {
                return Err(format!(
                    "Concept '{concept_id}' has narrower concepts: move or delete them first"
                ))
            }
            Some(_) => {}
        }
        let concept = self
            .concepts
            .remove(concept_id)
            .ok_or_else(|| format!("Concept '{concept_id}' not found in collection"))?;
        for parent in &concept.broader {
            if let Some(parent) = self.concepts.get_mut(parent) {
                parent.narrower.retain(|c| c != concept_id);
            }
        }
        self.top_concepts.retain(|c| c != concept_id);
        for value in concept.pref_label.values() {
            self.value_index.remove(&value.id);
        }
        self.rebuild_label_index();
        Ok(concept)
    }

    /// Get the label for a concept in this collection
    pub fn get_label(&self, concept_id: &str, language: &str) -> Option<String> {
        self.get_concept(concept_id)
            .and_then(|c| c.get_label(language))
    }

    /// Parse collection from JSON array of concepts
    pub fn from_concepts_json(id: String, json: &str) -> Result<Self, String> {
        let concepts: Vec<RdmConcept> = serde_json::from_str(json)
            .map_err(|e| format!("Failed to parse concepts JSON: {}", e))?;

        let mut collection = Self::new(id);
        for concept in concepts {
            collection.add_concept(concept);
        }
        Ok(collection)
    }

    /// Get the number of concepts in this collection
    pub fn len(&self) -> usize {
        self.concepts.len()
    }

    /// Check if the collection is empty
    pub fn is_empty(&self) -> bool {
        self.concepts.is_empty()
    }

    /// Check if a concept exists in the collection
    pub fn has_concept(&self, concept_id: &str) -> bool {
        self.concepts.contains_key(concept_id)
    }

    /// Get all concept IDs
    pub fn get_concept_ids(&self) -> Vec<&String> {
        self.concepts.keys().collect()
    }

    /// Get the first parent ID for a concept (from broader field)
    ///
    /// Returns None if the concept doesn't exist or has no parent (top-level concept).
    /// SKOS concepts can have multiple parents; this returns only the first one.
    pub fn get_parent_id(&self, concept_id: &str) -> Option<String> {
        self.get_concept(concept_id)
            .and_then(|c| c.broader.first().cloned())
    }

    // =========================================================================
    // Value ID Lookups (for StaticValue compatibility)
    // =========================================================================

    /// Look up a value by its VALUE ID
    ///
    /// This is the primary lookup method used by ViewModels.
    /// Returns None if the value ID is not found in this collection.
    pub fn get_value_by_id(&self, value_id: &str) -> Option<&RdmValue> {
        self.value_index
            .get(value_id)
            .and_then(|(concept_id, lang)| {
                self.concepts
                    .get(concept_id)
                    .and_then(|c| c.pref_label.get(lang))
            })
    }

    /// Get concept ID from value ID
    ///
    /// Returns the concept ID that contains the given value ID.
    pub fn get_concept_id_for_value(&self, value_id: &str) -> Option<&str> {
        self.value_index
            .get(value_id)
            .map(|(concept_id, _)| concept_id.as_str())
    }

    /// Check if a value ID exists in this collection
    pub fn has_value(&self, value_id: &str) -> bool {
        self.value_index.contains_key(value_id)
    }

    /// Get all value IDs in this collection
    pub fn get_value_ids(&self) -> Vec<&String> {
        self.value_index.keys().collect()
    }

    // =========================================================================
    // Label-based Lookups
    // =========================================================================

    /// Find a concept by exact label match (case-insensitive)
    ///
    /// Searches pref_label and alt_labels across all languages.
    /// Returns the first match if found. When multiple concepts share the same
    /// label (common in hierarchical collections like administrative areas),
    /// a deterministic result is returned by selecting the concept with the
    /// lexicographically smallest ID.
    pub fn find_by_label(&self, label: &str) -> Option<&RdmConcept> {
        let key = label.trim().to_lowercase();
        // O(1) index hit; among concepts sharing a label, the lexicographically
        // smallest id wins (same determinism as the old scan-then-sort).
        self.label_index
            .get(&key)?
            .iter()
            .filter(|id| self.concepts.contains_key(*id))
            .min()
            .and_then(|id| self.concepts.get(id))
    }

    /// Find all concepts by exact label match (case-insensitive)
    pub fn find_all_by_label(&self, label: &str) -> Vec<&RdmConcept> {
        let key = label.trim().to_lowercase();
        let Some(ids) = self.label_index.get(&key) else {
            return Vec::new();
        };
        let mut ids: Vec<&String> = ids.iter().collect();
        ids.sort(); // deterministic order
        ids.into_iter()
            .filter_map(|id| self.concepts.get(id))
            .collect()
    }

    /// Search concepts by label prefix (case-insensitive)
    pub fn search(&self, query: &str, language: Option<&str>) -> Vec<&RdmConcept> {
        let lang = language.unwrap_or("en");
        let query_lower = query.to_lowercase();

        self.concepts
            .values()
            .filter(|c| {
                // Check pref_label
                if let Some(label) = c.pref_label.get(lang) {
                    if label.value.to_lowercase().starts_with(&query_lower) {
                        return true;
                    }
                }
                // Check alt_labels
                if let Some(alts) = c.alt_labels.get(lang) {
                    if alts
                        .iter()
                        .any(|l| l.to_lowercase().starts_with(&query_lower))
                    {
                        return true;
                    }
                }
                false
            })
            .collect()
    }
}

// =============================================================================
// RDM Cache
// =============================================================================

/// Cache for RDM collections, enabling concept UUID -> label lookups
#[derive(Debug, Clone, Default)]
pub struct RdmCache {
    collections: BTreeMap<String, RdmCollection>,
}

impl RdmCache {
    /// Create a new empty cache
    pub fn new() -> Self {
        Self {
            collections: BTreeMap::new(),
        }
    }

    /// Add a collection from JSON
    ///
    /// @param collection_id - The collection identifier
    /// @param concepts_json - JSON array of concepts with {id, prefLabel: {lang: label}}
    pub fn add_collection_from_json(
        &mut self,
        collection_id: &str,
        concepts_json: &str,
    ) -> Result<(), String> {
        let collection =
            RdmCollection::from_concepts_json(collection_id.to_string(), concepts_json)?;

        self.collections
            .insert(collection_id.to_string(), collection);
        Ok(())
    }

    /// Add a collection, merging with any existing collection that has the same ID.
    ///
    /// When merging:
    /// - New concepts with labels always win over existing bare stubs (no labels).
    /// - Existing concepts with labels are kept if the incoming concept is bare.
    /// - If both have labels, the incoming concept wins (last-writer-wins).
    /// - New concepts that don't exist yet are always added.
    pub fn add_collection(&mut self, collection: RdmCollection) {
        if let Some(existing) = self.collections.get_mut(&collection.id) {
            // Merge: iterate over incoming concepts
            for (concept_id, incoming_concept) in collection.concepts {
                let incoming_has_labels = !incoming_concept.pref_label.is_empty();
                let should_insert = match existing.concepts.get(&concept_id) {
                    None => true, // New concept — always add
                    Some(existing_concept) => {
                        let existing_has_labels = !existing_concept.pref_label.is_empty();
                        // Replace if incoming has labels, or if existing is also bare
                        incoming_has_labels || !existing_has_labels
                    }
                };
                if should_insert {
                    existing.add_concept(incoming_concept);
                }
            }
            // A merge can replace a concept, leaving stale label entries behind;
            // rebuild the index so it exactly reflects the merged concepts.
            existing.rebuild_label_index();
            // Merge top_concepts (deduplicated by add_concept)
            // Update name if incoming has one, with its names by language
            if collection.name.is_some() {
                existing.name = collection.name;
                existing.pref_labels = collection.pref_labels;
            }
        } else {
            self.collections.insert(collection.id.clone(), collection);
        }
    }

    /// Check if a collection is loaded
    pub fn has_collection(&self, collection_id: &str) -> bool {
        self.collections.contains_key(collection_id)
    }

    /// Get all loaded collection IDs
    pub fn get_collection_ids(&self) -> Vec<String> {
        self.collections.keys().cloned().collect()
    }

    /// Look up the label for a concept
    ///
    /// @param collection_id - The collection to search in
    /// @param concept_id - The concept UUID
    /// @param language - The language code (e.g., "en")
    /// @returns The label string, or None if not found
    pub fn lookup_label(
        &self,
        collection_id: &str,
        concept_id: &str,
        language: &str,
    ) -> Option<String> {
        self.collections
            .get(collection_id)
            .and_then(|c| c.get_label(concept_id, language))
    }

    /// Look up full concept info
    pub fn lookup_concept(&self, collection_id: &str, concept_id: &str) -> Option<&RdmConcept> {
        self.collections
            .get(collection_id)
            .and_then(|c| c.get_concept(concept_id))
    }

    /// Get the first parent ID for a concept
    ///
    /// Returns None if the collection doesn't exist, concept doesn't exist,
    /// or concept has no parent (top-level concept).
    pub fn get_parent_id(&self, collection_id: &str, concept_id: &str) -> Option<String> {
        self.collections
            .get(collection_id)
            .and_then(|c| c.get_parent_id(concept_id))
    }

    // =========================================================================
    // Value ID Lookups (for StaticValue compatibility)
    // =========================================================================

    /// Look up a value by its VALUE ID
    ///
    /// This is the primary lookup method used by ViewModels.
    /// Returns None if the collection or value ID is not found.
    pub fn lookup_value(&self, collection_id: &str, value_id: &str) -> Option<&RdmValue> {
        self.collections
            .get(collection_id)
            .and_then(|c| c.get_value_by_id(value_id))
    }

    /// [`Self::lookup_value`] as every binding's `lookupValue` / `lookup_value`
    /// returns it.
    pub fn lookup_value_info(&self, collection_id: &str, value_id: &str) -> Option<RdmValueInfo> {
        self.lookup_value(collection_id, value_id)
            .map(RdmValueInfo::from)
    }

    /// Get concept ID from value ID
    ///
    /// Returns the concept ID that contains the given value ID.
    pub fn get_concept_id_for_value(&self, collection_id: &str, value_id: &str) -> Option<&str> {
        self.collections
            .get(collection_id)
            .and_then(|c| c.get_concept_id_for_value(value_id))
    }

    /// Validate that a value exists in a collection
    pub fn validate_value(&self, collection_id: &str, value_id: &str) -> bool {
        self.collections
            .get(collection_id)
            .map(|c| c.has_value(value_id))
            .unwrap_or(false)
    }

    /// Get a collection by ID
    pub fn get_collection(&self, collection_id: &str) -> Option<&RdmCollection> {
        self.collections.get(collection_id)
    }

    /// Get a mutable reference to a collection by ID
    pub fn get_collection_mut(&mut self, collection_id: &str) -> Option<&mut RdmCollection> {
        self.collections.get_mut(collection_id)
    }

    /// Clear all cached collections
    pub fn clear(&mut self) {
        self.collections.clear();
    }

    /// Remove a specific collection from the cache
    pub fn remove_collection(&mut self, collection_id: &str) -> bool {
        self.collections.remove(collection_id).is_some()
    }

    // (compose helpers `unwrap_json_label` / `source_display_name` are defined
    // as free functions below this impl.)

    /// Compose one or more source collections into a target collection, then
    /// remove the source collections from the cache.
    ///
    /// This models a controlled-list composition: distinct source lists (e.g. a
    /// Historic England base thesaurus and a separately-authored NIHED
    /// extension) are folded into a single target list, and the antecedent
    /// sources are dropped so they do not export as separate/competing
    /// controlled lists. Because each concept then lives in exactly one
    /// collection, the SKOS export emits it once (with a single `inScheme`) and
    /// the arches_controlled_lists importer assigns it to exactly one List.
    ///
    /// - If `target_id` does not exist it is created (optionally named).
    /// - Each source's concepts are merged into the target using the same
    ///   additive semantics as [`add_collection`] (labeled concepts win over
    ///   bare stubs).
    /// - A source equal to `target_id` is left in place (the target may be one
    ///   of its own antecedents); all other sources are removed.
    ///
    /// Returns the number of source collections removed.
    pub fn compose_collections(
        &mut self,
        target_id: &str,
        target_name: Option<String>,
        source_ids: &[String],
    ) -> usize {
        // If no explicit name was given, derive one by joining the source
        // collections' display names (in order) with " + " — e.g. a base
        // thesaurus and a NIHED extension compose to
        // "Evidence + NIHED Evidence Extension".
        let resolved_name = target_name.or_else(|| {
            let names: Vec<String> = source_ids
                .iter()
                .filter_map(|sid| self.collections.get(sid))
                .filter_map(source_display_name)
                .collect();
            if names.is_empty() {
                None
            } else {
                Some(names.join(" + "))
            }
        });

        // Ensure the target exists (create empty if absent), applying the name.
        match self.collections.get_mut(target_id) {
            Some(existing) => {
                // The composed name is one string: names it had by
                // language would contradict it.
                if resolved_name.is_some() {
                    existing.name = resolved_name.clone();
                    existing.pref_labels.clear();
                }
            }
            None => {
                let mut created = RdmCollection::new(target_id.to_string());
                created.name = resolved_name.clone();
                self.collections.insert(target_id.to_string(), created);
            }
        }

        let mut removed = 0;
        for sid in source_ids {
            if sid == target_id {
                continue; // target is one of its own antecedents; keep it
            }
            // Fold the source's concepts into the target by relabelling a clone
            // to the target id and reusing add_collection's merge. Clearing the
            // name avoids overwriting the target's name with the source's.
            if let Some(src) = self.collections.get(sid).cloned() {
                let mut relabeled = src;
                relabeled.id = target_id.to_string();
                relabeled.name = None;
                relabeled.pref_labels.clear();
                self.add_collection(relabeled);
            }
            if self.remove_collection(sid) {
                removed += 1;
            }
        }
        removed
    }

    /// Apply controlled-list compositions declared in a CSV to the cache.
    ///
    /// This is the CSV-driven form of [`compose_collections`], so compositions
    /// can live in a reference-data mutation CSV alongside the graph mutations
    /// rather than in imperative code.
    ///
    /// Header columns (order-independent; unknown columns are ignored, so a
    /// `repoint` column for downstream node re-pointing may travel with it):
    /// - `target` (required): id of the composed list;
    /// - `sources` (required): `;`-separated source list ids to fold in;
    /// - `name` (optional): display name; if blank it is auto-derived (see
    ///   [`compose_collections`]).
    ///
    /// Returns the composed `target` id of each row processed. Rows with an
    /// empty `target` are skipped.
    pub fn apply_composition_csv(&mut self, csv_text: &str) -> Result<Vec<String>, String> {
        let mut reader = csv::Reader::from_reader(csv_text.as_bytes());
        let headers = reader
            .headers()
            .map_err(|e| format!("composition CSV: {}", e))?
            .clone();
        let col = |name: &str| headers.iter().position(|h| h.trim() == name);
        let target_i =
            col("target").ok_or_else(|| "composition CSV missing 'target' column".to_string())?;
        let sources_i =
            col("sources").ok_or_else(|| "composition CSV missing 'sources' column".to_string())?;
        let name_i = col("name");

        let mut composed = Vec::new();
        for record in reader.records() {
            let record = record.map_err(|e| format!("composition CSV: {}", e))?;
            let target = record.get(target_i).unwrap_or("").trim();
            if target.is_empty() {
                continue;
            }
            let sources: Vec<String> = record
                .get(sources_i)
                .unwrap_or("")
                .split(';')
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .collect();
            let name = name_i
                .and_then(|i| record.get(i))
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_string);
            self.compose_collections(target, name, &sources);
            composed.push(target.to_string());
        }
        Ok(composed)
    }

    /// Get the number of cached collections
    pub fn len(&self) -> usize {
        self.collections.len()
    }

    /// Check if the cache is empty
    pub fn is_empty(&self) -> bool {
        self.collections.is_empty()
    }

    /// Validate that a concept exists in a collection
    pub fn validate_concept(&self, collection_id: &str, concept_id: &str) -> bool {
        self.collections
            .get(collection_id)
            .map(|c| c.has_concept(concept_id))
            .unwrap_or(false)
    }

    /// Look up a concept by label in a specific collection.
    ///
    /// Delegates to [`RdmCollection::find_by_label`]: case-insensitive, matching
    /// pref and alt labels. When several concepts share the label the one with
    /// the lexicographically smallest id is returned; None only when nothing matches.
    pub fn lookup_by_label(&self, collection_id: &str, label: &str) -> Option<&RdmConcept> {
        self.collections
            .get(collection_id)
            .and_then(|c| c.find_by_label(label))
    }

    /// Look up a concept by label, returning all matches
    pub fn lookup_all_by_label(&self, collection_id: &str, label: &str) -> Vec<&RdmConcept> {
        self.collections
            .get(collection_id)
            .map(|c| c.find_all_by_label(label))
            .unwrap_or_default()
    }

    /// Search across all collections (for autocomplete)
    pub fn search_all(&self, query: &str, language: Option<&str>) -> Vec<(&str, &RdmConcept)> {
        self.collections
            .iter()
            .flat_map(|(coll_id, collection)| {
                collection
                    .search(query, language)
                    .into_iter()
                    .map(move |c| (coll_id.as_str(), c))
            })
            .collect()
    }
}

// =============================================================================
// SKOS → RDM Conversion
// =============================================================================

use crate::skos::{SkosCollection, SkosConcept, SkosNodeType, SkosValue};

impl RdmCache {
    /// Convert a `SkosCollection` to an `RdmCollection` and add it to the cache.
    ///
    /// Returns the collection ID.
    pub fn add_from_skos_collection(&mut self, skos: &SkosCollection) -> String {
        let rdm = skos_to_rdm_collection(skos);
        let id = rdm.id.clone();
        self.add_collection(rdm);
        id
    }

    /// Add multiple SKOS collections to the cache.
    ///
    /// After adding, enriches any existing collections that have bare concept stubs
    /// (concepts with no labels) if the newly-added data provides labels for those
    /// concept IDs. This handles the common Arches pattern where collections.xml and
    /// concepts.xml are separate files.
    ///
    /// Returns the list of collection IDs added.
    pub fn add_from_skos_collections(&mut self, collections: &[SkosCollection]) -> Vec<String> {
        let added_ids: Vec<String> = collections
            .iter()
            .map(|skos| self.add_from_skos_collection(skos))
            .collect();

        // Cross-collection enrichment: if any existing collection has bare concepts
        // (no labels), and a newly-added collection has the same concept ID with labels,
        // copy the labels across.
        self.enrich_bare_concepts(&added_ids);

        // Enrichment sets concept labels via get_concept_mut, bypassing the
        // incremental label index; rebuild so enriched labels are findable.
        for coll in self.collections.values_mut() {
            coll.rebuild_label_index();
        }

        added_ids
    }

    /// Enrich bare concepts across all collections.
    ///
    /// A "bare concept" is one that exists in a collection (as a member reference)
    /// but has no pref_labels — typically because it was loaded from a collections.xml
    /// that only declared member URIs without inline concept definitions.
    ///
    /// This checks bidirectionally: newly-added collections can enrich existing ones,
    /// and existing collections can enrich newly-added ones.
    fn enrich_bare_concepts(&mut self, newly_added_ids: &[String]) {
        // Build a global lookup of concept_id -> labels from ALL collections
        let mut concept_labels: HashMap<String, BTreeMap<String, RdmValue>> = HashMap::new();

        for coll in self.collections.values() {
            for (concept_id, concept) in &coll.concepts {
                if !concept.pref_label.is_empty() {
                    concept_labels
                        .entry(concept_id.clone())
                        .or_insert_with(|| concept.pref_label.clone());
                }
            }
        }

        if concept_labels.is_empty() {
            return;
        }

        // Find and enrich bare concepts in all collections that were involved
        // (either newly added or existing ones that reference newly-added concepts)
        let all_collection_ids: Vec<String> = self.collections.keys().cloned().collect();
        for coll_id in &all_collection_ids {
            let needs_enrichment: Vec<String> = {
                if let Some(coll) = self.collections.get(coll_id) {
                    coll.concepts
                        .iter()
                        .filter(|(_, concept)| concept.pref_label.is_empty())
                        .filter(|(id, _)| concept_labels.contains_key(*id))
                        .map(|(id, _)| id.clone())
                        .collect()
                } else {
                    vec![]
                }
            };

            if needs_enrichment.is_empty() {
                continue;
            }

            // Only enrich if this collection is newly added OR if it references
            // concepts from a newly-added collection
            let dominated_by_new = newly_added_ids.contains(coll_id)
                || needs_enrichment
                    .iter()
                    .any(|cid| self.concept_in_collections(cid, newly_added_ids));

            if !dominated_by_new {
                continue;
            }

            if let Some(coll) = self.collections.get_mut(coll_id) {
                for concept_id in needs_enrichment {
                    if let Some(labels) = concept_labels.get(&concept_id) {
                        // Build value index entries first
                        let mut new_index_entries: Vec<(String, String, String)> = Vec::new();
                        let mut enriched_labels = labels.clone();
                        for (lang, value) in enriched_labels.iter_mut() {
                            value.concept_id = concept_id.clone();
                            value.language = lang.clone();
                            new_index_entries.push((
                                value.id.clone(),
                                concept_id.clone(),
                                lang.clone(),
                            ));
                        }

                        // Apply to concept
                        if let Some(concept) = coll.get_concept_mut(&concept_id) {
                            concept.pref_label = enriched_labels;
                        }

                        // Update value index
                        for (value_id, cid, lang) in new_index_entries {
                            coll.value_index.insert(value_id, (cid, lang));
                        }
                    }
                }
            }
        }
    }

    /// Check if a concept ID exists (with labels) in any of the specified collections.
    fn concept_in_collections(&self, concept_id: &str, collection_ids: &[String]) -> bool {
        collection_ids.iter().any(|coll_id| {
            self.collections
                .get(coll_id)
                .and_then(|c| c.get_concept(concept_id))
                .map(|concept| !concept.pref_label.is_empty())
                .unwrap_or(false)
        })
    }
}

/// Unwrap an Arches-style JSON label literal to its plain value.
///
/// Collection names may be stored as `{"id": "...", "value": "Label"}` or a
/// language map `{"en": {"value": "Label"}}` (depending on the loader path).
/// Returns the plain `value`, or the input unchanged if it is not such a literal.
fn unwrap_json_label(raw: &str) -> String {
    if let Ok(v) = serde_json::from_str::<serde_json::Value>(raw) {
        if let Some(val) = v.get("value").and_then(|x| x.as_str()) {
            return val.to_string();
        }
        if let Some(obj) = v.as_object() {
            for sub in obj.values() {
                if let Some(val) = sub.get("value").and_then(|x| x.as_str()) {
                    return val.to_string();
                }
            }
        }
    }
    raw.to_string()
}

/// Best-effort display name for a collection, used when composing list names.
///
/// Prefers the collection's own name (JSON-unwrapped); if that is missing or a
/// placeholder (equal to the collection id), falls back to the label of the
/// first top concept — e.g. the FISH Evidence list carries a placeholder name
/// but its top concept is "Evidence".
fn source_display_name(collection: &RdmCollection) -> Option<String> {
    if let Some(name) = &collection.name {
        let clean = unwrap_json_label(name);
        if !clean.is_empty() && clean != collection.id {
            return Some(clean);
        }
    }
    collection
        .top_concepts
        .first()
        .and_then(|cid| collection.concepts.get(cid))
        .and_then(|c| c.get_label("en"))
}

/// A SKOS concept's labels by language, as the cache keeps them: their text.
fn label_strings(labels: &HashMap<String, Vec<SkosValue>>) -> HashMap<String, Vec<String>> {
    labels
        .iter()
        .map(|(lang, values)| {
            (
                lang.clone(),
                values.iter().map(|v| v.value.clone()).collect(),
            )
        })
        .collect()
}

/// Convert a `SkosCollection` (parsed from SKOS XML or JSON) to an `RdmCollection`
/// suitable for label lookups.
///
/// Walks the hierarchical `concepts` tree recursively, setting broader/narrower
/// relationships. Falls back to `all_concepts` for flat structures.
pub fn skos_to_rdm_collection(skos: &SkosCollection) -> RdmCollection {
    let pref_labels: BTreeMap<String, String> = skos
        .pref_labels
        .iter()
        .map(|(lang, v)| (lang.clone(), v.value.clone()))
        .collect();
    let mut rdm = RdmCollection::with_name(
        skos.id.clone(),
        default_name(&pref_labels).unwrap_or_else(|| skos.id.clone()),
    );
    rdm.pref_labels = pref_labels;

    fn add_concept_recursive(
        rdm: &mut RdmCollection,
        skos_concept: &SkosConcept,
        parent_id: Option<&str>,
    ) {
        let mut pref_label: BTreeMap<String, RdmValue> = BTreeMap::new();
        for (lang, skos_value) in &skos_concept.pref_labels {
            pref_label.insert(
                lang.clone(),
                RdmValue::new(skos_value.id.clone(), skos_value.value.clone()),
            );
        }

        let narrower: Vec<String> = skos_concept
            .children
            .as_ref()
            .map(|children| children.iter().map(|c| c.id.clone()).collect())
            .unwrap_or_default();

        let broader = parent_id.map(|p| vec![p.to_string()]).unwrap_or_default();

        let rdm_concept = RdmConcept {
            id: skos_concept.id.clone(),
            // Carry the concept's own URI (SKOS rdf:about) through so reference
            // values can use it verbatim instead of synthesizing one.
            uri: skos_concept.uri.clone(),
            pref_label,
            // The cache keeps label and note strings; `scope_note` (each
            // language's first) is filled from `scope_notes` as it's added.
            alt_labels: label_strings(&skos_concept.alt_labels),
            hidden_labels: label_strings(&skos_concept.hidden_labels),
            broader,
            narrower,
            scope_note: HashMap::new(),
            scope_notes: label_strings(&skos_concept.scope_notes),
            definitions: label_strings(&skos_concept.definitions),
            // Carry through any explicit sort order from the SKOS input.
            sort_order: skos_concept.sort_order,
        };

        rdm.add_concept(rdm_concept);

        if let Some(ref children) = skos_concept.children {
            for child in children {
                add_concept_recursive(rdm, child, Some(&skos_concept.id));
            }
        }
    }

    for skos_concept in skos.concepts.values() {
        add_concept_recursive(&mut rdm, skos_concept, None);
    }

    // Fallback for flat structures (all_concepts without hierarchy)
    if rdm.is_empty() && !skos.all_concepts.is_empty() {
        for skos_concept in skos.all_concepts.values() {
            if !rdm.has_concept(&skos_concept.id) {
                add_concept_recursive(&mut rdm, skos_concept, None);
            }
        }
    }

    rdm
}

/// Convert an `RdmCollection` to a `SkosCollection` for SKOS XML serialization.
///
/// This is the inverse of `skos_to_rdm_collection`. The `node_type` parameter
/// determines whether the output uses `skos:ConceptScheme` (with narrower/broader)
/// or `skos:Collection` (with member relations, Arches-compatible).
pub fn rdm_to_skos_collection(rdm: &RdmCollection, node_type: &str) -> SkosCollection {
    rdm_to_skos_collection_excluding(rdm, node_type, &HashSet::new())
}

/// Convert an [`RdmCollection`] to a [`SkosCollection`], excluding any concept
/// IDs in `exclude_ids`. This is used during export to avoid emitting the same
/// concept in multiple XML files (which causes duplicate-key errors in the
/// `arches_controlled_lists` importer).
pub fn rdm_to_skos_collection_excluding(
    rdm: &RdmCollection,
    node_type: &str,
    already_emitted: &HashSet<String>,
) -> SkosCollection {
    // Build collection pref_labels
    let mut collection_pref_labels = HashMap::new();
    for (lang, name) in &rdm.pref_labels {
        collection_pref_labels.insert(
            lang.clone(),
            SkosValue {
                id: generate_value_uuid(&rdm.id, name, lang).to_string(),
                value: name.clone(),
            },
        );
    }
    // A collection with one name only: it in English, as before.
    if let Some(name) = rdm.name.as_ref().filter(|_| rdm.pref_labels.is_empty()) {
        collection_pref_labels.insert(
            "en".to_string(),
            SkosValue {
                id: generate_value_uuid(&rdm.id, name, "en").to_string(),
                value: name.clone(),
            },
        );
    }

    // Convert all concepts (flat list first). A concept whose canonical id was
    // already emitted by an earlier-exported list is CLONED here — emitted with a
    // distinct, deterministic per-(list, concept) `rdf:about` — rather than
    // dropped. CLM pins each ListItem to one List, so a concept genuinely shared
    // by two lists (e.g. "Antrim" in both County and Administrative Area) must
    // become two ListItems.
    //
    // Why the clone id goes on `rdf:about` but NOT on identity: the CLM importer
    // derives the ListItem primary key from `rdf:about`
    // (`uuid5(baseuuid, rdf:about)`), so a shared `rdf:about` collides — hence the
    // distinct clone. But it takes the ListItem *uri* from `dcterms:identifier`
    // when present, and the model's uniqueness is per-`(list, uri)`. So the clone
    // keeps the CANONICAL concept id as its `dcterms:identifier` (`source`): the
    // two ListItems get distinct pks but the SAME uri, preserving "Antrim is
    // Antrim" across lists instead of fragmenting it into two identities.
    //
    // Hierarchy is preserved for clones: a nested concept list incorporated into
    // two collections keeps its parent/child structure in both (the second gets
    // clone rdf:abouts throughout), because the map below is keyed by canonical id
    // and the tree pass recurses on canonical `narrower` ids.
    let mut all_skos_concepts: HashMap<String, SkosConcept> = HashMap::new();
    let mut all_narrower_ids: HashSet<String> = HashSet::new();

    for concept_id in rdm.get_concept_ids() {
        if let Some(rdm_concept) = rdm.get_concept(concept_id) {
            let is_clone = already_emitted.contains(concept_id.as_str());
            let emit_id = if is_clone {
                generate_value_uuid(&rdm.id, concept_id, "clone").to_string()
            } else {
                concept_id.clone()
            };

            let mut pref_labels = HashMap::new();
            for (lang, rdm_value) in &rdm_concept.pref_label {
                let value_id = if is_clone {
                    generate_value_uuid(&emit_id, &rdm_value.value, lang).to_string()
                } else if rdm_value.id.is_empty() || rdm_value.id == "__pending__" {
                    generate_value_uuid(concept_id, &rdm_value.value, lang).to_string()
                } else {
                    rdm_value.id.clone()
                };
                pref_labels.insert(
                    lang.clone(),
                    SkosValue {
                        id: value_id,
                        value: rdm_value.value.clone(),
                    },
                );
            }

            // Alternative labels and scope notes, their ids as a prefLabel's.
            let id_for = |value: &str, lang: &str| {
                generate_value_uuid(if is_clone { &emit_id } else { concept_id }, value, lang)
                    .to_string()
            };
            let skos_values = |labels: &HashMap<String, Vec<String>>| {
                labels
                    .iter()
                    .map(|(lang, values)| {
                        let values = values
                            .iter()
                            .map(|value| SkosValue {
                                id: id_for(value, lang),
                                value: value.clone(),
                            })
                            .collect();
                        (lang.clone(), values)
                    })
                    .collect()
            };
            let alt_labels = skos_values(&rdm_concept.alt_labels);
            let hidden_labels = skos_values(&rdm_concept.hidden_labels);
            // Every note; `scope_note` alone for a concept never added to a
            // collection (which fills `scope_notes` from it).
            let scope_notes = if rdm_concept.scope_notes.is_empty() {
                rdm_concept
                    .scope_note
                    .iter()
                    .map(|(lang, value)| {
                        let note = SkosValue {
                            id: id_for(value, lang),
                            value: value.clone(),
                        };
                        (lang.clone(), vec![note])
                    })
                    .collect()
            } else {
                skos_values(&rdm_concept.scope_notes)
            };
            let definitions = skos_values(&rdm_concept.definitions);

            let skos_concept = SkosConcept {
                id: emit_id.clone(),
                uri: None,
                pref_labels,
                alt_labels,
                hidden_labels,
                scope_notes,
                definitions,
                // dcterms:identifier = canonical concept id (same across every list
                // the concept appears in) → the importer sets ListItem.uri to it,
                // so all copies share one identity while pks (from rdf:about) differ.
                source: Some(concept_id.clone()),
                sort_order: rdm_concept.sort_order,
                children: None,
                dropped: Vec::new(),
            };

            // Key by CANONICAL id: the hierarchy pass recurses on canonical
            // `narrower` ids, so it must resolve clones by their canonical id. The
            // emitted rdf:about (clone or canonical) lives in SkosConcept.id, so
            // the serialized structure carries the right per-list ids either way.
            all_skos_concepts.insert(concept_id.clone(), skos_concept);
            all_narrower_ids.extend(rdm_concept.narrower.iter().cloned());
        }
    }

    let skos_node_type = if node_type == "Collection" {
        SkosNodeType::Collection
    } else {
        SkosNodeType::ConceptScheme
    };

    // Build hierarchy — top-level concepts are those not in any narrower list.
    // `placed` tracks concepts already claimed by a parent to avoid emitting
    // the same concept under multiple parents (diamond hierarchies).
    let mut hierarchy: HashMap<String, SkosConcept> = HashMap::new();
    let mut placed: HashSet<String> = HashSet::new();

    for concept_id in rdm.get_concept_ids() {
        // Clones are NOT skipped here: a nested concept list shared by two
        // collections must keep its structure in both. The tree is built from
        // canonical ids (the map is keyed canonically) while each emitted node
        // carries its own rdf:about (clone id for the later list).
        if !all_narrower_ids.contains(concept_id) {
            if let Some(concept_with_children) =
                build_concept_tree_from_rdm(concept_id, &all_skos_concepts, rdm, &mut placed)
            {
                hierarchy.insert(concept_id.clone(), concept_with_children);
            }
        }
    }

    let top_level_concepts = if hierarchy.is_empty() {
        all_skos_concepts.clone()
    } else {
        hierarchy
    };

    SkosCollection {
        id: rdm.id.clone(),
        uri: None,
        pref_labels: collection_pref_labels,
        alt_labels: HashMap::new(),
        scope_notes: HashMap::new(),
        node_type: skos_node_type,
        concepts: top_level_concepts,
        all_concepts: all_skos_concepts,
        values: HashMap::new(),
    }
}

/// Build a concept tree recursively from RDM narrower relationships.
///
/// `placed` tracks concept IDs already claimed by a parent, preventing the
/// same concept from appearing under multiple parents (diamond hierarchies)
/// which would produce duplicate `<skos:Concept>` elements in SKOS XML.
fn build_concept_tree_from_rdm(
    concept_id: &str,
    all_concepts: &HashMap<String, SkosConcept>,
    rdm_collection: &RdmCollection,
    placed: &mut HashSet<String>,
) -> Option<SkosConcept> {
    if !placed.insert(concept_id.to_string()) {
        return None; // already claimed by another parent
    }

    let mut concept = all_concepts.get(concept_id)?.clone();

    if let Some(rdm_concept) = rdm_collection.get_concept(concept_id) {
        if !rdm_concept.narrower.is_empty() {
            let mut children = Vec::new();
            for child_id in &rdm_concept.narrower {
                if let Some(child) =
                    build_concept_tree_from_rdm(child_id, all_concepts, rdm_collection, placed)
                {
                    children.push(child);
                }
            }
            if !children.is_empty() {
                concept.children = Some(children);
            }
        }
    }

    Some(concept)
}

// =============================================================================
// ExternalResolver Implementation
// =============================================================================

use crate::type_serialization::ExternalResolver;

impl ExternalResolver for RdmCache {
    fn resolve_concept(
        &self,
        collection_id: &str,
        concept_id: &str,
        language: &str,
    ) -> Option<String> {
        self.lookup_label(collection_id, concept_id, language)
    }

    fn resolve_concept_value(
        &self,
        collection_id: &str,
        id: &str,
        language: &str,
    ) -> Option<crate::type_serialization::ConceptValueInfo> {
        let collection = self.collections.get(collection_id)?;
        // A value id (Arches' tile form) names its label; a concept id, its
        // label in `language`.
        let (concept, value) = match collection.get_value_by_id(id) {
            Some(value) => (collection.get_concept(&value.concept_id)?, value),
            None => {
                let concept = collection.get_concept(id)?;
                (concept, concept.get_value(language)?)
            }
        };
        Some(crate::type_serialization::ConceptValueInfo {
            value_id: value.id.clone(),
            concept_id: concept.id.clone(),
            concept_source: concept.uri.clone(),
            text: value.value.clone(),
        })
    }
}

// =============================================================================
// ConceptLookup Implementation
// =============================================================================

use crate::label_resolution::ConceptLookup;

impl ConceptLookup for RdmCache {
    fn lookup_by_label(&self, collection_id: &str, label: &str) -> Option<String> {
        self.collections
            .get(collection_id)
            .and_then(|c| c.find_by_label(label))
            .map(|c| c.id.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn skos_uri_carries_through_to_rdm_concept() {
        let skos: crate::skos::SkosCollection = serde_json::from_value(json!({
            "id": "coll",
            "prefLabels": {"en": {"id": "vc", "value": "Coll"}},
            "concepts": {
                "u1": {
                    "id": "1052ed22-def2-5e6b-a5a2-ddff79e08e70",
                    "uri": "https://vocab.example/aat/300021147",
                    "prefLabels": {"en": {"id": "v1", "value": "noun"}}
                }
            }
        }))
        .unwrap();
        let rdm = skos_to_rdm_collection(&skos);
        let c = rdm
            .get_concept("1052ed22-def2-5e6b-a5a2-ddff79e08e70")
            .expect("concept present");
        assert_eq!(
            c.uri.as_deref(),
            Some("https://vocab.example/aat/300021147")
        );
    }

    #[test]
    fn a_collection_keeps_its_name_in_each_language() {
        let skos = |labels: serde_json::Value| -> crate::skos::SkosCollection {
            serde_json::from_value(json!({"id": "coll", "prefLabels": labels, "concepts": {}}))
                .unwrap()
        };
        let rdm = skos_to_rdm_collection(&skos(json!({
            "ga": {"id": "vg", "value": "Ábhair"},
            "en": {"id": "ve", "value": "Materials"}
        })));
        assert_eq!(rdm.name.as_deref(), Some("Materials"));
        let both: BTreeMap<String, String> = [
            ("en".to_string(), "Materials".to_string()),
            ("ga".to_string(), "Ábhair".to_string()),
        ]
        .into();
        assert_eq!(rdm.pref_labels, both);

        // Through the JSON every binding gives and takes, and back to SKOS.
        let json = serde_json::to_value(&rdm).unwrap();
        assert_eq!(
            json["prefLabels"],
            json!({"en": "Materials", "ga": "Ábhair"})
        );
        let read: RdmCollection = serde_json::from_value(json).unwrap();
        assert_eq!(read.pref_labels, both);
        let out = rdm_to_skos_collection(&read, "ConceptScheme");
        let mut names: Vec<_> = out
            .pref_labels
            .iter()
            .map(|(lang, v)| (lang.as_str(), v.value.as_str()))
            .collect();
        names.sort();
        assert_eq!(names, [("en", "Materials"), ("ga", "Ábhair")]);

        // With no English name, the first language's, not the id.
        let irish = skos_to_rdm_collection(&skos(json!({"ga": {"id": "vg", "value": "Ábhair"}})));
        assert_eq!(irish.name.as_deref(), Some("Ábhair"));
        // JSON with names by language but no `name` takes the same default.
        let named: RdmCollection = serde_json::from_value(
            json!({"id": "c", "prefLabels": {"ga": "Ábhair", "cy": "Deunyddiau"}}),
        )
        .unwrap();
        assert_eq!(named.name.as_deref(), Some("Deunyddiau"));
        // One name only serialises as it always has.
        let plain = serde_json::to_value(RdmCollection::with_name("c".into(), "C".into())).unwrap();
        assert!(plain.get("prefLabels").is_none(), "{plain}");
    }

    #[test]
    fn concept_without_uri_is_backwards_compatible() {
        let c: RdmConcept = serde_json::from_value(json!({
            "id": "1052ed22-def2-5e6b-a5a2-ddff79e08e70",
            "pref_label": {"en": {"id": "v1", "value": "noun"}}
        }))
        .expect("legacy concept JSON (no uri) must still deserialize");
        assert_eq!(c.uri, None);

        let reser = serde_json::to_value(&c).unwrap();
        assert!(
            reser.get("uri").is_none(),
            "a uri-less concept must not emit a `uri` key: {reser}"
        );
    }

    #[test]
    fn find_by_label_matches_pref_and_alt_case_insensitively() {
        let coll = RdmCollection::from_concepts_json(
            "c".into(),
            r#"[
                {"id":"1052ed22-def2-5e6b-a5a2-ddff79e08e70",
                 "pref_label":{"en":{"id":"v1","value":"Noun"}},
                 "altLabels":{"en":["substantive"]}}
            ]"#,
        )
        .unwrap();
        // pref label, case/space-insensitive
        assert_eq!(
            coll.find_by_label("  noun ").unwrap().id,
            "1052ed22-def2-5e6b-a5a2-ddff79e08e70"
        );
        // alt label
        assert_eq!(
            coll.find_by_label("SUBSTANTIVE").unwrap().id,
            "1052ed22-def2-5e6b-a5a2-ddff79e08e70"
        );
        // miss
        assert!(coll.find_by_label("verb").is_none());
    }

    #[test]
    fn find_by_label_is_deterministic_when_label_is_shared() {
        // Two concepts share a label → the lexicographically smallest id wins,
        // and find_all returns both. Guards the index against nondeterminism.
        let coll = RdmCollection::from_concepts_json(
            "c".into(),
            r#"[
                {"id":"bbbbbbbb-def2-5e6b-a5a2-ddff79e08e70","pref_label":{"en":{"id":"vb","value":"bank"}}},
                {"id":"aaaaaaaa-def2-5e6b-a5a2-ddff79e08e70","pref_label":{"en":{"id":"va","value":"bank"}}}
            ]"#,
        )
        .unwrap();
        assert_eq!(
            coll.find_by_label("bank").unwrap().id,
            "aaaaaaaa-def2-5e6b-a5a2-ddff79e08e70"
        );
        assert_eq!(coll.find_all_by_label("bank").len(), 2);
    }

    // Perf regression guard: `find_by_label` must be indexed (≈O(1)), not an
    // O(concepts) scan. The scan made reference resolution O(refs × concepts) —
    // hours on real controlled lists. Indexed, 10k lookups over 10k concepts is
    // ~10ms; the old scan is ~30s, so the 3s bound catches a reintroduced scan
    // with a large margin while tolerating slow CI.
    #[test]
    fn find_by_label_is_indexed_not_linear() {
        let m = 10_000usize;
        let concepts: String = (0..m)
            .map(|i| {
                format!(
                    r#"{{"id":"{:08x}-def2-5e6b-a5a2-ddff79e08e70","pref_label":{{"en":{{"id":"v{i}","value":"term {i}"}}}}}}"#,
                    i
                )
            })
            .collect::<Vec<_>>()
            .join(",");
        let coll = RdmCollection::from_concepts_json("c".into(), &format!("[{concepts}]")).unwrap();

        let n = 10_000usize;
        let t = std::time::Instant::now();
        let mut hits = 0;
        for i in 0..n {
            if coll.find_by_label(&format!("term {}", i % m)).is_some() {
                hits += 1;
            }
        }
        let dt = t.elapsed();
        assert_eq!(hits, n);
        assert!(
            dt.as_secs_f64() < 3.0,
            "{n} label lookups over {m} concepts took {dt:?} — find_by_label looks like a scan, not an index"
        );
    }

    #[test]
    fn test_concept_label_lookup() {
        let mut cache = RdmCache::new();

        let concepts_json = r#"[
            {
                "id": "concept-1",
                "prefLabel": {"en": "English Label", "de": "German Label"}
            },
            {
                "id": "concept-2",
                "prefLabel": {"en": "Second Concept"}
            }
        ]"#;

        cache
            .add_collection_from_json("collection-1", concepts_json)
            .unwrap();

        assert!(cache.has_collection("collection-1"));
        assert!(!cache.has_collection("collection-2"));

        assert_eq!(
            cache.lookup_label("collection-1", "concept-1", "en"),
            Some("English Label".to_string())
        );
        assert_eq!(
            cache.lookup_label("collection-1", "concept-1", "de"),
            Some("German Label".to_string())
        );
        // Fallback to en
        assert_eq!(
            cache.lookup_label("collection-1", "concept-1", "fr"),
            Some("English Label".to_string())
        );
        // Not found
        assert_eq!(cache.lookup_label("collection-1", "concept-3", "en"), None);
    }

    #[test]
    fn test_clear_cache() {
        let mut cache = RdmCache::new();

        cache
            .add_collection_from_json("coll-1", r#"[{"id": "c1", "prefLabel": {"en": "C1"}}]"#)
            .unwrap();
        cache
            .add_collection_from_json("coll-2", r#"[{"id": "c2", "prefLabel": {"en": "C2"}}]"#)
            .unwrap();

        assert_eq!(cache.get_collection_ids().len(), 2);

        cache.clear();
        assert_eq!(cache.get_collection_ids().len(), 0);
    }

    #[test]
    fn test_hierarchical_concepts() {
        let mut collection = RdmCollection::new("coll-1".to_string());

        // Create parent concept (no broader)
        let mut parent_labels = BTreeMap::new();
        parent_labels.insert(
            "en".to_string(),
            RdmValue::new("v-parent-en".to_string(), "Parent".to_string()),
        );
        let parent = RdmConcept {
            id: "parent".to_string(),
            pref_label: parent_labels,
            narrower: vec!["child".to_string()],
            ..Default::default()
        };

        // Create child concept (has broader)
        let mut child_labels = BTreeMap::new();
        child_labels.insert(
            "en".to_string(),
            RdmValue::new("v-child-en".to_string(), "Child".to_string()),
        );
        let child = RdmConcept {
            id: "child".to_string(),
            pref_label: child_labels,
            broader: vec!["parent".to_string()],
            ..Default::default()
        };

        collection.add_concept(parent);
        collection.add_concept(child);

        // Collection should have 2 concepts
        assert_eq!(collection.len(), 2);

        // Only parent should be in top_concepts (child has broader)
        let top = collection.get_top_concepts();
        assert_eq!(top.len(), 1);
        assert_eq!(top[0].id, "parent");

        // Both concepts should be accessible
        assert!(collection.has_concept("parent"));
        assert!(collection.has_concept("child"));
    }

    #[test]
    fn test_get_concept_mut() {
        let mut collection = RdmCollection::new("coll-1".to_string());

        let mut labels = BTreeMap::new();
        labels.insert(
            "en".to_string(),
            RdmValue::new("v-c1-en".to_string(), "Original".to_string()),
        );
        let concept = RdmConcept {
            id: "c1".to_string(),
            pref_label: labels,
            ..Default::default()
        };

        collection.add_concept(concept);

        // Modify the concept
        if let Some(c) = collection.get_concept_mut("c1") {
            c.narrower.push("c2".to_string());
            c.pref_label.insert(
                "de".to_string(),
                RdmValue::new("v-c1-de".to_string(), "Geändert".to_string()),
            );
        }

        // Verify changes persisted
        let c = collection.get_concept("c1").unwrap();
        assert_eq!(c.narrower, vec!["c2".to_string()]);
        assert_eq!(
            c.pref_label.get("de").map(|v| v.value.as_str()),
            Some("Geändert")
        );
    }

    #[test]
    fn test_add_child_concept_hierarchy() {
        let mut collection = RdmCollection::new("coll-1".to_string());

        // Add parent
        let mut parent_labels = BTreeMap::new();
        parent_labels.insert(
            "en".to_string(),
            RdmValue::new("v-animals-en".to_string(), "Animals".to_string()),
        );
        let parent = RdmConcept {
            id: "animals".to_string(),
            pref_label: parent_labels,
            ..Default::default()
        };
        collection.add_concept(parent);

        // Update parent's narrower list
        if let Some(p) = collection.get_concept_mut("animals") {
            p.narrower.push("mammals".to_string());
        }

        // Add child with broader pointing to parent
        let mut child_labels = BTreeMap::new();
        child_labels.insert(
            "en".to_string(),
            RdmValue::new("v-mammals-en".to_string(), "Mammals".to_string()),
        );
        let child = RdmConcept {
            id: "mammals".to_string(),
            pref_label: child_labels,
            broader: vec!["animals".to_string()],
            ..Default::default()
        };
        collection.add_concept(child);

        // Verify hierarchy
        let top = collection.get_top_concepts();
        assert_eq!(top.len(), 1);
        assert_eq!(top[0].id, "animals");
        assert_eq!(top[0].narrower, vec!["mammals".to_string()]);

        let child = collection.get_concept("mammals").unwrap();
        assert_eq!(child.broader, vec!["animals".to_string()]);
    }

    #[test]
    fn a_concept_value_resolves_by_value_id_or_concept_id() {
        use crate::type_serialization::{ConceptValueInfo, ExternalResolver};
        let mut cache = RdmCache::new();
        let concepts_json = r#"[{
            "id": "concept-1",
            "uri": "http://example.org/concept-1",
            "prefLabels": {
                "en": { "id": "value-1-en", "value": "English Label" },
                "de": { "id": "value-1-de", "value": "German Label" }
            }
        }]"#;
        cache
            .add_collection_from_json("collection-1", concepts_json)
            .unwrap();
        let info = |value_id: &str, text: &str| ConceptValueInfo {
            value_id: value_id.into(),
            concept_id: "concept-1".into(),
            concept_source: Some("http://example.org/concept-1".into()),
            text: text.into(),
        };
        // A value id names its own label, whatever the language.
        assert_eq!(
            cache.resolve_concept_value("collection-1", "value-1-de", "en"),
            Some(info("value-1-de", "German Label"))
        );
        // A concept id, its label in the language.
        assert_eq!(
            cache.resolve_concept_value("collection-1", "concept-1", "de"),
            Some(info("value-1-de", "German Label"))
        );
        assert_eq!(
            cache.resolve_concept_value("collection-1", "nonexistent", "en"),
            None
        );
        assert_eq!(
            cache.resolve_concept_value("no-collection", "concept-1", "en"),
            None
        );
    }

    #[test]
    fn test_value_id_lookup() {
        let mut cache = RdmCache::new();

        // JSON with explicit value IDs
        let concepts_json = r#"[
            {
                "id": "concept-1",
                "prefLabels": {
                    "en": { "id": "value-1-en", "value": "English Label" },
                    "de": { "id": "value-1-de", "value": "German Label" }
                }
            },
            {
                "id": "concept-2",
                "prefLabels": {
                    "en": { "id": "value-2-en", "value": "Second Concept" }
                }
            }
        ]"#;

        cache
            .add_collection_from_json("collection-1", concepts_json)
            .unwrap();

        // Look up by value ID
        let value = cache.lookup_value("collection-1", "value-1-en").unwrap();
        assert_eq!(value.id, "value-1-en");
        assert_eq!(value.value, "English Label");
        assert_eq!(value.concept_id, "concept-1");
        assert_eq!(value.language, "en");

        // Get concept ID from value ID
        assert_eq!(
            cache.get_concept_id_for_value("collection-1", "value-1-de"),
            Some("concept-1")
        );

        // Non-existent value ID
        assert!(cache.lookup_value("collection-1", "nonexistent").is_none());
        assert!(cache
            .get_concept_id_for_value("collection-1", "nonexistent")
            .is_none());

        // Validate existence
        assert!(cache.validate_value("collection-1", "value-2-en"));
        assert!(!cache.validate_value("collection-1", "nonexistent"));
    }

    #[test]
    fn test_simple_preflabel_format_generates_ids() {
        let mut cache = RdmCache::new();

        // JSON with simple string format (no value IDs)
        let concepts_json = r#"[
            {
                "id": "concept-1",
                "prefLabel": {"en": "Label One", "de": "Etikett Eins"}
            }
        ]"#;

        cache
            .add_collection_from_json("collection-1", concepts_json)
            .unwrap();

        // Value IDs should be generated deterministically
        let collection = cache.get_collection("collection-1").unwrap();
        let concept = collection.get_concept("concept-1").unwrap();

        // Check that value IDs were generated (not __pending__)
        let en_value = concept.pref_label.get("en").unwrap();
        assert_ne!(en_value.id, "__pending__");
        assert_eq!(en_value.value, "Label One");

        // Should be able to look up by the generated value ID
        let looked_up = collection.get_value_by_id(&en_value.id).unwrap();
        assert_eq!(looked_up.value, "Label One");
        assert_eq!(looked_up.concept_id, "concept-1");
    }

    #[test]
    fn test_get_parent_id() {
        let mut cache = RdmCache::new();

        let concepts_json = r#"[
            {
                "id": "parent-concept",
                "prefLabel": {"en": "Parent"}
            },
            {
                "id": "child-concept",
                "prefLabel": {"en": "Child"},
                "broader": ["parent-concept"]
            }
        ]"#;

        cache
            .add_collection_from_json("coll-1", concepts_json)
            .unwrap();

        // Child should have parent
        assert_eq!(
            cache.get_parent_id("coll-1", "child-concept"),
            Some("parent-concept".to_string())
        );

        // Parent has no parent (top-level)
        assert_eq!(cache.get_parent_id("coll-1", "parent-concept"), None);

        // Non-existent concept
        assert_eq!(cache.get_parent_id("coll-1", "nonexistent"), None);
    }

    fn seed_base_and_ext(cache: &mut RdmCache) {
        cache
            .add_collection_from_json("base", r#"[{"id": "b1", "prefLabel": {"en": "Base One"}}]"#)
            .unwrap();
        cache
            .add_collection_from_json("ext", r#"[{"id": "e1", "prefLabel": {"en": "Ext One"}}]"#)
            .unwrap();
    }

    #[test]
    fn test_compose_collections_basic() {
        let mut cache = RdmCache::new();
        seed_base_and_ext(&mut cache);

        let removed = cache.compose_collections(
            "composed",
            Some("Composed".to_string()),
            &["base".to_string(), "ext".to_string()],
        );

        assert_eq!(removed, 2, "both antecedents removed");
        assert!(cache.has_collection("composed"));
        assert!(!cache.has_collection("base"), "antecedent removed");
        assert!(!cache.has_collection("ext"), "antecedent removed");
        let composed = cache.get_collection("composed").unwrap();
        assert!(composed.has_concept("b1"), "base concept merged in");
        assert!(composed.has_concept("e1"), "ext concept merged in");
        assert_eq!(composed.name, Some("Composed".to_string()));
    }

    #[test]
    fn test_compose_collections_name_join() {
        let mut cache = RdmCache::new();
        seed_base_and_ext(&mut cache);
        cache.get_collection_mut("base").unwrap().name = Some("Evidence".to_string());
        cache.get_collection_mut("ext").unwrap().name =
            Some("NIHED Evidence Extension".to_string());

        // name = None -> derived from the source names, joined with " + "
        cache.compose_collections("composed", None, &["base".to_string(), "ext".to_string()]);

        assert_eq!(
            cache.get_collection("composed").unwrap().name,
            Some("Evidence + NIHED Evidence Extension".to_string())
        );
    }

    #[test]
    fn test_compose_collections_name_falls_back_to_top_concept() {
        // A source with a placeholder name (equal to its id) falls back to its
        // top concept's label.
        let mut cache = RdmCache::new();
        cache
            .add_collection_from_json("base", r#"[{"id": "b1", "prefLabel": {"en": "Base One"}}]"#)
            .unwrap();
        cache.get_collection_mut("base").unwrap().name = Some("base".to_string()); // placeholder

        cache.compose_collections("composed", None, &["base".to_string()]);
        assert_eq!(
            cache.get_collection("composed").unwrap().name,
            Some("Base One".to_string())
        );
    }

    #[test]
    fn test_compose_collections_keeps_target_when_it_is_a_source() {
        let mut cache = RdmCache::new();
        seed_base_and_ext(&mut cache);

        // target is one of its own antecedents: kept in place, only ext removed
        let removed =
            cache.compose_collections("base", None, &["base".to_string(), "ext".to_string()]);

        assert_eq!(removed, 1);
        assert!(cache.has_collection("base"));
        assert!(!cache.has_collection("ext"));
        let base = cache.get_collection("base").unwrap();
        assert!(base.has_concept("b1"));
        assert!(base.has_concept("e1"));
    }

    #[test]
    fn test_apply_composition_csv() {
        let mut cache = RdmCache::new();
        seed_base_and_ext(&mut cache);

        // the 'repoint' column is unknown to alizarin and must be ignored
        let csv = "target,sources,name,repoint\ncomposed,base;ext,My Composed,base\n";
        let composed = cache.apply_composition_csv(csv).unwrap();

        assert_eq!(composed, vec!["composed".to_string()]);
        assert!(cache.has_collection("composed"));
        assert!(!cache.has_collection("base"));
        assert!(!cache.has_collection("ext"));
        let c = cache.get_collection("composed").unwrap();
        assert!(c.has_concept("b1"));
        assert!(c.has_concept("e1"));
        assert_eq!(c.name, Some("My Composed".to_string()));
    }

    #[test]
    fn test_apply_composition_csv_blank_name_and_empty_rows() {
        let mut cache = RdmCache::new();
        seed_base_and_ext(&mut cache);
        cache.get_collection_mut("base").unwrap().name = Some("Base".to_string());
        cache.get_collection_mut("ext").unwrap().name = Some("Ext".to_string());

        // blank name -> derived; a row with an empty target is skipped
        let csv = "target,sources,name\ncomposed,base;ext,\n,x;y,\n";
        let composed = cache.apply_composition_csv(csv).unwrap();

        assert_eq!(composed, vec!["composed".to_string()]);
        assert_eq!(
            cache.get_collection("composed").unwrap().name,
            Some("Base + Ext".to_string())
        );
    }

    #[test]
    fn test_apply_composition_csv_missing_required_column() {
        let mut cache = RdmCache::new();
        let err = cache
            .apply_composition_csv("target,name\nx,y\n")
            .unwrap_err();
        assert!(
            err.contains("sources"),
            "error names the missing column: {err}"
        );
    }
}
