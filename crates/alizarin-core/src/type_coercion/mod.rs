//! Type coercion handlers for Alizarin datatypes.
//!
//! This module provides platform-agnostic type coercion/validation logic
//! that can be used from TypeScript (via WASM), Python (via PyO3), or native Rust.
//!
//! ## Submodules
//!
//! - `config` - Language configuration
//! - `result` - CoercionResult type
//! - `scalars` - Phase 1: Simple scalars (Date, EDTF, NonLocalizedString, Number)
//! - `strings` - Phase 2: Dict types (String, Url, GeoJSON)
//! - `domain` - Phase 3: Config-dependent types (Boolean, DomainValue, DomainValueList)
//! - `rdm` - Phase 4: RDM-dependent types (ConceptValue, ConceptList)
//! - `resources` - Phase 5: Format normalization (ResourceInstance, ResourceInstanceList)
//! - `helpers` - Helper functions

mod config;
mod domain;
mod helpers;
mod rdm;
mod resources;
mod result;
mod scalars;
mod strings;

use serde_json::Value;

use crate::extension_type_registry::ExtensionTypeRegistry;

// Re-export core types
pub use config::{
    get_current_language, get_descriptor_languages, set_current_language, set_descriptor_languages,
    DEFAULT_LANGUAGE,
};
pub use helpers::value_type_name;
pub use result::CoercionResult;

// Re-export coercion functions
pub use domain::{coerce_boolean, coerce_domain_value, coerce_domain_value_list};
pub use rdm::{coerce_concept_list, coerce_concept_value};
pub use resources::{coerce_resource_instance, coerce_resource_instance_list};
pub use scalars::{
    coerce_date, coerce_edtf, coerce_non_localized_string, coerce_number, normalize_date_string,
};
pub use strings::{coerce_geojson, coerce_string, coerce_url};

/// Coerce a value based on datatype.
///
/// This is the main entry point for type coercion. For extension type support,
/// use [`coerce_value_with_registry`] instead.
///
/// Config parameter usage by type:
/// - string: `{"language": "en"}` - language for wrapping plain strings
/// - boolean: `{"trueLabel": {...}, "falseLabel": {...}}` - labels for display
/// - domain-value/domain-value-list: `{"options": [...]}` - domain options for lookup
pub fn coerce_value(datatype: &str, value: &Value, config: Option<&Value>) -> CoercionResult {
    coerce_value_with_registry(datatype, value, config, None)
}

/// The datatypes core handles itself (keep in step with the match in
/// [`coerce_value_with_registry`]). Anything else, apart from `semantic`, which
/// carries no value, is an extension's.
pub const CORE_DATATYPES: &[&str] = &[
    "number",
    "non-localized-string",
    "edtf",
    "date",
    "string",
    "url",
    "geojson-feature-collection",
    "boolean",
    "domain-value",
    "domain-value-list",
    "concept",
    "concept-list",
    "resource-instance",
    "resource-instance-list",
];

/// Whether `datatype` belongs to an extension (not core, not `semantic`).
pub fn is_extension_datatype(datatype: &str) -> bool {
    datatype != "semantic" && !CORE_DATATYPES.contains(&datatype)
}

/// Coerce a value based on datatype, with optional extension registry.
///
/// When the datatype is not handled by core, the extension registry is consulted.
/// If a handler is found that supports coercion, it is used. Otherwise, the value
/// passes through unchanged.
pub fn coerce_value_with_registry(
    datatype: &str,
    value: &Value,
    config: Option<&Value>,
    extension_registry: Option<&ExtensionTypeRegistry>,
) -> CoercionResult {
    coerce_value_with_concepts(datatype, value, config, extension_registry, None)
}

/// As [`coerce_value_with_registry`], with `concept`/`concept-list` values
/// resolved and checked in their node's collection against `concepts` (see
/// [`coerce_concept_value`]); `None` checks only a UUID's form.
pub fn coerce_value_with_concepts(
    datatype: &str,
    value: &Value,
    config: Option<&Value>,
    extension_registry: Option<&ExtensionTypeRegistry>,
    concepts: Option<&crate::label_resolution::ConceptSources>,
) -> CoercionResult {
    match datatype {
        // Phase 1: Simple scalars
        "number" => coerce_number(value),
        "non-localized-string" => coerce_non_localized_string(value),
        "edtf" => coerce_edtf(value),
        "date" => coerce_date(value),
        // Phase 2: Dict types
        "string" => {
            let language = config
                .and_then(|c| c.get("language"))
                .and_then(|l| l.as_str());
            coerce_string(value, language)
        }
        "url" => coerce_url(value),
        "geojson-feature-collection" => coerce_geojson(value),
        // Phase 3: Config-dependent types
        "boolean" => coerce_boolean(value, config),
        "domain-value" => coerce_domain_value(value, config),
        "domain-value-list" => coerce_domain_value_list(value, config),
        // Phase 4: RDM-dependent types
        "concept" => coerce_concept_value(value, config, concepts),
        "concept-list" => coerce_concept_list(value, config, concepts),
        // Phase 5: Format normalization
        "resource-instance" => coerce_resource_instance(value, config),
        "resource-instance-list" => coerce_resource_instance_list(value, config),
        _ => {
            // Check extension registry for a handler
            if let Some(registry) = extension_registry {
                match registry.coerce(datatype, value, config) {
                    Ok(Some(result)) => return result,
                    Ok(None) => {} // No handler or handler doesn't support coercion
                    Err(e) => return CoercionResult::error(e.message),
                }
            }
            // Unknown type - pass through unchanged but flag as passthrough
            CoercionResult::success_passthrough(value.clone())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    // Dispatcher tests
    #[test]
    fn test_coerce_value_dispatcher() {
        assert!(!coerce_value("number", &json!(42), None).is_error());
        assert!(!coerce_value("non-localized-string", &json!("test"), None).is_error());
        assert!(!coerce_value("edtf", &json!("2023"), None).is_error());
        assert!(!coerce_value("date", &json!("2023-05-15"), None).is_error());
    }

    #[test]
    fn test_coerce_value_unknown_type() {
        // Unknown types pass through unchanged but flagged as passthrough
        let result = coerce_value("unknown-type", &json!({"foo": "bar"}), None);
        assert!(!result.is_error());
        assert!(result.passthrough);
        assert_eq!(result.tile_data, json!({"foo": "bar"}));
    }

    #[test]
    fn test_coerce_value_known_type_not_passthrough() {
        let result = coerce_value("string", &json!("test"), None);
        assert!(!result.passthrough);
    }

    #[test]
    fn test_coerce_value_string() {
        let result = coerce_value("string", &json!("test"), Some(&json!({"language": "de"})));
        assert!(!result.is_error());
        assert_eq!(
            result.tile_data,
            json!({"de": {"value": "test", "direction": "ltr"}})
        );
    }

    #[test]
    fn test_coerce_value_url() {
        let result = coerce_value("url", &json!("https://test.com"), None);
        assert!(!result.is_error());
        assert_eq!(result.tile_data["url"], json!("https://test.com"));
    }

    #[test]
    fn test_coerce_value_geojson() {
        let result = coerce_value(
            "geojson-feature-collection",
            &json!({"type": "Point", "coordinates": [1, 2]}),
            None,
        );
        assert!(!result.is_error());
    }

    #[test]
    fn test_coerce_value_boolean() {
        let result = coerce_value("boolean", &json!(true), None);
        assert!(!result.is_error());
        assert_eq!(result.tile_data, json!(true));
    }

    #[test]
    fn test_coerce_value_domain_value() {
        let result = coerce_value(
            "domain-value",
            &json!("550e8400-e29b-41d4-a716-446655440000"),
            None,
        );
        assert!(!result.is_error());
    }

    #[test]
    fn test_coerce_value_domain_value_list() {
        let result = coerce_value(
            "domain-value-list",
            &json!(["550e8400-e29b-41d4-a716-446655440000"]),
            None,
        );
        assert!(!result.is_error());
    }

    #[test]
    fn test_coerce_value_concept() {
        let result = coerce_value(
            "concept",
            &json!("550e8400-e29b-41d4-a716-446655440000"),
            None,
        );
        assert!(!result.is_error());
        assert_eq!(
            result.tile_data,
            json!("550e8400-e29b-41d4-a716-446655440000")
        );
    }

    #[test]
    fn test_coerce_value_concept_list() {
        let result = coerce_value(
            "concept-list",
            &json!(["550e8400-e29b-41d4-a716-446655440000"]),
            None,
        );
        assert!(!result.is_error());
    }

    #[test]
    fn test_coerce_value_resource_instance() {
        let result = coerce_value(
            "resource-instance",
            &json!("550e8400-e29b-41d4-a716-446655440000"),
            None,
        );
        assert!(!result.is_error());
        let arr = result.tile_data.as_array().unwrap();
        assert_eq!(
            arr[0]["resourceId"],
            json!("550e8400-e29b-41d4-a716-446655440000")
        );
    }

    #[test]
    fn test_coerce_value_resource_instance_list() {
        let result = coerce_value(
            "resource-instance-list",
            &json!(["550e8400-e29b-41d4-a716-446655440000"]),
            None,
        );
        assert!(!result.is_error());
        let arr = result.tile_data.as_array().unwrap();
        assert_eq!(arr.len(), 1);
    }

    // Round-trip tests
    #[test]
    fn test_domain_value_round_trip() {
        let uuid = "550e8400-e29b-41d4-a716-446655440000";
        let result1 = coerce_domain_value(&json!(uuid), None);
        assert!(!result1.is_error());
        let result2 = coerce_domain_value(&result1.tile_data, None);
        assert!(!result2.is_error());
        assert_eq!(result2.tile_data, result1.tile_data);
    }

    #[test]
    fn test_domain_value_list_round_trip() {
        let uuid1 = "550e8400-e29b-41d4-a716-446655440000";
        let uuid2 = "660e8400-e29b-41d4-a716-446655440001";
        let result1 = coerce_domain_value_list(&json!([uuid1, uuid2]), None);
        assert!(!result1.is_error());
        let result2 = coerce_domain_value_list(&result1.tile_data, None);
        assert!(!result2.is_error());
        assert_eq!(result2.tile_data, result1.tile_data);
    }

    // Extension registry tests
    mod registry_coercion {
        use super::*;
        use crate::extension_type_registry::{
            ExtensionError, ExtensionTypeHandler, ExtensionTypeRegistry, HandlerCapabilities,
        };
        use std::sync::Arc;

        struct FakeHandler;

        impl ExtensionTypeHandler for FakeHandler {
            fn capabilities(&self) -> HandlerCapabilities {
                HandlerCapabilities::coercion_only()
            }

            fn coerce(
                &self,
                value: &Value,
                _config: Option<&Value>,
            ) -> Result<CoercionResult, ExtensionError> {
                Ok(CoercionResult::success(
                    json!({ "coerced": value }),
                    json!({ "display": value }),
                ))
            }
        }

        #[test]
        fn test_extension_handler_used_for_unknown_type() {
            let mut registry = ExtensionTypeRegistry::new();
            registry.register("custom-ext", Arc::new(FakeHandler));

            let result =
                coerce_value_with_registry("custom-ext", &json!("hello"), None, Some(&registry));
            assert!(!result.is_error());
            assert!(!result.passthrough);
            assert_eq!(result.tile_data, json!({ "coerced": "hello" }));
        }

        #[test]
        fn test_no_registry_falls_through_to_passthrough() {
            let result = coerce_value_with_registry("custom-ext", &json!("hello"), None, None);
            assert!(result.passthrough);
        }

        #[test]
        fn test_registry_without_handler_falls_through() {
            let registry = ExtensionTypeRegistry::new();
            let result =
                coerce_value_with_registry("custom-ext", &json!("hello"), None, Some(&registry));
            assert!(result.passthrough);
        }

        #[test]
        fn test_core_types_not_affected_by_registry() {
            let mut registry = ExtensionTypeRegistry::new();
            // Register a handler for "number" — it should be ignored since core handles it
            registry.register("number", Arc::new(FakeHandler));

            let result = coerce_value_with_registry("number", &json!(42), None, Some(&registry));
            assert!(!result.is_error());
            // Core handler produces tile_data = 42, not {"coerced": 42}
            assert_eq!(result.tile_data, json!(42));
        }
    }
}
