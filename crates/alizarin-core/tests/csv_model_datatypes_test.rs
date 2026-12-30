//! Model CSVs declare any datatype core knows or an extension registered,
//! and a node's config as JSON (`config` column), so an extension's field,
//! such as linked-text's, can be declared in one.

use std::sync::Arc;

use alizarin_core::csv_model_loader::{
    build_graph_from_model_csvs, validate_model_csvs_from_strings, DiagnosticLevel,
};
use alizarin_core::extension_type_registry::{
    ExtensionTypeHandler, ExtensionTypeRegistry, HandlerCapabilities,
};
use alizarin_core::graph_mutator::MutatorOptions;
use alizarin_core::{register_widget_for_datatype, set_global_extension_registry};
use serde_json::{json, Value};

const NAMESPACE: &str = "1a79f1c8-9505-4bea-a18e-28a053f725ca";
const GRAPH: &str = "name,ontology_class,author,description,is_resource
Site,http://www.cidoc-crm.org/cidoc-crm/E27_Site,,,true";
const HEADER: &str =
    "parent_alias,alias,name,datatype,cardinality,ontology_class,parent_property,graphs,config";
const CRM: &str = "http://www.cidoc-crm.org/cidoc-crm/";

/// A node row under the root, with its `graphs` and `config` cells.
fn row(alias: &str, datatype: &str, graphs: &str, config: &str) -> String {
    let config = if config.is_empty() {
        String::new()
    } else {
        format!("\"{}\"", config.replace('"', "\"\""))
    };
    format!(",{alias},{alias},{datatype},1,{CRM}E62_String,{CRM}P3_has_note,{graphs},{config}")
}

fn nodes(rows: &[String]) -> String {
    format!("{HEADER}\n{}", rows.join("\n"))
}

fn errors(nodes: &str) -> Vec<String> {
    validate_model_csvs_from_strings(GRAPH, nodes, None)
        .into_iter()
        .filter(|d| d.level == DiagnosticLevel::Error)
        .map(|d| d.message)
        .collect()
}

/// Needs a `unit`.
struct Scaled;

impl ExtensionTypeHandler for Scaled {
    fn capabilities(&self) -> HandlerCapabilities {
        HandlerCapabilities::default()
    }

    fn check_node_config(&self, _old: Option<&Value>, new: &Value) -> Result<(), String> {
        new.get("unit")
            .map(|_| ())
            .ok_or("scaled: needs a unit".into())
    }
}

fn config_of(nodes_csv: &str, alias: &str) -> Value {
    let (graph, _) =
        build_graph_from_model_csvs(GRAPH, nodes_csv, None, NAMESPACE, MutatorOptions::default())
            .unwrap_or_else(|e| panic!("{e}"));
    let node = graph
        .nodes
        .iter()
        .find(|n| n.alias.as_deref() == Some(alias))
        .unwrap();
    Value::Object(node.config.clone().into_iter().collect())
}

// One test: the extension registry is process-wide.
#[test]
fn a_model_csv_takes_registered_datatypes_and_a_config_per_node() {
    // Core's own, edtf and url among them, need no extension.
    let core = nodes(&[row("when", "edtf", "", ""), row("home", "url", "", "")]);
    assert_eq!(errors(&core), Vec::<String>::new());

    // An extension's, before it is registered, is refused, saying why.
    let scaled = nodes(&[row("height", "scaled", "", r#"{"unit": "m"}"#)]);
    let refused = errors(&scaled);
    assert_eq!(refused.len(), 1, "{refused:?}");
    assert!(
        refused[0].contains("\"scaled\": not a core datatype, and no extension registers it"),
        "{refused:?}"
    );

    let mut registry = ExtensionTypeRegistry::new();
    registry.register("scaled", Arc::new(Scaled));
    set_global_extension_registry(registry);
    register_widget_for_datatype("scaled", "number-widget");

    // Registered, it loads, with the config the row gave.
    assert_eq!(errors(&scaled), Vec::<String>::new());
    assert_eq!(config_of(&scaled, "height"), json!({"unit": "m"}));

    // The datatype's handler checks that config as any added node's.
    let unitless = nodes(&[row("height", "scaled", "", r#"{"scale": 2}"#)]);
    let err =
        build_graph_from_model_csvs(GRAPH, &unitless, None, NAMESPACE, MutatorOptions::default())
            .unwrap_err()
            .to_string();
    assert!(err.contains("scaled: needs a unit"), "{err}");

    // `config` is laid over what `graphs` gives, its keys winning.
    let target = "5e19aa00-0000-4000-8000-000000000001";
    let linked = nodes(&[row(
        "visited",
        "resource-instance",
        target,
        r#"{"note": "kept"}"#,
    )]);
    let config = config_of(&linked, "visited");
    assert_eq!(config["note"], "kept");
    assert_eq!(config["graphs"][0]["graphid"], target);

    // A config that isn't a JSON object is refused, naming the node.
    let broken = nodes(&[row("height", "scaled", "", "[1, 2]")]);
    let refused = errors(&broken);
    assert!(
        refused
            .iter()
            .any(|e| e.contains("config of \"height\" is not a JSON object")),
        "{refused:?}"
    );
}
