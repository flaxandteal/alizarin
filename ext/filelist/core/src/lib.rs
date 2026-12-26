//! Shared file-list type logic.
//!
//! This crate provides the core types for the "file-list" datatype, and its
//! C-ABI handler ([`c_abi`]). It is used by:
//! - `ext/filelist/napi` (Node.js bindings, via the C ABI)
//! - `ext/filelist/python` (Python extension, via the C ABI)
//! - `ext/filelist/wasm` (the JS extension's WASM build)
//!
//! Those take it with `default-features = false`, linking no alizarin-core.
//! The `core` feature (on by default) adds the in-process
//! `ExtensionTypeHandler`, for a Rust program that links core itself.

/// Shared C-ABI `TypeHandlerInfo` builder for the python + napi bindings.
pub mod c_abi;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashMap;
#[cfg(feature = "core")]
use std::sync::Arc;

#[cfg(feature = "core")]
use alizarin_core::extension_type_registry::{
    ExtensionError, ExtensionTypeHandler, HandlerCapabilities,
};
#[cfg(feature = "core")]
use alizarin_core::type_coercion::CoercionResult;

// =============================================================================
// Localized String Types
// =============================================================================

/// A localized string with direction and value.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct LocalizedStringValue {
    #[serde(default)]
    pub direction: String,
    #[serde(default)]
    pub value: String,
}

/// A map of language codes to localized string values.
pub type LocalizedString = HashMap<String, LocalizedStringValue>;

const DEFAULT_LANGUAGE: &str = "en";

/// Deserialize a localized string field that may be null, a bare string, or a proper i18n dict.
/// Bare strings are coerced to `{"en": {"value": "<string>", "direction": "ltr"}}`.
fn deserialize_localized_string_lenient<'de, D>(
    deserializer: D,
) -> Result<Option<LocalizedString>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    use serde::de;

    struct LocalizedStringVisitor;

    impl<'de> de::Visitor<'de> for LocalizedStringVisitor {
        type Value = Option<LocalizedString>;

        fn expecting(&self, formatter: &mut std::fmt::Formatter) -> std::fmt::Result {
            formatter.write_str("null, a string, or a localized string map")
        }

        fn visit_none<E: de::Error>(self) -> Result<Self::Value, E> {
            Ok(None)
        }

        fn visit_unit<E: de::Error>(self) -> Result<Self::Value, E> {
            Ok(None)
        }

        fn visit_str<E: de::Error>(self, v: &str) -> Result<Self::Value, E> {
            if v.is_empty() {
                return Ok(None);
            }
            let mut map = HashMap::new();
            map.insert(
                DEFAULT_LANGUAGE.to_string(),
                LocalizedStringValue {
                    direction: "ltr".to_string(),
                    value: v.to_string(),
                },
            );
            Ok(Some(map))
        }

        fn visit_map<M: de::MapAccess<'de>>(self, map: M) -> Result<Self::Value, M::Error> {
            let result: LocalizedString =
                Deserialize::deserialize(de::value::MapAccessDeserializer::new(map))?;
            if result.is_empty() {
                Ok(None)
            } else {
                Ok(Some(result))
            }
        }
    }

    deserializer.deserialize_any(LocalizedStringVisitor)
}

// =============================================================================
// FileListItem Type
// =============================================================================

/// A single file in a file-list.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct FileListItem {
    #[serde(default)]
    pub accepted: bool,

    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "deserialize_localized_string_lenient"
    )]
    pub alt_text: Option<LocalizedString>,

    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "deserialize_localized_string_lenient"
    )]
    pub attribution: Option<LocalizedString>,

    #[serde(default)]
    pub content: Option<String>,

    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "deserialize_localized_string_lenient"
    )]
    pub description: Option<LocalizedString>,

    #[serde(default)]
    pub file_id: Option<String>,

    #[serde(default)]
    pub index: Option<i64>,

    #[serde(default)]
    pub last_modified: Option<i64>,

    #[serde(default)]
    pub name: String,

    #[serde(default)]
    pub path: Option<String>,

    #[serde(default)]
    pub selected: bool,

    #[serde(default)]
    pub size: Option<i64>,

    #[serde(default)]
    pub status: Option<String>,

    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "deserialize_localized_string_lenient"
    )]
    pub title: Option<LocalizedString>,

    #[serde(default, rename = "type")]
    pub file_type: Option<String>,

    #[serde(default)]
    pub url: Option<String>,

    #[serde(default)]
    pub renderer: Option<String>,

    #[serde(flatten)]
    pub extra: HashMap<String, Value>,
}

impl FileListItem {
    /// Get the display string for this file item.
    pub fn to_display_string(&self, lang: Option<&str>) -> String {
        let target_lang = lang.unwrap_or("en");

        if let Some(ref title) = self.title {
            if let Some(localized) = title.get(target_lang) {
                if !localized.value.is_empty() {
                    return localized.value.clone();
                }
            }
            for localized in title.values() {
                if !localized.value.is_empty() {
                    return localized.value.clone();
                }
            }
        }

        if !self.name.is_empty() {
            return self.name.clone();
        }

        self.file_id
            .clone()
            .unwrap_or_else(|| "(unnamed file)".to_string())
    }

    /// Get the alt text in a specific language.
    pub fn get_alt_text(&self, lang: Option<&str>) -> Option<String> {
        let target_lang = lang.unwrap_or("en");

        if let Some(ref alt_text) = self.alt_text {
            if let Some(localized) = alt_text.get(target_lang) {
                if !localized.value.is_empty() {
                    return Some(localized.value.clone());
                }
            }
        }
        None
    }

    /// Check if this is an image file based on MIME type.
    pub fn is_image(&self) -> bool {
        self.file_type
            .as_ref()
            .map(|t| t.starts_with("image/"))
            .unwrap_or(false)
    }
}

// =============================================================================
// Coercion Logic
// =============================================================================

/// Coerce a value to file-list tile data format.
pub fn coerce_filelist_value(value: &Value) -> Result<(Value, Value), String> {
    match value {
        Value::Array(arr) => {
            let mut tile_data = Vec::new();
            let mut resolved = Vec::new();

            for (idx, item) in arr.iter().enumerate() {
                let (item_tile, item_resolved) = coerce_single_file(item, idx)?;
                tile_data.push(item_tile);
                resolved.push(item_resolved);
            }

            // Moved, not re-serialised as json!(vec) would.
            Ok((Value::Array(tile_data), Value::Array(resolved)))
        }

        Value::Object(_) => {
            let (item_tile, item_resolved) = coerce_single_file(value, 0)?;
            Ok((
                Value::Array(vec![item_tile]),
                Value::Array(vec![item_resolved]),
            ))
        }

        Value::Null => Ok((Value::Null, Value::Null)),

        _ => Err(format!("Could not coerce value to file-list: {:?}", value)),
    }
}

/// Coerce a single file value.
pub fn coerce_single_file(value: &Value, index: usize) -> Result<(Value, Value), String> {
    match value {
        Value::Object(_) => {
            // Read from the borrowed value: no copy of the object first.
            let mut file = FileListItem::deserialize(value)
                .map_err(|e| format!("Invalid file object: {}", e))?;

            if file.index.is_none() {
                file.index = Some(index as i64);
            }

            let tile_data = serde_json::to_value(&file)
                .map_err(|e| format!("Failed to serialize file: {}", e))?;

            Ok((tile_data.clone(), tile_data))
        }

        Value::String(url) => {
            let file = FileListItem {
                url: Some(url.clone()),
                name: url.split('/').next_back().unwrap_or("file").to_string(),
                index: Some(index as i64),
                status: Some("uploaded".to_string()),
                ..Default::default()
            };

            let tile_data = serde_json::to_value(&file)
                .map_err(|e| format!("Failed to serialize file: {}", e))?;

            Ok((tile_data.clone(), tile_data))
        }

        _ => Err(format!("Could not coerce single file from: {:?}", value)),
    }
}

// =============================================================================
// Display Rendering Logic
// =============================================================================

/// Render a file-list value to a display string.
pub fn render_filelist_display_value(
    resolved: &Value,
    lang: Option<&str>,
) -> Result<String, String> {
    match resolved {
        Value::Object(_) => {
            let file: FileListItem = serde_json::from_value(resolved.clone())
                .map_err(|e| format!("Invalid file: {}", e))?;
            Ok(file.to_display_string(lang))
        }

        Value::Array(arr) => {
            let mut displays = Vec::new();
            for item in arr {
                match serde_json::from_value::<FileListItem>(item.clone()) {
                    Ok(file) => displays.push(file.to_display_string(lang)),
                    Err(_) => continue,
                }
            }
            Ok(displays.join(", "))
        }

        Value::Null => Ok(String::new()),

        _ => Err(format!("Unexpected resolved type: {:?}", resolved)),
    }
}

// =============================================================================
// Render leaves
// =============================================================================

/// A file-list value as the host's render tree shows it: each file a
/// `{"@kind": "file", "text", "url", "alt_text", "image"}` leaf, `text` its
/// display string, `image` whether its type is an image's. Core's markdown
/// shows an image with a URL as an image, any other file with one as a link.
/// `None` for an empty value or one that isn't a file list.
pub fn filelist_render_leaf(value: &Value, lang: Option<&str>) -> Option<Value> {
    let leaf = |item: &Value| -> Option<Value> {
        let file = FileListItem::deserialize(item).ok()?;
        Some(serde_json::json!({
            alizarin_extension_api::rendered::KIND: "file",
            "text": file.to_display_string(lang),
            "url": file.url,
            "alt_text": file.get_alt_text(lang),
            "image": file.is_image(),
        }))
    };
    match value {
        Value::Array(items) if !items.is_empty() => {
            Some(Value::Array(items.iter().filter_map(leaf).collect()))
        }
        Value::Object(_) => leaf(value),
        _ => None,
    }
}

/// A node's file-list values' render leaves (`render_leaves`): each value's
/// [`filelist_render_leaf`], in order.
pub fn filelist_render_leaves(values: &[&Value], lang: Option<&str>) -> Vec<Option<Value>> {
    values
        .iter()
        .map(|value| filelist_render_leaf(value, lang))
        .collect()
}

// =============================================================================
// ExtensionTypeHandler Implementation
// =============================================================================

/// File-list type handler implementing `ExtensionTypeHandler`, in-process
/// (`core` feature).
#[cfg(feature = "core")]
pub struct FileListTypeHandler;

#[cfg(feature = "core")]
impl ExtensionTypeHandler for FileListTypeHandler {
    fn capabilities(&self) -> HandlerCapabilities {
        HandlerCapabilities {
            can_coerce: true,
            can_render_display: true,
            can_render_search: false,
            can_resolve_markers: false,
            can_index: false,
            can_validate: false,
        }
    }

    fn coerce(
        &self,
        value: &Value,
        _config: Option<&Value>,
    ) -> Result<CoercionResult, ExtensionError> {
        match coerce_filelist_value(value) {
            Ok((tile_data, display_value)) => Ok(CoercionResult::success(tile_data, display_value)),
            Err(e) => Err(ExtensionError::new(e)),
        }
    }

    fn render_display(
        &self,
        tile_data: &Value,
        language: &str,
        _ctx: Option<&alizarin_core::type_serialization::SerializationContext>,
    ) -> Result<Option<String>, ExtensionError> {
        match render_filelist_display_value(tile_data, Some(language)) {
            Ok(s) if s.is_empty() => Ok(None),
            Ok(s) => Ok(Some(s)),
            Err(e) => Err(ExtensionError::new(e)),
        }
    }

    fn can_render_leaves(&self) -> bool {
        true
    }

    fn render_leaves(
        &self,
        values: &[&Value],
        language: &str,
        _config: Option<&Value>,
    ) -> Result<Vec<Option<Value>>, ExtensionError> {
        Ok(filelist_render_leaves(values, Some(language)))
    }

    fn description(&self) -> &str {
        "File-list type handler"
    }
}

/// Create an `Arc<dyn ExtensionTypeHandler>` for the file-list type.
#[cfg(feature = "core")]
pub fn create_filelist_handler() -> Arc<dyn ExtensionTypeHandler> {
    Arc::new(FileListTypeHandler)
}

/// The datatype name this handler registers for.
pub const DATATYPE_NAME: &str = "file-list";

/// What the `file-list` datatype brings with it, which the host applies when
/// it registers the handler (the C ABI's `declarations`, and the WASM
/// handler's): its value is a list of files in one tile value, as Arches
/// stores it (`FileListDataType.transform_value_for_tile`).
pub const DECLARATIONS: &str = r#"{"list": true}"#;

/// Register the file-list handler for [`DATATYPE_NAME`] into `registry`.
///
/// One-call convenience for Rust consumers wiring the `"file-list"` datatype.
#[cfg(feature = "core")]
pub fn register(registry: &mut alizarin_core::extension_type_registry::ExtensionTypeRegistry) {
    registry.register(
        DATATYPE_NAME.to_string(),
        std::sync::Arc::new(FileListTypeHandler),
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn test_file_display_with_title() {
        let file = FileListItem {
            name: "test.png".to_string(),
            title: Some({
                let mut m = HashMap::new();
                m.insert(
                    "en".to_string(),
                    LocalizedStringValue {
                        direction: "ltr".to_string(),
                        value: "My Image".to_string(),
                    },
                );
                m
            }),
            ..Default::default()
        };

        assert_eq!(file.to_display_string(Some("en")), "My Image");
    }

    #[test]
    fn test_file_display_fallback() {
        let file = FileListItem {
            name: "test.png".to_string(),
            ..Default::default()
        };
        assert_eq!(file.to_display_string(Some("en")), "test.png");
    }

    #[test]
    fn test_coerce_single_object() {
        let value = json!({"name": "file.png", "url": "/files/1"});
        let (tile_data, _) = coerce_filelist_value(&value).unwrap();
        assert!(tile_data.is_array());
        assert_eq!(tile_data.as_array().unwrap().len(), 1);
    }

    #[test]
    fn test_coerce_array() {
        let value = json!([
            {"name": "a.png", "url": "/a"},
            {"name": "b.jpg", "url": "/b"}
        ]);
        let (tile_data, _) = coerce_filelist_value(&value).unwrap();
        assert!(tile_data.is_array());
        assert_eq!(tile_data.as_array().unwrap().len(), 2);
    }

    #[test]
    fn test_render_display() {
        let resolved = json!([
            {"name": "file1.png", "title": {"en": {"direction": "ltr", "value": "First"}}},
            {"name": "file2.jpg"}
        ]);
        assert_eq!(
            render_filelist_display_value(&resolved, Some("en")).unwrap(),
            "First, file2.jpg"
        );
    }

    #[test]
    fn test_handler_trait() {
        let handler = FileListTypeHandler;
        let caps = handler.capabilities();
        assert!(caps.can_coerce);
        assert!(caps.can_render_display);

        let resolved = json!([{"name": "test.png"}]);
        let display = handler.render_display(&resolved, "en", None).unwrap();
        assert_eq!(display, Some("test.png".to_string()));
    }

    #[test]
    fn test_null_metadata_fields_omitted_from_serialization() {
        let file = FileListItem {
            name: "test.png".to_string(),
            title: None,
            description: None,
            alt_text: None,
            attribution: None,
            ..Default::default()
        };
        let json = serde_json::to_value(&file).unwrap();
        assert!(!json.as_object().unwrap().contains_key("title"));
        assert!(!json.as_object().unwrap().contains_key("description"));
        assert!(!json.as_object().unwrap().contains_key("alt_text"));
        assert!(!json.as_object().unwrap().contains_key("attribution"));
    }

    #[test]
    fn test_coerce_file_with_null_title() {
        let value = json!({"name": "photo.jpg", "title": null, "description": null});
        let (tile_data, _) = coerce_filelist_value(&value).unwrap();
        let items = tile_data.as_array().unwrap();
        assert_eq!(items.len(), 1);
        assert!(!items[0].as_object().unwrap().contains_key("title"));
        assert!(!items[0].as_object().unwrap().contains_key("description"));
    }

    #[test]
    fn test_coerce_file_with_bare_string_metadata() {
        let value = json!({
            "name": "photo.jpg",
            "title": "My Photo",
            "altText": "A nice photo",
            "description": "Some description",
            "attribution": "Photographer Name"
        });
        let (tile_data, _) = coerce_filelist_value(&value).unwrap();
        let item = &tile_data.as_array().unwrap()[0];
        let title = item.get("title").unwrap();
        assert!(title.is_object());
        assert_eq!(title["en"]["value"].as_str().unwrap(), "My Photo");
        assert_eq!(title["en"]["direction"].as_str().unwrap(), "ltr");

        let desc = item.get("description").unwrap();
        assert_eq!(desc["en"]["value"].as_str().unwrap(), "Some description");

        let attr = item.get("attribution").unwrap();
        assert_eq!(attr["en"]["value"].as_str().unwrap(), "Photographer Name");
    }

    #[test]
    fn test_is_image() {
        let image = FileListItem {
            file_type: Some("image/png".to_string()),
            ..Default::default()
        };
        assert!(image.is_image());

        let pdf = FileListItem {
            file_type: Some("application/pdf".to_string()),
            ..Default::default()
        };
        assert!(!pdf.is_image());
    }

    #[test]
    fn each_file_is_a_file_leaf_and_an_empty_value_none() {
        let photo = json!([{
            "name": "rath.jpg", "type": "image/jpeg", "url": "/files/rath.jpg",
            "alt_text": {"en": {"value": "The ringfort", "direction": "ltr"}},
            "title": {"en": {"value": "Ráth", "direction": "ltr"}},
        }, {"name": "plan.pdf", "type": "application/pdf"}]);
        let leaves = filelist_render_leaves(&[&photo, &json!(null), &json!([])], Some("en"));
        assert_eq!(
            leaves,
            vec![
                Some(json!([
                    {"@kind": "file", "text": "Ráth", "url": "/files/rath.jpg",
                     "alt_text": "The ringfort", "image": true},
                    {"@kind": "file", "text": "plan.pdf", "url": null,
                     "alt_text": null, "image": false},
                ])),
                None,
                None,
            ]
        );
    }
}
