//! CSV Business Data Loader
//!
//! Parses a CSV file of resource instances into [`StaticResource`]s,
//! resolving node aliases to UUIDs against a built [`StaticGraph`] and
//! concept labels to UUIDs against [`SkosCollection`]s.
//!
//! ## CSV Format
//!
//! ```csv
//! ResourceID,name_value,name_type,birth_date
//! john-1,John Smith,Preferred Name,1850-03-15
//! john-1,Seán Mac Gabhann,Alternative Name,
//! jane-1,Jane Doe,Birth Name,1820-06-01
//! ```
//!
//! - First column: `ResourceID` — human-readable identifier (stored as legacyid)
//! - Remaining columns: node aliases from the graph
//! - Multiple rows per ResourceID for cardinality-n nodegroups
//! - Concept values as labels (resolved against collections)
//! - Multilingual columns via `alias (lang)` headers
//! - Empty cells are skipped
//!
//! ## Example
//! ```rust,ignore
//! use alizarin_core::csv_business_data_loader::build_resources_from_business_csv;
//!
//! let resources = build_resources_from_business_csv(
//!     csv_data, &graph, &collections, Default::default(),
//! ).unwrap();
//! ```

use std::collections::{BTreeMap, HashMap};

use crate::csv_model_loader::{CsvModelDiagnostic, CsvModelError, DiagnosticLevel};
use crate::extension_type_registry::ExtensionTypeRegistry;
use crate::graph::{
    StaticGraph, StaticNode, StaticResource, StaticResourceDescriptors, StaticResourceMetadata,
    StaticTile,
};
use crate::graph_mutator::{generate_uuid_v5, generate_uuid_v5_with_ns};
use crate::label_resolution::{
    node_collection_id, resolve_concept_value, ConceptIdKind, ConceptSources,
};
use crate::skos::SkosCollection;
use crate::type_coercion::{coerce_geojson, normalize_date_string};
use serde_json::Value;

/// Options for business data CSV loading
#[derive(Debug, Clone)]
pub struct BusinessDataCsvOptions {
    /// Default language code for string values (default: "en")
    pub default_language: String,
    /// Whether to error on unresolved concept labels (default: true)
    pub strict_concepts: bool,
    /// Layer namespace for cardinality-n tile ids, as for tree conversion
    /// (`tree_to_tiles_with_namespace`). Given, they are derived
    /// (`multi_tile_id`), so the same CSV always yields the same ids; each
    /// layer must use its own, or two layers adding to the same nodegroup
    /// would fuse their tiles. `None` gives them random ids, which can never
    /// collide across layers but are not reproducible. Cardinality-1 tiles
    /// are canonical either way, and resource ids always use the default
    /// namespace so cross-layer lookup works.
    pub uuid_namespace: Option<String>,
}

impl Default for BusinessDataCsvOptions {
    fn default() -> Self {
        Self {
            default_language: "en".to_string(),
            strict_concepts: true,
            uuid_namespace: None,
        }
    }
}

/// A parsed column header
#[derive(Debug, Clone)]
struct ColumnMapping {
    alias: String,
    language: Option<String>,
    node: ColumnNode,
}

/// Resolved node info for a column
#[derive(Debug, Clone)]
struct ColumnNode {
    nodeid: String,
    nodegroup_id: String,
    datatype: String,
}

/// Parse a header like "alias" or "alias (lang)" into (alias, Option<lang>)
fn parse_header(header: &str) -> (String, Option<String>) {
    let trimmed = header.trim();
    if let Some(paren_start) = trimmed.rfind('(') {
        if trimmed.ends_with(')') {
            let alias = trimmed[..paren_start].trim().to_string();
            let lang = trimmed[paren_start + 1..trimmed.len() - 1]
                .trim()
                .to_string();
            if !alias.is_empty() && !lang.is_empty() {
                return (alias, Some(lang));
            }
        }
    }
    (trimmed.to_string(), None)
}

/// Format a string value for tile data
fn format_string_value(value: &str, language: &str) -> serde_json::Value {
    serde_json::json!({
        language: {
            "value": value,
            "direction": "ltr"
        }
    })
}

/// Merge a language variant into an existing string value
fn merge_string_language(
    existing: &serde_json::Value,
    value: &str,
    language: &str,
) -> serde_json::Value {
    let mut obj = match existing.as_object() {
        Some(o) => o.clone(),
        None => serde_json::Map::new(),
    };
    obj.insert(
        language.to_string(),
        serde_json::json!({
            "value": value,
            "direction": "ltr"
        }),
    );
    serde_json::Value::Object(obj)
}

/// Context for coercing CSV cell values
struct CoerceContext<'a> {
    /// Where `concept`/`concept-list` values, and extension handlers' RDM
    /// markers, resolve: the supplied cache, the collections passed to the
    /// build, then the global RDM cache, per collection.
    concepts: &'a ConceptSources<'a>,
    diagnostics: &'a mut Vec<CsvModelDiagnostic>,
    line: usize,
    strict_concepts: bool,
    /// Extension-datatype handlers; `None` = core-only coercion.
    registry: Option<&'a ExtensionTypeRegistry>,
    /// The graph, for its prebuilt node configs (lent to handlers, not
    /// cloned per cell).
    graph: &'a StaticGraph,
    /// Handlers' resolved values in this file: a node's distinct values are
    /// resolved once each, as tree conversion's batches do.
    markers: &'a crate::json_conversion::MarkerCache,
}

/// The allowed target model graphids for a link node, read from each
/// `config.graphs[*].graphid` (populated from the `graphs` column in nodes.csv,
/// see C4). Empty if the node declares no target models.
fn link_target_graphids(node: &StaticNode) -> Vec<&str> {
    node.config
        .get("graphs")
        .and_then(|g| g.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|entry| entry.get("graphid").and_then(|v| v.as_str()))
                .filter(|s| !s.is_empty())
                .collect()
        })
        .unwrap_or_default()
}

/// Build one Arches resource-instance link object from a single CSV cell token.
///
/// A token that is already a UUID is used verbatim. A non-UUID token (a business
/// `ResourceID`, e.g. `ferrymen`) is resolved to the deterministic resource
/// instance id of the target model — `uuid5(("resource", target_graphid), token)`,
/// the same derivation the loader uses when it builds that resource — provided the
/// link node declares exactly one target model in `config.graphs` (C4). With no
/// target model, or with several (so the key is ambiguous), a non-UUID token cannot
/// be resolved and is rejected with an error diagnostic rather than stored as an
/// unresolvable literal (C3).
fn build_resource_link(
    token: &str,
    node: &StaticNode,
    node_label: &str,
    ctx: &mut CoerceContext<'_>,
) -> Option<serde_json::Value> {
    let resource_id = if uuid::Uuid::parse_str(token).is_ok() {
        token.to_string()
    } else {
        let targets = link_target_graphids(node);
        match targets.as_slice() {
            [single] => crate::json_conversion::resource_id_for_key(single, token),
            other => {
                let reason = if other.is_empty() {
                    "the node declares no target model (graphs) to derive a resource id from"
                } else {
                    "the node allows multiple target models, so a bare ResourceID is ambiguous — \
                     use a resource instance UUID"
                };
                ctx.diagnostics.push(CsvModelDiagnostic {
                    level: DiagnosticLevel::Error,
                    file: "business_data.csv".to_string(),
                    line: Some(ctx.line),
                    message: format!(
                        "Cannot resolve ResourceID '{}' for link node '{}': value is not a UUID and {}",
                        token, node_label, reason
                    ),
                });
                return None;
            }
        }
    };

    let rxr_id = generate_uuid_v5(("resource-x-resource", None), &resource_id);
    Some(serde_json::json!({
        "resourceId": resource_id,
        "resourceXresourceId": rxr_id,
        "ontologyProperty": "",
        "inverseOntologyProperty": ""
    }))
}

/// Convert a CSV cell value to the appropriate tile data value
fn coerce_value(
    raw: &str,
    datatype: &str,
    language: &str,
    node: &StaticNode,
    ctx: &mut CoerceContext<'_>,
) -> Option<serde_json::Value> {
    if raw.is_empty() {
        return None;
    }

    let node_label = node.alias.as_deref().unwrap_or(&node.nodeid);

    match datatype {
        "string" => Some(format_string_value(raw, language)),
        "number" => match raw.parse::<f64>() {
            Ok(n) => Some(serde_json::json!(n)),
            Err(_) => {
                ctx.diagnostics.push(CsvModelDiagnostic {
                    level: DiagnosticLevel::Error,
                    file: "business_data.csv".to_string(),
                    line: Some(ctx.line),
                    message: format!("Cannot parse '{}' as number for node '{}'", raw, node_label),
                });
                None
            }
        },
        "date" => {
            let normalized = normalize_date_string(raw).unwrap_or_else(|_| raw.to_string());
            Some(serde_json::Value::String(normalized))
        }
        "boolean" => match raw.to_lowercase().as_str() {
            "true" | "yes" | "1" => Some(serde_json::Value::Bool(true)),
            "false" | "no" | "0" => Some(serde_json::Value::Bool(false)),
            _ => {
                ctx.diagnostics.push(CsvModelDiagnostic {
                    level: DiagnosticLevel::Error,
                    file: "business_data.csv".to_string(),
                    line: Some(ctx.line),
                    message: format!(
                        "Cannot parse '{}' as boolean for node '{}'",
                        raw, node_label
                    ),
                });
                None
            }
        },
        "concept" => resolve_concept_cell(raw, node, ctx).map(serde_json::Value::String),
        "domain-value" => resolve_domain_value(raw, node, ctx).map(serde_json::Value::String),
        "concept-list" | "domain-value-list" => {
            let resolve_one = if datatype == "concept-list" {
                resolve_concept_cell
            } else {
                resolve_domain_value
            };
            let ids: Vec<serde_json::Value> = raw
                .split(',')
                .map(|s| s.trim())
                .filter(|s| !s.is_empty())
                .filter_map(|label| resolve_one(label, node, ctx))
                .map(serde_json::Value::String)
                .collect();
            if ids.is_empty() {
                None
            } else {
                Some(serde_json::Value::Array(ids))
            }
        }
        // A single resource-instance is stored in the SAME shape as a list — an
        // array of link objects — just constrained to one entry, matching how
        // Arches and the ORM read side (ResourceInstanceViewModel) treat it (C2).
        "resource-instance" => {
            let link = build_resource_link(raw.trim(), node, node_label, ctx)?;
            Some(serde_json::Value::Array(vec![link]))
        }
        "resource-instance-list" => {
            let arr: Vec<serde_json::Value> = raw
                .split(',')
                .map(|s| s.trim())
                .filter(|s| !s.is_empty())
                .filter_map(|r| build_resource_link(r, node, node_label, ctx))
                .collect();
            if arr.is_empty() {
                None
            } else {
                Some(serde_json::Value::Array(arr))
            }
        }
        "geojson-feature-collection" => match serde_json::from_str::<serde_json::Value>(raw) {
            Ok(v) => {
                let result = coerce_geojson(&v);
                if result.is_error() {
                    ctx.diagnostics.push(CsvModelDiagnostic {
                        level: DiagnosticLevel::Error,
                        file: "business_data.csv".to_string(),
                        line: Some(ctx.line),
                        message: format!(
                            "Invalid GeoJSON for node '{}': {}",
                            node_label,
                            result.error.unwrap_or_default()
                        ),
                    });
                    None
                } else {
                    for warning in &result.warnings {
                        ctx.diagnostics.push(CsvModelDiagnostic {
                            level: DiagnosticLevel::Warning,
                            file: "business_data.csv".to_string(),
                            line: Some(ctx.line),
                            message: format!("Node '{}': {}", node_label, warning),
                        });
                    }
                    Some(result.tile_data)
                }
            }
            Err(_) => {
                ctx.diagnostics.push(CsvModelDiagnostic {
                    level: DiagnosticLevel::Error,
                    file: "business_data.csv".to_string(),
                    line: Some(ctx.line),
                    message: format!("Cannot parse GeoJSON for node '{}'", node_label),
                });
                None
            }
        },
        "file-list" => {
            ctx.diagnostics.push(CsvModelDiagnostic {
                level: DiagnosticLevel::Warning,
                file: "business_data.csv".to_string(),
                line: Some(ctx.line),
                message: format!(
                    "file-list datatype not supported in CSV import for node '{}'",
                    node_label
                ),
            });
            None
        }
        "semantic" => None,
        _ => {
            // Extension datatypes core doesn't own (e.g. CLM `reference`):
            // delegate to the registered handler's coerce, then its
            // resolve_markers, against the build's concept sources, as tree
            // conversion does: the tile value is the handler's (for CLM,
            // Arches' references).
            if let Some(reg) = ctx.registry {
                // The graph's config for the node, `{}` when it has none (as
                // the handler was always given).
                let empty = serde_json::Value::Object(Default::default());
                let cfg = ctx.graph.node_config_value(&node.nodeid).unwrap_or(&empty);
                let coerced = match reg.coerce(
                    datatype,
                    &serde_json::Value::String(raw.to_string()),
                    Some(cfg),
                ) {
                    // A value the handler refuses is the author's mistake, as
                    // any other bad cell: an error, naming what's wrong, and
                    // nothing stored.
                    Err(e) => Err(e.message),
                    Ok(Some(result)) => match &result.error {
                        Some(message) => Err(message.clone()),
                        None => Ok(Some(result)),
                    },
                    Ok(None) => Ok(None),
                };
                let coerced = match coerced {
                    Err(message) => {
                        ctx.diagnostics.push(CsvModelDiagnostic {
                            level: DiagnosticLevel::Error,
                            file: "business_data.csv".to_string(),
                            line: Some(ctx.line),
                            message: format!(
                                "Invalid '{}' value for node '{}': {}",
                                datatype, node_label, message
                            ),
                        });
                        return None;
                    }
                    Ok(coerced) => coerced,
                };
                if coerced.is_none() && reg.has(datatype) {
                    ctx.diagnostics.push(CsvModelDiagnostic {
                        level: DiagnosticLevel::Warning,
                        file: "business_data.csv".to_string(),
                        line: Some(ctx.line),
                        message: format!(
                            "The '{}' handler has no coercion, so node '{}' stores the cell \
                             as a raw string",
                            datatype, node_label
                        ),
                    });
                    return Some(serde_json::Value::String(raw.to_string()));
                }
                if let Some(result) = coerced {
                    for warning in &result.warnings {
                        ctx.diagnostics.push(CsvModelDiagnostic {
                            level: DiagnosticLevel::Warning,
                            file: "business_data.csv".to_string(),
                            line: Some(ctx.line),
                            message: format!("{} for node '{}'", warning, node_label),
                        });
                    }
                    // Resolved once per distinct value in the file; an error
                    // isn't kept, so each of its cells reports it.
                    let markers = ctx.markers;
                    let key = crate::json_conversion::MarkerCache::key(
                        &node.nodeid,
                        language,
                        &result.tile_data,
                    );
                    let held = markers.get(key, &node.nodeid, language, &result.tile_data);
                    let resolved = match held {
                        Some(Some(hit)) => (*hit).clone(),
                        Some(None) => result.tile_data,
                        None => match reg.resolve_markers(
                            datatype,
                            &result.tile_data,
                            language,
                            Some(cfg),
                            ctx.concepts,
                        ) {
                            Ok(resolved) => {
                                markers.insert(
                                    key,
                                    &node.nodeid,
                                    language,
                                    &result.tile_data,
                                    resolved.as_ref(),
                                );
                                resolved.unwrap_or(result.tile_data)
                            }
                            Err(e) => {
                                concept_diagnostic(ctx, node, e.message);
                                result.tile_data
                            }
                        },
                    };
                    report_unresolved_markers(&resolved, node, ctx);
                    return Some(resolved);
                }
            }
            ctx.diagnostics.push(CsvModelDiagnostic {
                level: DiagnosticLevel::Warning,
                file: "business_data.csv".to_string(),
                line: Some(ctx.line),
                message: format!(
                    "Unknown datatype '{}' for node '{}', storing as raw string",
                    datatype, node_label
                ),
            });
            Some(serde_json::Value::String(raw.to_string()))
        }
    }
}

/// A diagnostic for each RDM lookup marker the node's handler left
/// unresolved (`{"__needs_rdm_label_lookup": true, "label": ...}` or
/// `{"__needs_rdm_lookup": true, "uuid": ...}`): a label or id its collection,
/// in the build's concept sources, doesn't hold.
fn report_unresolved_markers(value: &Value, node: &StaticNode, ctx: &mut CoerceContext<'_>) {
    let is_marker = |key: &str| value.get(key).and_then(|v| v.as_bool()).unwrap_or(false);
    let raw = if is_marker("__needs_rdm_label_lookup") {
        value.get("label")
    } else if is_marker("__needs_rdm_lookup") {
        value.get("uuid")
    } else {
        None
    };
    match (value, raw.and_then(|v| v.as_str())) {
        (Value::Array(items), _) => {
            for item in items {
                report_unresolved_markers(item, node, ctx);
            }
        }
        (_, Some(raw)) => {
            let config = Value::Object(node.config.clone().into_iter().collect());
            let collection = ctx
                .registry
                .and_then(|registry| registry.get(&node.datatype))
                .and_then(|handler| handler.collection_id(&config))
                .unwrap_or_else(|| "(none named)".to_string());
            concept_diagnostic(
                ctx,
                node,
                format!("cannot resolve '{raw}' in collection '{collection}'"),
            );
        }
        _ => {}
    }
}

/// A `concept`/`concept-list` cell as the value id its tile stores, resolved
/// in the node's `rdmCollection` ([`resolve_concept_value`]); a diagnostic if
/// it isn't the collection's.
fn resolve_concept_cell(
    raw: &str,
    node: &StaticNode,
    ctx: &mut CoerceContext<'_>,
) -> Option<String> {
    let Some(collection_id) = node_collection_id(node) else {
        concept_diagnostic(
            ctx,
            node,
            format!("cannot resolve '{raw}': the node has no rdmCollection"),
        );
        return None;
    };
    match resolve_concept_value(ctx.concepts, collection_id, raw, ConceptIdKind::Value) {
        Ok(Some(id)) => Some(id),
        Ok(None) => Some(raw.to_string()),
        Err(message) => {
            concept_diagnostic(ctx, node, message);
            None
        }
    }
}

/// A concept value's diagnostic: an error with `strict_concepts`, else a
/// warning.
fn concept_diagnostic(ctx: &mut CoerceContext<'_>, node: &StaticNode, message: String) {
    let level = if ctx.strict_concepts {
        DiagnosticLevel::Error
    } else {
        DiagnosticLevel::Warning
    };
    ctx.diagnostics.push(CsvModelDiagnostic {
        level,
        file: "business_data.csv".to_string(),
        line: Some(ctx.line),
        message: format!(
            "{} for node '{}'",
            message,
            node.alias.as_deref().unwrap_or(&node.nodeid)
        ),
    });
}

/// Resolve a `domain-value` cell to the option id its tile stores, from the
/// node's own options (`config.options`, as Arches keeps them): an option's
/// id, or its text in any language, ignoring case.
fn resolve_domain_value(
    cell: &str,
    node: &StaticNode,
    ctx: &mut CoerceContext<'_>,
) -> Option<String> {
    let domain = crate::node_config::NodeConfigDomain::from_config(&node.config);
    let found = domain
        .value_from_id(cell.trim())
        .or_else(|| domain.value_from_label(cell));
    if let Some(option) = found {
        return Some(option.id.clone());
    }
    concept_diagnostic(
        ctx,
        node,
        format!("'{cell}' is none of the domain's options"),
    );
    None
}

/// Build resources from a business data CSV.
///
/// Resolves node aliases to UUIDs from the graph, concept labels to UUIDs
/// from the collections. Generates deterministic UUIDs for resources and tiles.
///
/// # Arguments
/// * `csv_data` - The CSV string (headers + data rows)
/// * `graph` - A built StaticGraph with node definitions
/// * `collections` - SKOS collections for concept resolution
/// * `options` - Loading options
///
/// # Returns
/// A list of StaticResources, or error with diagnostics
pub fn build_resources_from_business_csv(
    csv_data: &str,
    graph: &StaticGraph,
    collections: &[SkosCollection],
    options: BusinessDataCsvOptions,
) -> Result<Vec<StaticResource>, CsvModelError> {
    build_resources_from_business_csv_with_context(
        csv_data,
        graph,
        collections,
        None,
        options,
        None,
    )
}

/// Build resources, resolving concept/reference labels to ids.
///
/// Each `concept`/`concept-list` value (label or id) resolves in its node's
/// `rdmCollection` only, as the JSON load's validation checks it
/// ([`resolve_concept_value`]): against `supplied`, else `collections`, else
/// the global RDM cache, per collection. An extension handler's RDM markers
/// resolve the same way, in the collection the handler names.
///
/// When `registry` is provided, unknown datatypes are coerced via their
/// extension handler instead of stored as bare strings.
///
/// Drops the load's warnings; [`build_resources_from_business_csv_with_warnings`]
/// returns them.
pub fn build_resources_from_business_csv_with_context(
    csv_data: &str,
    graph: &StaticGraph,
    collections: &[SkosCollection],
    registry: Option<&ExtensionTypeRegistry>,
    options: BusinessDataCsvOptions,
    supplied: Option<&crate::RdmCache>,
) -> Result<Vec<StaticResource>, CsvModelError> {
    build_resources_from_business_csv_with_warnings(
        csv_data,
        graph,
        collections,
        registry,
        options,
        supplied,
    )
    .map(|(resources, _)| resources)
}

/// [`build_resources_from_business_csv_with_context`], with the warnings of a
/// load that succeeds (an unmatched column, an unresolved concept when not
/// strict, a handler's warning). A load with an error returns every
/// diagnostic, warnings too, in its `CsvModelError`.
pub fn build_resources_from_business_csv_with_warnings(
    csv_data: &str,
    graph: &StaticGraph,
    collections: &[SkosCollection],
    registry: Option<&ExtensionTypeRegistry>,
    options: BusinessDataCsvOptions,
    supplied: Option<&crate::RdmCache>,
) -> Result<(Vec<StaticResource>, Vec<CsvModelDiagnostic>), CsvModelError> {
    if let Some(ns) = options.uuid_namespace.as_deref() {
        crate::graph_mutator::check_uuid_namespace(ns).map_err(|message| CsvModelError {
            diagnostics: vec![CsvModelDiagnostic {
                level: DiagnosticLevel::Error,
                file: "business_data.csv".to_string(),
                line: None,
                message,
            }],
        })?;
    }
    let mut diagnostics: Vec<CsvModelDiagnostic> = Vec::new();

    // Build lookup indices
    let alias_to_node: HashMap<String, &StaticNode> = graph
        .nodes
        .iter()
        .filter_map(|n| n.alias.as_ref().map(|a| (a.clone(), n)))
        .collect();

    let concepts = ConceptSources::new(supplied, Some(collections));
    // One for the file: the concepts are fixed for it, as for a batch.
    let markers = crate::json_conversion::MarkerCache::default();

    // Parse CSV
    let mut reader = csv::ReaderBuilder::new()
        .has_headers(true)
        .flexible(true)
        .trim(csv::Trim::All)
        .from_reader(csv_data.as_bytes());

    // Parse headers
    let headers = reader.headers().map_err(|e| CsvModelError {
        diagnostics: vec![CsvModelDiagnostic {
            level: DiagnosticLevel::Error,
            file: "business_data.csv".to_string(),
            line: Some(1),
            message: format!("Failed to parse CSV headers: {}", e),
        }],
    })?;

    let header_vec: Vec<String> = headers.iter().map(|h| h.to_string()).collect();

    // First column must be ResourceID
    if header_vec.is_empty() || header_vec[0].to_lowercase() != "resourceid" {
        return Err(CsvModelError {
            diagnostics: vec![CsvModelDiagnostic {
                level: DiagnosticLevel::Error,
                file: "business_data.csv".to_string(),
                line: Some(1),
                message: "First column must be 'ResourceID'".to_string(),
            }],
        });
    }

    // Map columns to nodes
    let mut column_mappings: Vec<Option<ColumnMapping>> = Vec::new();
    column_mappings.push(None); // ResourceID column

    for header in &header_vec[1..] {
        let (alias, lang) = parse_header(header);
        if let Some(node) = alias_to_node.get(&alias) {
            if node.datatype == "semantic" {
                diagnostics.push(CsvModelDiagnostic {
                    level: DiagnosticLevel::Warning,
                    file: "business_data.csv".to_string(),
                    line: Some(1),
                    message: format!(
                        "Column '{}' maps to semantic node '{}' — semantic nodes don't carry data, column will be ignored",
                        header, alias
                    ),
                });
                column_mappings.push(None);
            } else {
                column_mappings.push(Some(ColumnMapping {
                    alias: alias.clone(),
                    language: lang,
                    node: ColumnNode {
                        nodeid: node.nodeid.clone(),
                        nodegroup_id: node
                            .nodegroup_id
                            .clone()
                            .unwrap_or_else(|| node.nodeid.clone()),
                        datatype: node.datatype.clone(),
                    },
                }));
            }
        } else {
            diagnostics.push(CsvModelDiagnostic {
                level: DiagnosticLevel::Warning,
                file: "business_data.csv".to_string(),
                line: Some(1),
                message: format!(
                    "Column '{}' does not match any node alias in graph '{}'",
                    header,
                    graph.name.to_string_default()
                ),
            });
            column_mappings.push(None);
        }
    }

    // Read all rows and group by ResourceID
    let mut resource_rows: Vec<(String, Vec<(usize, csv::StringRecord)>)> = Vec::new();
    let mut current_id: Option<String> = None;

    for (row_idx, result) in reader.records().enumerate() {
        let line = row_idx + 2; // 1-indexed, after header
        let record = result.map_err(|e| CsvModelError {
            diagnostics: vec![CsvModelDiagnostic {
                level: DiagnosticLevel::Error,
                file: "business_data.csv".to_string(),
                line: Some(line),
                message: format!("Failed to parse CSV row: {}", e),
            }],
        })?;

        let resource_id = record.get(0).unwrap_or("").trim().to_string();
        if resource_id.is_empty() {
            diagnostics.push(CsvModelDiagnostic {
                level: DiagnosticLevel::Warning,
                file: "business_data.csv".to_string(),
                line: Some(line),
                message: "Empty ResourceID, skipping row".to_string(),
            });
            continue;
        }

        match &current_id {
            Some(id) if id == &resource_id => {
                resource_rows.last_mut().unwrap().1.push((line, record));
            }
            _ => {
                // Check for non-contiguous duplicates
                if resource_rows.iter().any(|(id, _)| id == &resource_id) {
                    diagnostics.push(CsvModelDiagnostic {
                        level: DiagnosticLevel::Error,
                        file: "business_data.csv".to_string(),
                        line: Some(line),
                        message: format!(
                            "Non-contiguous ResourceID '{}' — rows for the same resource must be grouped together",
                            resource_id
                        ),
                    });
                    continue;
                }
                current_id = Some(resource_id.clone());
                resource_rows.push((resource_id, vec![(line, record)]));
            }
        }
    }

    // Check for errors so far
    if diagnostics
        .iter()
        .any(|d| d.level == DiagnosticLevel::Error)
    {
        return Err(CsvModelError { diagnostics });
    }

    // Build nodegroup cardinality lookup
    let ng_cardinality: HashMap<String, String> = graph
        .nodegroups
        .iter()
        .map(|ng| {
            (
                ng.nodegroupid.clone(),
                ng.cardinality.clone().unwrap_or_else(|| "1".to_string()),
            )
        })
        .collect();

    // Build parent nodegroup lookup
    let ng_parent: HashMap<String, String> = graph
        .nodegroups
        .iter()
        .filter_map(|ng| {
            ng.parentnodegroup_id
                .as_ref()
                .map(|p| (ng.nodegroupid.clone(), p.clone()))
        })
        .collect();

    let ng_position: HashMap<&str, usize> = graph
        .nodegroups
        .iter()
        .enumerate()
        .map(|(i, ng)| (ng.nodegroupid.as_str(), i))
        .collect();

    // Number of ancestors, bounded by the nodegroup count so a malformed cycle
    // can't loop forever.
    let ng_depth = |ng_id: &str| -> usize {
        let mut depth = 0;
        let mut current = ng_id;
        while let Some(parent) = ng_parent.get(current) {
            if depth > ng_parent.len() {
                break;
            }
            depth += 1;
            current = parent;
        }
        depth
    };

    // Build resources
    let mut resources: Vec<StaticResource> = Vec::new();

    // Tile ID generator: uses custom namespace if provided, default otherwise.
    // Resource IDs always use the default namespace so cross-layer lookup works.
    let gen_tile_id = |group: (&str, Option<&str>), key: &str| -> String {
        match &options.uuid_namespace {
            Some(ns) => generate_uuid_v5_with_ns(ns, group, key),
            None => generate_uuid_v5(group, key),
        }
    };

    for (resource_id, rows) in &resource_rows {
        let resourceinstanceid = generate_uuid_v5(("resource", Some(&graph.graphid)), resource_id);

        // Determine display name: use first non-empty string value, or resource_id
        let display_name = find_display_name(rows, &column_mappings, resource_id);

        // Group data by nodegroup
        // For each nodegroup, collect: Vec<(row_index, BTreeMap<nodeid, value>)>
        type TileData = BTreeMap<String, serde_json::Value>;
        let mut ng_data: HashMap<String, Vec<(usize, TileData)>> = HashMap::new();

        for (line, record) in rows {
            // For this row, group cell values by nodegroup
            let mut row_ng_data: HashMap<String, TileData> = HashMap::new();

            for (col_idx, mapping) in column_mappings.iter().enumerate() {
                let Some(mapping) = mapping else { continue };
                let raw = record.get(col_idx).unwrap_or("").trim();
                if raw.is_empty() {
                    continue;
                }

                let language = mapping
                    .language
                    .as_deref()
                    .unwrap_or(&options.default_language);

                let node = alias_to_node.get(&mapping.alias).unwrap();

                let mut ctx = CoerceContext {
                    concepts: &concepts,
                    diagnostics: &mut diagnostics,
                    line: *line,
                    strict_concepts: options.strict_concepts,
                    registry,
                    graph,
                    markers: &markers,
                };
                let value = coerce_value(raw, &mapping.node.datatype, language, node, &mut ctx);

                if let Some(val) = value {
                    let ng_entry = row_ng_data
                        .entry(mapping.node.nodegroup_id.clone())
                        .or_default();

                    // Handle multilingual merge for strings
                    if mapping.node.datatype == "string" && mapping.language.is_some() {
                        if let Some(existing) = ng_entry.get(&mapping.node.nodeid) {
                            let merged = merge_string_language(existing, raw, language);
                            ng_entry.insert(mapping.node.nodeid.clone(), merged);
                        } else {
                            ng_entry.insert(mapping.node.nodeid.clone(), val);
                        }
                    } else {
                        ng_entry.insert(mapping.node.nodeid.clone(), val);
                    }
                }
            }

            // Merge this row's data into the nodegroup tracker
            for (ng_id, data) in row_ng_data {
                let entries = ng_data.entry(ng_id).or_default();
                entries.push((*line, data));
            }
        }

        // A child's tile hangs from its parent's, so every ancestor of a
        // nodegroup with data gets an empty tile if it has none, as tree-to-tiles
        // writes one: otherwise the child would be an orphan no read can place.
        let with_data: Vec<(String, usize)> = ng_data
            .iter()
            .map(|(ng_id, entries)| (ng_id.clone(), entries.first().map_or(0, |(line, _)| *line)))
            .collect();
        for (ng_id, line) in with_data {
            let mut current = ng_id.as_str();
            for _ in 0..ng_parent.len() {
                let Some(parent) = ng_parent.get(current) else {
                    break;
                };
                if ng_data.contains_key(parent) {
                    break;
                }
                ng_data.insert(parent.clone(), vec![(line, TileData::new())]);
                current = parent;
            }
        }

        // Check for errors before building tiles
        if diagnostics
            .iter()
            .any(|d| d.level == DiagnosticLevel::Error)
        {
            return Err(CsvModelError { diagnostics });
        }

        // Build tiles
        let mut tiles: Vec<StaticTile> = Vec::new();

        // Track parent tiles for nested nodegroups
        let mut parent_tile_ids: HashMap<String, Vec<String>> = HashMap::new();

        // Every parent before its children, at any depth, so a child can always
        // find its parent's tile; ties follow the graph's nodegroup order, so tile
        // order doesn't depend on HashMap iteration.
        let mut ng_ids: Vec<String> = ng_data.keys().cloned().collect();
        ng_ids.sort_by_key(|ng_id| (ng_depth(ng_id), ng_position.get(ng_id.as_str()).copied()));

        for ng_id in &ng_ids {
            let entries = ng_data.get(ng_id).unwrap();
            let cardinality = ng_cardinality.get(ng_id).map(|s| s.as_str()).unwrap_or("1");

            let parent_ng_id = ng_parent.get(ng_id);

            if cardinality == "n" {
                // Each entry (row) gets its own tile
                for (sortorder, (_line, data)) in entries.iter().enumerate() {
                    let tileid = match options.uuid_namespace.as_deref() {
                        Some(ns) => crate::graph::multi_tile_id(
                            Some(ns),
                            &resourceinstanceid,
                            ng_id,
                            sortorder as u32,
                        ),
                        None => uuid::Uuid::new_v4().to_string(),
                    };

                    let parenttile_id = parent_ng_id
                        .and_then(|png_id| {
                            parent_tile_ids.get(png_id).and_then(|ids| {
                                // Match by sortorder for cardinality-n parents,
                                // or first tile for cardinality-1 parents
                                ids.get(sortorder).or_else(|| ids.first())
                            })
                        })
                        .cloned();

                    tiles.push(StaticTile {
                        tileid: Some(tileid.clone()),
                        nodegroup_id: ng_id.clone(),
                        parenttile_id,
                        resourceinstance_id: resourceinstanceid.clone(),
                        sortorder: Some(sortorder as i32),
                        provisionaledits: None,
                        data: data.clone(),
                    });

                    parent_tile_ids
                        .entry(ng_id.clone())
                        .or_default()
                        .push(tileid);
                }
            } else {
                // Cardinality 1: merge all entries into a single tile
                let mut merged_data = TileData::new();
                for (_line, data) in entries {
                    for (node_id, value) in data {
                        if let Some(existing) = merged_data.get(node_id) {
                            // For strings, merge languages; otherwise, warn on conflict
                            if existing.is_object() && value.is_object() {
                                let merged = merge_objects(
                                    existing.as_object().unwrap(),
                                    value.as_object().unwrap(),
                                );
                                merged_data
                                    .insert(node_id.clone(), serde_json::Value::Object(merged));
                            } else if existing != value {
                                diagnostics.push(CsvModelDiagnostic {
                                    level: DiagnosticLevel::Warning,
                                    file: "business_data.csv".to_string(),
                                    line: Some(*_line),
                                    message: format!(
                                        "Conflicting values for node '{}' in cardinality-1 nodegroup '{}', using last value",
                                        node_id, ng_id
                                    ),
                                });
                                merged_data.insert(node_id.clone(), value.clone());
                            }
                        } else {
                            merged_data.insert(node_id.clone(), value.clone());
                        }
                    }
                }

                let tileid = gen_tile_id(("tile", Some(&resourceinstanceid)), ng_id);

                let parenttile_id = parent_ng_id
                    .and_then(|png_id| parent_tile_ids.get(png_id).and_then(|ids| ids.first()))
                    .cloned();

                tiles.push(StaticTile {
                    tileid: Some(tileid.clone()),
                    nodegroup_id: ng_id.clone(),
                    parenttile_id,
                    resourceinstance_id: resourceinstanceid.clone(),
                    sortorder: Some(0),
                    provisionaledits: None,
                    data: merged_data,
                });

                parent_tile_ids
                    .entry(ng_id.clone())
                    .or_default()
                    .push(tileid);
            }
        }

        // Rewrite cardinality-1 tile ids to their canonical (derivable) form, so a
        // standalone layer can compute and override them — including nested ones,
        // which the namespace-based ids above left unaddressable (L7). Cardinality-n
        // tiles keep their namespace-isolated ids (so they still accumulate across
        // layers); this only rewrites single-valued tiles and fixes up the
        // parenttile_id of their children. Mirrors json_conversion::tree_to_tiles.
        crate::json_conversion::assign_canonical_tile_ids(
            &mut tiles,
            crate::json_conversion::cardinality_one(graph),
            &resourceinstanceid,
            crate::json_conversion::MultiTileIds::Keep,
        );

        resources.push(StaticResource {
            resourceinstance: StaticResourceMetadata {
                resourceinstanceid: resourceinstanceid.clone(),
                graph_id: graph.graphid.clone(),
                name: display_name,
                legacyid: Some(resource_id.clone()),
                descriptors: StaticResourceDescriptors::default(),
                publication_id: None,
                principaluser_id: None,
                // Written against this version of the model, as Arches
                // stamps a resource on save
                graph_publication_id: graph.publication_id(),
                createdtime: None,
                lastmodified: None,
                resource_instance_lifecycle_state_id: None,
                lifecycle_state_conflict: Vec::new(),
            },
            tiles: Some(tiles),
            metadata: HashMap::new(),
            cache: None,
            scopes: None,
            tiles_loaded: Some(true),
        });
    }

    // Stored derive functions (e.g. UTM), as tree-to-tiles runs them.
    if let Err(message) =
        crate::graph::apply_stored_derive_functions_to_resources(&mut resources, graph, None)
    {
        diagnostics.push(CsvModelDiagnostic {
            level: DiagnosticLevel::Error,
            file: "business_data.csv".to_string(),
            line: None,
            message,
        });
    }

    // Check for any remaining errors
    if diagnostics
        .iter()
        .any(|d| d.level == DiagnosticLevel::Error)
    {
        return Err(CsvModelError { diagnostics });
    }

    // No errors, so these are all warnings.
    Ok((resources, diagnostics))
}

/// Find the display name from the first non-empty string column value
fn find_display_name(
    rows: &[(usize, csv::StringRecord)],
    column_mappings: &[Option<ColumnMapping>],
    fallback: &str,
) -> String {
    for (_line, record) in rows {
        for (col_idx, mapping) in column_mappings.iter().enumerate() {
            if let Some(mapping) = mapping {
                if mapping.node.datatype == "string" && mapping.language.is_none() {
                    let raw = record.get(col_idx).unwrap_or("").trim();
                    if !raw.is_empty() {
                        return raw.to_string();
                    }
                }
            }
        }
    }
    fallback.to_string()
}

/// Merge two JSON objects (for multilingual string merging)
fn merge_objects(
    a: &serde_json::Map<String, serde_json::Value>,
    b: &serde_json::Map<String, serde_json::Value>,
) -> serde_json::Map<String, serde_json::Value> {
    let mut result = a.clone();
    for (k, v) in b {
        result.insert(k.clone(), v.clone());
    }
    result
}

/// Every binding's business-data-from-CSV entry point: the graph and
/// collections as JSON, extension types coerced through `registry`, and each
/// concept value resolved in its node's collection as
/// [`build_resources_from_business_csv_with_context`] does: against the
/// collections, else the global RDM cache, per collection (so a global cache
/// holding another version of one of these can't override it). The resources
/// as a business data file, with the load's warnings beside it.
pub fn business_data_from_csv_json(
    csv_data: &str,
    graph_json: &str,
    collections_json: &str,
    options: BusinessDataCsvOptions,
    registry: Option<&ExtensionTypeRegistry>,
) -> Result<BusinessDataCsvResult, String> {
    let graph: StaticGraph =
        serde_json::from_str(graph_json).map_err(|e| format!("Invalid graph JSON: {e}"))?;
    let collections: Vec<SkosCollection> = serde_json::from_str(collections_json)
        .map_err(|e| format!("Invalid collections JSON: {e}"))?;
    let (resources, warnings) = build_resources_from_business_csv_with_warnings(
        csv_data,
        &graph,
        &collections,
        registry,
        options,
        None,
    )
    .map_err(|e| e.to_string())?;
    Ok(BusinessDataCsvResult {
        business_data: crate::BusinessData { resources },
        warnings,
    })
}

/// A business-data CSV load: the resources, as a business data file's
/// `business_data`, and the load's warnings (empty when there are none).
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct BusinessDataCsvResult {
    pub business_data: crate::BusinessData,
    pub warnings: Vec<CsvModelDiagnostic>,
}

pub fn wrap_business_data(resources: &[StaticResource]) -> serde_json::Value {
    serde_json::json!({
        "business_data": {
            "resources": resources
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::csv_model_loader::build_graph_from_model_csvs;
    use crate::graph_mutator::MutatorOptions;

    const GRAPH_CSV: &str = "name,ontology_class,author,description,is_resource
Historical Person,http://www.cidoc-crm.org/cidoc-crm/E21_Person,,A person,true";

    const NODES_CSV: &str = "\
parent_alias,alias,name,datatype,cardinality,ontology_class,parent_property,description,collection_name,required,searchable,exportable,sortorder
,names,Names,semantic,n,http://www.cidoc-crm.org/cidoc-crm/E41_Appellation,http://www.cidoc-crm.org/cidoc-crm/P1_is_identified_by,,,,,,1
names,name_value,Name Value,string,1,http://www.cidoc-crm.org/cidoc-crm/E33_Linguistic_Object,http://www.cidoc-crm.org/cidoc-crm/P3_has_note,,,true,true,,2
names,name_type,Name Type,concept,1,http://www.cidoc-crm.org/cidoc-crm/E55_Type,http://www.cidoc-crm.org/cidoc-crm/P2_has_type,,Name Types,,,,3
,birth_date,Birth Date,date,1,http://www.cidoc-crm.org/cidoc-crm/E52_Time-Span,http://www.cidoc-crm.org/cidoc-crm/P4_has_time-span,,,,,,4
,person_type,Person Type,concept,1,http://www.cidoc-crm.org/cidoc-crm/E55_Type,http://www.cidoc-crm.org/cidoc-crm/P2_has_type,,Person Types,,,,5";

    const COLLECTIONS_CSV: &str = "\
collection_name,concept_label,parent_label,sort_order
Name Types,Preferred Name,,1
Name Types,Alternative Name,,2
Name Types,Birth Name,,3
Person Types,Historical Figure,,1
Person Types,Fictional Character,,2";

    fn build_test_graph() -> (StaticGraph, Vec<SkosCollection>) {
        build_graph_from_model_csvs(
            GRAPH_CSV,
            NODES_CSV,
            Some(COLLECTIONS_CSV),
            "https://example.org/test",
            MutatorOptions::default(),
        )
        .expect("Failed to build test graph")
    }

    #[test]
    fn test_single_resource() {
        let (graph, collections) = build_test_graph();

        let csv = "\
ResourceID,name_value,birth_date
john-1,John Smith,1850-03-15";

        let resources = build_resources_from_business_csv(
            csv,
            &graph,
            &collections,
            BusinessDataCsvOptions {
                strict_concepts: false,
                ..Default::default()
            },
        )
        .expect("Should build successfully");

        assert_eq!(resources.len(), 1);
        let r = &resources[0];
        assert_eq!(r.resourceinstance.name, "John Smith");
        assert_eq!(r.resourceinstance.legacyid.as_deref(), Some("john-1"));
        assert_eq!(r.resourceinstance.graph_id, graph.graphid);
        assert!(!r.tiles.as_ref().unwrap().is_empty());
    }

    #[test]
    fn test_cardinality_n() {
        let (graph, collections) = build_test_graph();

        let csv = "\
ResourceID,name_value,name_type
john-1,John Smith,Preferred Name
john-1,Seán Mac Gabhann,Alternative Name";

        let resources =
            build_resources_from_business_csv(csv, &graph, &collections, Default::default())
                .expect("Should build successfully");

        assert_eq!(resources.len(), 1);
        let tiles = resources[0].tiles.as_ref().unwrap();
        // names is cardinality-n, so 2 rows = 2 tiles for that nodegroup
        let names_ng = graph
            .nodes
            .iter()
            .find(|n| n.alias.as_deref() == Some("names"))
            .unwrap()
            .nodeid
            .clone();
        let name_tiles: Vec<_> = tiles
            .iter()
            .filter(|t| t.nodegroup_id == names_ng)
            .collect();
        assert_eq!(name_tiles.len(), 2);
    }

    #[test]
    fn test_concept_resolution() {
        let (graph, collections) = build_test_graph();

        let csv = "\
ResourceID,name_value,name_type
john-1,John Smith,Preferred Name";

        let resources =
            build_resources_from_business_csv(csv, &graph, &collections, Default::default())
                .expect("Should build successfully");

        let tiles = resources[0].tiles.as_ref().unwrap();
        // Find the tile that has name_type data
        let name_type_node = graph
            .nodes
            .iter()
            .find(|n| n.alias.as_deref() == Some("name_type"))
            .unwrap();

        let has_concept = tiles.iter().any(|t| {
            t.data
                .get(&name_type_node.nodeid)
                .map(|v| v.is_string() && uuid::Uuid::parse_str(v.as_str().unwrap()).is_ok())
                .unwrap_or(false)
        });
        assert!(has_concept, "name_type should be resolved to a UUID");
    }

    /// The test graph with `person_type` a `domain-value` node, options as
    /// Arches keeps them in its config.
    fn domain_graph() -> (StaticGraph, Vec<SkosCollection>, String) {
        let (mut graph, collections) = build_test_graph();
        let node = graph
            .nodes
            .iter_mut()
            .find(|n| n.alias.as_deref() == Some("person_type"))
            .unwrap();
        node.datatype = "domain-value".to_string();
        node.config.insert(
            "options".to_string(),
            serde_json::json!([
                {"id": "5f6b0f2a-0000-4000-8000-000000000001", "selected": false,
                 "text": {"en": "Historical", "ga": "Stairiúil"}},
                {"id": "5f6b0f2a-0000-4000-8000-000000000002", "selected": false,
                 "text": {"en": "Fictional"}}
            ]),
        );
        let nodeid = node.nodeid.clone();
        graph.build_indices();
        (graph, collections, nodeid)
    }

    #[test]
    fn a_domain_value_resolves_from_its_nodes_options() {
        // By text in any language, ignoring case, or by option id; concept
        // cells in the same row still resolve through their collection
        let (graph, collections, nodeid) = domain_graph();
        let csv = "\
ResourceID,name_value,name_type,person_type
a,A,Preferred Name,historical
b,B,Preferred Name,Stairiúil
c,C,Preferred Name,5f6b0f2a-0000-4000-8000-000000000002";
        let resources = build_resources_from_business_csv(
            csv,
            &graph,
            &collections,
            BusinessDataCsvOptions {
                strict_concepts: true,
                ..Default::default()
            },
        )
        .expect("every cell resolves");
        let stored: Vec<_> = resources
            .iter()
            .map(|r| {
                r.tiles
                    .as_ref()
                    .unwrap()
                    .iter()
                    .find_map(|t| t.data.get(&nodeid).cloned())
                    .unwrap()
            })
            .collect();
        assert_eq!(
            stored,
            [
                "5f6b0f2a-0000-4000-8000-000000000001",
                "5f6b0f2a-0000-4000-8000-000000000001",
                "5f6b0f2a-0000-4000-8000-000000000002",
            ]
        );
    }

    #[test]
    fn a_domain_value_that_is_none_of_the_options_is_an_error_when_strict() {
        // Neither text nor id: a concept collection's label, and a UUID that
        // isn't an option, used to pass
        let (graph, collections, _) = domain_graph();
        for cell in ["Historical Figure", "5f6b0f2a-0000-4000-8000-0000000000ff"] {
            let csv = format!("ResourceID,name_value,person_type\na,A,{cell}");
            let err = build_resources_from_business_csv(
                &csv,
                &graph,
                &collections,
                BusinessDataCsvOptions {
                    strict_concepts: true,
                    ..Default::default()
                },
            )
            .unwrap_err();
            assert!(
                err.to_string()
                    .contains(&format!("'{cell}' is none of the domain's options")),
                "{err}"
            );
        }
    }

    #[test]
    fn test_concept_stored_as_value_id_not_concept_id() {
        // C1: a concept tile must store the matched prefLabel's VALUE id (what the
        // ORM read side resolves by), not the concept id.
        let (graph, collections) = build_test_graph();
        let csv = "ResourceID,name_value,name_type\njohn-1,John Smith,Preferred Name";
        let resources =
            build_resources_from_business_csv(csv, &graph, &collections, Default::default())
                .expect("Should build");

        let name_type = graph
            .nodes
            .iter()
            .find(|n| n.alias.as_deref() == Some("name_type"))
            .unwrap();
        let stored = resources[0]
            .tiles
            .as_ref()
            .unwrap()
            .iter()
            .find_map(|t| t.data.get(&name_type.nodeid).and_then(|v| v.as_str()))
            .expect("name_type value stored");

        // The concept labelled "Preferred Name": its id and its prefLabel value id.
        let (concept_id, value_id) = collections
            .iter()
            .flat_map(|c| c.all_concepts.values())
            .find_map(|c| {
                c.pref_labels
                    .values()
                    .find(|v| v.value == "Preferred Name")
                    .map(|v| (c.id.clone(), v.id.clone()))
            })
            .expect("'Preferred Name' concept should exist");

        assert_eq!(
            stored, value_id,
            "concept tile must store the value id (C1)"
        );
        assert_ne!(
            stored, concept_id,
            "concept tile must NOT store the concept id (C1)"
        );
    }

    #[test]
    fn test_multilingual() {
        let (graph, collections) = build_test_graph();

        let csv = "\
ResourceID,name_value,name_value (ga)
john-1,John Smith,Seán Mac Gabhann";

        let resources = build_resources_from_business_csv(
            csv,
            &graph,
            &collections,
            BusinessDataCsvOptions {
                strict_concepts: false,
                ..Default::default()
            },
        )
        .expect("Should build successfully");

        let tiles = resources[0].tiles.as_ref().unwrap();
        let name_node = graph
            .nodes
            .iter()
            .find(|n| n.alias.as_deref() == Some("name_value"))
            .unwrap();

        // Find the tile with name data
        let name_tile = tiles
            .iter()
            .find(|t| t.data.contains_key(&name_node.nodeid))
            .expect("Should have a tile with name data");

        let name_val = &name_tile.data[&name_node.nodeid];
        assert!(name_val.get("en").is_some(), "Should have English value");
        assert!(name_val.get("ga").is_some(), "Should have Irish value");
    }

    #[test]
    fn test_multiple_resources() {
        let (graph, collections) = build_test_graph();

        let csv = "\
ResourceID,name_value,birth_date
john-1,John Smith,1850-03-15
jane-1,Jane Doe,1820-06-01";

        let resources = build_resources_from_business_csv(
            csv,
            &graph,
            &collections,
            BusinessDataCsvOptions {
                strict_concepts: false,
                ..Default::default()
            },
        )
        .expect("Should build successfully");

        assert_eq!(resources.len(), 2);
        assert_eq!(resources[0].resourceinstance.name, "John Smith");
        assert_eq!(resources[1].resourceinstance.name, "Jane Doe");

        // UUIDs should be different
        assert_ne!(
            resources[0].resourceinstance.resourceinstanceid,
            resources[1].resourceinstance.resourceinstanceid
        );
    }

    const TEST_LAYER_NS: &str = "6ba7b810-9dad-11d1-80b4-00c04fd430c8";

    fn build_john(uuid_namespace: Option<&str>) -> Vec<StaticResource> {
        let (graph, collections) = build_test_graph();
        let csv = "\
ResourceID,name_value
john-1,John Smith";
        build_resources_from_business_csv(
            csv,
            &graph,
            &collections,
            BusinessDataCsvOptions {
                strict_concepts: false,
                uuid_namespace: uuid_namespace.map(str::to_string),
                ..Default::default()
            },
        )
        .unwrap()
    }

    #[test]
    fn a_namespace_that_is_no_uuid_is_an_error_not_a_panic() {
        let (graph, collections) = build_test_graph();
        let Err(err) = build_resources_from_business_csv(
            "ResourceID,name_value\njohn-1,John Smith",
            &graph,
            &collections,
            BusinessDataCsvOptions {
                uuid_namespace: Some("layer-a".to_string()),
                ..Default::default()
            },
        ) else {
            panic!("a namespace that is no UUID was accepted");
        };
        assert!(
            err.diagnostics[0]
                .message
                .contains("'layer-a' is not a UUID"),
            "{:?}",
            err.diagnostics
        );
    }

    /// An extension datatype whose markers resolve to `{resolved, config}`,
    /// counting its resolves; "bad" fails to resolve.
    struct Counted(std::sync::atomic::AtomicUsize);
    impl crate::extension_type_registry::ExtensionTypeHandler for Counted {
        fn capabilities(&self) -> crate::extension_type_registry::HandlerCapabilities {
            crate::extension_type_registry::HandlerCapabilities {
                can_coerce: true,
                can_resolve_markers: true,
                ..Default::default()
            }
        }
        fn coerce(
            &self,
            value: &Value,
            _config: Option<&Value>,
        ) -> Result<crate::CoercionResult, crate::extension_type_registry::ExtensionError> {
            let marker = serde_json::json!({"label": value});
            Ok(crate::CoercionResult::success(marker.clone(), marker))
        }
        fn resolve_markers(
            &self,
            tile_data: &Value,
            _language: &str,
            config: Option<&Value>,
            _concepts: &crate::label_resolution::ConceptSources,
        ) -> Result<Option<Value>, crate::extension_type_registry::ExtensionError> {
            self.0.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            if tile_data["label"] == "bad" {
                return Err(crate::extension_type_registry::ExtensionError::new(
                    "no such kind",
                ));
            }
            Ok(Some(
                serde_json::json!({"resolved": tile_data["label"], "config": config}),
            ))
        }
    }

    /// The test graph with `birth_date` a `counted` node with a config, and a
    /// registry whose `counted` handler counts its resolves.
    fn counted_graph() -> (
        StaticGraph,
        Vec<SkosCollection>,
        ExtensionTypeRegistry,
        std::sync::Arc<Counted>,
    ) {
        let (mut graph, collections) = build_test_graph();
        let node = graph
            .nodes
            .iter_mut()
            .find(|n| n.alias.as_deref() == Some("birth_date"))
            .unwrap();
        node.datatype = "counted".to_string();
        node.config
            .insert("list".to_string(), serde_json::json!("kinds"));
        graph.invalidate_indices();
        let handler = std::sync::Arc::new(Counted(Default::default()));
        let mut registry = ExtensionTypeRegistry::new();
        registry.register("counted", handler.clone());
        (graph, collections, registry, handler)
    }

    #[test]
    fn an_extension_value_repeated_in_a_file_resolves_once() {
        let (graph, collections, registry, handler) = counted_graph();
        let csv = "ResourceID,birth_date\na-1,Bowl\na-2,Bowl\na-3,Cup\na-4,Bowl";
        let resources = build_resources_from_business_csv_with_context(
            csv,
            &graph,
            &collections,
            Some(&registry),
            BusinessDataCsvOptions::default(),
            None,
        )
        .expect("built");
        // Two distinct values, two resolves, however many cells hold them.
        assert_eq!(handler.0.load(std::sync::atomic::Ordering::Relaxed), 2);
        let node = node_by_alias(&graph, "birth_date");
        let values: Vec<_> = resources
            .iter()
            .map(|r| r.tiles.as_ref().unwrap()[0].data[&node.nodeid].clone())
            .collect();
        // Each its own value, with the node's config lent to the handler.
        let expected =
            |label: &str| serde_json::json!({"resolved": label, "config": {"list": "kinds"}});
        assert_eq!(
            values,
            vec![
                expected("Bowl"),
                expected("Bowl"),
                expected("Cup"),
                expected("Bowl")
            ]
        );
    }

    #[test]
    fn an_extension_value_that_fails_to_resolve_is_resolved_again_on_each_line() {
        let (graph, collections, registry, handler) = counted_graph();
        let csv = "ResourceID,birth_date\na-1,bad\na-2,Bowl\na-3,bad";
        let resources = build_resources_from_business_csv_with_context(
            csv,
            &graph,
            &collections,
            Some(&registry),
            BusinessDataCsvOptions {
                strict_concepts: false,
                ..Default::default()
            },
            None,
        )
        .expect("built, its failures warnings");
        // A failure isn't kept, so each of its cells is resolved (and so
        // reported, on its own line), and keeps its value unresolved.
        assert_eq!(handler.0.load(std::sync::atomic::Ordering::Relaxed), 3);
        let node = node_by_alias(&graph, "birth_date");
        let bad: Vec<_> = resources
            .iter()
            .map(|r| r.tiles.as_ref().unwrap()[0].data[&node.nodeid].clone())
            .filter(|v| v.get("resolved").is_none())
            .collect();
        assert_eq!(bad, vec![serde_json::json!({"label": "bad"}); 2]);
    }

    /// An extension datatype that refuses "broken" and warns on "odd".
    struct Picky;
    impl crate::extension_type_registry::ExtensionTypeHandler for Picky {
        fn capabilities(&self) -> crate::extension_type_registry::HandlerCapabilities {
            crate::extension_type_registry::HandlerCapabilities::coercion_only()
        }
        fn coerce(
            &self,
            value: &Value,
            _config: Option<&Value>,
        ) -> Result<crate::CoercionResult, crate::extension_type_registry::ExtensionError> {
            if value == "broken" {
                return Err(crate::extension_type_registry::ExtensionError::new(
                    "no link [[place/nowhere]]",
                ));
            }
            let mut result = crate::CoercionResult::success(value.clone(), value.clone());
            if value == "odd" {
                result.warnings.push("an odd value".to_string());
            }
            Ok(result)
        }
    }

    /// A handler that only displays: it can't coerce.
    struct DisplayOnly;
    impl crate::extension_type_registry::ExtensionTypeHandler for DisplayOnly {
        fn capabilities(&self) -> crate::extension_type_registry::HandlerCapabilities {
            crate::extension_type_registry::HandlerCapabilities::display_only()
        }
    }

    /// The test graph with `birth_date` of `datatype`, handled by `handler`.
    fn graph_handled_by(
        datatype: &str,
        handler: std::sync::Arc<dyn crate::extension_type_registry::ExtensionTypeHandler>,
    ) -> (StaticGraph, Vec<SkosCollection>, ExtensionTypeRegistry) {
        let (mut graph, collections) = build_test_graph();
        graph
            .nodes
            .iter_mut()
            .find(|n| n.alias.as_deref() == Some("birth_date"))
            .unwrap()
            .datatype = datatype.to_string();
        graph.invalidate_indices();
        let mut registry = ExtensionTypeRegistry::new();
        registry.register(datatype, handler);
        (graph, collections, registry)
    }

    #[test]
    fn a_value_its_handler_refuses_fails_the_load_with_the_handlers_message() {
        let (graph, collections, registry) = graph_handled_by("picky", std::sync::Arc::new(Picky));
        let Err(err) = build_resources_from_business_csv_with_context(
            "ResourceID,birth_date\na-1,fine\na-2,broken",
            &graph,
            &collections,
            Some(&registry),
            BusinessDataCsvOptions::default(),
            None,
        ) else {
            panic!("a refused value was stored");
        };
        let messages: Vec<_> = err
            .diagnostics
            .iter()
            .map(|d| (d.level.clone(), d.line, d.message.clone()))
            .collect();
        assert_eq!(
            messages,
            vec![(
                DiagnosticLevel::Error,
                Some(3),
                "Invalid 'picky' value for node 'birth_date': no link [[place/nowhere]]"
                    .to_string()
            )]
        );
    }

    /// Line 2's diagnostics, from a load that fails: line 3's `name_value`
    /// is a value `picky` refuses, so the warnings before come back with the
    /// error.
    fn diagnostics_of_failed_load(
        cell: &str,
        graph: &StaticGraph,
        collections: &[SkosCollection],
        registry: &ExtensionTypeRegistry,
    ) -> Vec<(DiagnosticLevel, Option<usize>, String)> {
        let mut graph = graph.clone();
        graph
            .nodes
            .iter_mut()
            .find(|n| n.alias.as_deref() == Some("name_value"))
            .unwrap()
            .datatype = "picky".to_string();
        graph.invalidate_indices();
        let mut registry = registry.clone();
        registry.register("picky", std::sync::Arc::new(Picky));
        let (graph, registry) = (&graph, &registry);
        let csv = format!("ResourceID,birth_date,name_value\na-1,{cell},fine\na-2,{cell},broken");
        let Err(err) = build_resources_from_business_csv_with_context(
            &csv,
            graph,
            collections,
            Some(registry),
            BusinessDataCsvOptions::default(),
            None,
        ) else {
            panic!("the load should fail on line 3");
        };
        err.diagnostics
            .into_iter()
            .filter(|d| d.line == Some(2))
            .map(|d| (d.level, d.line, d.message))
            .collect()
    }

    #[test]
    fn a_handlers_warnings_are_reported_on_their_line() {
        let (graph, collections, registry) = graph_handled_by("picky", std::sync::Arc::new(Picky));
        assert_eq!(
            diagnostics_of_failed_load("odd", &graph, &collections, &registry),
            vec![(
                DiagnosticLevel::Warning,
                Some(2),
                "an odd value for node 'birth_date'".to_string()
            )]
        );
    }

    #[test]
    fn a_handler_with_no_coercion_is_not_called_an_unknown_datatype() {
        let (graph, collections, registry) =
            graph_handled_by("shown", std::sync::Arc::new(DisplayOnly));
        assert_eq!(
            diagnostics_of_failed_load("as is", &graph, &collections, &registry),
            vec![(
                DiagnosticLevel::Warning,
                Some(2),
                "The 'shown' handler has no coercion, so node 'birth_date' stores the cell \
                 as a raw string"
                    .to_string()
            )]
        );
    }

    #[test]
    fn test_deterministic_uuids() {
        let r1 = build_john(Some(TEST_LAYER_NS));
        let r2 = build_john(Some(TEST_LAYER_NS));

        assert_eq!(
            r1[0].resourceinstance.resourceinstanceid,
            r2[0].resourceinstance.resourceinstanceid
        );
        assert_eq!(
            r1[0].tiles.as_ref().unwrap()[0].tileid,
            r2[0].tiles.as_ref().unwrap()[0].tileid,
        );
    }

    #[test]
    fn test_without_namespace_multi_valued_ids_are_random() {
        let r1 = build_john(None);
        let r2 = build_john(None);

        // `names` is cardinality-n: a fresh id each build, so two layers built
        // without namespaces can never fuse their tiles.
        assert_eq!(
            r1[0].resourceinstance.resourceinstanceid, r2[0].resourceinstance.resourceinstanceid,
            "resource ids stay deterministic"
        );
        assert_ne!(
            r1[0].tiles.as_ref().unwrap()[0].tileid,
            r2[0].tiles.as_ref().unwrap()[0].tileid,
        );
    }

    /// Four nested semantic nodes, `lvl1` (n) > `lvl2` (n) > `lvl3` (n) > `lvl4`
    /// (1), each with one string, `v1`..`v4`.
    fn nested_graph() -> (StaticGraph, Vec<SkosCollection>) {
        const C: &str = "http://www.cidoc-crm.org/cidoc-crm/";
        let row = |parent: &str, alias: &str, datatype: &str, card: &str| {
            format!("{parent},{alias},{alias},{datatype},{card},{C}E1,{C}P1,,,,,,")
        };
        let nodes = [
            "parent_alias,alias,name,datatype,cardinality,ontology_class,parent_property,description,collection_name,required,searchable,exportable,sortorder".to_string(),
            row("", "lvl1", "semantic", "n"),
            row("lvl1", "v1", "string", "1"),
            row("lvl1", "lvl2", "semantic", "n"),
            row("lvl2", "v2", "string", "1"),
            row("lvl2", "lvl3", "semantic", "n"),
            row("lvl3", "v3", "string", "1"),
            row("lvl3", "lvl4", "semantic", "1"),
            row("lvl4", "v4", "string", "1"),
        ]
        .join("\n");
        build_graph_from_model_csvs(
            &format!("name,ontology_class,author,description,is_resource\nP,{C}E21_Person,,,true"),
            &nodes,
            None,
            "https://example.org/test",
            MutatorOptions::default(),
        )
        .unwrap()
    }

    /// Each tile's parent tile is in the resource and of its parent nodegroup.
    fn assert_parent_links(graph: &StaticGraph, tiles: &[StaticTile]) {
        let ng_parent: HashMap<&str, &str> = graph
            .nodegroups
            .iter()
            .filter_map(|ng| Some((ng.nodegroupid.as_str(), ng.parentnodegroup_id.as_deref()?)))
            .collect();
        let tile_ng: HashMap<&str, &str> = tiles
            .iter()
            .map(|t| (t.tileid.as_deref().unwrap(), t.nodegroup_id.as_str()))
            .collect();
        for tile in tiles {
            let expected_parent_ng = ng_parent.get(tile.nodegroup_id.as_str()).copied();
            let actual_parent_ng = tile.parenttile_id.as_deref().map(|p| {
                *tile_ng
                    .get(p)
                    .expect("parenttile_id must name a tile in the resource")
            });
            assert_eq!(
                actual_parent_ng, expected_parent_ng,
                "tile {:?}",
                tile.tileid
            );
        }
    }

    /// Four levels of nesting: every child tile must point at its parent's tile,
    /// and output must be identical however the HashMaps happen to iterate.
    #[test]
    fn test_deeply_nested_parent_links_and_order_are_stable() {
        let (graph, collections) = nested_graph();
        let csv = "ResourceID,v1,v2,v3,v4\nr0,a,b,c,d\nr0,e,f,g,h";

        let build = || {
            build_resources_from_business_csv(
                csv,
                &graph,
                &collections,
                BusinessDataCsvOptions {
                    strict_concepts: false,
                    uuid_namespace: Some(TEST_LAYER_NS.to_string()),
                    ..Default::default()
                },
            )
            .unwrap()
        };

        let first = serde_json::to_value(build()).unwrap();
        for _ in 0..32 {
            assert_eq!(serde_json::to_value(build()).unwrap(), first);
        }

        let tiles = build().remove(0).tiles.unwrap();
        assert!(
            tiles.len() > 3,
            "expected tiles at every level, got {}",
            tiles.len()
        );
        assert_parent_links(&graph, &tiles);
    }

    /// A row filling only the deepest nodegroup still gets a tile at every
    /// level above it, each empty, so the child isn't an orphan.
    #[test]
    fn test_a_child_only_row_gets_its_ancestors_tiles() {
        let (graph, collections) = nested_graph();
        let resources = build_resources_from_business_csv(
            "ResourceID,v4\nr0,d",
            &graph,
            &collections,
            BusinessDataCsvOptions {
                strict_concepts: false,
                ..Default::default()
            },
        )
        .unwrap();
        let tiles = resources[0].tiles.as_ref().unwrap();
        // `lvl4`, cardinality 1, shares `lvl3`'s nodegroup.
        assert_eq!(graph.nodegroups.len(), 3);
        assert_eq!(tiles.len(), 3, "a tile per nodegroup: {tiles:#?}");
        assert_eq!(
            tiles.iter().filter(|t| t.data.is_empty()).count(),
            2,
            "the two ancestors' tiles are empty"
        );
        assert_parent_links(&graph, tiles);
    }

    #[test]
    fn test_unknown_alias_warning() {
        let (graph, collections) = build_test_graph();

        let csv = "\
ResourceID,name_value,nonexistent_field
john-1,John Smith,some value";

        // Should succeed with warning (unknown column ignored)
        let result = build_resources_from_business_csv(
            csv,
            &graph,
            &collections,
            BusinessDataCsvOptions {
                strict_concepts: false,
                ..Default::default()
            },
        );
        assert!(result.is_ok());
    }

    #[test]
    fn test_empty_resourceid_skipped() {
        let (graph, collections) = build_test_graph();

        let csv = "\
ResourceID,name_value
,John Smith
john-1,Jane Doe";

        let resources = build_resources_from_business_csv(
            csv,
            &graph,
            &collections,
            BusinessDataCsvOptions {
                strict_concepts: false,
                ..Default::default()
            },
        )
        .expect("Should build (skipping empty ResourceID)");

        assert_eq!(resources.len(), 1);
        assert_eq!(resources[0].resourceinstance.name, "Jane Doe");
    }

    #[test]
    fn test_wrap_business_data() {
        let (graph, collections) = build_test_graph();

        let csv = "\
ResourceID,name_value
john-1,John Smith";

        let resources = build_resources_from_business_csv(
            csv,
            &graph,
            &collections,
            BusinessDataCsvOptions {
                strict_concepts: false,
                ..Default::default()
            },
        )
        .unwrap();

        let wrapped = wrap_business_data(&resources);
        assert!(wrapped.get("business_data").is_some());
        assert!(
            wrapped["business_data"]["resources"]
                .as_array()
                .unwrap()
                .len()
                == 1
        );
    }

    // --- CSV link cluster (C2/C3/C4) --------------------------------------

    const LINK_GRAPH_CSV: &str = "name,ontology_class,author,description,is_resource
Patronage,http://www.cidoc-crm.org/cidoc-crm/E21_Person,,links,true";

    // `patron`/`allies` target the single "Faction" model; `either` allows two
    // models (ambiguous for a bare key); `orphan` has no graphs (trailing empty
    // column) — the latter two exercise the reject paths.
    const LINK_NODES_CSV: &str = "\
parent_alias,alias,name,datatype,cardinality,ontology_class,parent_property,description,collection_name,required,searchable,exportable,sortorder,graphs
,patron,Patron,resource-instance,1,http://www.cidoc-crm.org/cidoc-crm/E39_Actor,http://www.cidoc-crm.org/cidoc-crm/P51_has_former_or_current_owner,,,,,,1,Faction
,allies,Allies,resource-instance-list,n,http://www.cidoc-crm.org/cidoc-crm/E39_Actor,http://www.cidoc-crm.org/cidoc-crm/P107i_is_current_or_former_member_of,,,,,,2,Faction
,either,Either,resource-instance,1,http://www.cidoc-crm.org/cidoc-crm/E39_Actor,http://www.cidoc-crm.org/cidoc-crm/P51_has_former_or_current_owner,,,,,,3,Faction|Guild
,orphan,Orphan,resource-instance,1,http://www.cidoc-crm.org/cidoc-crm/E39_Actor,http://www.cidoc-crm.org/cidoc-crm/P51_has_former_or_current_owner,,,,,,4,";

    fn build_link_graph() -> (StaticGraph, Vec<SkosCollection>) {
        build_graph_from_model_csvs(
            LINK_GRAPH_CSV,
            LINK_NODES_CSV,
            None,
            "https://example.org/test",
            MutatorOptions::default(),
        )
        .expect("Failed to build link graph")
    }

    fn faction_graphid() -> String {
        crate::graph_mutator::generate_uuid_v5(("skeleton", None), "Faction")
    }

    fn node_by_alias<'a>(graph: &'a StaticGraph, alias: &str) -> &'a StaticNode {
        graph
            .nodes
            .iter()
            .find(|n| n.alias.as_deref() == Some(alias))
            .unwrap_or_else(|| panic!("node '{}' not found", alias))
    }

    fn link_tile_value<'a>(
        resources: &'a [StaticResource],
        node: &StaticNode,
    ) -> Option<&'a serde_json::Value> {
        resources[0]
            .tiles
            .as_ref()
            .unwrap()
            .iter()
            .find_map(|t| t.data.get(&node.nodeid))
    }

    #[test]
    fn test_link_node_carries_target_graphid_config() {
        // C4: a `graphs` entry resolves to the target model's deterministic graphid
        // and lands in config.graphs; multiple entries produce multiple graphids.
        let (graph, _) = build_link_graph();
        let patron = node_by_alias(&graph, "patron");
        assert_eq!(
            link_target_graphids(patron),
            vec![faction_graphid().as_str()]
        );

        let guild_graphid = crate::graph_mutator::generate_uuid_v5(("skeleton", None), "Guild");
        assert_eq!(
            link_target_graphids(node_by_alias(&graph, "either")),
            vec![faction_graphid().as_str(), guild_graphid.as_str()]
        );
        // A link node with no graphs declares no targets.
        assert!(link_target_graphids(node_by_alias(&graph, "orphan")).is_empty());
    }

    #[test]
    fn test_resource_instance_singular_uses_list_shape_and_resolves_non_uuid() {
        // C2: a single resource-instance is stored as a one-element array of link
        // objects (not a bare string). C3: a non-UUID ResourceID is resolved to the
        // target model's deterministic resource id.
        let (graph, collections) = build_link_graph();
        let csv = "ResourceID,patron\nhouse-1,ferrymen";
        let resources = build_resources_from_business_csv(
            csv,
            &graph,
            &collections,
            BusinessDataCsvOptions {
                strict_concepts: false,
                ..Default::default()
            },
        )
        .expect("Should build");

        let patron = node_by_alias(&graph, "patron");
        let value = link_tile_value(&resources, patron).expect("patron link stored");
        let arr = value
            .as_array()
            .expect("resource-instance stored as array (C2)");
        assert_eq!(arr.len(), 1);

        let expected = generate_uuid_v5(("resource", Some(&faction_graphid())), "ferrymen");
        assert_eq!(
            arr[0].get("resourceId").and_then(|v| v.as_str()),
            Some(expected.as_str()),
            "non-UUID ResourceID must resolve via uuid5(target_graph, key) (C3)"
        );
        assert!(
            arr[0].get("resourceXresourceId").is_some(),
            "link object must carry the Arches resourceXresourceId field (C2)"
        );
    }

    #[test]
    fn test_resource_instance_accepts_uuid_verbatim() {
        // C3: a value that is already a UUID is used as-is.
        let (graph, collections) = build_link_graph();
        let uuid = "11111111-1111-1111-1111-111111111111";
        let csv = format!("ResourceID,patron\nhouse-1,{}", uuid);
        let resources = build_resources_from_business_csv(
            &csv,
            &graph,
            &collections,
            BusinessDataCsvOptions {
                strict_concepts: false,
                ..Default::default()
            },
        )
        .expect("Should build");

        let patron = node_by_alias(&graph, "patron");
        let value = link_tile_value(&resources, patron).expect("patron link stored");
        assert_eq!(
            value.as_array().unwrap()[0]
                .get("resourceId")
                .and_then(|v| v.as_str()),
            Some(uuid)
        );
    }

    #[test]
    fn test_non_uuid_link_without_target_model_is_rejected() {
        // C3: a non-UUID ResourceID on a link node with no target model cannot be
        // resolved, so it is rejected with an error rather than stored as a dangling
        // literal that never links.
        let (graph, collections) = build_link_graph();
        let csv = "ResourceID,orphan\nhouse-1,ferrymen";
        let result = build_resources_from_business_csv(
            csv,
            &graph,
            &collections,
            BusinessDataCsvOptions {
                strict_concepts: false,
                ..Default::default()
            },
        );
        let err = result.expect_err("non-UUID link without a target model must be rejected");
        assert!(
            err.diagnostics
                .iter()
                .any(|d| d.message.contains("no target model")),
            "error should explain the missing target model, got: {:?}",
            err.diagnostics
        );
    }

    #[test]
    fn test_non_uuid_link_with_multiple_targets_is_rejected_as_ambiguous() {
        // C3: a bare ResourceID against a node that allows several target models is
        // ambiguous (the key could live in any of them), so it is rejected.
        let (graph, collections) = build_link_graph();
        let csv = "ResourceID,either\nhouse-1,ferrymen";
        let result = build_resources_from_business_csv(
            csv,
            &graph,
            &collections,
            BusinessDataCsvOptions {
                strict_concepts: false,
                ..Default::default()
            },
        );
        let err = result.expect_err("ambiguous multi-target link must be rejected");
        assert!(
            err.diagnostics
                .iter()
                .any(|d| d.message.contains("ambiguous")),
            "error should explain the ambiguity, got: {:?}",
            err.diagnostics
        );
    }

    // --- L7: canonical (derivable) tile ids for cardinality-1 tiles ----------
    //
    // NOTE: `canonical_tile_id` is an alizarin-specific deterministic scheme, NOT
    // an Arches one — Arches mints random tile ids. It exists so a standalone layer
    // can COMPUTE (and therefore override) a cardinality-1 tile it has never seen.
    // This test asserts the CSV loader now uses it (matching json_conversion's
    // tree_to_tiles), not that the ids match Arches.

    #[test]
    fn test_cardinality_one_tiles_use_canonical_ids() {
        use crate::graph::canonical_tile_id;

        // The standard test graph: `birth_date` and `person_type` are root
        // cardinality-1 nodegroups (CSV can't nest a cardinality-1 nodegroup — a
        // non-root cardinality-1 node folds into its parent's nodegroup).
        let (graph, collections) = build_test_graph();

        let csv = "ResourceID,name_value,birth_date\njohn-1,John Smith,1850-03-15";
        let resources = build_resources_from_business_csv(
            csv,
            &graph,
            &collections,
            BusinessDataCsvOptions {
                strict_concepts: false,
                ..Default::default()
            },
        )
        .expect("Should build");

        let resid = generate_uuid_v5(("resource", Some(&graph.graphid)), "john-1");
        let birth_ng = node_by_alias(&graph, "birth_date").nodeid.clone();

        let tiles = resources[0].tiles.as_ref().unwrap();
        let birth_tile = tiles
            .iter()
            .find(|t| t.nodegroup_id == birth_ng)
            .expect("birth_date tile present");

        // The id a standalone layer would compute from (resource id, nodegroup id).
        let expected = canonical_tile_id(&resid, &birth_ng, None);
        assert_eq!(
            birth_tile.tileid.as_deref(),
            Some(expected.as_str()),
            "root cardinality-1 tile must carry its canonical, derivable id (L7)"
        );

        // And it is NOT the old namespace-based gen_tile_id derivation, proving the
        // loader switched schemes.
        let old_style = generate_uuid_v5(("tile", Some(&resid)), &birth_ng);
        assert_ne!(
            birth_tile.tileid.as_deref(),
            Some(old_style.as_str()),
            "tile id must no longer use the non-canonical gen_tile_id derivation"
        );
    }

    #[test]
    fn test_csv_layers_compose_cardinality_one_override_without_spurious_warning() {
        // End-to-end L7: two CSV-built layers of the same resource differ on a
        // cardinality-1 nodegroup. Because that tile now has a canonical id, it
        // collides across layers by design and the topmost overrides — and the
        // intended collision must NOT trip merge_resources' divergent-data warning.
        use crate::graph::compose_resource_across_layers;

        let (graph, collections) = build_test_graph();
        let build = |date: &str| {
            let csv = format!("ResourceID,birth_date\njohn-1,{}", date);
            build_resources_from_business_csv(
                &csv,
                &graph,
                &collections,
                BusinessDataCsvOptions {
                    strict_concepts: false,
                    ..Default::default()
                },
            )
            .expect("Should build")
            .pop()
            .expect("one resource")
        };

        let top = build("1850-03-15");
        let bottom = build("1799-01-01");

        // Topmost-first.
        let (composed, warnings) = compose_resource_across_layers(vec![top, bottom], &graph, false)
            .expect("compose should succeed");

        assert!(
            warnings.is_empty(),
            "an intended cardinality-1 override must not warn, got: {:?}",
            warnings
        );

        let birth_ng = node_by_alias(&graph, "birth_date").nodeid.clone();
        let birth_node = node_by_alias(&graph, "birth_date").nodeid.clone();
        let tiles = composed.tiles.as_ref().unwrap();
        let birth_tile = tiles
            .iter()
            .find(|t| t.nodegroup_id == birth_ng)
            .expect("birth_date tile present after compose");
        assert_eq!(
            birth_tile.data.get(&birth_node).and_then(|v| v.as_str()),
            Some("1850-03-15"),
            "the topmost layer's value must win the override"
        );
    }
}
