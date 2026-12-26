//! The markup core's renderers ([`crate::renderers`], behind the ORMs'
//! `MarkdownRenderer` and `FlatMarkdownRenderer`) give each kind of value.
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
    /// A file (a file-list's): an image with a URL shown as one (its text,
    /// then its alt text, as the caption), any other file with one linked.
    File {
        text: String,
        #[serde(default)]
        url: Option<String>,
        #[serde(default)]
        alt_text: Option<String>,
        #[serde(default)]
        image: bool,
    },
    FlatSemantic {
        node_name: String,
        entries: Vec<FlatEntry>,
    },
}

/// Plain text as markdown: HTML's `& < >` as entities (the fragments sit in
/// inline HTML), and markdown's link, emphasis and code characters escaped,
/// so a title or label shows as written.
pub fn escape_text(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '\\' | '`' | '*' | '_' | '[' | ']' | '~' => {
                out.push('\\');
                out.push(c);
            }
            _ => out.push(c),
        }
    }
    out
}

/// A link destination (trimmed): the characters that would end or break
/// `(...)` percent-encoded.
fn escape_url(url: &str) -> String {
    let mut out = String::with_capacity(url.len());
    for c in url.trim().chars() {
        match c {
            ' ' => out.push_str("%20"),
            '(' => out.push_str("%28"),
            ')' => out.push_str("%29"),
            '<' => out.push_str("%3C"),
            '>' => out.push_str("%3E"),
            _ => out.push(c),
        }
    }
    out
}

/// A single-quoted attribute value.
fn escape_attr(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('\'', "&#39;")
        .replace('<', "&lt;")
}

/// `[text](url)`, or the text alone without a URL; both escaped.
fn link(text: &str, url: Option<&str>) -> String {
    match url {
        Some(url) => format!("[{}]({})", escape_text(text), escape_url(url)),
        None => escape_text(text),
    }
}

/// A span of `class` with `data-id` and any further attributes, around
/// `text` (markup already).
fn span(class: &str, id: &str, more: &[(&str, &str)], text: &str) -> String {
    let more: String = more
        .iter()
        .map(|(name, value)| format!("       {name}='{}'", escape_attr(value)))
        .collect();
    let id = escape_attr(id);
    format!("<span       class='{class}' data-id='{id}'{more}     >       {text}     </span>")
}

/// The markup for a value.
pub fn render_fragment(input: &FragmentInput) -> Fragment {
    match input {
        FragmentInput::Url { text, href } => Fragment {
            text: link(text, Some(href)),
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
            text: format!(
                "<time datetime='{}'>       {}     </time>",
                escape_attr(text),
                escape_text(text)
            ),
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
            text: link(label, Some(url)),
            clean: label.clone(),
        },
        FragmentInput::File {
            text,
            url,
            alt_text,
            image,
        } => Fragment {
            text: match (url, image) {
                (Some(url), true) => {
                    let caption = match alt_text {
                        Some(alt) => format!("{text}: {alt}"),
                        None => text.clone(),
                    };
                    format!("!{}", link(&caption, Some(url)))
                }
                (url, _) => link(text, url.as_deref()),
            },
            clean: text.clone(),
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
/// Names and aliases are escaped; values are markup already.
fn flat_semantic(node_name: &str, entries: &[FlatEntry]) -> String {
    let mut lines = vec![format!(
        "* <span class='node-type'>{}</span> &rarr;",
        escape_text(node_name)
    )];
    let children: Vec<String> = entries
        .iter()
        .map(|entry| {
            let name = link(&entry.name, entry.url.as_deref());
            let label = format!(
                "  * <span class='node-name'>{name}</span> <span class='node-alias'>[*{}*]</span>:",
                escape_text(&entry.alias)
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
