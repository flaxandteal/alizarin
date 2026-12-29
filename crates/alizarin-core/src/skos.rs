//! SKOS RDF/XML Parser and Serializer
//!
//! Parses SKOS concept schemes from RDF/XML format into structures
//! compatible with Alizarin's StaticCollection format, and serializes
//! them back to SKOS RDF/XML.

use rio_api::model::{Literal, Subject, Term, Triple};
use rio_api::parser::TriplesParser;
use rio_xml::RdfXmlParser;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

// SKOS namespace URIs (documented for reference):
// - SKOS: http://www.w3.org/2004/02/skos/core#
// - RDF:  http://www.w3.org/1999/02/22-rdf-syntax-ns#
// - DCTERMS: http://purl.org/dc/terms/

// SKOS predicates
const SKOS_CONCEPT: &str = "http://www.w3.org/2004/02/skos/core#Concept";
const SKOS_CONCEPT_SCHEME: &str = "http://www.w3.org/2004/02/skos/core#ConceptScheme";
const SKOS_COLLECTION: &str = "http://www.w3.org/2004/02/skos/core#Collection";
const SKOS_PREF_LABEL: &str = "http://www.w3.org/2004/02/skos/core#prefLabel";
const SKOS_ALT_LABEL: &str = "http://www.w3.org/2004/02/skos/core#altLabel";
const SKOS_HIDDEN_LABEL: &str = "http://www.w3.org/2004/02/skos/core#hiddenLabel";
const SKOS_SCOPE_NOTE: &str = "http://www.w3.org/2004/02/skos/core#scopeNote";
const SKOS_DEFINITION: &str = "http://www.w3.org/2004/02/skos/core#definition";
const SKOS_NARROWER: &str = "http://www.w3.org/2004/02/skos/core#narrower";
const SKOS_BROADER: &str = "http://www.w3.org/2004/02/skos/core#broader";
const SKOS_MEMBER: &str = "http://www.w3.org/2004/02/skos/core#member";
const SKOS_IN_SCHEME: &str = "http://www.w3.org/2004/02/skos/core#inScheme";
const RDF_TYPE: &str = "http://www.w3.org/1999/02/22-rdf-syntax-ns#type";
const RDF_VALUE: &str = "http://www.w3.org/1999/02/22-rdf-syntax-ns#value";
const DCTERMS_TITLE: &str = "http://purl.org/dc/terms/title";
const DCTERMS_IDENTIFIER: &str = "http://purl.org/dc/terms/identifier";

/// A parsed SKOS concept.
///
/// Its alternative and hidden labels, scope notes and definitions are read
/// from JSON in any shape they're found in (see [`lenient_values`]): an
/// optional field in another shape is dropped, and named in `dropped`, rather
/// than failing the concept and so its whole collection.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(from = "RawSkosConcept")]
pub struct SkosConcept {
    pub id: String,
    #[serde(default)]
    pub uri: Option<String>,
    #[serde(
        rename = "prefLabels",
        serialize_with = "crate::sorted_serde::sorted_map"
    )]
    pub pref_labels: HashMap<String, SkosValue>,
    /// `skos:altLabel`s by language, in document order. Absent when empty, so
    /// a concept without them serialises as it did before they were read.
    #[serde(
        rename = "altLabels",
        default,
        skip_serializing_if = "HashMap::is_empty",
        serialize_with = "crate::sorted_serde::sorted_map"
    )]
    pub alt_labels: HashMap<String, Vec<SkosValue>>,
    /// `skos:hiddenLabel`s by language, in document order; absent when empty.
    #[serde(
        rename = "hiddenLabels",
        default,
        skip_serializing_if = "HashMap::is_empty",
        serialize_with = "crate::sorted_serde::sorted_map"
    )]
    pub hidden_labels: HashMap<String, Vec<SkosValue>>,
    /// `skos:scopeNote`s by language, in document order; absent when empty.
    #[serde(
        rename = "scopeNotes",
        default,
        skip_serializing_if = "HashMap::is_empty",
        serialize_with = "crate::sorted_serde::sorted_map"
    )]
    pub scope_notes: HashMap<String, Vec<SkosValue>>,
    /// `skos:definition`s by language, in document order; absent when empty.
    /// Kept apart from scope notes, as SKOS does: a definition is a complete
    /// explanation of the concept, a scope note a partial one.
    #[serde(
        default,
        skip_serializing_if = "HashMap::is_empty",
        serialize_with = "crate::sorted_serde::sorted_map"
    )]
    pub definitions: HashMap<String, Vec<SkosValue>>,
    pub source: Option<String>,
    #[serde(rename = "sortOrder")]
    pub sort_order: Option<i32>,
    pub children: Option<Vec<SkosConcept>>,
    /// The JSON fields read in a shape no label or note takes, so dropped
    /// (`"altLabels"`, ...): a loader reports them. Never serialised.
    #[serde(skip)]
    pub dropped: Vec<String>,
}

/// A [`SkosConcept`] as JSON gives it, its labels and notes not yet read.
#[derive(Deserialize)]
struct RawSkosConcept {
    id: String,
    #[serde(default)]
    uri: Option<String>,
    #[serde(rename = "prefLabels")]
    pref_labels: HashMap<String, SkosValue>,
    #[serde(rename = "altLabels", default)]
    alt_labels: Option<serde_json::Value>,
    #[serde(rename = "hiddenLabels", default)]
    hidden_labels: Option<serde_json::Value>,
    #[serde(rename = "scopeNotes", default)]
    scope_notes: Option<serde_json::Value>,
    #[serde(default)]
    definitions: Option<serde_json::Value>,
    #[serde(default)]
    source: Option<String>,
    #[serde(rename = "sortOrder", default)]
    sort_order: Option<i32>,
    #[serde(default)]
    children: Option<Vec<SkosConcept>>,
}

impl From<RawSkosConcept> for SkosConcept {
    fn from(raw: RawSkosConcept) -> Self {
        let mut dropped = Vec::new();
        let mut read = |field: &str, value: Option<serde_json::Value>| {
            lenient_values(&raw.id, value).unwrap_or_else(|| {
                dropped.push(field.to_string());
                HashMap::new()
            })
        };
        let alt_labels = read("altLabels", raw.alt_labels);
        let hidden_labels = read("hiddenLabels", raw.hidden_labels);
        let scope_notes = read("scopeNotes", raw.scope_notes);
        let definitions = read("definitions", raw.definitions);
        SkosConcept {
            id: raw.id,
            uri: raw.uri,
            pref_labels: raw.pref_labels,
            alt_labels,
            hidden_labels,
            scope_notes,
            definitions,
            source: raw.source,
            sort_order: raw.sort_order,
            children: raw.children,
            dropped,
        }
    }
}

/// A concept's labels or notes by language, from the shapes they're found
/// in: `{lang: [value]}` (alizarin's own), `{lang: value}`, or a bare value
/// (taken as English, as a translatable string's is). A value is a string
/// (`"Rock"`, or Arches' JSON literal `"{\"id\": ..., \"value\": ...}"`, as
/// in its SKOS), or an object with a `value` and maybe an `id` (alizarin's
/// `{id, value}`, Arches' string `{value, direction}`). A value without an id
/// takes one derived from the concept, language and text, as a parsed
/// label's. `None` for any other shape; absent or null is empty.
fn lenient_values(
    concept_id: &str,
    value: Option<serde_json::Value>,
) -> Option<HashMap<String, Vec<SkosValue>>> {
    use serde_json::Value;
    let one = |lang: &str, value: &Value| -> Option<SkosValue> {
        match value {
            Value::String(text) => {
                let (id, value) = parse_arches_label(text, concept_id, lang);
                Some(SkosValue { id, value })
            }
            Value::Object(fields) => {
                let text = fields.get("value")?.as_str()?;
                let id = match fields.get("id").and_then(Value::as_str) {
                    Some(id) if !id.is_empty() => id.to_string(),
                    _ => generate_value_id(concept_id, lang, text),
                };
                Some(SkosValue {
                    id,
                    value: text.to_string(),
                })
            }
            _ => None,
        }
    };
    let per_language = |lang: &str, value: &Value| -> Option<Vec<SkosValue>> {
        match value {
            Value::Array(items) => items.iter().map(|item| one(lang, item)).collect(),
            Value::Null => Some(Vec::new()),
            other => Some(vec![one(lang, other)?]),
        }
    };
    let mut values = HashMap::new();
    match value {
        None | Some(Value::Null) => {}
        Some(Value::Object(by_lang)) if !by_lang.contains_key("value") => {
            for (lang, value) in &by_lang {
                let read = per_language(lang, value)?;
                if !read.is_empty() {
                    values.insert(lang.clone(), read);
                }
            }
        }
        Some(bare) => {
            values.insert("en".to_string(), per_language("en", &bare)?);
        }
    }
    Some(values)
}

/// A simple value with id
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SkosValue {
    #[serde(default)]
    pub id: String,
    pub value: String,
}

/// The type of SKOS grouping structure
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum SkosNodeType {
    /// A ConceptScheme uses narrower/broader hierarchy
    #[default]
    ConceptScheme,
    /// A Collection uses flat member relationships (Arches-compatible)
    Collection,
}

/// A parsed SKOS collection/concept scheme
///
/// Deserializes from both the canonical format (with `__allConcepts`, `__values`)
/// and the Arches pkg format (with only `concepts` and no internal fields).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SkosCollection {
    pub id: String,
    #[serde(default)]
    pub uri: Option<String>,
    #[serde(
        rename = "prefLabels",
        serialize_with = "crate::sorted_serde::sorted_map"
    )]
    pub pref_labels: HashMap<String, SkosValue>,
    #[serde(
        rename = "altLabels",
        default,
        serialize_with = "crate::sorted_serde::sorted_map"
    )]
    pub alt_labels: HashMap<String, Vec<SkosValue>>,
    #[serde(
        rename = "scopeNotes",
        default,
        serialize_with = "crate::sorted_serde::sorted_map"
    )]
    pub scope_notes: HashMap<String, SkosValue>,
    /// The type of this grouping (ConceptScheme or Collection)
    #[serde(rename = "nodeType", default)]
    pub node_type: SkosNodeType,
    /// For ConceptScheme: hierarchical concepts (top-level with children)
    /// For Collection: flat member concepts (no hierarchy)
    #[serde(default, serialize_with = "crate::sorted_serde::sorted_map")]
    pub concepts: HashMap<String, SkosConcept>,
    #[serde(
        rename = "__allConcepts",
        default,
        serialize_with = "crate::sorted_serde::sorted_map"
    )]
    pub all_concepts: HashMap<String, SkosConcept>,
    #[serde(
        rename = "__values",
        default,
        serialize_with = "crate::sorted_serde::sorted_map"
    )]
    pub values: HashMap<String, SkosValue>,
}

impl SkosCollection {
    /// `concept <id>: <field>` for each field a concept in it dropped as
    /// unreadable (its [`SkosConcept::dropped`]), sorted, once each.
    pub fn dropped_fields(&self) -> Vec<String> {
        fn walk(concept: &SkosConcept, out: &mut std::collections::BTreeSet<String>) {
            for field in &concept.dropped {
                out.insert(format!("concept {}: {}", concept.id, field));
            }
            for child in concept.children.iter().flatten() {
                walk(child, out);
            }
        }
        let mut out = std::collections::BTreeSet::new();
        for concept in self.concepts.values().chain(self.all_concepts.values()) {
            walk(concept, &mut out);
        }
        out.into_iter().collect()
    }
}

/// Internal structure for collecting triples during parsing
#[derive(Debug, Default)]
struct ParsedData {
    /// URI -> type (Concept, ConceptScheme, or Collection)
    types: HashMap<String, String>,
    /// URI -> labels (predicate, value, language)
    labels: HashMap<String, Vec<(String, String, String)>>,
    /// URI -> scope notes (language, value)
    scope_notes: HashMap<String, Vec<(String, String)>>,
    /// URI -> definitions (language, value)
    definitions: HashMap<String, Vec<(String, String)>>,
    /// Each scope note or definition (subject, is a definition, note) in
    /// document order, until [`ParsedData::resolve_notes`] files them
    notes: Vec<(String, bool, NoteObject)>,
    /// Node (a URI, or `_:` and a blank node's id) -> its `rdf:value`s
    /// (language, value)
    values: HashMap<String, Vec<(String, String)>>,
    /// URI -> the field of each note it has with no text to keep
    textless_notes: HashMap<String, Vec<&'static str>>,
    /// URI -> narrower URIs (for ConceptScheme hierarchy)
    narrower: HashMap<String, Vec<String>>,
    /// URI -> broader URIs (for ConceptScheme hierarchy)
    broader: HashMap<String, Vec<String>>,
    /// Collection URI -> member URIs (for Collection membership)
    members: HashMap<String, Vec<String>>,
    /// URI -> scheme URIs
    in_scheme: HashMap<String, Vec<String>>,
    /// Scheme URI -> its titles (language, value), in document order
    scheme_titles: HashMap<String, Vec<(String, String)>>,
    /// URI -> identifier
    identifiers: HashMap<String, String>,
    /// URI -> sort order
    sort_orders: HashMap<String, i32>,
}

/// A note's object: a literal (language, value), or a resource (a URI, or
/// `_:` and a blank node's id) whose `rdf:value` holds its text.
#[derive(Debug)]
enum NoteObject {
    Text(String, String),
    Resource(String),
}

/// A literal's value and language ("en" without a tag).
fn literal_text(lit: Literal) -> (String, String) {
    match lit {
        Literal::LanguageTaggedString { value, language } => {
            (value.to_string(), language.to_string())
        }
        Literal::Simple { value } | Literal::Typed { value, .. } => {
            (value.to_string(), "en".to_string())
        }
    }
}

/// Extract UUID from URI or generate a deterministic one via UUID5.
fn extract_or_generate_id(uri: &str) -> String {
    use std::sync::OnceLock;

    static UUID_RE: OnceLock<regex_lite::Regex> = OnceLock::new();
    let uuid_regex = UUID_RE.get_or_init(|| {
        regex_lite::Regex::new(r"([0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12})")
            .unwrap()
    });

    // Use the LAST uuid in the URI, not the first. For hierarchical heritagedata
    // URIs like `.../schemes/<scheme-uuid>/concepts/<concept-uuid>` the entity's
    // own id is the most-specific (last) uuid; `captures()` returned the first
    // (the scheme), collapsing every concept in a scheme onto the scheme id and
    // leaving a single, coin-flipped survivor. For flat `<base>/<uuid>` URIs the
    // first and last match are the same, so existing lists are unaffected.
    if let Some(m) = uuid_regex.find_iter(uri).last() {
        return m.as_str().to_string();
    }

    // Generate deterministic UUID from URI using proper UUID v5
    uuid::Uuid::new_v5(&uuid::Uuid::NAMESPACE_URL, uri.as_bytes()).to_string()
}

/// Generate a value ID using UUID5 (delegates to rdm_namespace).
fn generate_value_id(concept_id: &str, lang: &str, value: &str) -> String {
    crate::rdm_namespace::generate_value_uuid(concept_id, value, lang).to_string()
}

/// Parse Arches-style JSON-wrapped label values
/// Arches labels can be: {"id": "uuid", "value": "label"} or just "label"
fn parse_arches_label(raw_value: &str, fallback_id: &str, lang: &str) -> (String, String) {
    // Try to parse as JSON object with id and value fields
    if let Ok(parsed) = serde_json::from_str::<serde_json::Value>(raw_value) {
        if let Some(obj) = parsed.as_object() {
            let id = obj
                .get("id")
                .and_then(|v| v.as_str())
                .map(|s| s.to_string())
                .unwrap_or_else(|| generate_value_id(fallback_id, lang, raw_value));
            let value = obj
                .get("value")
                .and_then(|v| v.as_str())
                .map(|s| s.to_string())
                .unwrap_or_else(|| raw_value.to_string());
            return (id, value);
        }
    }
    // Not JSON, treat as plain string
    (
        generate_value_id(fallback_id, lang, raw_value),
        raw_value.to_string(),
    )
}

impl ParsedData {
    fn process_triple(&mut self, triple: Triple) {
        let subject_uri = match triple.subject {
            Subject::NamedNode(n) => n.iri.to_string(),
            // A blank node is read only as a note's resource, for its text.
            Subject::BlankNode(b) if triple.predicate.iri == RDF_VALUE => format!("_:{}", b.id),
            _ => return,
        };

        let predicate = triple.predicate.iri;

        match predicate {
            RDF_TYPE => {
                if let Term::NamedNode(obj) = triple.object {
                    self.types.insert(subject_uri, obj.iri.to_string());
                }
            }
            SKOS_PREF_LABEL | SKOS_ALT_LABEL | SKOS_HIDDEN_LABEL => {
                if let Term::Literal(lit) = triple.object {
                    let (value, lang) = match lit {
                        Literal::Simple { value } => (value.to_string(), "en".to_string()),
                        Literal::LanguageTaggedString { value, language } => {
                            (value.to_string(), language.to_string())
                        }
                        Literal::Typed { value, .. } => (value.to_string(), "en".to_string()),
                    };
                    self.labels.entry(subject_uri).or_default().push((
                        predicate.to_string(),
                        value,
                        lang,
                    ));
                }
            }
            SKOS_NARROWER => {
                if let Term::NamedNode(obj) = triple.object {
                    self.narrower
                        .entry(subject_uri)
                        .or_default()
                        .push(obj.iri.to_string());
                }
            }
            SKOS_BROADER => {
                if let Term::NamedNode(obj) = triple.object {
                    self.broader
                        .entry(subject_uri)
                        .or_default()
                        .push(obj.iri.to_string());
                }
            }
            SKOS_MEMBER => {
                if let Term::NamedNode(obj) = triple.object {
                    self.members
                        .entry(subject_uri)
                        .or_default()
                        .push(obj.iri.to_string());
                }
            }
            SKOS_SCOPE_NOTE | SKOS_DEFINITION => {
                let note = match triple.object {
                    Term::Literal(lit) => {
                        let (value, lang) = literal_text(lit);
                        NoteObject::Text(lang, value)
                    }
                    // A note as a resource (SKOS allows either): its text is
                    // its rdf:value, found once every triple is read.
                    Term::NamedNode(n) => NoteObject::Resource(n.iri.to_string()),
                    Term::BlankNode(b) => NoteObject::Resource(format!("_:{}", b.id)),
                    _ => return,
                };
                self.notes
                    .push((subject_uri, predicate == SKOS_DEFINITION, note));
            }
            RDF_VALUE => {
                if let Term::Literal(lit) = triple.object {
                    let (value, lang) = literal_text(lit);
                    self.values
                        .entry(subject_uri)
                        .or_default()
                        .push((lang, value));
                }
            }
            SKOS_IN_SCHEME => {
                if let Term::NamedNode(obj) = triple.object {
                    self.in_scheme
                        .entry(subject_uri)
                        .or_default()
                        .push(obj.iri.to_string());
                }
            }
            DCTERMS_TITLE => {
                if let Term::Literal(lit) = triple.object {
                    let (value, lang) = literal_text(lit);
                    self.scheme_titles
                        .entry(subject_uri)
                        .or_default()
                        .push((lang, value));
                }
            }
            DCTERMS_IDENTIFIER => {
                if let Term::Literal(lit) = triple.object {
                    let value = match lit {
                        Literal::Simple { value } => value.to_string(),
                        Literal::LanguageTaggedString { value, .. } => value.to_string(),
                        Literal::Typed { value, .. } => value.to_string(),
                    };
                    self.identifiers.insert(subject_uri, value);
                }
            }
            _ => {
                // Check for sort order (various possible predicates)
                if predicate.contains("sortorder") || predicate.contains("sortOrder") {
                    if let Term::Literal(lit) = triple.object {
                        let value = match lit {
                            Literal::Simple { value } => value,
                            Literal::LanguageTaggedString { value, .. } => value,
                            Literal::Typed { value, .. } => value,
                        };
                        if let Ok(order) = value.parse::<i32>() {
                            self.sort_orders.insert(subject_uri, order);
                        }
                    }
                }
            }
        }
    }

    /// File each note under its subject, in document order: a literal as
    /// written, a resource as its `rdf:value`s, each in its own language.
    /// A resource with none (a link to a document, say) has no text to
    /// keep, so is recorded against its subject instead.
    fn resolve_notes(&mut self) {
        for (subject, definition, note) in std::mem::take(&mut self.notes) {
            let texts = match note {
                NoteObject::Text(lang, value) => vec![(lang, value)],
                NoteObject::Resource(node) => self.values.get(&node).cloned().unwrap_or_default(),
            };
            let (notes, field) = if definition {
                (&mut self.definitions, "definitions")
            } else {
                (&mut self.scope_notes, "scopeNotes")
            };
            if texts.is_empty() {
                self.textless_notes.entry(subject).or_default().push(field);
            } else {
                notes.entry(subject).or_default().extend(texts);
            }
        }
    }
}

/// Parse SKOS RDF/XML and return collections
pub fn parse_skos_to_collections(
    xml_content: &str,
    base_uri: &str,
) -> Result<Vec<SkosCollection>, String> {
    let mut data = ParsedData::default();

    // Parse base URI into Iri
    let base_iri =
        oxiri::Iri::parse(base_uri.to_string()).map_err(|e| format!("Invalid base URI: {}", e))?;

    // Parse RDF/XML
    let mut parser = RdfXmlParser::new(xml_content.as_bytes(), Some(base_iri));

    parser
        .parse_all(&mut |triple| {
            data.process_triple(triple);
            Ok(()) as Result<(), std::io::Error>
        })
        .map_err(|e| format!("RDF/XML parse error: {}", e))?;
    data.resolve_notes();

    // Find all concept schemes
    let scheme_uris: Vec<String> = data
        .types
        .iter()
        .filter(|(_, t)| *t == SKOS_CONCEPT_SCHEME)
        .map(|(uri, _)| uri.clone())
        .collect();

    // Find all concepts
    let concept_uris: Vec<String> = data
        .types
        .iter()
        .filter(|(_, t)| *t == SKOS_CONCEPT)
        .map(|(uri, _)| uri.clone())
        .collect();

    // Build concept map
    let mut all_concepts: HashMap<String, SkosConcept> = HashMap::new();

    for uri in &concept_uris {
        let id = extract_or_generate_id(uri);

        // Build prefLabels
        let mut pref_labels: HashMap<String, SkosValue> = HashMap::new();
        if let Some(labels) = data.labels.get(uri) {
            for (pred, value, lang) in labels {
                if pred == SKOS_PREF_LABEL {
                    let (label_id, label_value) = parse_arches_label(value, &id, lang);
                    pref_labels.insert(
                        lang.clone(),
                        SkosValue {
                            id: label_id,
                            value: label_value,
                        },
                    );
                }
            }
        }

        // If no prefLabel, use first available label (not a hidden one)
        if pref_labels.is_empty() {
            if let Some(labels) = data.labels.get(uri) {
                if let Some((_, value, lang)) =
                    labels.iter().find(|(pred, _, _)| pred != SKOS_HIDDEN_LABEL)
                {
                    let (label_id, label_value) = parse_arches_label(value, &id, lang);
                    pref_labels.insert(
                        lang.clone(),
                        SkosValue {
                            id: label_id,
                            value: label_value,
                        },
                    );
                }
            }
        }

        // Alternative and hidden labels and scope notes, by language in
        // document order, their ids as a prefLabel's.
        let mut alt_labels: HashMap<String, Vec<SkosValue>> = HashMap::new();
        let mut hidden_labels: HashMap<String, Vec<SkosValue>> = HashMap::new();
        let value = |raw: &str, lang: &str| {
            let (id, value) = parse_arches_label(raw, &id, lang);
            SkosValue { id, value }
        };
        for (pred, raw, lang) in data.labels.get(uri).into_iter().flatten() {
            let labels = match pred.as_str() {
                SKOS_ALT_LABEL => &mut alt_labels,
                SKOS_HIDDEN_LABEL => &mut hidden_labels,
                _ => continue,
            };
            labels
                .entry(lang.clone())
                .or_default()
                .push(value(raw, lang));
        }
        let notes = |by_uri: &HashMap<String, Vec<(String, String)>>| {
            let mut notes: HashMap<String, Vec<SkosValue>> = HashMap::new();
            for (lang, raw) in by_uri.get(uri).into_iter().flatten() {
                notes
                    .entry(lang.clone())
                    .or_default()
                    .push(value(raw, lang));
            }
            notes
        };
        let scope_notes = notes(&data.scope_notes);
        let definitions = notes(&data.definitions);

        let concept = SkosConcept {
            id: id.clone(),
            uri: Some(uri.clone()),
            pref_labels,
            alt_labels,
            hidden_labels,
            scope_notes,
            definitions,
            source: data.identifiers.get(uri).cloned().or(Some(uri.clone())),
            sort_order: data.sort_orders.get(uri).copied(),
            children: None,
            dropped: data
                .textless_notes
                .get(uri)
                .into_iter()
                .flatten()
                .map(|field| format!("{field} (a note resource with no rdf:value)"))
                .collect(),
        };

        all_concepts.insert(uri.clone(), concept);
    }

    // Build hierarchy - find narrower relationships
    // Use HashSet to deduplicate (both narrower and broader can specify the same relationship)
    let mut children_map: HashMap<String, HashSet<String>> = HashMap::new();
    for (parent_uri, narrower_uris) in &data.narrower {
        children_map
            .entry(parent_uri.clone())
            .or_default()
            .extend(narrower_uris.iter().cloned());
    }

    // Also build from broader relationships
    for (child_uri, broader_uris) in &data.broader {
        for parent_uri in broader_uris {
            children_map
                .entry(parent_uri.clone())
                .or_default()
                .insert(child_uri.clone());
        }
    }

    // Convert HashSet to Vec for the rest of the processing
    let children_map: HashMap<String, Vec<String>> = children_map
        .into_iter()
        .map(|(k, v)| (k, v.into_iter().collect()))
        .collect();

    // Find top-level concepts (not narrower of another *concept*).
    // Exclude scheme URIs from the parent set so that concepts listed as
    // skos:narrower of their ConceptScheme are still treated as top-level.
    let scheme_uri_set: HashSet<&String> = scheme_uris.iter().collect();
    let all_narrower: HashSet<String> = children_map
        .iter()
        .filter(|(parent, _)| !scheme_uri_set.contains(parent))
        .flat_map(|(_, children)| children.iter().cloned())
        .collect();

    // Recursive function to build concept with children
    fn build_concept_tree(
        uri: &str,
        all_concepts: &HashMap<String, SkosConcept>,
        children_map: &HashMap<String, Vec<String>>,
        _sort_orders: &HashMap<String, i32>,
    ) -> Option<SkosConcept> {
        let concept = all_concepts.get(uri)?;
        let mut result = concept.clone();

        if let Some(child_uris) = children_map.get(uri) {
            let mut children: Vec<SkosConcept> = child_uris
                .iter()
                .filter_map(|child_uri| {
                    build_concept_tree(child_uri, all_concepts, children_map, _sort_orders)
                })
                .collect();

            // Sort children by sort_order, then id (deterministic tiebreak)
            children.sort_by(|a, b| {
                a.sort_order
                    .unwrap_or(i32::MAX)
                    .cmp(&b.sort_order.unwrap_or(i32::MAX))
                    .then_with(|| a.id.cmp(&b.id))
            });

            if !children.is_empty() {
                result.children = Some(children);
            }
        }

        Some(result)
    }

    // Filter a concept tree to only include concepts that are members of the collection
    fn filter_concept_tree_to_members(
        concept: &SkosConcept,
        member_uris: &std::collections::HashSet<&String>,
    ) -> SkosConcept {
        let mut result = concept.clone();

        if let Some(ref children) = concept.children {
            let filtered_children: Vec<SkosConcept> = children
                .iter()
                .filter(|child| {
                    // Include child if it or any of its descendants is a member
                    let child_uri = child.uri.as_ref().unwrap_or(&child.id);
                    member_uris.contains(child_uri)
                        || member_uris.iter().any(|m| m.as_str() == child.id.as_str())
                })
                .map(|child| filter_concept_tree_to_members(child, member_uris))
                .collect();

            result.children = if filtered_children.is_empty() {
                None
            } else {
                Some(filtered_children)
            };
        }

        result
    }

    // Build collections
    let mut collections: Vec<SkosCollection> = Vec::new();

    for scheme_uri in &scheme_uris {
        let scheme_id = extract_or_generate_id(scheme_uri);
        // Its title in each language (a language's first), else its id.
        let titles = match data.scheme_titles.get(scheme_uri) {
            Some(titles) if !titles.is_empty() => titles.clone(),
            _ => vec![("en".to_string(), scheme_id.clone())],
        };

        // Find concepts in this scheme
        let scheme_concept_uris: Vec<&String> = data
            .in_scheme
            .iter()
            .filter(|(_, schemes)| schemes.contains(scheme_uri))
            .map(|(concept_uri, _)| concept_uri)
            .collect();

        // Find top-level concepts for this scheme
        let top_level: Vec<String> = scheme_concept_uris
            .iter()
            .filter(|uri| !all_narrower.contains(**uri))
            .map(|uri| (*uri).clone())
            .collect();

        // Build concept trees
        let mut concepts: HashMap<String, SkosConcept> = HashMap::new();
        for uri in &top_level {
            if let Some(concept) =
                build_concept_tree(uri, &all_concepts, &children_map, &data.sort_orders)
            {
                concepts.insert(concept.id.clone(), concept);
            }
        }

        let mut pref_labels = HashMap::new();
        for (lang, title) in titles {
            pref_labels
                .entry(lang.clone())
                .or_insert_with(|| SkosValue {
                    id: generate_value_id(&scheme_id, &lang, &title),
                    value: title,
                });
        }

        // Build alt_labels for this scheme
        let mut alt_labels: HashMap<String, Vec<SkosValue>> = HashMap::new();
        if let Some(labels) = data.labels.get(scheme_uri) {
            for (pred, value, lang) in labels {
                if pred == SKOS_ALT_LABEL {
                    alt_labels.entry(lang.clone()).or_default().push(SkosValue {
                        id: generate_value_id(&scheme_id, lang, value),
                        value: value.clone(),
                    });
                }
            }
        }

        // Build scope_notes for this scheme
        let mut scope_notes: HashMap<String, SkosValue> = HashMap::new();
        if let Some(notes) = data.scope_notes.get(scheme_uri) {
            for (lang, value) in notes {
                scope_notes.insert(
                    lang.clone(),
                    SkosValue {
                        id: generate_value_id(&scheme_id, lang, value),
                        value: value.clone(),
                    },
                );
            }
        }

        collections.push(SkosCollection {
            id: scheme_id,
            uri: Some(scheme_uri.clone()),
            pref_labels,
            alt_labels,
            scope_notes,
            node_type: SkosNodeType::ConceptScheme,
            concepts,
            all_concepts: HashMap::new(),
            values: HashMap::new(),
        });
    }

    // Find all SKOS Collections (distinct from ConceptSchemes)
    let collection_uris: Vec<String> = data
        .types
        .iter()
        .filter(|(_, t)| *t == SKOS_COLLECTION)
        .map(|(uri, _)| uri.clone())
        .collect();

    // Build SKOS Collections (flat member structure, no hierarchy)
    for collection_uri in &collection_uris {
        let collection_id = extract_or_generate_id(collection_uri);

        // Build prefLabels for the collection
        let mut pref_labels: HashMap<String, SkosValue> = HashMap::new();
        if let Some(labels) = data.labels.get(collection_uri) {
            for (pred, value, lang) in labels {
                if pred == SKOS_PREF_LABEL {
                    // Handle Arches JSON-wrapped labels: {"id": "...", "value": "..."}
                    let (label_id, label_value) = parse_arches_label(value, &collection_id, lang);
                    pref_labels.insert(
                        lang.clone(),
                        SkosValue {
                            id: label_id,
                            value: label_value,
                        },
                    );
                }
            }
        }

        // Build alt_labels for the collection
        let mut alt_labels: HashMap<String, Vec<SkosValue>> = HashMap::new();
        if let Some(labels) = data.labels.get(collection_uri) {
            for (pred, value, lang) in labels {
                if pred == SKOS_ALT_LABEL {
                    let (label_id, label_value) = parse_arches_label(value, &collection_id, lang);
                    alt_labels.entry(lang.clone()).or_default().push(SkosValue {
                        id: label_id,
                        value: label_value,
                    });
                }
            }
        }

        // Build scope_notes for the collection
        let mut scope_notes: HashMap<String, SkosValue> = HashMap::new();
        if let Some(notes) = data.scope_notes.get(collection_uri) {
            for (lang, value) in notes {
                let (note_id, note_value) = parse_arches_label(value, &collection_id, lang);
                scope_notes.insert(
                    lang.clone(),
                    SkosValue {
                        id: note_id,
                        value: note_value,
                    },
                );
            }
        }

        // Get member concepts - find top-level concepts that are members
        // Collections use member for membership but concepts can have hierarchy via narrower/broader
        // Arches sometimes uses skos:member on concepts within collections to express hierarchy
        // (instead of skos:narrower), so we recursively expand member URIs and treat concept-level
        // skos:member relationships as children.
        let mut concepts: HashMap<String, SkosConcept> = HashMap::new();
        if let Some(member_uris) = data.members.get(collection_uri) {
            // Recursively expand member URIs: if a member concept itself has skos:member
            // children, include those as members of the collection too
            let mut all_member_uris: Vec<String> = member_uris.clone();
            let mut seen: std::collections::HashSet<String> = member_uris.iter().cloned().collect();
            let mut i = 0;
            while i < all_member_uris.len() {
                if let Some(nested) = data.members.get(&all_member_uris[i]) {
                    for child in nested {
                        if seen.insert(child.clone()) {
                            all_member_uris.push(child.clone());
                        }
                    }
                }
                i += 1;
            }

            // Build extended children map: merge concept-level skos:member relationships
            // into the narrower/broader hierarchy so build_concept_tree can find them
            let mut collection_children_map = children_map.clone();
            for uri in &all_member_uris {
                if let Some(nested) = data.members.get(uri) {
                    let entry = collection_children_map.entry(uri.clone()).or_default();
                    for child in nested {
                        if !entry.contains(child) {
                            entry.push(child.clone());
                        }
                    }
                }
            }

            // Find member URIs that are top-level (not narrower of another member)
            let member_set: std::collections::HashSet<&String> = all_member_uris.iter().collect();
            let top_level_members: Vec<&String> = all_member_uris
                .iter()
                .filter(|uri| {
                    // This is a top-level member if no other member has it as narrower
                    !all_member_uris.iter().any(|other| {
                        if let Some(children) = collection_children_map.get(other.as_str()) {
                            children.contains(&(**uri).to_string())
                        } else {
                            false
                        }
                    })
                })
                .collect();

            for member_uri in top_level_members {
                if let Some(concept) = build_concept_tree(
                    member_uri,
                    &all_concepts,
                    &collection_children_map,
                    &data.sort_orders,
                ) {
                    // Filter children to only include those that are also members
                    let filtered_concept = filter_concept_tree_to_members(&concept, &member_set);
                    concepts.insert(filtered_concept.id.clone(), filtered_concept);
                }
            }
        }

        collections.push(SkosCollection {
            id: collection_id,
            uri: Some(collection_uri.clone()),
            pref_labels,
            alt_labels,
            scope_notes,
            node_type: SkosNodeType::Collection,
            concepts,
            all_concepts: HashMap::new(),
            values: HashMap::new(),
        });
    }

    // If no schemes or collections found, create default collection with all concepts
    if collections.is_empty() && !all_concepts.is_empty() {
        let top_level: Vec<String> = concept_uris
            .iter()
            .filter(|uri| !all_narrower.contains(*uri))
            .cloned()
            .collect();

        let mut concepts: HashMap<String, SkosConcept> = HashMap::new();
        for uri in &top_level {
            if let Some(concept) =
                build_concept_tree(uri, &all_concepts, &children_map, &data.sort_orders)
            {
                concepts.insert(concept.id.clone(), concept);
            }
        }

        let default_id = extract_or_generate_id(base_uri);
        let mut pref_labels = HashMap::new();
        pref_labels.insert(
            "en".to_string(),
            SkosValue {
                id: generate_value_id(&default_id, "en", "Imported Concepts"),
                value: "Imported Concepts".to_string(),
            },
        );

        collections.push(SkosCollection {
            id: default_id,
            uri: Some(base_uri.to_string()),
            pref_labels,
            alt_labels: HashMap::new(),
            scope_notes: HashMap::new(),
            node_type: SkosNodeType::ConceptScheme,
            concepts,
            all_concepts: HashMap::new(),
            values: HashMap::new(),
        });
    }

    Ok(collections)
}

// ============================================================================
// SKOS XML Writer
// ============================================================================

/// XML escape helper for attribute values (escapes quotes)
fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

/// XML escape helper for element content (quotes don't need escaping)
fn xml_escape_content(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

// =============================================================================
// Deterministic Sorting Helpers
// =============================================================================
// These ensure XML and JSON outputs are identical for the same input,
// enabling git diff comparisons.

/// Get sorted iterator over HashMap by key
fn sorted_by_key<K: Ord, V>(map: &HashMap<K, V>) -> Vec<(&K, &V)> {
    let mut entries: Vec<_> = map.iter().collect();
    entries.sort_by_key(|(k, _)| *k);
    entries
}

/// Get sorted children by ID
fn sorted_children(children: &Option<Vec<SkosConcept>>) -> Vec<&SkosConcept> {
    match children {
        Some(kids) => {
            let mut sorted: Vec<&SkosConcept> = kids.iter().collect();
            sorted.sort_by(|a, b| {
                a.sort_order
                    .unwrap_or(i32::MAX)
                    .cmp(&b.sort_order.unwrap_or(i32::MAX))
                    .then_with(|| a.id.cmp(&b.id))
            });
            sorted
        }
        None => vec![],
    }
}

/// Get concepts sorted by explicit `sortOrder` when present, then by id.
/// The id tiebreak keeps output deterministic even when sortOrder is unset.
fn sorted_concepts(concepts: &HashMap<String, SkosConcept>) -> Vec<&SkosConcept> {
    let mut sorted: Vec<_> = concepts.values().collect();
    sorted.sort_by(|a, b| {
        a.sort_order
            .unwrap_or(i32::MAX)
            .cmp(&b.sort_order.unwrap_or(i32::MAX))
            .then_with(|| a.id.cmp(&b.id))
    });
    sorted
}

/// Write a concept's alternative and hidden labels, scope notes and
/// definitions, by language, each language's in order.
fn write_concept_notes_xml(concept: &SkosConcept, output: &mut String) {
    for (tag, by_lang) in [
        ("altLabel", &concept.alt_labels),
        ("hiddenLabel", &concept.hidden_labels),
        ("scopeNote", &concept.scope_notes),
        ("definition", &concept.definitions),
    ] {
        for (lang, values) in sorted_by_key(by_lang) {
            for value in values {
                output.push_str(&format!(
                    "    <skos:{tag} xml:lang=\"{}\">{}</skos:{tag}>\n",
                    xml_escape(lang),
                    xml_escape_content(&value.value)
                ));
            }
        }
    }
}

/// Write a concept and its children recursively to XML
fn write_concept_xml(
    concept: &SkosConcept,
    scheme_uri: &str,
    base_uri: &str,
    parent_uri: Option<&str>,
    output: &mut String,
) {
    let concept_uri = match &concept.uri {
        Some(uri) if !uri.is_empty() => uri.clone(),
        _ => format!("{}{}", base_uri, concept.id),
    };

    output.push_str(&format!(
        "  <skos:Concept rdf:about=\"{}\">\n",
        xml_escape(&concept_uri)
    ));

    // Add inScheme
    output.push_str(&format!(
        "    <skos:inScheme rdf:resource=\"{}\"/>\n",
        xml_escape(scheme_uri)
    ));

    // Add broader (parent) relationship if this is a child concept
    if let Some(parent) = parent_uri {
        output.push_str(&format!(
            "    <skos:broader rdf:resource=\"{}\"/>\n",
            xml_escape(parent)
        ));
    }

    // Add prefLabels (sorted by language for deterministic output)
    for (lang, value) in sorted_by_key(&concept.pref_labels) {
        output.push_str(&format!(
            "    <skos:prefLabel xml:lang=\"{}\">{}</skos:prefLabel>\n",
            xml_escape(lang),
            xml_escape_content(&value.value)
        ));
    }
    write_concept_notes_xml(concept, output);

    // Add sort order if present
    if let Some(order) = concept.sort_order {
        output.push_str(&format!(
            "    <arches:sortorder rdf:datatype=\"http://www.w3.org/2001/XMLSchema#integer\">{}</arches:sortorder>\n",
            order
        ));
    }

    // Add identifier/source if present
    if let Some(ref source) = concept.source {
        output.push_str(&format!(
            "    <dcterms:identifier>{}</dcterms:identifier>\n",
            xml_escape_content(source)
        ));
    }

    // Add narrower relationships for children (sorted by ID for deterministic output)
    for child in sorted_children(&concept.children) {
        let child_uri = match &child.uri {
            Some(uri) if !uri.is_empty() => uri.clone(),
            _ => format!("{}{}", base_uri, child.id),
        };
        output.push_str(&format!(
            "    <skos:narrower rdf:resource=\"{}\"/>\n",
            xml_escape(&child_uri)
        ));
    }

    output.push_str("  </skos:Concept>\n");

    // Recursively write children (sorted by ID for deterministic output)
    for child in sorted_children(&concept.children) {
        write_concept_xml(child, scheme_uri, base_uri, Some(&concept_uri), output);
    }
}

/// Write a concept for a Collection (uses member relation but concepts can have hierarchy)
fn write_collection_concept_xml(
    concept: &SkosConcept,
    base_uri: &str,
    parent_uri: Option<&str>,
    output: &mut String,
) {
    let concept_uri = match &concept.uri {
        Some(uri) if !uri.is_empty() => uri.clone(),
        _ => format!("{}{}", base_uri, concept.id),
    };

    output.push_str(&format!(
        "  <skos:Concept rdf:about=\"{}\">\n",
        xml_escape(&concept_uri)
    ));

    // Add broader (parent) relationship if this is a child concept
    if let Some(parent) = parent_uri {
        output.push_str(&format!(
            "    <skos:broader rdf:resource=\"{}\"/>\n",
            xml_escape(parent)
        ));
    }

    // Add prefLabels (sorted by language for deterministic output)
    for (lang, value) in sorted_by_key(&concept.pref_labels) {
        output.push_str(&format!(
            "    <skos:prefLabel xml:lang=\"{}\">{}</skos:prefLabel>\n",
            xml_escape(lang),
            xml_escape_content(&value.value)
        ));
    }
    write_concept_notes_xml(concept, output);

    // Add sort order if present
    if let Some(order) = concept.sort_order {
        output.push_str(&format!(
            "    <arches:sortorder rdf:datatype=\"http://www.w3.org/2001/XMLSchema#integer\">{}</arches:sortorder>\n",
            order
        ));
    }

    // Add identifier/source if present
    if let Some(ref source) = concept.source {
        output.push_str(&format!(
            "    <dcterms:identifier>{}</dcterms:identifier>\n",
            xml_escape_content(source)
        ));
    }

    // Add narrower relationships for children (sorted by ID for deterministic output)
    for child in sorted_children(&concept.children) {
        let child_uri = match &child.uri {
            Some(uri) if !uri.is_empty() => uri.clone(),
            _ => format!("{}{}", base_uri, child.id),
        };
        output.push_str(&format!(
            "    <skos:narrower rdf:resource=\"{}\"/>\n",
            xml_escape(&child_uri)
        ));
    }

    output.push_str("  </skos:Concept>\n");

    // Recursively write children (sorted by ID for deterministic output)
    for child in sorted_children(&concept.children) {
        write_collection_concept_xml(child, base_uri, Some(&concept_uri), output);
    }
}

/// Collect all concept URIs from a concept tree (for member listing)
fn collect_all_concept_uris(concept: &SkosConcept, base_uri: &str, uris: &mut Vec<String>) {
    let concept_uri = match &concept.uri {
        Some(uri) if !uri.is_empty() => uri.clone(),
        _ => format!("{}{}", base_uri, concept.id),
    };
    uris.push(concept_uri);

    if let Some(ref children) = concept.children {
        for child in children {
            collect_all_concept_uris(child, base_uri, uris);
        }
    }
}

/// Serialize a SkosCollection to SKOS RDF/XML format
pub fn collection_to_skos_xml(collection: &SkosCollection, base_uri: &str) -> String {
    let mut output = String::new();

    // XML declaration and RDF root with namespaces
    output.push_str(
        r#"<?xml version="1.0" encoding="utf-8"?>
<rdf:RDF
  xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#"
  xmlns:skos="http://www.w3.org/2004/02/skos/core#"
  xmlns:dcterms="http://purl.org/dc/terms/"
  xmlns:arches="http://localhost:8000/"
>
"#,
    );

    // Build collection/scheme URI
    let entity_uri = collection
        .uri
        .clone()
        .unwrap_or_else(|| format!("{}{}", base_uri, collection.id));

    match collection.node_type {
        SkosNodeType::Collection => {
            // Write SKOS Collection (flat, member-based)
            output.push_str(&format!(
                "  <skos:Collection rdf:about=\"{}\">\n",
                xml_escape(&entity_uri)
            ));

            // Add prefLabels (sorted by language for deterministic output)
            for (lang, value) in sorted_by_key(&collection.pref_labels) {
                let json_value = serde_json::json!({
                    "id": value.id,
                    "value": value.value
                });
                output.push_str(&format!(
                    "    <skos:prefLabel xml:lang=\"{}\">{}</skos:prefLabel>\n",
                    xml_escape(lang),
                    xml_escape_content(&json_value.to_string())
                ));
            }

            // Add altLabels (sorted by language for deterministic output)
            for (lang, values) in sorted_by_key(&collection.alt_labels) {
                for value in values {
                    let json_value = serde_json::json!({
                        "id": value.id,
                        "value": value.value
                    });
                    output.push_str(&format!(
                        "    <skos:altLabel xml:lang=\"{}\">{}</skos:altLabel>\n",
                        xml_escape(lang),
                        xml_escape_content(&json_value.to_string())
                    ));
                }
            }

            // Add scopeNotes (sorted by language for deterministic output)
            for (lang, value) in sorted_by_key(&collection.scope_notes) {
                let json_value = serde_json::json!({
                    "id": value.id,
                    "value": value.value
                });
                output.push_str(&format!(
                    "    <skos:scopeNote xml:lang=\"{}\">{}</skos:scopeNote>\n",
                    xml_escape(lang),
                    xml_escape_content(&json_value.to_string())
                ));
            }

            // Add member references for ALL concepts (sorted for deterministic output)
            let mut all_concept_uris: Vec<String> = Vec::new();
            for concept in sorted_concepts(&collection.concepts) {
                collect_all_concept_uris(concept, base_uri, &mut all_concept_uris);
            }
            // Sort member URIs for deterministic output
            all_concept_uris.sort();
            for concept_uri in &all_concept_uris {
                output.push_str(&format!(
                    "    <skos:member>\n      <skos:Concept rdf:about=\"{}\"/>\n    </skos:member>\n",
                    xml_escape(concept_uri)
                ));
            }

            output.push_str("  </skos:Collection>\n");

            // Write the concept definitions (sorted by ID for deterministic output)
            for concept in sorted_concepts(&collection.concepts) {
                write_collection_concept_xml(concept, base_uri, None, &mut output);
            }
        }
        SkosNodeType::ConceptScheme => {
            // Write ConceptScheme (hierarchical, narrower/broader)
            output.push_str(&format!(
                "  <skos:ConceptScheme rdf:about=\"{}\">\n",
                xml_escape(&entity_uri)
            ));

            // Add title from prefLabels (sorted by language for deterministic output)
            for (lang, value) in sorted_by_key(&collection.pref_labels) {
                output.push_str(&format!(
                    "    <dcterms:title xml:lang=\"{}\">{}</dcterms:title>\n",
                    xml_escape(lang),
                    xml_escape_content(&value.value)
                ));
            }

            // Add altLabels (sorted by language for deterministic output)
            for (lang, values) in sorted_by_key(&collection.alt_labels) {
                for value in values {
                    output.push_str(&format!(
                        "    <skos:altLabel xml:lang=\"{}\">{}</skos:altLabel>\n",
                        xml_escape(lang),
                        xml_escape_content(&value.value)
                    ));
                }
            }

            // Add scopeNotes (sorted by language for deterministic output)
            for (lang, value) in sorted_by_key(&collection.scope_notes) {
                output.push_str(&format!(
                    "    <skos:scopeNote xml:lang=\"{}\">{}</skos:scopeNote>\n",
                    xml_escape(lang),
                    xml_escape_content(&value.value)
                ));
            }

            // Add hasTopConcept references for each top-level concept (sorted by ID)
            for concept in sorted_concepts(&collection.concepts) {
                let concept_uri = match &concept.uri {
                    Some(uri) if !uri.is_empty() => uri.clone(),
                    _ => format!("{}{}", base_uri, concept.id),
                };
                output.push_str(&format!(
                    "    <skos:hasTopConcept rdf:resource=\"{}\"/>\n",
                    xml_escape(&concept_uri)
                ));
            }

            output.push_str("  </skos:ConceptScheme>\n");

            // Write all top-level concepts (and their children recursively, sorted by ID)
            for concept in sorted_concepts(&collection.concepts) {
                write_concept_xml(concept, &entity_uri, base_uri, None, &mut output);
            }
        }
    }

    output.push_str("</rdf:RDF>\n");

    output
}

/// Serialize multiple SkosCollections to SKOS RDF/XML
pub fn collections_to_skos_xml(collections: &[SkosCollection], base_uri: &str) -> String {
    let mut output = String::new();

    // XML declaration and RDF root with namespaces
    output.push_str(
        r#"<?xml version="1.0" encoding="utf-8"?>
<rdf:RDF
  xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#"
  xmlns:skos="http://www.w3.org/2004/02/skos/core#"
  xmlns:dcterms="http://purl.org/dc/terms/"
  xmlns:arches="http://localhost:8000/"
>
"#,
    );

    for collection in collections {
        let entity_uri = collection
            .uri
            .clone()
            .unwrap_or_else(|| format!("{}{}", base_uri, collection.id));

        match collection.node_type {
            SkosNodeType::Collection => {
                // Write SKOS Collection
                output.push_str(&format!(
                    "  <skos:Collection rdf:about=\"{}\">\n",
                    xml_escape(&entity_uri)
                ));

                // Sorted by language for deterministic output
                for (lang, value) in sorted_by_key(&collection.pref_labels) {
                    let json_value = serde_json::json!({
                        "id": value.id,
                        "value": value.value
                    });
                    output.push_str(&format!(
                        "    <skos:prefLabel xml:lang=\"{}\">{}</skos:prefLabel>\n",
                        xml_escape(lang),
                        xml_escape_content(&json_value.to_string())
                    ));
                }

                // Sorted by language for deterministic output
                for (lang, values) in sorted_by_key(&collection.alt_labels) {
                    for value in values {
                        let json_value = serde_json::json!({
                            "id": value.id,
                            "value": value.value
                        });
                        output.push_str(&format!(
                            "    <skos:altLabel xml:lang=\"{}\">{}</skos:altLabel>\n",
                            xml_escape(lang),
                            xml_escape_content(&json_value.to_string())
                        ));
                    }
                }

                // Sorted by language for deterministic output
                for (lang, value) in sorted_by_key(&collection.scope_notes) {
                    let json_value = serde_json::json!({
                        "id": value.id,
                        "value": value.value
                    });
                    output.push_str(&format!(
                        "    <skos:scopeNote xml:lang=\"{}\">{}</skos:scopeNote>\n",
                        xml_escape(lang),
                        xml_escape_content(&json_value.to_string())
                    ));
                }

                // Add member references for ALL concepts (including nested children)
                // Collect from sorted concepts for deterministic output
                let mut all_concept_uris: Vec<String> = Vec::new();
                for concept in sorted_concepts(&collection.concepts) {
                    collect_all_concept_uris(concept, base_uri, &mut all_concept_uris);
                }
                // Sort the final list for deterministic output
                all_concept_uris.sort();
                for concept_uri in &all_concept_uris {
                    output.push_str(&format!(
                        "    <skos:member>\n      <skos:Concept rdf:about=\"{}\"/>\n    </skos:member>\n",
                        xml_escape(concept_uri)
                    ));
                }

                output.push_str("  </skos:Collection>\n");

                // Write the concept definitions (sorted by ID for deterministic output)
                for concept in sorted_concepts(&collection.concepts) {
                    write_collection_concept_xml(concept, base_uri, None, &mut output);
                }
            }
            SkosNodeType::ConceptScheme => {
                // Write ConceptScheme
                output.push_str(&format!(
                    "  <skos:ConceptScheme rdf:about=\"{}\">\n",
                    xml_escape(&entity_uri)
                ));

                // Sorted by language for deterministic output
                for (lang, value) in sorted_by_key(&collection.pref_labels) {
                    output.push_str(&format!(
                        "    <dcterms:title xml:lang=\"{}\">{}</dcterms:title>\n",
                        xml_escape(lang),
                        xml_escape_content(&value.value)
                    ));
                }

                // Sorted by language for deterministic output
                for (lang, values) in sorted_by_key(&collection.alt_labels) {
                    for value in values {
                        output.push_str(&format!(
                            "    <skos:altLabel xml:lang=\"{}\">{}</skos:altLabel>\n",
                            xml_escape(lang),
                            xml_escape_content(&value.value)
                        ));
                    }
                }

                // Sorted by language for deterministic output
                for (lang, value) in sorted_by_key(&collection.scope_notes) {
                    output.push_str(&format!(
                        "    <skos:scopeNote xml:lang=\"{}\">{}</skos:scopeNote>\n",
                        xml_escape(lang),
                        xml_escape_content(&value.value)
                    ));
                }

                // Add hasTopConcept references for each top-level concept (sorted by ID)
                for concept in sorted_concepts(&collection.concepts) {
                    let concept_uri = match &concept.uri {
                        Some(uri) if !uri.is_empty() => uri.clone(),
                        _ => format!("{}{}", base_uri, concept.id),
                    };
                    output.push_str(&format!(
                        "    <skos:hasTopConcept rdf:resource=\"{}\"/>\n",
                        xml_escape(&concept_uri)
                    ));
                }

                output.push_str("  </skos:ConceptScheme>\n");

                // Write concepts (sorted by ID for deterministic output)
                for concept in sorted_concepts(&collection.concepts) {
                    write_concept_xml(concept, &entity_uri, base_uri, None, &mut output);
                }
            }
        }
    }

    output.push_str("</rdf:RDF>\n");

    output
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEST_SKOS: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#"
         xmlns:skos="http://www.w3.org/2004/02/skos/core#"
         xmlns:dcterms="http://purl.org/dc/terms/">
  <skos:ConceptScheme rdf:about="http://example.org/scheme/1">
    <dcterms:title>Test Scheme</dcterms:title>
  </skos:ConceptScheme>
  <skos:Concept rdf:about="http://example.org/concept/1">
    <skos:inScheme rdf:resource="http://example.org/scheme/1"/>
    <skos:prefLabel xml:lang="en">Concept One</skos:prefLabel>
  </skos:Concept>
</rdf:RDF>"#;

    const TEST_SKOS_WITH_HIERARCHY: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#"
         xmlns:skos="http://www.w3.org/2004/02/skos/core#"
         xmlns:dcterms="http://purl.org/dc/terms/"
         xmlns:arches="http://localhost:8000/">
  <skos:ConceptScheme rdf:about="http://example.org/scheme/test-scheme">
    <dcterms:title>Hierarchical Test</dcterms:title>
  </skos:ConceptScheme>
  <skos:Concept rdf:about="http://example.org/concept/parent">
    <skos:inScheme rdf:resource="http://example.org/scheme/test-scheme"/>
    <skos:prefLabel xml:lang="en">Parent Concept</skos:prefLabel>
    <skos:prefLabel xml:lang="de">Elternkonzept</skos:prefLabel>
    <arches:sortorder rdf:datatype="http://www.w3.org/2001/XMLSchema#integer">0</arches:sortorder>
    <skos:narrower rdf:resource="http://example.org/concept/child1"/>
    <skos:narrower rdf:resource="http://example.org/concept/child2"/>
  </skos:Concept>
  <skos:Concept rdf:about="http://example.org/concept/child1">
    <skos:inScheme rdf:resource="http://example.org/scheme/test-scheme"/>
    <skos:broader rdf:resource="http://example.org/concept/parent"/>
    <skos:prefLabel xml:lang="en">Child One</skos:prefLabel>
    <arches:sortorder rdf:datatype="http://www.w3.org/2001/XMLSchema#integer">1</arches:sortorder>
  </skos:Concept>
  <skos:Concept rdf:about="http://example.org/concept/child2">
    <skos:inScheme rdf:resource="http://example.org/scheme/test-scheme"/>
    <skos:broader rdf:resource="http://example.org/concept/parent"/>
    <skos:prefLabel xml:lang="en">Child Two</skos:prefLabel>
    <arches:sortorder rdf:datatype="http://www.w3.org/2001/XMLSchema#integer">2</arches:sortorder>
  </skos:Concept>
</rdf:RDF>"#;

    // Regression: heritagedata scheme URIs carry TWO uuids —
    // `.../schemes/<scheme>/concepts/<concept>`. The concept's own id is the
    // LAST (most-specific) uuid; extracting the first collapsed every concept in
    // a scheme onto the scheme id (see extract_or_generate_id).
    #[test]
    fn test_extract_id_uses_last_uuid_in_hierarchical_uri() {
        let scheme = "8196a6cc-77df-4439-8b04-f5d13472a064";
        let concept = "c263f872-172d-4a02-9eae-32dc56b0ab5a";
        let uri = format!(
            "http://purl.org/heritagedata/schemes/{}/concepts/{}",
            scheme, concept
        );
        assert_eq!(
            extract_or_generate_id(&uri),
            concept,
            "must pick the concept uuid, not the scheme"
        );
        // Flat single-uuid URIs must be unaffected.
        assert_eq!(
            extract_or_generate_id(&format!("http://example.org/{}", scheme)),
            scheme
        );
    }

    // Regression: two concepts under one heritagedata scheme must both survive
    // (previously they collapsed to one nondeterministic survivor).
    #[test]
    fn test_heritagedata_scheme_concepts_do_not_collapse() {
        const SCHEME: &str =
            "http://purl.org/heritagedata/schemes/aaaaaaaa-aaaa-aaaa-aaaa-aaaaaaaaaaaa";
        let hd = format!(
            r#"<?xml version="1.0" encoding="utf-8"?>
<rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#"
         xmlns:skos="http://www.w3.org/2004/02/skos/core#">
  <skos:ConceptScheme rdf:about="{s}"/>
  <skos:Concept rdf:about="{s}/concepts/11111111-1111-1111-1111-111111111111">
    <skos:inScheme rdf:resource="{s}"/>
    <skos:prefLabel xml:lang="en">Funder A</skos:prefLabel>
  </skos:Concept>
  <skos:Concept rdf:about="{s}/concepts/22222222-2222-2222-2222-222222222222">
    <skos:inScheme rdf:resource="{s}"/>
    <skos:prefLabel xml:lang="en">Funder B</skos:prefLabel>
  </skos:Concept>
</rdf:RDF>"#,
            s = SCHEME
        );
        fn count(c: &SkosConcept) -> usize {
            1 + c
                .children
                .as_ref()
                .map_or(0, |ch| ch.iter().map(count).sum())
        }
        let cols = parse_skos_to_collections(&hd, "http://purl.org/heritagedata/").unwrap();
        let total: usize = cols
            .iter()
            .flat_map(|c| c.concepts.values().chain(c.all_concepts.values()))
            .map(count)
            .sum();
        // Both funder concepts must survive (previously collapsed to 1).
        assert!(total >= 2, "both concepts must survive, got {total}");
    }

    #[test]
    fn test_parse_skos() {
        let result = parse_skos_to_collections(TEST_SKOS, "http://example.org/");
        assert!(result.is_ok());
        let collections = result.unwrap();
        assert_eq!(collections.len(), 1);
        assert!(!collections[0].concepts.is_empty());
    }

    #[test]
    fn a_schemes_title_in_each_language_is_its_name_in_each() {
        let xml = TEST_SKOS.replace(
            "<dcterms:title>Test Scheme</dcterms:title>",
            r#"<dcterms:title xml:lang="ga">Scéim Tástála</dcterms:title>
    <dcterms:title xml:lang="ga">Scéim Eile</dcterms:title>
    <dcterms:title>Test Scheme</dcterms:title>"#,
        );
        let names = |xml: &str| -> Vec<(String, String)> {
            let collections = parse_skos_to_collections(xml, "http://example.org/").unwrap();
            let mut names: Vec<_> = collections[0]
                .pref_labels
                .iter()
                .map(|(lang, v)| (lang.clone(), v.value.clone()))
                .collect();
            names.sort();
            names
        };
        // Untagged is English, as it was; a language's first title is its.
        let read = names(&xml);
        assert_eq!(
            read,
            [
                ("en".to_string(), "Test Scheme".to_string()),
                ("ga".to_string(), "Scéim Tástála".to_string())
            ]
        );
        // And it writes and reads back the same.
        let collections = parse_skos_to_collections(&xml, "http://example.org/").unwrap();
        let again = collection_to_skos_xml(&collections[0], "http://example.org/");
        assert_eq!(names(&again), read);
    }

    #[test]
    fn test_parse_hierarchical_skos() {
        let result = parse_skos_to_collections(TEST_SKOS_WITH_HIERARCHY, "http://example.org/");
        assert!(result.is_ok());
        let collections = result.unwrap();
        assert_eq!(collections.len(), 1);

        let collection = &collections[0];
        // Should have one top-level concept (parent)
        assert_eq!(collection.concepts.len(), 1);

        // Find the parent concept
        let parent = collection.concepts.values().next().unwrap();
        assert!(parent.pref_labels.contains_key("en"));
        assert_eq!(parent.pref_labels["en"].value, "Parent Concept");

        // Parent should have 2 children
        assert!(parent.children.is_some());
        let children = parent.children.as_ref().unwrap();
        assert_eq!(children.len(), 2);

        // Children should be sorted by sort_order
        assert_eq!(children[0].pref_labels["en"].value, "Child One");
        assert_eq!(children[1].pref_labels["en"].value, "Child Two");
    }

    #[test]
    fn test_serialize_collection_to_xml() {
        // Create a simple collection
        let mut pref_labels = HashMap::new();
        pref_labels.insert(
            "en".to_string(),
            SkosValue {
                id: "label-1".to_string(),
                value: "Test Collection".to_string(),
            },
        );

        let mut concept_labels = HashMap::new();
        concept_labels.insert(
            "en".to_string(),
            SkosValue {
                id: "concept-label-1".to_string(),
                value: "Test Concept".to_string(),
            },
        );

        let concept = SkosConcept {
            id: "concept-1".to_string(),
            uri: Some("http://example.org/concept/1".to_string()),
            pref_labels: concept_labels,
            alt_labels: HashMap::new(),
            hidden_labels: HashMap::new(),
            scope_notes: HashMap::new(),
            source: Some("http://example.org/source/1".to_string()),
            sort_order: Some(0),
            children: None,
            ..Default::default()
        };

        let mut concepts = HashMap::new();
        concepts.insert("concept-1".to_string(), concept);

        let collection = SkosCollection {
            id: "collection-1".to_string(),
            uri: None,
            pref_labels,
            alt_labels: HashMap::new(),
            scope_notes: HashMap::new(),
            node_type: SkosNodeType::ConceptScheme,
            concepts,
            all_concepts: HashMap::new(),
            values: HashMap::new(),
        };

        let xml = collection_to_skos_xml(&collection, "http://example.org/");

        // Verify XML structure
        assert!(xml.contains("<?xml version=\"1.0\""));
        assert!(xml.contains("xmlns:skos=\"http://www.w3.org/2004/02/skos/core#\""));
        assert!(xml.contains("skos:ConceptScheme"));
        assert!(xml.contains("skos:Concept"));
        assert!(xml.contains("Test Collection"));
        assert!(xml.contains("Test Concept"));
        assert!(xml.contains("skos:prefLabel"));
        assert!(xml.contains("xml:lang=\"en\""));
    }

    #[test]
    fn test_serialize_hierarchical_collection() {
        // Create collection with nested concepts
        let mut pref_labels = HashMap::new();
        pref_labels.insert(
            "en".to_string(),
            SkosValue {
                id: "label-1".to_string(),
                value: "Hierarchical Collection".to_string(),
            },
        );

        let mut child_labels = HashMap::new();
        child_labels.insert(
            "en".to_string(),
            SkosValue {
                id: "child-label-1".to_string(),
                value: "Child Concept".to_string(),
            },
        );

        let child = SkosConcept {
            id: "child-1".to_string(),
            uri: Some("http://example.org/concept/child".to_string()),
            pref_labels: child_labels,
            alt_labels: HashMap::new(),
            hidden_labels: HashMap::new(),
            scope_notes: HashMap::new(),
            source: None,
            sort_order: Some(1),
            children: None,
            ..Default::default()
        };

        let mut parent_labels = HashMap::new();
        parent_labels.insert(
            "en".to_string(),
            SkosValue {
                id: "parent-label-1".to_string(),
                value: "Parent Concept".to_string(),
            },
        );

        let parent = SkosConcept {
            id: "parent-1".to_string(),
            uri: Some("http://example.org/concept/parent".to_string()),
            pref_labels: parent_labels,
            alt_labels: HashMap::new(),
            hidden_labels: HashMap::new(),
            scope_notes: HashMap::new(),
            source: None,
            sort_order: Some(0),
            children: Some(vec![child]),
            ..Default::default()
        };

        let mut concepts = HashMap::new();
        concepts.insert("parent-1".to_string(), parent);

        let collection = SkosCollection {
            id: "hier-collection".to_string(),
            uri: None,
            pref_labels,
            alt_labels: HashMap::new(),
            scope_notes: HashMap::new(),
            node_type: SkosNodeType::ConceptScheme,
            concepts,
            all_concepts: HashMap::new(),
            values: HashMap::new(),
        };

        let xml = collection_to_skos_xml(&collection, "http://example.org/");

        // Verify hierarchy is represented
        assert!(xml.contains("skos:narrower"));
        assert!(xml.contains("skos:broader"));
        assert!(xml.contains("Parent Concept"));
        assert!(xml.contains("Child Concept"));
    }

    #[test]
    fn test_xml_escape() {
        assert_eq!(xml_escape("test"), "test");
        assert_eq!(xml_escape("a < b"), "a &lt; b");
        assert_eq!(xml_escape("a > b"), "a &gt; b");
        assert_eq!(xml_escape("a & b"), "a &amp; b");
        assert_eq!(xml_escape("\"quoted\""), "&quot;quoted&quot;");
        assert_eq!(xml_escape("it's"), "it&apos;s");
        assert_eq!(
            xml_escape("<script>alert('xss')</script>"),
            "&lt;script&gt;alert(&apos;xss&apos;)&lt;/script&gt;"
        );
    }

    const TEST_SKOS_WITH_NOTES: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#"
         xmlns:skos="http://www.w3.org/2004/02/skos/core#"
         xmlns:dcterms="http://purl.org/dc/terms/">
  <skos:ConceptScheme rdf:about="http://example.org/scheme/1">
    <dcterms:title>Materials</dcterms:title>
  </skos:ConceptScheme>
  <skos:ConceptScheme rdf:about="http://example.org/scheme/2">
    <dcterms:title>Glazing</dcterms:title>
  </skos:ConceptScheme>
  <skos:Concept rdf:about="http://example.org/concept/1">
    <skos:inScheme rdf:resource="http://example.org/scheme/1"/>
    <skos:inScheme rdf:resource="http://example.org/scheme/2"/>
    <skos:prefLabel xml:lang="en">acrylic glass</skos:prefLabel>
    <skos:altLabel xml:lang="en">perspex</skos:altLabel>
    <skos:altLabel xml:lang="en">plexiglas</skos:altLabel>
    <skos:altLabel xml:lang="ga">gloine aicrileach</skos:altLabel>
    <skos:hiddenLabel xml:lang="en">perpsex</skos:hiddenLabel>
    <skos:scopeNote xml:lang="en">A transparent thermoplastic, often used in place of glass.</skos:scopeNote>
  </skos:Concept>
  <skos:Concept rdf:about="http://example.org/concept/2">
    <skos:inScheme rdf:resource="http://example.org/scheme/1"/>
    <skos:prefLabel xml:lang="en">obsidian</skos:prefLabel>
  </skos:Concept>
</rdf:RDF>"#;

    /// A concept's alternative, hidden labels and scope notes as (lang, text).
    fn notes(concept: &SkosConcept) -> [Vec<(String, String)>; 3] {
        [
            &concept.alt_labels,
            &concept.hidden_labels,
            &concept.scope_notes,
        ]
        .map(|by_lang| {
            sorted_by_key(by_lang)
                .into_iter()
                .flat_map(|(lang, values)| values.iter().map(|v| (lang.clone(), v.value.clone())))
                .collect()
        })
    }

    fn acrylic(collection: &SkosCollection) -> &SkosConcept {
        collection
            .concepts
            .values()
            .find(|c| c.pref_labels["en"].value == "acrylic glass")
            .expect("the concept")
    }

    #[test]
    fn a_concepts_alt_and_hidden_labels_and_scope_notes_are_kept() {
        let collections =
            parse_skos_to_collections(TEST_SKOS_WITH_NOTES, "http://example.org/").unwrap();
        assert_eq!(collections.len(), 2);
        let en = |s: &str| ("en".to_string(), s.to_string());
        let expected = [
            vec![
                en("perspex"),
                en("plexiglas"),
                ("ga".to_string(), "gloine aicrileach".to_string()),
            ],
            vec![en("perpsex")],
            vec![en(
                "A transparent thermoplastic, often used in place of glass.",
            )],
        ];
        // In both collections the concept is in.
        for collection in &collections {
            let concept = acrylic(collection);
            assert_eq!(notes(concept), expected, "in {}", collection.id);
            // Ids as a prefLabel's: derived from the concept, language and text.
            assert_eq!(
                concept.alt_labels["en"][0].id,
                generate_value_id(&concept.id, "en", "perspex")
            );
        }

        // XML → collection → XML → collection keeps them, ids and all.
        for collection in &collections {
            let xml = collection_to_skos_xml(collection, "http://example.org/");
            let again = parse_skos_to_collections(&xml, "http://example.org/").unwrap();
            let (before, after) = (acrylic(collection), acrylic(&again[0]));
            assert_eq!(notes(after), expected);
            assert_eq!(before.alt_labels["ga"][0].id, after.alt_labels["ga"][0].id);
            assert_eq!(
                serde_json::to_value(before).unwrap(),
                serde_json::to_value(after).unwrap()
            );
        }

        // As the RDM cache's concept: label strings, one scope note per language.
        let rdm = crate::rdm_cache::skos_to_rdm_collection(&collections[0]);
        let cached = rdm.get_concept(&acrylic(&collections[0]).id).unwrap();
        assert_eq!(cached.alt_labels["en"], vec!["perspex", "plexiglas"]);
        assert_eq!(cached.hidden_labels["en"], vec!["perpsex"]);
        assert_eq!(
            cached.scope_note["en"],
            "A transparent thermoplastic, often used in place of glass."
        );
        // A hidden label finds nothing by label, so it can't write a value.
        assert!(rdm.find_by_label("perpsex").is_none());
        assert_eq!(rdm.find_by_label("perspex").unwrap().id, cached.id);

        // And back, with the same ids; and on to XML and in again.
        let back = crate::rdm_cache::rdm_to_skos_collection(&rdm, "ConceptScheme");
        let (before, after) = (acrylic(&collections[0]), acrylic(&back));
        assert_eq!(after.alt_labels["en"][1].id, before.alt_labels["en"][1].id);
        for (a, b) in [
            (&after.hidden_labels, &before.hidden_labels),
            (&after.scope_notes, &before.scope_notes),
        ] {
            assert_eq!(
                serde_json::to_value(a).unwrap(),
                serde_json::to_value(b).unwrap()
            );
        }
        let xml = collection_to_skos_xml(&back, "http://example.org/");
        let again = parse_skos_to_collections(&xml, "http://example.org/").unwrap();
        assert_eq!(notes(acrylic(&again[0]))[1], expected[1]);
    }

    const TEST_SKOS_WITH_DEFINITIONS: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#"
         xmlns:skos="http://www.w3.org/2004/02/skos/core#"
         xmlns:dcterms="http://purl.org/dc/terms/">
  <skos:ConceptScheme rdf:about="http://example.org/scheme/1">
    <dcterms:title>Materials</dcterms:title>
  </skos:ConceptScheme>
  <skos:Concept rdf:about="http://example.org/concept/1">
    <skos:inScheme rdf:resource="http://example.org/scheme/1"/>
    <skos:prefLabel xml:lang="en">acrylic glass</skos:prefLabel>
    <skos:scopeNote xml:lang="en">Sheet or moulded forms.</skos:scopeNote>
    <skos:definition xml:lang="en">A transparent thermoplastic.</skos:definition>
    <skos:scopeNote xml:lang="en">Not glass, despite the name.</skos:scopeNote>
  </skos:Concept>
  <skos:Concept rdf:about="http://example.org/concept/2">
    <skos:inScheme rdf:resource="http://example.org/scheme/1"/>
    <skos:prefLabel xml:lang="en">obsidian</skos:prefLabel>
    <skos:definition xml:lang="en">Volcanic glass.</skos:definition>
    <skos:definition xml:lang="ga">Gloine bholcánach.</skos:definition>
  </skos:Concept>
</rdf:RDF>"#;

    #[test]
    fn a_note_written_as_a_resource_is_read_as_its_rdf_value() {
        let xml = r#"<?xml version="1.0" encoding="utf-8"?>
<rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#"
         xmlns:skos="http://www.w3.org/2004/02/skos/core#"
         xmlns:dcterms="http://purl.org/dc/terms/">
  <skos:ConceptScheme rdf:about="http://example.org/scheme/1">
    <dcterms:title>Materials</dcterms:title>
  </skos:ConceptScheme>
  <skos:Concept rdf:about="http://example.org/concept/1">
    <skos:inScheme rdf:resource="http://example.org/scheme/1"/>
    <skos:prefLabel xml:lang="en">flint</skos:prefLabel>
    <skos:scopeNote xml:lang="en">A literal note.</skos:scopeNote>
    <skos:scopeNote rdf:parseType="Resource">
      <rdf:value xml:lang="en">A blank node's note.</rdf:value>
      <dcterms:creator>Someone</dcterms:creator>
    </skos:scopeNote>
    <skos:scopeNote rdf:resource="http://example.org/docs/guide.pdf"/>
    <skos:definition rdf:resource="http://example.org/notes/d1"/>
    <skos:scopeNote xml:lang="en">Another literal.</skos:scopeNote>
  </skos:Concept>
  <rdf:Description rdf:about="http://example.org/notes/d1">
    <rdf:value xml:lang="en">A hard grey rock.</rdf:value>
    <rdf:value xml:lang="ga">Carraig chrua liath.</rdf:value>
  </rdf:Description>
</rdf:RDF>"#;
        let collections = parse_skos_to_collections(xml, "http://example.org/").unwrap();
        let flint = named(&collections[0], "flint");
        // In document order, each resource as its rdf:value, by language.
        assert_eq!(
            texts(&flint.scope_notes, "en"),
            [
                "A literal note.",
                "A blank node's note.",
                "Another literal."
            ]
        );
        assert_eq!(texts(&flint.definitions, "en"), ["A hard grey rock."]);
        assert_eq!(texts(&flint.definitions, "ga"), ["Carraig chrua liath."]);
        // The document link has no text: dropped, and said so.
        assert_eq!(
            flint.dropped,
            ["scopeNotes (a note resource with no rdf:value)"]
        );
        // The rdf:value's node is no concept of its own.
        assert_eq!(collections[0].concepts.len(), 1);
        // Written back as literals.
        let out = collection_to_skos_xml(&collections[0], "http://example.org/");
        assert!(
            out.contains("<skos:definition xml:lang=\"ga\">Carraig chrua liath.</skos:definition>")
        );
    }

    fn texts(by_lang: &HashMap<String, Vec<SkosValue>>, lang: &str) -> Vec<String> {
        by_lang[lang].iter().map(|v| v.value.clone()).collect()
    }

    fn named<'a>(collection: &'a SkosCollection, label: &str) -> &'a SkosConcept {
        collection
            .concepts
            .values()
            .find(|c| c.pref_labels["en"].value == label)
            .expect("the concept")
    }

    #[test]
    fn definitions_are_kept_apart_from_every_scope_note() {
        let collections =
            parse_skos_to_collections(TEST_SKOS_WITH_DEFINITIONS, "http://example.org/").unwrap();
        let (acrylic, obsidian) = (
            named(&collections[0], "acrylic glass"),
            named(&collections[0], "obsidian"),
        );
        // Both scope notes, in order, and the definition on its own.
        assert_eq!(
            texts(&acrylic.scope_notes, "en"),
            ["Sheet or moulded forms.", "Not glass, despite the name."]
        );
        assert_eq!(
            texts(&acrylic.definitions, "en"),
            ["A transparent thermoplastic."]
        );
        // A definition and no scope note: no scope note.
        assert!(obsidian.scope_notes.is_empty());
        assert_eq!(texts(&obsidian.definitions, "ga"), ["Gloine bholcánach."]);
        assert_eq!(
            obsidian.definitions["en"][0].id,
            generate_value_id(&obsidian.id, "en", "Volcanic glass.")
        );

        // XML out (as skos:definition) and in again.
        let xml = collection_to_skos_xml(&collections[0], "http://example.org/");
        assert!(xml.contains("<skos:definition xml:lang=\"en\">Volcanic glass.</skos:definition>"));
        let again = parse_skos_to_collections(&xml, "http://example.org/").unwrap();
        for label in ["acrylic glass", "obsidian"] {
            assert_eq!(
                serde_json::to_value(named(&collections[0], label)).unwrap(),
                serde_json::to_value(named(&again[0], label)).unwrap()
            );
        }

        // The RDM cache's concept: every note, the first as `scopeNote`, and
        // the definitions; and back, with the same ids.
        let rdm = crate::rdm_cache::skos_to_rdm_collection(&collections[0]);
        let cached = rdm.get_concept(&acrylic.id).unwrap();
        assert_eq!(cached.scope_note["en"], "Sheet or moulded forms.");
        assert_eq!(cached.scope_notes["en"].len(), 2);
        assert_eq!(cached.definitions["en"], ["A transparent thermoplastic."]);
        let back = crate::rdm_cache::rdm_to_skos_collection(&rdm, "ConceptScheme");
        for label in ["acrylic glass", "obsidian"] {
            let (before, after) = (named(&collections[0], label), named(&back, label));
            for (a, b) in [
                (&after.scope_notes, &before.scope_notes),
                (&after.definitions, &before.definitions),
            ] {
                assert_eq!(
                    serde_json::to_value(a).unwrap(),
                    serde_json::to_value(b).unwrap()
                );
            }
        }
    }

    #[test]
    fn rdm_json_names_every_scope_note_only_when_a_language_has_more_than_one() {
        let collections =
            parse_skos_to_collections(TEST_SKOS_WITH_DEFINITIONS, "http://example.org/").unwrap();
        let rdm = crate::rdm_cache::skos_to_rdm_collection(&collections[0]);
        let json = serde_json::to_value(&rdm).unwrap();
        let concept = |label: &str| {
            json["concepts"]
                .as_array()
                .unwrap()
                .iter()
                .find(|c| c["pref_label"]["en"]["value"] == label)
                .unwrap()
                .clone()
        };
        let acrylic = concept("acrylic glass");
        assert_eq!(acrylic["scopeNote"]["en"], "Sheet or moulded forms.");
        assert_eq!(
            acrylic["scopeNotes"]["en"][1],
            "Not glass, despite the name."
        );
        // None, or one per language: as RDM JSON was.
        let obsidian = concept("obsidian");
        assert!(obsidian.get("scopeNotes").is_none(), "{obsidian}");
        assert_eq!(obsidian["definitions"]["ga"][0], "Gloine bholcánach.");

        // Read back: one note per language fills `scope_notes` from
        // `scopeNote`, and several keep their order.
        let read: crate::rdm_cache::RdmCollection = serde_json::from_value(json).unwrap();
        let acrylic = read
            .get_concept(&named(&collections[0], "acrylic glass").id)
            .unwrap();
        assert_eq!(acrylic.scope_notes["en"][1], "Not glass, despite the name.");
        let one: crate::rdm_cache::RdmCollection = serde_json::from_value(serde_json::json!({
            "id": "c", "concepts": [{"id": "k", "prefLabel": {"en": "K"}, "scopeNote": {"en": "N"}}]
        }))
        .unwrap();
        assert_eq!(one.get_concept("k").unwrap().scope_notes["en"], ["N"]);
    }

    #[test]
    fn a_concepts_labels_and_notes_are_read_in_every_shape_found() {
        let collection: SkosCollection = serde_json::from_value(serde_json::json!({
            "id": "c",
            "prefLabels": {"en": {"id": "p", "value": "Materials"}},
            "concepts": {
                "k": {
                    "id": "k",
                    "prefLabels": {"en": {"id": "kp", "value": "stone"}},
                    // The RDM form: strings per language.
                    "altLabels": {"en": ["rock", "pebble"]},
                    // One string per language, as a translatable string.
                    "hiddenLabels": {"en": "stoen"},
                    // Arches' string, and its JSON literal (as in its SKOS).
                    "scopeNotes": {
                        "en": {"value": "Mineral matter.", "direction": "ltr"},
                        "ga": "{\"id\": \"sn-ga\", \"value\": \"Ábhar mianrach.\"}"
                    },
                    // A bare string: English.
                    "definitions": "Naturally occurring solid."
                },
                "j": {
                    "id": "j",
                    "prefLabels": {"en": {"id": "jp", "value": "sand"}},
                    "altLabels": {"en": [{"id": "ja", "value": "grit"}]},
                    // No shape a label takes: dropped, not the collection.
                    "hiddenLabels": {"en": 42},
                    "scopeNotes": [["no"]]
                }
            }
        }))
        .expect("the collection loads");
        let stone = &collection.concepts["k"];
        assert_eq!(texts(&stone.alt_labels, "en"), ["rock", "pebble"]);
        assert_eq!(
            stone.alt_labels["en"][1].id,
            generate_value_id("k", "en", "pebble")
        );
        assert_eq!(texts(&stone.hidden_labels, "en"), ["stoen"]);
        assert_eq!(texts(&stone.scope_notes, "en"), ["Mineral matter."]);
        assert_eq!(stone.scope_notes["ga"][0].id, "sn-ga");
        assert_eq!(texts(&stone.scope_notes, "ga"), ["Ábhar mianrach."]);
        assert_eq!(
            texts(&stone.definitions, "en"),
            ["Naturally occurring solid."]
        );
        assert!(stone.dropped.is_empty());

        let sand = &collection.concepts["j"];
        assert_eq!(sand.alt_labels["en"][0].id, "ja");
        assert!(sand.hidden_labels.is_empty() && sand.scope_notes.is_empty());
        assert_eq!(sand.dropped, ["hiddenLabels", "scopeNotes"]);
        // What it serialises is alizarin's own shape, and never `dropped`.
        let json = serde_json::to_value(stone).unwrap();
        assert_eq!(json["altLabels"]["en"][0]["value"], "rock");
        assert!(json.get("dropped").is_none());
    }

    #[test]
    fn a_loader_reports_the_files_it_skipped_and_the_fields_it_dropped() {
        let dir = std::env::temp_dir().join(format!("alizarin-skos-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let concept = |hidden: serde_json::Value| {
            serde_json::json!({
                "id": "c", "prefLabels": {"en": {"id": "p", "value": "C"}},
                "concepts": {"k": {"id": "k", "prefLabels": {"en": {"id": "kp", "value": "K"}},
                                   "hiddenLabels": hidden}}
            })
        };
        std::fs::write(
            dir.join("a-good.json"),
            concept(serde_json::json!({"en": ["x"]})).to_string(),
        )
        .unwrap();
        let mut odd = concept(serde_json::json!(7));
        odd["id"] = "d".into();
        std::fs::write(dir.join("b-odd.json"), odd.to_string()).unwrap();
        std::fs::write(dir.join("c-broken.json"), "{\"id\": \"e\"}").unwrap();
        std::fs::write(dir.join("d-broken.xml"), "<rdf:RDF").unwrap();

        let load = crate::loader::load_collections_from_dir_reporting(
            dir.to_str().unwrap(),
            "http://example.org/",
        )
        .unwrap();
        std::fs::remove_dir_all(&dir).unwrap();
        let ids: Vec<_> = load.collections.iter().map(|c| c.id.as_str()).collect();
        assert_eq!(ids, ["c", "d"]);
        let names = |files: &[(std::path::PathBuf, String)]| -> Vec<String> {
            files
                .iter()
                .map(|(file, _)| file.file_name().unwrap().to_string_lossy().into_owned())
                .collect()
        };
        assert_eq!(names(&load.skipped), ["c-broken.json", "d-broken.xml"]);
        assert!(
            load.skipped[0].1.contains("prefLabels"),
            "{:?}",
            load.skipped
        );
        assert_eq!(names(&load.dropped), ["b-odd.json"]);
        assert_eq!(load.dropped[0].1, "concept k: hiddenLabels");
    }

    #[test]
    fn a_hidden_label_reaches_the_rdm_cache_from_skos_json() {
        let collections =
            parse_skos_to_collections(TEST_SKOS_WITH_NOTES, "http://example.org/").unwrap();
        // Materials, which has both concepts.
        let materials = collections.iter().find(|c| c.concepts.len() == 2).unwrap();
        let json = serde_json::to_string(materials).unwrap();
        let from_json: SkosCollection = serde_json::from_str(&json).unwrap();
        let mut cache = crate::rdm_cache::RdmCache::new();
        cache.add_from_skos_collections(&[from_json]);
        let rdm = cache.get_collection(&materials.id).unwrap();
        let cached = rdm.get_concept(&acrylic(materials).id).unwrap();
        assert_eq!(cached.hidden_labels["en"], vec!["perpsex"]);

        // A concept without them: its RDM JSON has no hiddenLabels key.
        let json = serde_json::to_value(rdm.find_by_label("obsidian").unwrap()).unwrap();
        assert!(json.get("hiddenLabels").is_none());
        assert!(json.get("altLabels").is_some());
    }

    #[test]
    fn a_concept_without_them_serialises_without_them() {
        let collections =
            parse_skos_to_collections(TEST_SKOS_WITH_NOTES, "http://example.org/").unwrap();
        let obsidian = collections
            .iter()
            .flat_map(|c| c.concepts.values())
            .find(|c| c.pref_labels["en"].value == "obsidian")
            .unwrap();
        let json = serde_json::to_value(obsidian).unwrap();
        let keys: Vec<&String> = json.as_object().unwrap().keys().collect();
        assert_eq!(
            keys,
            ["children", "id", "prefLabels", "sortOrder", "source", "uri"]
        );
    }

    #[test]
    fn test_round_trip_simple() {
        // Parse -> Serialize -> Parse should preserve data
        let result = parse_skos_to_collections(TEST_SKOS, "http://example.org/");
        assert!(result.is_ok());
        let collections = result.unwrap();
        assert_eq!(collections.len(), 1);

        // Serialize back to XML
        let xml = collection_to_skos_xml(&collections[0], "http://example.org/");

        // Parse again
        let result2 = parse_skos_to_collections(&xml, "http://example.org/");
        assert!(result2.is_ok());
        let collections2 = result2.unwrap();
        assert_eq!(collections2.len(), 1);

        // Verify concept count matches
        assert_eq!(
            collections[0].concepts.len(),
            collections2[0].concepts.len()
        );

        // Verify concept labels are preserved
        for (id, concept) in &collections[0].concepts {
            // Find matching concept in round-tripped collection
            let found = collections2[0].concepts.values().find(|c| {
                c.pref_labels
                    .values()
                    .any(|v| concept.pref_labels.values().any(|v2| v.value == v2.value))
            });
            assert!(
                found.is_some(),
                "Concept with id {} not found after round-trip",
                id
            );
        }
    }

    #[test]
    fn test_round_trip_hierarchical() {
        // Parse hierarchical SKOS
        let result = parse_skos_to_collections(TEST_SKOS_WITH_HIERARCHY, "http://example.org/");
        assert!(result.is_ok());
        let collections = result.unwrap();

        // Serialize
        let xml = collection_to_skos_xml(&collections[0], "http://example.org/");

        // Parse again
        let result2 = parse_skos_to_collections(&xml, "http://example.org/");
        assert!(result2.is_ok());
        let collections2 = result2.unwrap();

        // Should still have 1 top-level concept
        assert_eq!(collections2[0].concepts.len(), 1);

        // Should still have children
        let parent = collections2[0].concepts.values().next().unwrap();
        assert!(parent.children.is_some());

        let children = parent.children.as_ref().unwrap();
        assert_eq!(children.len(), 2);

        // Children labels preserved
        let child_labels: Vec<&str> = children
            .iter()
            .filter_map(|c| c.pref_labels.get("en").map(|v| v.value.as_str()))
            .collect();
        assert!(child_labels.contains(&"Child One"));
        assert!(child_labels.contains(&"Child Two"));
    }

    #[test]
    fn test_round_trip_multilingual() {
        // Parse with multiple languages
        let result = parse_skos_to_collections(TEST_SKOS_WITH_HIERARCHY, "http://example.org/");
        assert!(result.is_ok());
        let collections = result.unwrap();

        let parent = collections[0].concepts.values().next().unwrap();
        // Original should have both en and de labels
        assert!(parent.pref_labels.contains_key("en"));
        assert!(parent.pref_labels.contains_key("de"));
        assert_eq!(parent.pref_labels["de"].value, "Elternkonzept");

        // Serialize and parse again
        let xml = collection_to_skos_xml(&collections[0], "http://example.org/");
        let result2 = parse_skos_to_collections(&xml, "http://example.org/");
        assert!(result2.is_ok());
        let collections2 = result2.unwrap();

        let parent2 = collections2[0].concepts.values().next().unwrap();
        // Should preserve both languages
        assert!(parent2.pref_labels.contains_key("en"));
        assert!(parent2.pref_labels.contains_key("de"));
        assert_eq!(parent2.pref_labels["de"].value, "Elternkonzept");
    }

    // ========================================================================
    // SKOS Collection (flat member-based) Tests - Arches compatibility
    // ========================================================================

    const TEST_ARCHES_COLLECTION: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#"
         xmlns:skos="http://www.w3.org/2004/02/skos/core#"
         xmlns:dcterms="http://purl.org/dc/terms/">
  <skos:Collection rdf:about="http://localhost:8000/7dde2f92-9f8a-44cf-817f-ec8c5c736f69">
    <skos:prefLabel xml:lang="en-us">{"id": "956f8913-f728-4f82-b3ae-3aaf4ce7891a", "value": "Test Collection"}</skos:prefLabel>
    <skos:altLabel xml:lang="en-us">{"id": "5e328859-7a75-494f-948d-730169def957", "value": "Test Alt"}</skos:altLabel>
    <skos:scopeNote xml:lang="en-us">{"id": "d91df30b-3c8b-4455-93de-77ff1096cb9d", "value": "Testing collection"}</skos:scopeNote>
    <skos:member>
      <skos:Concept rdf:about="http://localhost:8000/86be632e-0dad-4d88-b5da-3d65875d6239"/>
    </skos:member>
    <skos:member>
      <skos:Concept rdf:about="http://localhost:8000/54c5c8ac-890d-4f8e-b19a-dfa2401eaea3"/>
    </skos:member>
  </skos:Collection>
  <skos:Concept rdf:about="http://localhost:8000/86be632e-0dad-4d88-b5da-3d65875d6239">
    <skos:prefLabel xml:lang="en">Concept One</skos:prefLabel>
  </skos:Concept>
  <skos:Concept rdf:about="http://localhost:8000/54c5c8ac-890d-4f8e-b19a-dfa2401eaea3">
    <skos:prefLabel xml:lang="en">Concept Two</skos:prefLabel>
  </skos:Concept>
</rdf:RDF>"#;

    #[test]
    fn test_parse_arches_collection() {
        let result = parse_skos_to_collections(TEST_ARCHES_COLLECTION, "http://localhost:8000/");
        assert!(result.is_ok());
        let collections = result.unwrap();

        // Should have one Collection
        assert_eq!(collections.len(), 1);
        let collection = &collections[0];

        // Should be a Collection type, not ConceptScheme
        assert_eq!(collection.node_type, SkosNodeType::Collection);

        // Should have the correct prefLabel (parsed from JSON)
        assert!(collection.pref_labels.contains_key("en-us"));
        assert_eq!(collection.pref_labels["en-us"].value, "Test Collection");
        assert_eq!(
            collection.pref_labels["en-us"].id,
            "956f8913-f728-4f82-b3ae-3aaf4ce7891a"
        );

        // Should have altLabel
        assert!(collection.alt_labels.contains_key("en-us"));
        assert_eq!(collection.alt_labels["en-us"][0].value, "Test Alt");

        // Should have scopeNote
        assert!(collection.scope_notes.contains_key("en-us"));
        assert_eq!(collection.scope_notes["en-us"].value, "Testing collection");

        // Should have 2 member concepts (flat, no hierarchy)
        assert_eq!(collection.concepts.len(), 2);

        // Concepts should not have children (flat structure)
        for concept in collection.concepts.values() {
            assert!(concept.children.is_none());
        }
    }

    #[test]
    fn test_serialize_arches_collection() {
        // Create a Collection (not ConceptScheme)
        let mut pref_labels = HashMap::new();
        pref_labels.insert(
            "en-us".to_string(),
            SkosValue {
                id: "label-uuid-1".to_string(),
                value: "Test Collection".to_string(),
            },
        );

        let mut alt_labels = HashMap::new();
        alt_labels.insert(
            "en-us".to_string(),
            vec![SkosValue {
                id: "alt-uuid-1".to_string(),
                value: "Alt Label".to_string(),
            }],
        );

        let mut scope_notes = HashMap::new();
        scope_notes.insert(
            "en-us".to_string(),
            SkosValue {
                id: "note-uuid-1".to_string(),
                value: "A scope note".to_string(),
            },
        );

        let mut concept_labels = HashMap::new();
        concept_labels.insert(
            "en".to_string(),
            SkosValue {
                id: "concept-label-1".to_string(),
                value: "Member Concept".to_string(),
            },
        );

        let concept = SkosConcept {
            id: "concept-1".to_string(),
            uri: Some("http://localhost:8000/concept-1".to_string()),
            pref_labels: concept_labels,
            alt_labels: HashMap::new(),
            hidden_labels: HashMap::new(),
            scope_notes: HashMap::new(),
            source: None,
            sort_order: None,
            children: None,
            ..Default::default()
        };

        let mut concepts = HashMap::new();
        concepts.insert("concept-1".to_string(), concept);

        let collection = SkosCollection {
            id: "collection-1".to_string(),
            uri: Some("http://localhost:8000/collection-1".to_string()),
            pref_labels,
            alt_labels,
            scope_notes,
            node_type: SkosNodeType::Collection,
            concepts,
            all_concepts: HashMap::new(),
            values: HashMap::new(),
        };

        let xml = collection_to_skos_xml(&collection, "http://localhost:8000/");

        // Verify Collection structure (not ConceptScheme)
        assert!(xml.contains("skos:Collection"));
        assert!(!xml.contains("skos:ConceptScheme"));

        // Verify member relation (not narrower/broader)
        assert!(xml.contains("skos:member"));
        assert!(!xml.contains("skos:narrower"));
        assert!(!xml.contains("skos:broader"));

        // Verify labels are JSON-wrapped for Arches compatibility
        assert!(xml.contains("\"id\":"));
        assert!(xml.contains("\"value\":"));
        assert!(xml.contains("Test Collection"));
        assert!(xml.contains("Alt Label"));
        assert!(xml.contains("A scope note"));
    }

    #[test]
    fn test_round_trip_arches_collection() {
        // Parse Arches Collection
        let result = parse_skos_to_collections(TEST_ARCHES_COLLECTION, "http://localhost:8000/");
        assert!(result.is_ok());
        let collections = result.unwrap();
        assert_eq!(collections.len(), 1);

        let original = &collections[0];
        assert_eq!(original.node_type, SkosNodeType::Collection);

        // Serialize back to XML
        let xml = collection_to_skos_xml(original, "http://localhost:8000/");

        // Parse again
        let result2 = parse_skos_to_collections(&xml, "http://localhost:8000/");
        assert!(result2.is_ok());
        let collections2 = result2.unwrap();
        assert_eq!(collections2.len(), 1);

        let round_tripped = &collections2[0];

        // Should still be a Collection
        assert_eq!(round_tripped.node_type, SkosNodeType::Collection);

        // Should preserve prefLabel with ID
        assert!(round_tripped.pref_labels.contains_key("en-us"));
        assert_eq!(round_tripped.pref_labels["en-us"].value, "Test Collection");
        assert_eq!(
            round_tripped.pref_labels["en-us"].id,
            "956f8913-f728-4f82-b3ae-3aaf4ce7891a"
        );

        // Should preserve member count
        assert_eq!(round_tripped.concepts.len(), original.concepts.len());

        // Members should still be flat (no children)
        for concept in round_tripped.concepts.values() {
            assert!(concept.children.is_none());
        }
    }

    #[test]
    fn test_parse_arches_label_json() {
        // Test the JSON label parsing
        let (id, value) = parse_arches_label(
            r#"{"id": "uuid-123", "value": "Label Text"}"#,
            "fallback",
            "en",
        );
        assert_eq!(id, "uuid-123");
        assert_eq!(value, "Label Text");
    }

    #[test]
    fn test_parse_arches_label_plain() {
        // Test plain text label parsing
        let (id, value) = parse_arches_label("Plain Label", "fallback", "en");
        assert_ne!(id, "fallback"); // Should generate a hash-based ID
        assert_eq!(value, "Plain Label");
    }

    // ==========================================================================
    // Hierarchical Collection Tests
    // ==========================================================================

    /// Test data for a Collection with hierarchical concepts (narrower/broader)
    const TEST_HIERARCHICAL_COLLECTION: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#"
         xmlns:skos="http://www.w3.org/2004/02/skos/core#"
         xmlns:dcterms="http://purl.org/dc/terms/">
  <skos:Collection rdf:about="http://localhost:8000/hierarchical-collection">
    <skos:prefLabel xml:lang="en">{"id": "coll-label-1", "value": "Hierarchical Collection"}</skos:prefLabel>
    <skos:member>
      <skos:Concept rdf:about="http://localhost:8000/parent-concept"/>
    </skos:member>
    <skos:member>
      <skos:Concept rdf:about="http://localhost:8000/child-concept-1"/>
    </skos:member>
    <skos:member>
      <skos:Concept rdf:about="http://localhost:8000/child-concept-2"/>
    </skos:member>
  </skos:Collection>
  <skos:Concept rdf:about="http://localhost:8000/parent-concept">
    <skos:prefLabel xml:lang="en">Parent</skos:prefLabel>
    <skos:narrower rdf:resource="http://localhost:8000/child-concept-1"/>
    <skos:narrower rdf:resource="http://localhost:8000/child-concept-2"/>
  </skos:Concept>
  <skos:Concept rdf:about="http://localhost:8000/child-concept-1">
    <skos:prefLabel xml:lang="en">Child One</skos:prefLabel>
    <skos:broader rdf:resource="http://localhost:8000/parent-concept"/>
  </skos:Concept>
  <skos:Concept rdf:about="http://localhost:8000/child-concept-2">
    <skos:prefLabel xml:lang="en">Child Two</skos:prefLabel>
    <skos:broader rdf:resource="http://localhost:8000/parent-concept"/>
  </skos:Concept>
</rdf:RDF>"#;

    #[test]
    fn test_parse_hierarchical_collection() {
        let result =
            parse_skos_to_collections(TEST_HIERARCHICAL_COLLECTION, "http://localhost:8000/");
        assert!(result.is_ok());
        let collections = result.unwrap();

        // Should have one Collection
        assert_eq!(collections.len(), 1);
        let collection = &collections[0];

        // Should be a Collection type
        assert_eq!(collection.node_type, SkosNodeType::Collection);

        // Should have one top-level concept (the parent)
        assert_eq!(collection.concepts.len(), 1);

        // The parent should have children
        let parent = collection.concepts.values().next().unwrap();
        assert_eq!(parent.pref_labels["en"].value, "Parent");
        assert!(parent.children.is_some());

        let children = parent.children.as_ref().unwrap();
        assert_eq!(children.len(), 2);

        // Children should have correct labels
        let child_labels: Vec<&str> = children
            .iter()
            .map(|c| c.pref_labels["en"].value.as_str())
            .collect();
        assert!(child_labels.contains(&"Child One"));
        assert!(child_labels.contains(&"Child Two"));
    }

    #[test]
    fn test_serialize_hierarchical_collection_with_children() {
        // Create a Collection with hierarchical concepts
        let mut pref_labels = HashMap::new();
        pref_labels.insert(
            "en".to_string(),
            SkosValue {
                id: "label-1".to_string(),
                value: "Hierarchical Collection".to_string(),
            },
        );

        // Create child concepts
        let mut child1_labels = HashMap::new();
        child1_labels.insert(
            "en".to_string(),
            SkosValue {
                id: "child1-label".to_string(),
                value: "Child One".to_string(),
            },
        );
        let child1 = SkosConcept {
            id: "child-1".to_string(),
            uri: None,
            pref_labels: child1_labels,
            alt_labels: HashMap::new(),
            hidden_labels: HashMap::new(),
            scope_notes: HashMap::new(),
            source: None,
            sort_order: None,
            children: None,
            ..Default::default()
        };

        let mut child2_labels = HashMap::new();
        child2_labels.insert(
            "en".to_string(),
            SkosValue {
                id: "child2-label".to_string(),
                value: "Child Two".to_string(),
            },
        );
        let child2 = SkosConcept {
            id: "child-2".to_string(),
            uri: None,
            pref_labels: child2_labels,
            alt_labels: HashMap::new(),
            hidden_labels: HashMap::new(),
            scope_notes: HashMap::new(),
            source: None,
            sort_order: None,
            children: None,
            ..Default::default()
        };

        // Create parent with children
        let mut parent_labels = HashMap::new();
        parent_labels.insert(
            "en".to_string(),
            SkosValue {
                id: "parent-label".to_string(),
                value: "Parent".to_string(),
            },
        );
        let parent = SkosConcept {
            id: "parent".to_string(),
            uri: None,
            pref_labels: parent_labels,
            alt_labels: HashMap::new(),
            hidden_labels: HashMap::new(),
            scope_notes: HashMap::new(),
            source: None,
            sort_order: None,
            children: Some(vec![child1, child2]),
            ..Default::default()
        };

        let mut concepts = HashMap::new();
        concepts.insert("parent".to_string(), parent);

        let collection = SkosCollection {
            id: "coll-1".to_string(),
            uri: None,
            pref_labels,
            alt_labels: HashMap::new(),
            scope_notes: HashMap::new(),
            node_type: SkosNodeType::Collection,
            concepts,
            all_concepts: HashMap::new(),
            values: HashMap::new(),
        };

        let xml = collection_to_skos_xml(&collection, "http://localhost:8000/");

        // Should be a Collection
        assert!(xml.contains("skos:Collection"));

        // Should have 3 members (parent + 2 children) - all concepts listed as members
        // Each member has opening <skos:member> and closing </skos:member>, so count opening tags
        let member_count = xml.matches("<skos:member>").count();
        assert_eq!(
            member_count, 3,
            "Should list all concepts including children as members"
        );

        // Should have narrower/broader relationships on concepts
        assert!(
            xml.contains("skos:narrower"),
            "Parent should have narrower relationships"
        );
        assert!(
            xml.contains("skos:broader"),
            "Children should have broader relationships"
        );

        // Should contain all concept labels
        assert!(xml.contains("Parent"));
        assert!(xml.contains("Child One"));
        assert!(xml.contains("Child Two"));
    }

    #[test]
    fn test_round_trip_hierarchical_collection() {
        // Parse hierarchical Collection
        let result =
            parse_skos_to_collections(TEST_HIERARCHICAL_COLLECTION, "http://localhost:8000/");
        assert!(result.is_ok());
        let collections = result.unwrap();
        assert_eq!(collections.len(), 1);

        let original = &collections[0];
        assert_eq!(original.node_type, SkosNodeType::Collection);

        // Verify original has hierarchy
        assert_eq!(original.concepts.len(), 1);
        let original_parent = original.concepts.values().next().unwrap();
        assert!(original_parent.children.is_some());
        assert_eq!(original_parent.children.as_ref().unwrap().len(), 2);

        // Serialize to XML
        let xml = collection_to_skos_xml(original, "http://localhost:8000/");

        // Parse again
        let result2 = parse_skos_to_collections(&xml, "http://localhost:8000/");
        assert!(result2.is_ok());
        let collections2 = result2.unwrap();
        assert_eq!(collections2.len(), 1);

        let round_tripped = &collections2[0];

        // Should still be a Collection
        assert_eq!(round_tripped.node_type, SkosNodeType::Collection);

        // Should preserve hierarchy: one top-level concept with 2 children
        assert_eq!(round_tripped.concepts.len(), 1);
        let rt_parent = round_tripped.concepts.values().next().unwrap();
        assert!(
            rt_parent.children.is_some(),
            "Hierarchy should be preserved after round-trip"
        );
        assert_eq!(rt_parent.children.as_ref().unwrap().len(), 2);

        // Verify child labels preserved
        let child_labels: Vec<&str> = rt_parent
            .children
            .as_ref()
            .unwrap()
            .iter()
            .map(|c| c.pref_labels["en"].value.as_str())
            .collect();
        assert!(child_labels.contains(&"Child One"));
        assert!(child_labels.contains(&"Child Two"));
    }

    /// Test that loading a collections.xml (with only member references) and a separate
    /// concepts.xml (with full concept definitions) results in a collection that has
    /// fully-resolved concepts with labels.
    ///
    /// This simulates the real-world Arches pattern where collections and concepts
    /// are exported as separate XML files.
    #[test]
    fn test_cross_file_collection_concept_resolution() {
        // collections.xml: defines the collection with member URIs but NO concept details
        const COLLECTIONS_XML: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#"
         xmlns:skos="http://www.w3.org/2004/02/skos/core#">
  <skos:Collection rdf:about="http://localhost:8000/aaaaaaaa-bbbb-cccc-dddd-eeeeeeeeeeee">
    <skos:prefLabel xml:lang="en">My Test Collection</skos:prefLabel>
    <skos:member>
      <skos:Concept rdf:about="http://localhost:8000/11111111-1111-1111-1111-111111111111"/>
    </skos:member>
    <skos:member>
      <skos:Concept rdf:about="http://localhost:8000/22222222-2222-2222-2222-222222222222"/>
    </skos:member>
  </skos:Collection>
</rdf:RDF>"#;

        // concepts.xml: defines the concepts with full labels
        const CONCEPTS_XML: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#"
         xmlns:skos="http://www.w3.org/2004/02/skos/core#">
  <skos:Concept rdf:about="http://localhost:8000/11111111-1111-1111-1111-111111111111">
    <skos:prefLabel xml:lang="en">Alpha Concept</skos:prefLabel>
  </skos:Concept>
  <skos:Concept rdf:about="http://localhost:8000/22222222-2222-2222-2222-222222222222">
    <skos:prefLabel xml:lang="en">Beta Concept</skos:prefLabel>
  </skos:Concept>
</rdf:RDF>"#;

        let base_uri = "http://localhost:8000/";

        // Parse collections.xml first
        let collections = parse_skos_to_collections(COLLECTIONS_XML, base_uri).unwrap();
        assert_eq!(collections.len(), 1, "Should find one collection");

        let collection = &collections[0];
        assert_eq!(collection.node_type, SkosNodeType::Collection);

        // The collection references 2 member concepts as bare stubs
        // (no labels, just rdf:about URIs). Parser can only see one file.
        assert_eq!(
            collection.concepts.len(),
            2,
            "Collection should have 2 member concepts (bare stubs)"
        );

        // Verify they are indeed bare (no labels from the collection XML alone)
        let labels: Vec<&str> = collection
            .concepts
            .values()
            .filter_map(|c| c.pref_labels.get("en").map(|l| l.value.as_str()))
            .collect();
        assert!(
            labels.is_empty(),
            "Parser should produce bare concepts when definitions are in a separate file"
        );

        // Test the RDM cache cross-file enrichment path:
        // Load collections.xml into cache, then load concepts.xml,
        // and verify the collection gets enriched.
        use crate::rdm_cache::RdmCache;

        let mut cache = RdmCache::default();

        // Load collections first
        let coll_parsed = parse_skos_to_collections(COLLECTIONS_XML, base_uri).unwrap();
        cache.add_from_skos_collections(&coll_parsed);

        // Load concepts second
        let concepts_parsed = parse_skos_to_collections(CONCEPTS_XML, base_uri).unwrap();
        cache.add_from_skos_collections(&concepts_parsed);

        // The collection should now be able to resolve concept labels
        let collection_id = "aaaaaaaa-bbbb-cccc-dddd-eeeeeeeeeeee";
        let alpha_id = "11111111-1111-1111-1111-111111111111";
        let beta_id = "22222222-2222-2222-2222-222222222222";

        let alpha_label = cache.lookup_label(collection_id, alpha_id, "en");
        let beta_label = cache.lookup_label(collection_id, beta_id, "en");

        assert_eq!(
            alpha_label,
            Some("Alpha Concept".to_string()),
            "Cache should resolve Alpha Concept label after loading concepts.xml"
        );
        assert_eq!(
            beta_label,
            Some("Beta Concept".to_string()),
            "Cache should resolve Beta Concept label after loading concepts.xml"
        );
    }

    /// Same as above but with the reverse loading order:
    /// concepts.xml loaded first, then collections.xml.
    /// The collection should still get enriched concepts.
    #[test]
    fn test_cross_file_collection_concept_resolution_reverse_order() {
        const COLLECTIONS_XML: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#"
         xmlns:skos="http://www.w3.org/2004/02/skos/core#">
  <skos:Collection rdf:about="http://localhost:8000/aaaaaaaa-bbbb-cccc-dddd-eeeeeeeeeeee">
    <skos:prefLabel xml:lang="en">My Test Collection</skos:prefLabel>
    <skos:member>
      <skos:Concept rdf:about="http://localhost:8000/11111111-1111-1111-1111-111111111111"/>
    </skos:member>
    <skos:member>
      <skos:Concept rdf:about="http://localhost:8000/22222222-2222-2222-2222-222222222222"/>
    </skos:member>
  </skos:Collection>
</rdf:RDF>"#;

        const CONCEPTS_XML: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#"
         xmlns:skos="http://www.w3.org/2004/02/skos/core#">
  <skos:Concept rdf:about="http://localhost:8000/11111111-1111-1111-1111-111111111111">
    <skos:prefLabel xml:lang="en">Alpha Concept</skos:prefLabel>
  </skos:Concept>
  <skos:Concept rdf:about="http://localhost:8000/22222222-2222-2222-2222-222222222222">
    <skos:prefLabel xml:lang="en">Beta Concept</skos:prefLabel>
  </skos:Concept>
</rdf:RDF>"#;

        let base_uri = "http://localhost:8000/";
        use crate::rdm_cache::RdmCache;

        let mut cache = RdmCache::default();

        // Load concepts FIRST
        let concepts_parsed = parse_skos_to_collections(CONCEPTS_XML, base_uri).unwrap();
        cache.add_from_skos_collections(&concepts_parsed);

        // Load collections SECOND (has bare member references)
        let coll_parsed = parse_skos_to_collections(COLLECTIONS_XML, base_uri).unwrap();
        cache.add_from_skos_collections(&coll_parsed);

        // The collection should have enriched concepts from the already-cached data
        let collection_id = "aaaaaaaa-bbbb-cccc-dddd-eeeeeeeeeeee";
        let alpha_id = "11111111-1111-1111-1111-111111111111";
        let beta_id = "22222222-2222-2222-2222-222222222222";

        let alpha_label = cache.lookup_label(collection_id, alpha_id, "en");
        let beta_label = cache.lookup_label(collection_id, beta_id, "en");

        assert_eq!(
            alpha_label,
            Some("Alpha Concept".to_string()),
            "Cache should resolve Alpha Concept label when concepts loaded first"
        );
        assert_eq!(
            beta_label,
            Some("Beta Concept".to_string()),
            "Cache should resolve Beta Concept label when concepts loaded first"
        );
    }

    // ==========================================================================
    // Nested skos:member on concepts within a collection
    // ==========================================================================

    /// Test that when a Collection uses skos:member on concepts (instead of
    /// skos:narrower) to express hierarchy, the nested child concepts are still
    /// included as members of the collection.
    ///
    /// This is the pattern Arches uses for e.g. the NIHED Protection Type collection:
    /// ```xml
    /// <skos:Collection>
    ///   <skos:member>
    ///     <skos:Concept rdf:about="parent">
    ///       <skos:member rdf:resource="child1"/>
    ///       <skos:member rdf:resource="child2"/>
    ///     </skos:Concept>
    ///   </skos:member>
    /// </skos:Collection>
    /// ```
    #[test]
    fn test_collection_with_nested_member_hierarchy() {
        // Uses non-UUID identifiers — this test only checks SkosCollection parsing,
        // not RdmCache (which needs UUID-format IDs).
        const NESTED_MEMBER_XML: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#"
         xmlns:skos="http://www.w3.org/2004/02/skos/core#">
  <skos:Collection rdf:about="http://localhost:8000/11111111-aaaa-bbbb-cccc-000000000000">
    <skos:prefLabel xml:lang="en">Nested Member Collection</skos:prefLabel>
    <skos:member>
      <skos:Concept rdf:about="http://localhost:8000/22222222-aaaa-bbbb-cccc-000000000001">
        <skos:member rdf:resource="http://localhost:8000/33333333-aaaa-bbbb-cccc-000000000001"/>
        <skos:member rdf:resource="http://localhost:8000/33333333-aaaa-bbbb-cccc-000000000002"/>
      </skos:Concept>
    </skos:member>
    <skos:member>
      <skos:Concept rdf:about="http://localhost:8000/22222222-aaaa-bbbb-cccc-000000000002">
        <skos:member rdf:resource="http://localhost:8000/33333333-aaaa-bbbb-cccc-000000000003"/>
      </skos:Concept>
    </skos:member>
  </skos:Collection>
  <skos:Concept rdf:about="http://localhost:8000/22222222-aaaa-bbbb-cccc-000000000001">
    <skos:prefLabel xml:lang="en">Parent A</skos:prefLabel>
  </skos:Concept>
  <skos:Concept rdf:about="http://localhost:8000/22222222-aaaa-bbbb-cccc-000000000002">
    <skos:prefLabel xml:lang="en">Parent B</skos:prefLabel>
  </skos:Concept>
  <skos:Concept rdf:about="http://localhost:8000/33333333-aaaa-bbbb-cccc-000000000001">
    <skos:prefLabel xml:lang="en">Child A1</skos:prefLabel>
  </skos:Concept>
  <skos:Concept rdf:about="http://localhost:8000/33333333-aaaa-bbbb-cccc-000000000002">
    <skos:prefLabel xml:lang="en">Child A2</skos:prefLabel>
  </skos:Concept>
  <skos:Concept rdf:about="http://localhost:8000/33333333-aaaa-bbbb-cccc-000000000003">
    <skos:prefLabel xml:lang="en">Child B1</skos:prefLabel>
  </skos:Concept>
</rdf:RDF>"#;

        let result = parse_skos_to_collections(NESTED_MEMBER_XML, "http://localhost:8000/");
        assert!(result.is_ok());
        let collections = result.unwrap();
        assert_eq!(collections.len(), 1);
        let collection = &collections[0];

        // Should have 2 top-level concepts (Parent A, Parent B)
        assert_eq!(
            collection.concepts.len(),
            2,
            "Collection should have 2 top-level concepts"
        );

        // Parent A should have 2 children
        let parent_a = collection
            .concepts
            .values()
            .find(|c| c.pref_labels.get("en").map(|l| l.value.as_str()) == Some("Parent A"))
            .expect("Parent A should be in the collection");
        assert!(parent_a.children.is_some(), "Parent A should have children");
        let children_a = parent_a.children.as_ref().unwrap();
        assert_eq!(children_a.len(), 2, "Parent A should have 2 children");
        let child_labels_a: Vec<&str> = children_a
            .iter()
            .map(|c| c.pref_labels["en"].value.as_str())
            .collect();
        assert!(child_labels_a.contains(&"Child A1"));
        assert!(child_labels_a.contains(&"Child A2"));

        // Parent B should have 1 child
        let parent_b = collection
            .concepts
            .values()
            .find(|c| c.pref_labels.get("en").map(|l| l.value.as_str()) == Some("Parent B"))
            .expect("Parent B should be in the collection");
        assert!(parent_b.children.is_some(), "Parent B should have children");
        let children_b = parent_b.children.as_ref().unwrap();
        assert_eq!(children_b.len(), 1);
        assert_eq!(children_b[0].pref_labels["en"].value, "Child B1");
    }

    /// Test that nested member concepts can be found by label in the RDM cache.
    /// Simulates the real Arches pattern: concepts defined in one XML file,
    /// collection (with nested skos:member hierarchy) in another.
    #[test]
    fn test_nested_member_concepts_findable_by_label() {
        use crate::rdm_cache::RdmCache;

        // Concepts XML: defines concept scheme + concepts with labels
        // (matches Arches nihed_protection_type.xml pattern)
        const CONCEPT_XML: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#"
         xmlns:skos="http://www.w3.org/2004/02/skos/core#"
         xmlns:dcterms="http://purl.org/dc/terms/">
  <skos:ConceptScheme rdf:about="http://localhost:8000/99999999-0000-0000-0000-000000000001">
    <skos:hasTopConcept>
      <skos:Concept rdf:about="http://localhost:8000/aaaaaaaa-0000-0000-0000-000000000001">
        <skos:prefLabel xml:lang="en">Category A</skos:prefLabel>
        <skos:narrower rdf:resource="http://localhost:8000/bbbbbbbb-0000-0000-0000-000000000001"/>
        <skos:narrower rdf:resource="http://localhost:8000/bbbbbbbb-0000-0000-0000-000000000002"/>
        <skos:inScheme rdf:resource="http://localhost:8000/99999999-0000-0000-0000-000000000001"/>
      </skos:Concept>
    </skos:hasTopConcept>
  </skos:ConceptScheme>
  <skos:Concept rdf:about="http://localhost:8000/bbbbbbbb-0000-0000-0000-000000000001">
    <skos:prefLabel xml:lang="en">Item One</skos:prefLabel>
    <skos:inScheme rdf:resource="http://localhost:8000/99999999-0000-0000-0000-000000000001"/>
  </skos:Concept>
  <skos:Concept rdf:about="http://localhost:8000/bbbbbbbb-0000-0000-0000-000000000002">
    <skos:prefLabel xml:lang="en">Item Two</skos:prefLabel>
    <skos:inScheme rdf:resource="http://localhost:8000/99999999-0000-0000-0000-000000000001"/>
  </skos:Concept>
</rdf:RDF>"#;

        // Collection XML: defines collection with nested member hierarchy
        // (matches Arches C_nihed_protection_type.xml pattern)
        const COLLECTION_XML: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#"
         xmlns:skos="http://www.w3.org/2004/02/skos/core#">
  <skos:Collection rdf:about="http://localhost:8000/cccccccc-0000-0000-0000-000000000001">
    <skos:prefLabel xml:lang="en">My Collection</skos:prefLabel>
    <skos:member>
      <skos:Concept rdf:about="http://localhost:8000/aaaaaaaa-0000-0000-0000-000000000001">
        <skos:member rdf:resource="http://localhost:8000/bbbbbbbb-0000-0000-0000-000000000001"/>
        <skos:member rdf:resource="http://localhost:8000/bbbbbbbb-0000-0000-0000-000000000002"/>
      </skos:Concept>
    </skos:member>
  </skos:Collection>
  <skos:Concept rdf:about="http://localhost:8000/bbbbbbbb-0000-0000-0000-000000000001"/>
  <skos:Concept rdf:about="http://localhost:8000/bbbbbbbb-0000-0000-0000-000000000002"/>
</rdf:RDF>"#;

        let base_uri = "http://localhost:8000/";
        let mut cache = RdmCache::default();

        // Load concept definitions first (creates scheme with labeled concepts)
        let concepts = parse_skos_to_collections(CONCEPT_XML, base_uri).unwrap();
        cache.add_from_skos_collections(&concepts);

        // Load collection with nested member hierarchy (creates collection with bare concepts)
        let collections = parse_skos_to_collections(COLLECTION_XML, base_uri).unwrap();
        cache.add_from_skos_collections(&collections);

        let collection_id = "cccccccc-0000-0000-0000-000000000001";

        // All concepts should be findable by label in the collection
        // (enrichment should copy labels from the scheme)
        let cat_a = cache.lookup_by_label(collection_id, "Category A");
        assert!(
            cat_a.is_some(),
            "Category A should be findable by label in the collection"
        );

        let item_1 = cache.lookup_by_label(collection_id, "Item One");
        assert!(
            item_1.is_some(),
            "Item One (nested member) should be findable by label in the collection"
        );

        let item_2 = cache.lookup_by_label(collection_id, "Item Two");
        assert!(
            item_2.is_some(),
            "Item Two (nested member) should be findable by label in the collection"
        );
    }

    /// Test that a ConceptScheme using skos:narrower to reference its concepts
    /// still produces a collection with those concepts. Previously, the parser
    /// added scheme-to-concept narrower relationships to the `all_narrower` set,
    /// causing the concepts to be excluded from the scheme's top-level set and
    /// producing an empty collection.
    #[test]
    fn test_scheme_narrower_concepts_not_excluded() {
        const SCHEME_XML: &str = r#"<?xml version="1.0" encoding="ASCII"?>
<rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#"
         xmlns:skos="http://www.w3.org/2004/02/skos/core#">
  <skos:Concept rdf:about="http://localhost:8000/aaaa1111-0000-0000-0000-000000000001">
    <skos:prefLabel xml:lang="en">Concept Alpha</skos:prefLabel>
    <skos:inScheme>
      <skos:ConceptScheme rdf:about="http://localhost:8000/ssssssss-0000-0000-0000-000000000001">
        <skos:prefLabel xml:lang="en">Test Scheme</skos:prefLabel>
        <skos:narrower rdf:resource="http://localhost:8000/aaaa1111-0000-0000-0000-000000000001"/>
        <skos:narrower rdf:resource="http://localhost:8000/aaaa2222-0000-0000-0000-000000000001"/>
        <skos:hasTopConcept rdf:resource="http://localhost:8000/aaaa1111-0000-0000-0000-000000000001"/>
        <skos:hasTopConcept rdf:resource="http://localhost:8000/aaaa2222-0000-0000-0000-000000000001"/>
      </skos:ConceptScheme>
    </skos:inScheme>
  </skos:Concept>
  <skos:Concept rdf:about="http://localhost:8000/aaaa2222-0000-0000-0000-000000000001">
    <skos:prefLabel xml:lang="en">Concept Beta</skos:prefLabel>
    <skos:inScheme rdf:resource="http://localhost:8000/ssssssss-0000-0000-0000-000000000001"/>
  </skos:Concept>
</rdf:RDF>"#;

        let collections = parse_skos_to_collections(SCHEME_XML, "http://localhost:8000/").unwrap();

        assert_eq!(collections.len(), 1, "Should produce one scheme collection");

        let scheme = &collections[0];
        assert_eq!(scheme.node_type, SkosNodeType::ConceptScheme);
        assert_eq!(
            scheme.concepts.len(),
            2,
            "Scheme should contain both concepts even though they are skos:narrower of the scheme"
        );

        let alpha = scheme
            .concepts
            .values()
            .find(|c| c.pref_labels.get("en").map(|l| l.value.as_str()) == Some("Concept Alpha"));
        let beta = scheme
            .concepts
            .values()
            .find(|c| c.pref_labels.get("en").map(|l| l.value.as_str()) == Some("Concept Beta"));

        assert!(alpha.is_some(), "Concept Alpha should be in the scheme");
        assert!(beta.is_some(), "Concept Beta should be in the scheme");
    }

    /// End-to-end test: a ConceptScheme with skos:narrower concepts, loaded
    /// separately from a Collection that references the same concept UUIDs as
    /// bare stubs. The collection should be enriched with labels from the scheme.
    #[test]
    fn test_scheme_narrower_cross_file_enrichment() {
        const SCHEME_XML: &str = r#"<?xml version="1.0" encoding="ASCII"?>
<rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#"
         xmlns:skos="http://www.w3.org/2004/02/skos/core#">
  <skos:Concept rdf:about="http://localhost:8000/aaaa1111-0000-0000-0000-000000000001">
    <skos:prefLabel xml:lang="en">Vernacular</skos:prefLabel>
    <skos:inScheme>
      <skos:ConceptScheme rdf:about="http://localhost:8000/ssssssss-0000-0000-0000-000000000001">
        <skos:prefLabel xml:lang="en">Test Characterization</skos:prefLabel>
        <skos:narrower rdf:resource="http://localhost:8000/aaaa1111-0000-0000-0000-000000000001"/>
        <skos:narrower rdf:resource="http://localhost:8000/aaaa2222-0000-0000-0000-000000000001"/>
      </skos:ConceptScheme>
    </skos:inScheme>
  </skos:Concept>
  <skos:Concept rdf:about="http://localhost:8000/aaaa2222-0000-0000-0000-000000000001">
    <skos:prefLabel xml:lang="en">Industrial Archaeology</skos:prefLabel>
    <skos:inScheme rdf:resource="http://localhost:8000/ssssssss-0000-0000-0000-000000000001"/>
  </skos:Concept>
</rdf:RDF>"#;

        const COLLECTION_XML: &str = r#"<?xml version="1.0" encoding="ASCII"?>
<rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#"
         xmlns:skos="http://www.w3.org/2004/02/skos/core#">
  <skos:Collection rdf:about="http://localhost:8000/cccccccc-0000-0000-0000-000000000001">
    <skos:prefLabel xml:lang="en">Test Characterization Collection</skos:prefLabel>
    <skos:member>
      <skos:Concept rdf:about="http://localhost:8000/aaaa1111-0000-0000-0000-000000000001"/>
    </skos:member>
    <skos:member>
      <skos:Concept rdf:about="http://localhost:8000/aaaa2222-0000-0000-0000-000000000001"/>
    </skos:member>
  </skos:Collection>
</rdf:RDF>"#;

        use crate::rdm_cache::RdmCache;

        let base_uri = "http://localhost:8000/";
        let mut cache = RdmCache::default();

        // Load scheme (concepts with labels) first
        let scheme_parsed = parse_skos_to_collections(SCHEME_XML, base_uri).unwrap();
        cache.add_from_skos_collections(&scheme_parsed);

        // Load collection (bare member stubs) second
        let coll_parsed = parse_skos_to_collections(COLLECTION_XML, base_uri).unwrap();
        cache.add_from_skos_collections(&coll_parsed);

        let collection_id = "cccccccc-0000-0000-0000-000000000001";

        let vernacular = cache.lookup_by_label(collection_id, "Vernacular");
        assert!(
            vernacular.is_some(),
            "Should resolve 'Vernacular' in the collection after cross-file enrichment from scheme"
        );

        let industrial = cache.lookup_by_label(collection_id, "Industrial Archaeology");
        assert!(
            industrial.is_some(),
            "Should resolve 'Industrial Archaeology' in the collection after cross-file enrichment from scheme"
        );
    }
}
