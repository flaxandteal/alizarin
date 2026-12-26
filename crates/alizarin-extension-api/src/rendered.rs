//! **Rendered text**: text a Derive function writes to a `string` node with
//! values in it that only the host can show. The function knows which values
//! a text mentions (another node's, a linked resource) but not how to show
//! them: that needs the host's node configs, reference data, resource names
//! and handlers, and depends on the output asked for. So it writes each one
//! as a [`ValuePart`], and the host shows it when it displays the node.
//!
//! A language entry of the node's value is a `string` entry with
//! [`PARTS`] beside its `value`:
//!
//! ```json
//! {"value": "near place/culmore", "direction": "ltr",
//!  "parts": ["near ", {"datatype": "resource-instance",
//!                      "value": [{"resourceId": "7c13..."}],
//!                      "fallback": "place/culmore"}]}
//! ```
//!
//! `value` is the text with each part as its [`ValuePart::shown_as_written`],
//! for anything reading the entry as a plain string.

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// The key of a `string` language entry's parts.
pub const PARTS: &str = "parts";

/// The key a render leaf's kind is under, in the host's render tree and in
/// what an extension's `render_leaf` returns (e.g. `{"@kind":
/// "concept_value", "id", "concept_id", "concept_source", "text"}`). A node
/// alias can't contain `@`, so a leaf never clashes with a node's children.
pub const KIND: &str = "@kind";

/// A piece of rendered text: text as it is, or a value the host shows.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum TextPart {
    Text(String),
    Value(ValuePart),
}

/// A value in rendered text, shown by the host as it shows that datatype.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ValuePart {
    /// How the host shows it.
    pub datatype: String,
    /// The value, as stored.
    pub value: Value,
    /// The node it came from, whose config the host shows it by (a boolean's
    /// labels, a concept's collection); none for a link written in the text.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub node: Option<String>,
    /// Shown instead of the value's display, e.g. a link's written label.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    /// Shown where the host can't show the value: as it was written.
    pub fallback: String,
}

impl ValuePart {
    /// What a reader that doesn't show values sees: the label, else the
    /// fallback.
    pub fn shown_as_written(&self) -> &str {
        self.label.as_deref().unwrap_or(&self.fallback)
    }
}

/// Rendered text being built: adjacent text is kept as one part.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RenderedText(pub Vec<TextPart>);

impl RenderedText {
    pub fn push_text(&mut self, text: &str) {
        if text.is_empty() {
            return;
        }
        if let Some(TextPart::Text(last)) = self.0.last_mut() {
            last.push_str(text);
        } else {
            self.0.push(TextPart::Text(text.to_string()));
        }
    }

    pub fn push_value(&mut self, part: ValuePart) {
        self.0.push(TextPart::Value(part));
    }

    pub fn extend(&mut self, other: RenderedText) {
        for part in other.0 {
            match part {
                TextPart::Text(text) => self.push_text(&text),
                TextPart::Value(value) => self.push_value(value),
            }
        }
    }

    /// Whether it has any value parts (else it is plain text).
    pub fn has_values(&self) -> bool {
        self.0.iter().any(|p| matches!(p, TextPart::Value(_)))
    }

    /// The text with each value as written.
    pub fn as_written(&self) -> String {
        self.0
            .iter()
            .map(|p| match p {
                TextPart::Text(text) => text.as_str(),
                TextPart::Value(value) => value.shown_as_written(),
            })
            .collect()
    }

    /// A `string` language entry: `value` as written, with [`PARTS`] if it
    /// has any values.
    pub fn entry(&self, direction: &Value) -> Value {
        let mut entry = serde_json::Map::new();
        entry.insert("value".into(), Value::String(self.as_written()));
        entry.insert("direction".into(), direction.clone());
        if self.has_values() {
            entry.insert(
                PARTS.into(),
                serde_json::to_value(&self.0).unwrap_or(Value::Null),
            );
        }
        Value::Object(entry)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn link() -> ValuePart {
        ValuePart {
            datatype: "resource-instance".into(),
            value: json!([{"resourceId": "r1"}]),
            node: None,
            label: None,
            fallback: "place/culmore".into(),
        }
    }

    #[test]
    fn an_entry_reads_as_written_and_carries_its_values() {
        let mut text = RenderedText::default();
        text.push_text("near ");
        text.push_value(link());
        text.push_text(".");
        let entry = text.entry(&json!("ltr"));
        assert_eq!(entry["value"], "near place/culmore.");
        assert_eq!(entry["parts"][0], "near ");
        assert_eq!(entry["parts"][1]["fallback"], "place/culmore");
        assert!(entry["parts"][1].get("node").is_none());
        let parts: Vec<TextPart> = serde_json::from_value(entry["parts"].clone()).unwrap();
        assert_eq!(parts, text.0);
    }

    #[test]
    fn plain_text_is_a_plain_entry() {
        let mut text = RenderedText::default();
        text.push_text("a");
        text.push_text("b");
        assert_eq!(text.0, vec![TextPart::Text("ab".into())]);
        assert_eq!(
            text.entry(&json!("ltr")),
            json!({"value": "ab", "direction": "ltr"})
        );
    }

    #[test]
    fn a_label_is_shown_as_written() {
        let part = ValuePart {
            label: Some("Culmore".into()),
            ..link()
        };
        assert_eq!(part.shown_as_written(), "Culmore");
    }
}
