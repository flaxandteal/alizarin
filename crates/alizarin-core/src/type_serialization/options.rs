//! Serialization options and result types.

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Output mode for serialization
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SerializationMode {
    /// Output tile_data format (UUIDs, language maps as-is)
    #[default]
    TileData,
    /// Output display format (resolve UUIDs to labels, extract display strings)
    Display,
    /// Output search-indexable format (resolved JSON values, falls back to Display)
    SearchData,
    /// Output the render tree: each value a leaf (`{"@kind", ...}`) with
    /// its display text and what a link to it needs, for core's renderers.
    Render,
}

/// Options for value serialization
#[derive(Debug, Clone)]
pub struct SerializationOptions {
    /// Output mode: TileData, Display, or SearchData
    pub mode: SerializationMode,
    /// Primary language for display output (default: "en"). First in the
    /// fallback chain; see [`SerializationOptions::language_chain`].
    pub language: String,
    /// Ordered fallback languages tried after `language` when it is absent from
    /// an i18n string map. Empty by default; only i18n `string` datatypes
    /// consult it.
    pub fallback_languages: Vec<String>,
    /// Include all language variants for strings (only in TileData mode)
    pub include_all_languages: bool,
    /// Flatten outer nodes when children are empty (default: true)
    ///
    /// When true: `monument_type` with no `monument_metatype` → `"Hotel/Inn"`
    /// When false: `monument_type` with no `monument_metatype` → `{"_": "Hotel/Inn"}`
    pub flatten_empty_outer_nodes: bool,
    /// Key name for outer node's own value when merged with children (default: "_")
    ///
    /// When an outer node has both its own value and children, the output is:
    /// `{ "<outer_value_key>": ownValue, "child1": ..., "child2": ... }`
    pub outer_value_key: String,
}

impl Default for SerializationOptions {
    fn default() -> Self {
        Self {
            mode: SerializationMode::default(),
            language: String::new(),
            fallback_languages: Vec::new(),
            include_all_languages: false,
            flatten_empty_outer_nodes: true,
            outer_value_key: "_".to_string(),
        }
    }
}

impl SerializationOptions {
    /// Create options for tile_data output
    pub fn tile_data() -> Self {
        Self {
            mode: SerializationMode::TileData,
            language: "en".to_string(),
            fallback_languages: Vec::new(),
            include_all_languages: true,
            flatten_empty_outer_nodes: true,
            outer_value_key: "_".to_string(),
        }
    }

    /// Create options for display output in a single language.
    pub fn display(language: impl Into<String>) -> Self {
        Self {
            mode: SerializationMode::Display,
            language: language.into(),
            fallback_languages: Vec::new(),
            include_all_languages: false,
            flatten_empty_outer_nodes: true,
            outer_value_key: "_".to_string(),
        }
    }

    /// Create options for display output with an ordered language preference
    /// chain. The first entry is the primary `language`; the rest are
    /// [`fallback_languages`](Self::fallback_languages), tried in order. An empty
    /// slice defaults to `"en"`.
    pub fn display_seq<S: Into<String>>(languages: impl IntoIterator<Item = S>) -> Self {
        let mut it = languages.into_iter();
        let language = it
            .next()
            .map(Into::into)
            .unwrap_or_else(|| "en".to_string());
        Self {
            fallback_languages: it.map(Into::into).collect(),
            ..Self::display(language)
        }
    }

    /// Create options for search data output
    pub fn search_data(language: impl Into<String>) -> Self {
        Self {
            mode: SerializationMode::SearchData,
            language: language.into(),
            fallback_languages: Vec::new(),
            include_all_languages: false,
            flatten_empty_outer_nodes: true,
            outer_value_key: "_".to_string(),
        }
    }

    /// Create options for the render tree in a single language.
    pub fn render(language: impl Into<String>) -> Self {
        Self {
            mode: SerializationMode::Render,
            ..Self::display(language)
        }
    }

    /// These options in Display mode: what a render leaf's text is.
    pub fn as_display(&self) -> Self {
        Self {
            mode: SerializationMode::Display,
            ..self.clone()
        }
    }

    /// Check if we're in render mode
    pub fn is_render(&self) -> bool {
        self.mode == SerializationMode::Render
    }

    /// The language preference chain: the primary `language` first, then each of
    /// `fallback_languages` in order.
    pub fn language_chain(&self) -> impl Iterator<Item = &str> {
        std::iter::once(self.language.as_str())
            .chain(self.fallback_languages.iter().map(String::as_str))
    }

    /// Check if we're in display mode
    pub fn is_display(&self) -> bool {
        self.mode == SerializationMode::Display
    }

    /// Check if we're in a mode that resolves UUIDs to labels (Display or SearchData)
    pub fn is_display_like(&self) -> bool {
        matches!(
            self.mode,
            SerializationMode::Display | SerializationMode::SearchData
        )
    }

    /// Merge an outer node's own value with its children JSON.
    ///
    /// This handles the common pattern where a node has both a value (e.g., concept)
    /// and semantic children. The output format depends on options:
    ///
    /// - If `flatten_empty_outer_nodes` is true and children are empty: returns just `own_value`
    /// - Otherwise: returns `{ "<outer_value_key>": own_value, ...children }`
    ///
    /// # Arguments
    /// * `own_value` - The serialized value of the outer node itself
    /// * `children_json` - The serialized children (should be a JSON object)
    ///
    /// # Returns
    /// The merged JSON value
    pub fn merge_outer_with_children(&self, own_value: Value, children_json: Value) -> Value {
        if let Value::Object(mut children_map) = children_json {
            // If flatten_empty_outer_nodes is true and children are empty,
            // return just the own_value instead of wrapping
            if children_map.is_empty() && self.flatten_empty_outer_nodes {
                return own_value;
            }

            if !own_value.is_null() {
                children_map.insert(self.outer_value_key.clone(), own_value);
            }
            return Value::Object(children_map);
        }

        // No valid children object - just return own value
        own_value
    }
}

/// Result of a serialization operation
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SerializationResult {
    /// The serialized value
    pub value: Value,
    /// Error message if serialization failed
    pub error: Option<String>,
}

impl SerializationResult {
    pub fn success(value: Value) -> Self {
        SerializationResult { value, error: None }
    }

    pub fn error(message: impl Into<String>) -> Self {
        SerializationResult {
            value: Value::Null,
            error: Some(message.into()),
        }
    }

    pub fn is_error(&self) -> bool {
        self.error.is_some()
    }

    /// Unwrap the value, panicking if there was an error
    pub fn unwrap(self) -> Value {
        if let Some(err) = self.error {
            panic!("Serialization error: {}", err);
        }
        self.value
    }

    /// Get the value or a default if there was an error
    pub fn unwrap_or(self, default: Value) -> Value {
        if self.error.is_some() {
            default
        } else {
            self.value
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn test_merge_outer_flattens_when_children_empty() {
        let opts = SerializationOptions::display("en");
        let own_value = json!("Hotel/Inn");
        let children_json = json!({});

        let result = opts.merge_outer_with_children(own_value.clone(), children_json);

        // Should flatten to just the own_value when children are empty
        assert_eq!(result, json!("Hotel/Inn"));
    }

    #[test]
    fn test_merge_outer_wraps_when_children_present() {
        let opts = SerializationOptions::display("en");
        let own_value = json!("Hotel/Inn");
        let children_json = json!({"monument_metatype": "Some Value"});

        let result = opts.merge_outer_with_children(own_value, children_json);

        // Should wrap with "_" key when children exist
        assert_eq!(
            result,
            json!({
                "_": "Hotel/Inn",
                "monument_metatype": "Some Value"
            })
        );
    }

    #[test]
    fn test_merge_outer_no_flatten_when_disabled() {
        let mut opts = SerializationOptions::display("en");
        opts.flatten_empty_outer_nodes = false;

        let own_value = json!("Hotel/Inn");
        let children_json = json!({});

        let result = opts.merge_outer_with_children(own_value, children_json);

        // Should wrap even with empty children when flatten is disabled
        assert_eq!(result, json!({"_": "Hotel/Inn"}));
    }

    #[test]
    fn test_merge_outer_custom_key() {
        let mut opts = SerializationOptions::display("en");
        opts.flatten_empty_outer_nodes = false;
        opts.outer_value_key = "_value".to_string();

        let own_value = json!("Hotel/Inn");
        let children_json = json!({});

        let result = opts.merge_outer_with_children(own_value, children_json);

        // Should use custom key
        assert_eq!(result, json!({"_value": "Hotel/Inn"}));
    }

    #[test]
    fn test_merge_outer_null_own_value_with_children() {
        let opts = SerializationOptions::display("en");
        let own_value = Value::Null;
        let children_json = json!({"child": "value"});

        let result = opts.merge_outer_with_children(own_value, children_json);

        // Should return children without adding null own_value
        assert_eq!(result, json!({"child": "value"}));
    }

    #[test]
    fn test_is_display_like_display() {
        let opts = SerializationOptions::display("en");
        assert!(opts.is_display_like());
    }

    #[test]
    fn test_is_display_like_search_data() {
        let opts = SerializationOptions::search_data("en");
        assert!(opts.is_display_like());
    }

    #[test]
    fn test_is_display_like_tile_data() {
        let opts = SerializationOptions::tile_data();
        assert!(!opts.is_display_like());
    }

    #[test]
    fn test_search_data_factory() {
        let opts = SerializationOptions::search_data("fr");
        assert_eq!(opts.language, "fr");
        assert!(matches!(opts.mode, SerializationMode::SearchData));
        assert!(opts.flatten_empty_outer_nodes);
    }

    #[test]
    fn test_merge_outer_non_object_children() {
        let opts = SerializationOptions::display("en");
        let own_value = json!("Hotel/Inn");
        let children_json = json!("not an object");

        let result = opts.merge_outer_with_children(own_value.clone(), children_json);

        // Should return own_value when children_json is not an object
        assert_eq!(result, own_value);
    }
}
