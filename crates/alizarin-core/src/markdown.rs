//! The markup both ORMs' markdown renderers give each kind of value
//! (`MarkdownRenderer`, `FlatMarkdownRenderer` in js/renderers.ts and
//! renderers.py). Each ORM walks its view models and calls its host's URL
//! callbacks; the text for a value is made here, so the two agree.
//!
//! A fragment is `{text, clean}`: `text` the markdown (with inline HTML),
//! `clean` its plain-text form (the renderers' `Cleanable.__clean`). The
//! spacing inside the HTML is the renderers' long-standing output.

use serde::{Deserialize, Serialize};

/// A rendered value: its markdown and its plain text.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Fragment {
    pub text: String,
    pub clean: String,
}

/// A flat semantic node's child, as `FlatMarkdownRenderer` lists it.
#[derive(Debug, Clone, Deserialize)]
pub struct FlatEntry {
    /// The child node's name, and the link its host gives it, if any.
    pub name: String,
    #[serde(default)]
    pub url: Option<String>,
    pub alias: String,
    /// The child's value, already rendered.
    pub value: String,
}

/// What to render: each kind with the values its markup needs.
#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum FragmentInput {
    /// A URL: its label, linked to its address.
    Url {
        text: String,
        href: String,
    },
    DomainValue {
        id: String,
        text: String,
        #[serde(default)]
        url: Option<String>,
        clean: String,
    },
    Date {
        text: String,
    },
    ConceptValue {
        id: String,
        text: String,
        #[serde(default)]
        url: Option<String>,
        #[serde(default)]
        concept_id: Option<String>,
        #[serde(default)]
        concept_source: Option<String>,
        clean: String,
    },
    ResourceReference {
        id: String,
        graph_id: String,
        title: String,
        #[serde(default)]
        url: Option<String>,
        clean: String,
    },
    Geojson {
        label: String,
        url: String,
    },
    FlatSemantic {
        node_name: String,
        entries: Vec<FlatEntry>,
    },
}

/// `[text](url)` (the URL trimmed), or the text alone without one.
fn link(text: &str, url: Option<&str>) -> String {
    match url {
        Some(url) => format!("[{text}]({})", url.trim()),
        None => text.to_string(),
    }
}

/// A span of `class` with `data-id` and any further attributes, around `text`.
fn span(class: &str, id: &str, more: &[(&str, &str)], text: &str) -> String {
    let more: String = more
        .iter()
        .map(|(name, value)| format!("       {name}='{value}'"))
        .collect();
    format!("<span       class='{class}' data-id='{id}'{more}     >       {text}     </span>")
}

/// The markup for a value.
pub fn render_fragment(input: &FragmentInput) -> Fragment {
    match input {
        FragmentInput::Url { text, href } => Fragment {
            text: format!("[{text}]({href})"),
            clean: href.clone(),
        },
        FragmentInput::DomainValue {
            id,
            text,
            url,
            clean,
        } => Fragment {
            text: span(
                "alizarin-domain-value",
                id,
                &[],
                &link(text, url.as_deref()),
            ),
            clean: clean.clone(),
        },
        FragmentInput::Date { text } => Fragment {
            text: format!("<time datetime='{text}'>       {text}     </time>"),
            clean: text.clone(),
        },
        FragmentInput::ConceptValue {
            id,
            text,
            url,
            concept_id,
            concept_source,
            clean,
        } => Fragment {
            text: span(
                "alizarin-concept-value",
                id,
                &[
                    ("data-concept-id", concept_id.as_deref().unwrap_or("")),
                    ("data-concept-ref", concept_source.as_deref().unwrap_or("")),
                ],
                &link(text, url.as_deref()),
            ),
            clean: clean.clone(),
        },
        FragmentInput::ResourceReference {
            id,
            graph_id,
            title,
            url,
            clean,
        } => Fragment {
            text: span(
                "alizarin-resource-instance alizarin-related-resource",
                id,
                &[("data-graph-id", graph_id)],
                &link(title, url.as_deref()),
            ),
            clean: clean.clone(),
        },
        FragmentInput::Geojson { label, url } => Fragment {
            text: format!("[{label}]({url})"),
            clean: label.clone(),
        },
        FragmentInput::FlatSemantic { node_name, entries } => {
            let text = flat_semantic(node_name, entries);
            Fragment {
                clean: text.clone(),
                text,
            }
        }
    }
}

/// A semantic node as `FlatMarkdownRenderer` lists it: its name, then each
/// child's name, alias and value (a multi-line value indented under it).
fn flat_semantic(node_name: &str, entries: &[FlatEntry]) -> String {
    let mut lines = vec![format!(
        "* <span class='node-type'>{node_name}</span> &rarr;"
    )];
    let children: Vec<String> = entries
        .iter()
        .map(|entry| {
            let name = match &entry.url {
                Some(url) => format!("[{}]({url})", entry.name),
                None => entry.name.clone(),
            };
            let label = format!(
                "  * <span class='node-name'>{name}</span> <span class='node-alias'>[*{}*]</span>:",
                entry.alias
            );
            if entry.value.contains('\n') {
                let indented: Vec<String> = entry
                    .value
                    .split('\n')
                    .map(|line| format!("    {line}"))
                    .collect();
                format!(
                    "{label}<span class='node-value'>\n{}\n    </span>",
                    indented.join("\n")
                )
            } else {
                format!("{label} <span class='node-value'>{}</span>", entry.value)
            }
        })
        .collect();
    let body = children.join("\n");
    if body.is_empty() {
        lines[0].push_str("<span class='node-empty'>&lt;empty&gt;</span>");
    } else {
        lines.extend(body.split('\n').map(str::to_string));
    }
    lines
        .iter()
        .map(|line| format!("  {line}"))
        .collect::<Vec<_>>()
        .join("\n")
}

/// [`render_fragment`] from JSON (`{kind, ...}`): every binding's
/// `renderMarkdownFragment`.
pub fn render_fragment_from_json(input_json: &str) -> Result<Fragment, String> {
    let input: FragmentInput =
        serde_json::from_str(input_json).map_err(|e| format!("Invalid fragment: {e}"))?;
    Ok(render_fragment(&input))
}
