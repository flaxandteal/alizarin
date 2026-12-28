//! Building and editing RDM collections, in a cache or the global cache: the
//! one implementation behind every binding's collection editing (Python's
//! `RustRdmCollection.add_from_label` & co., and each binding's
//! `update_collection(_nested)`, SKOS JSON loaders and global-cache editors).

use indexmap::IndexMap;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};
use uuid::Uuid;

use crate::rdm_cache::{RdmCache, RdmCollection, RdmConcept, RdmValue, RdmValueInfo};
use crate::rdm_namespace::{generate_concept_uuid, labels_to_deterministic_string};
use crate::registry::{ensure_global_rdm_cache, with_global_rdm_cache, with_global_rdm_cache_mut};
use crate::skos::SkosCollection;
use crate::type_coercion::get_current_language;

// =============================================================================
// Labels
// =============================================================================

/// A concept's label: text in the current language, or `{language: text}`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum RdmLabel {
    Plain(String),
    Languages(BTreeMap<String, String>),
}

impl From<&str> for RdmLabel {
    fn from(text: &str) -> Self {
        RdmLabel::Plain(text.to_string())
    }
}

impl RdmLabel {
    /// The concept's preferred labels, trimmed; plain text is in the current
    /// language. Value ids are filled in as the concept is added.
    fn pref_label(&self) -> BTreeMap<String, RdmValue> {
        let pending =
            |text: &str| RdmValue::new("__pending__".to_string(), text.trim().to_string());
        match self {
            RdmLabel::Plain(text) => BTreeMap::from([(get_current_language(), pending(text))]),
            RdmLabel::Languages(labels) => labels
                .iter()
                .map(|(language, text)| (language.clone(), pending(text)))
                .collect(),
        }
    }

    /// What a concept id derives from: the trimmed text, or for several
    /// languages [`labels_to_deterministic_string`], trimmed.
    pub fn deterministic_string(&self) -> String {
        match self {
            RdmLabel::Plain(text) => text.trim().to_string(),
            RdmLabel::Languages(labels) => {
                let labels: HashMap<String, String> =
                    labels.iter().map(|(l, t)| (l.clone(), t.clone())).collect();
                labels_to_deterministic_string(&labels).trim().to_string()
            }
        }
    }
}

/// Labels and their children, in the order given: `{label: null | {child:
/// …}}`. A value that is not an object is a leaf.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct NestedLabels(pub IndexMap<String, NestedChildren>);

/// A nested label's children: an object of them, else none.
#[derive(Debug, Clone, Deserialize)]
#[serde(untagged)]
pub enum NestedChildren {
    Children(NestedLabels),
    Leaf(serde::de::IgnoredAny),
}

impl NestedLabels {
    /// Parse a nested structure from JSON text, keeping its key order (a
    /// `serde_json::Value` would sort it).
    pub fn from_json(json: &str) -> Result<Self, String> {
        serde_json::from_str(json).map_err(|e| format!("Invalid nested labels: {e}"))
    }
}

// =============================================================================
// Collections
// =============================================================================

impl RdmCollection {
    /// The id a concept labelled `label` gets: uuid5 of this collection's id
    /// (which must be a UUID) and the label's deterministic string.
    pub fn concept_id_for_label(&self, label: &RdmLabel) -> Result<String, String> {
        let namespace = Uuid::parse_str(&self.id)
            .map_err(|e| format!("Collection ID must be a valid UUID for auto-generation: {e}"))?;
        Ok(generate_concept_uuid(&namespace, &label.deterministic_string()).to_string())
    }

    /// Add a top-level concept labelled `label`, with id `id` or one derived
    /// from the label: its id.
    pub fn add_from_label(
        &mut self,
        label: &RdmLabel,
        id: Option<String>,
    ) -> Result<String, String> {
        self.add_labelled(label, id, None)
    }

    /// Add a concept labelled `label` under `parent_id` (which must exist),
    /// linking each to the other: its id.
    pub fn add_child_from_label(
        &mut self,
        parent_id: &str,
        label: &RdmLabel,
        id: Option<String>,
    ) -> Result<String, String> {
        if !self.has_concept(parent_id) {
            return Err(format!(
                "Parent concept '{parent_id}' not found in collection"
            ));
        }
        self.add_labelled(label, id, Some(parent_id))
    }

    fn add_labelled(
        &mut self,
        label: &RdmLabel,
        id: Option<String>,
        parent_id: Option<&str>,
    ) -> Result<String, String> {
        let concept_id = match id {
            Some(id) => id,
            None => self.concept_id_for_label(label)?,
        };
        let concept = RdmConcept {
            id: concept_id.clone(),
            pref_label: label.pref_label(),
            broader: parent_id.map(|p| vec![p.to_string()]).unwrap_or_default(),
            ..Default::default()
        };
        if let Some(parent) = parent_id.and_then(|p| self.get_concept_mut(p)) {
            parent.narrower.push(concept_id.clone());
        }
        self.add_concept(concept);
        Ok(concept_id)
    }

    /// Add each of `labels` as a top-level concept, skipping any whose derived
    /// id is already here: how many were added.
    pub fn update_from_labels(&mut self, labels: &[RdmLabel]) -> Result<usize, String> {
        let mut added = 0;
        for label in labels {
            if !self.has_concept(&self.concept_id_for_label(label)?) {
                self.add_from_label(label, None)?;
                added += 1;
            }
        }
        Ok(added)
    }

    /// Add `structure`'s labels, top-level or under their parent, in order,
    /// skipping any whose derived id is already here but still adding their
    /// new children: how many were added.
    pub fn update_from_nested_labels(&mut self, structure: &NestedLabels) -> Result<usize, String> {
        self.merge_nested(structure, None)
    }

    fn merge_nested(
        &mut self,
        structure: &NestedLabels,
        parent_id: Option<&str>,
    ) -> Result<usize, String> {
        let mut added = 0;
        for (text, children) in &structure.0 {
            let label = RdmLabel::from(text.as_str());
            let concept_id = self.concept_id_for_label(&label)?;
            if !self.has_concept(&concept_id) {
                match parent_id {
                    Some(parent) => self.add_child_from_label(parent, &label, None)?,
                    None => self.add_from_label(&label, None)?,
                };
                added += 1;
            }
            if let NestedChildren::Children(children) = children {
                added += self.merge_nested(children, Some(&concept_id))?;
            }
        }
        Ok(added)
    }
}

// =============================================================================
// Caches
// =============================================================================

/// SKOS collections from JSON: one, or an array of them (as Arches'
/// `reference_data/collections/*.json` and `concept_hierarchy.json` hold).
pub fn skos_collections_from_json(json: &str) -> Result<Vec<SkosCollection>, String> {
    if let Ok(single) = serde_json::from_str::<SkosCollection>(json) {
        return Ok(vec![single]);
    }
    serde_json::from_str::<Vec<SkosCollection>>(json)
        .map_err(|_| "Failed to parse JSON as SkosCollection or Vec<SkosCollection>".to_string())
}

/// SKOS collections read from JSON, each label and note in the one shape
/// whatever shape it was written in, with what could not be read.
#[derive(Debug, Clone, Serialize)]
pub struct SkosJsonRead {
    /// As read: one for a collection, each of an array's.
    pub collections: Vec<SkosCollection>,
    /// `concept <id>: <field>` for each field dropped for a shape not
    /// recognised (see [`SkosCollection::dropped_fields`]), sorted.
    pub dropped: Vec<String>,
}

/// Read the SKOS collections in `json` (one, or an array), reporting the
/// fields dropped: what each binding's `readSkosCollectionJson` returns.
pub fn read_skos_collections_json(json: &str) -> Result<SkosJsonRead, String> {
    let collections = skos_collections_from_json(json)?;
    let dropped: std::collections::BTreeSet<String> = collections
        .iter()
        .flat_map(|c| c.dropped_fields())
        .collect();
    Ok(SkosJsonRead {
        collections,
        dropped: dropped.into_iter().collect(),
    })
}

impl RdmCache {
    /// Add the SKOS collections in `json` (one or an array): their ids.
    pub fn add_from_skos_json(&mut self, json: &str) -> Result<Vec<String>, String> {
        Ok(self.add_from_skos_collections(&skos_collections_from_json(json)?))
    }

    /// As [`RdmCache::add_from_skos_json`], returning the fields dropped
    /// instead (see [`SkosJsonRead::dropped`]): each binding's
    /// `loadCollectionJson`.
    pub fn load_skos_json(&mut self, json: &str) -> Result<Vec<String>, String> {
        let read = read_skos_collections_json(json)?;
        self.add_from_skos_collections(&read.collections);
        Ok(read.dropped)
    }

    /// Edit a copy of collection `collection_id` with `edit`, storing it back
    /// (as [`RdmCache::add_collection`] merges) only if `edit` succeeds. None
    /// if there is no such collection.
    fn edit_collection<R>(
        &mut self,
        collection_id: &str,
        edit: impl FnOnce(&mut RdmCollection) -> Result<R, String>,
    ) -> Result<Option<R>, String> {
        let Some(mut collection) = self.get_collection(collection_id).cloned() else {
            return Ok(None);
        };
        let result = edit(&mut collection)?;
        self.add_collection(collection);
        Ok(Some(result))
    }

    /// [`RdmCollection::update_from_labels`] on collection `collection_id`.
    pub fn update_collection(
        &mut self,
        collection_id: &str,
        labels: &[RdmLabel],
    ) -> Result<usize, String> {
        self.edit_collection(collection_id, |c| c.update_from_labels(labels))?
            .ok_or_else(|| format!("Collection '{collection_id}' not found in cache"))
    }

    /// [`RdmCollection::update_from_nested_labels`] on collection `collection_id`.
    pub fn update_collection_nested(
        &mut self,
        collection_id: &str,
        structure: &NestedLabels,
    ) -> Result<usize, String> {
        self.edit_collection(collection_id, |c| c.update_from_nested_labels(structure))?
            .ok_or_else(|| format!("Collection '{collection_id}' not found in cache"))
    }

    /// Concept `concept_id`'s preferred label in `language` (else in English,
    /// else its first), as a value.
    pub fn concept_pref_label_info(
        &self,
        collection_id: &str,
        concept_id: &str,
        language: &str,
    ) -> Option<RdmValueInfo> {
        self.lookup_concept(collection_id, concept_id)?
            .get_value(language)
            .map(RdmValueInfo::from)
    }

    /// Every concept matching `query` in any collection, with its
    /// collection's id, as [`RdmCache::search_all`] finds them.
    pub fn search_all_owned(
        &self,
        query: &str,
        language: Option<&str>,
    ) -> Vec<(String, RdmConcept)> {
        self.search_all(query, language)
            .into_iter()
            .map(|(collection_id, concept)| (collection_id.to_string(), concept.clone()))
            .collect()
    }

    /// Apply one [`CollectionMutation`], in place: what a realign step does to
    /// the collections (`notes/realign-design.md`, item 5). Labels name their
    /// languages, so a step replays the same anywhere.
    pub fn apply_collection_mutation(
        &mut self,
        mutation: &CollectionMutation,
    ) -> Result<(), String> {
        let Some(collection_id) = mutation.collection() else {
            if let CollectionMutation::CreateCollection { id, name } = mutation {
                let id = match id {
                    Some(id) => id.clone(),
                    None => crate::rdm_namespace::generate_collection_uuid_in_namespace(name)?
                        .to_string(),
                };
                if self.has_collection(&id) {
                    return Err(format!("Collection '{id}' already exists"));
                }
                self.add_collection(RdmCollection::with_name(id, name.clone()));
            }
            return Ok(());
        };
        let collection = self
            .get_collection_mut(collection_id)
            .ok_or_else(|| format!("Collection '{collection_id}' not found"))?;
        match mutation {
            CollectionMutation::CreateCollection { .. } => Ok(()),
            CollectionMutation::AddConcept {
                id,
                labels,
                broader,
                ..
            } => {
                if labels.is_empty() {
                    return Err("A concept needs a label".into());
                }
                // One language derives the id from the text alone, as a plain
                // label does, so the id is the one the CSV loader gives
                let label = RdmLabel::Languages(labels.clone());
                let id = match id {
                    Some(id) => id.clone(),
                    None if labels.len() == 1 => collection.concept_id_for_label(
                        &RdmLabel::Plain(labels.values().next().cloned().unwrap_or_default()),
                    )?,
                    None => collection.concept_id_for_label(&label)?,
                };
                if collection.has_concept(&id) {
                    return Err(format!("Concept '{id}' already exists in collection"));
                }
                match broader {
                    Some(parent) => collection.add_child_from_label(parent, &label, Some(id)),
                    None => collection.add_from_label(&label, Some(id)),
                }
                .map(|_| ())
            }
            CollectionMutation::MoveConcept {
                concept, broader, ..
            } => collection.move_concept(concept, broader.as_deref()),
            CollectionMutation::RelabelConcept {
                concept, labels, ..
            } => collection.relabel_concept(concept, labels),
            CollectionMutation::DeleteConcept { concept, .. } => {
                collection.remove_concept(concept).map(|_| ())
            }
        }
    }
}

/// A change to the term lists, in the same ordered list as graph mutations
/// (`notes/realign-design.md`, item 5). Ids are made once, when a concept or a
/// label is made, and never re-derived: a relabel keeps them.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum CollectionMutation {
    /// A collection; its id derived from the name in the RDM namespace if not
    /// given
    CreateCollection {
        #[serde(default)]
        id: Option<String>,
        name: String,
    },
    /// A concept labelled `{language: text}`, under `broader` if given; its id
    /// derived from the label if not given (from the text, for one language)
    AddConcept {
        collection: String,
        #[serde(default)]
        id: Option<String>,
        labels: BTreeMap<String, String>,
        #[serde(default)]
        broader: Option<String>,
    },
    /// Under `broader`, or to the top with none
    MoveConcept {
        collection: String,
        concept: String,
        #[serde(default)]
        broader: Option<String>,
    },
    /// New text for the languages given, keeping the concept's id and each
    /// relabelled label's value id; its other labels stay
    RelabelConcept {
        collection: String,
        concept: String,
        labels: BTreeMap<String, String>,
    },
    /// Removed (one with narrower concepts is refused); data that holds it
    /// needs a rule
    DeleteConcept { collection: String, concept: String },
}

impl CollectionMutation {
    /// The existing collection it changes (none: `CreateCollection`)
    pub fn collection(&self) -> Option<&str> {
        match self {
            CollectionMutation::CreateCollection { .. } => None,
            CollectionMutation::AddConcept { collection, .. }
            | CollectionMutation::MoveConcept { collection, .. }
            | CollectionMutation::RelabelConcept { collection, .. }
            | CollectionMutation::DeleteConcept { collection, .. } => Some(collection),
        }
    }
}

// =============================================================================
// The global cache
// =============================================================================

/// Edit collection `collection_id` of the global cache as
/// [`RdmCache::edit_collection`] does; an error if it (or the cache) is missing.
fn edit_global_collection<R>(
    collection_id: &str,
    edit: impl FnOnce(&mut RdmCollection) -> Result<R, String>,
) -> Result<R, String> {
    with_global_rdm_cache_mut(|cache| cache.edit_collection(collection_id, edit))
        .transpose()?
        .flatten()
        .ok_or_else(|| format!("Collection '{collection_id}' not found in global cache"))
}

/// [`RdmCollection::update_from_labels`] on the global cache's collection.
pub fn update_collection_in_global_rdm_cache(
    collection_id: &str,
    labels: &[RdmLabel],
) -> Result<usize, String> {
    edit_global_collection(collection_id, |c| c.update_from_labels(labels))
}

/// [`RdmCollection::update_from_nested_labels`] on the global cache's collection.
pub fn update_collection_nested_in_global_rdm_cache(
    collection_id: &str,
    structure: &NestedLabels,
) -> Result<usize, String> {
    edit_global_collection(collection_id, |c| c.update_from_nested_labels(structure))
}

/// Add the SKOS collections in `json` (one or an array) to the global cache,
/// creating it if need be: their ids.
pub fn add_to_global_rdm_cache_from_skos_json(json: &str) -> Result<Vec<String>, String> {
    let collections = skos_collections_from_json(json)?;
    Ok(ensure_global_rdm_cache(|cache| {
        cache.add_from_skos_collections(&collections)
    }))
}

/// [`RdmCache::compose_collections`] on the global cache, creating it if need
/// be: how many source collections were removed.
pub fn compose_collections_in_global_rdm_cache(
    target_id: &str,
    target_name: Option<String>,
    source_ids: &[String],
) -> usize {
    ensure_global_rdm_cache(|cache| cache.compose_collections(target_id, target_name, source_ids))
}

/// [`RdmCache::apply_composition_csv`] on the global cache, creating it if
/// need be: each composed target's id.
pub fn compose_collections_from_csv_in_global_rdm_cache(csv: &str) -> Result<Vec<String>, String> {
    ensure_global_rdm_cache(|cache| cache.apply_composition_csv(csv))
}

/// Value `value_id` of collection `collection_id` in the global cache.
pub fn global_rdm_lookup_value(collection_id: &str, value_id: &str) -> Option<RdmValueInfo> {
    with_global_rdm_cache(|cache| cache.lookup_value_info(collection_id, value_id)).flatten()
}

/// [`RdmCache::concept_pref_label_info`] in the global cache.
pub fn global_rdm_concept_pref_label(
    collection_id: &str,
    concept_id: &str,
    language: &str,
) -> Option<RdmValueInfo> {
    with_global_rdm_cache(|cache| {
        cache.concept_pref_label_info(collection_id, concept_id, language)
    })
    .flatten()
}

#[cfg(test)]
mod tests {
    use super::*;

    const COLLECTION: &str = "c0c0c0c0-0000-4000-8000-000000000001";

    fn nested(json: &str) -> NestedLabels {
        NestedLabels::from_json(json).unwrap()
    }

    #[test]
    fn labels_add_once_each_and_nest_in_the_order_given() {
        let mut collection = RdmCollection::new(COLLECTION.to_string());
        let added = collection
            .update_from_labels(&["Red".into(), " Red ".into(), "Green".into()])
            .unwrap();
        assert_eq!(added, 2, "a label's id is its trimmed text's");

        let added = collection
            .update_from_nested_labels(&nested(r#"{"Zebra": {"Stripes": null}, "Ant": null}"#))
            .unwrap();
        assert_eq!(added, 3);
        let zebra = collection.concept_id_for_label(&"Zebra".into()).unwrap();
        let stripes = collection.concept_id_for_label(&"Stripes".into()).unwrap();
        assert_eq!(
            collection.get_concept(&zebra).unwrap().narrower,
            vec![stripes.clone()]
        );
        assert_eq!(collection.get_parent_id(&stripes), Some(zebra));

        // Existing parents take new children; nothing else is added twice.
        let added = collection
            .update_from_nested_labels(&nested(r#"{"Zebra": {"Stripes": null, "Mane": 1}}"#))
            .unwrap();
        assert_eq!(added, 1);
    }

    #[test]
    fn a_cache_edits_a_copy_and_keeps_it_only_on_success() {
        let mut cache = RdmCache::new();
        cache.add_collection(RdmCollection::new(COLLECTION.to_string()));
        assert_eq!(
            cache.update_collection(COLLECTION, &["A".into()]).unwrap(),
            1
        );
        let err = cache.update_collection("nope", &["A".into()]).unwrap_err();
        assert_eq!(err, "Collection 'nope' not found in cache");

        cache.add_collection(RdmCollection::new("not-a-uuid".to_string()));
        assert!(cache
            .update_collection("not-a-uuid", &["A".into()])
            .is_err());
        assert!(cache.get_collection("not-a-uuid").unwrap().is_empty());
    }

    #[test]
    fn a_collection_round_trips_through_its_json() {
        let mut collection =
            RdmCollection::with_name(COLLECTION.to_string(), "Colours".to_string());
        collection
            .update_from_nested_labels(&nested(r#"{"Red": {"Crimson": null}}"#))
            .unwrap();
        let json = serde_json::to_value(&collection).unwrap();
        let back: RdmCollection = serde_json::from_value(json.clone()).unwrap();
        assert_eq!(serde_json::to_value(&back).unwrap(), json);
        let crimson = back.concept_id_for_label(&"Crimson".into()).unwrap();
        assert!(back.get_parent_id(&crimson).is_some());
        assert_eq!(
            back.find_by_label("crimson").map(|c| c.id.clone()),
            Some(crimson)
        );
    }
}
