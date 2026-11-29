use std::io::Write;

use anyhow::{bail, Context, Result};
use serde::Serialize;
use serde_json::Value;

use crate::docs::map::{
    paragraph_spans, resolve_insert_text_location, DocumentLocation, DocumentMap, DocumentRange,
    InsertTextSelector,
};
use crate::docs::markdown::{FootnoteFill, MarkdownSource, MarkdownWrite, WriteTarget};

use super::{
    compact_preview, docs_range, insert_preview_text, replace_text_preview_after,
    request_body_with_revision, resolve_replace_ranges, set_request_body_suggest_write_mode,
    suggestion_suffix, write_json_line, ReplaceTarget,
};

const INSERT_COMMAND: &str = "text insert";
const REPLACE_COMMAND: &str = "text replace";

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct InsertMarkdownCommand {
    pub document_id: String,
    pub markdown: MarkdownSource,
    pub selector: InsertTextSelector,
    pub tab_id: Option<String>,
    pub suggest: bool,
    pub dry_run: bool,
    pub json: bool,
    pub required_revision_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ReplaceMarkdownCommand {
    pub document_id: String,
    pub markdown: MarkdownSource,
    pub target: ReplaceTarget,
    pub tab_id: Option<String>,
    pub suggest: bool,
    pub dry_run: bool,
    pub json: bool,
    pub required_revision_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct MarkdownDocsChange {
    revision_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    location: Option<DocumentLocation>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    ranges: Vec<DocumentRange>,
    request_body: Value,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    footnotes: Vec<FootnotePreview>,
    preview: MarkdownPreview,
    #[serde(skip)]
    fills: Vec<FootnoteFill>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
struct FootnotePreview {
    create_footnote_request_index: usize,
    text: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
struct MarkdownPreview {
    command: String,
    summary: String,
    changes: Vec<MarkdownPreviewChange>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
struct MarkdownPreviewChange {
    index: i64,
    before: String,
    after: String,
}

pub(crate) fn prepare_insert_markdown_change(
    document_map: &DocumentMap,
    command: &InsertMarkdownCommand,
) -> Result<super::PreparedDocsChange> {
    ensure_single_tab_content(&command.markdown)?;
    let resolved = resolve_insert_text_location(document_map, &command.selector)?;
    let index = resolved
        .location
        .index
        .context("Markdown insert selector resolved without a Google Docs index")?;
    let write = command
        .markdown
        .write_requests(0, write_target(document_map, index, index));
    let inserted = inserted_preview(&command.markdown);
    let after = compact_preview(&insert_preview_text(
        &resolved.preview_before,
        resolved.preview_offset,
        &inserted,
    ));
    let change = MarkdownDocsChange::new(
        document_map,
        write,
        WriteSettings {
            tab_id: command.tab_id.as_deref(),
            suggest: command.suggest,
            required_revision_id: command.required_revision_id.as_deref(),
        },
        MarkdownPreview {
            command: INSERT_COMMAND.into(),
            summary: format!("Insert Markdown at index {index}"),
            changes: vec![MarkdownPreviewChange {
                index,
                before: resolved.preview_before.clone(),
                after,
            }],
        },
        &command.markdown,
    );
    Ok(super::PreparedDocsChange::Markdown(MarkdownDocsChange {
        location: Some(resolved.location),
        ..change
    }))
}

pub(crate) fn prepare_replace_markdown_change(
    document_map: &DocumentMap,
    command: &ReplaceMarkdownCommand,
) -> Result<super::PreparedDocsChange> {
    ensure_single_tab_content(&command.markdown)?;
    let mut ranges = resolve_replace_ranges(document_map, &command.target)?;
    ranges.sort_by_key(|range| std::cmp::Reverse(range.start_index));
    let inserted = inserted_preview(&command.markdown);
    let mut write = MarkdownWrite::default();
    let mut changes = Vec::new();
    for range in &ranges {
        if range.end_index > range.start_index {
            write.append(MarkdownWrite::new(vec![serde_json::json!({
                "deleteContentRange": { "range": docs_range(range) }
            })]));
        }
        write.append(command.markdown.write_requests(
            0,
            write_target(document_map, range.start_index, range.end_index),
        ));
        changes.push(MarkdownPreviewChange {
            index: range.start_index,
            before: range.preview.clone(),
            after: replace_text_preview_after(document_map, range, "", &inserted),
        });
    }
    changes.reverse();
    let summary = match ranges.as_slice() {
        [range] => format!(
            "Replace range {}..{} with Markdown",
            range.start_index, range.end_index
        ),
        _ => format!("Replace {} ranges with Markdown", ranges.len()),
    };
    let change = MarkdownDocsChange::new(
        document_map,
        write,
        WriteSettings {
            tab_id: command.tab_id.as_deref(),
            suggest: command.suggest,
            required_revision_id: command.required_revision_id.as_deref(),
        },
        MarkdownPreview {
            command: REPLACE_COMMAND.into(),
            summary,
            changes,
        },
        &command.markdown,
    );
    Ok(super::PreparedDocsChange::Markdown(MarkdownDocsChange {
        ranges,
        ..change
    }))
}

struct WriteSettings<'a> {
    tab_id: Option<&'a str>,
    suggest: bool,
    required_revision_id: Option<&'a str>,
}

impl MarkdownDocsChange {
    fn new(
        document_map: &DocumentMap,
        mut write: MarkdownWrite,
        settings: WriteSettings<'_>,
        mut preview: MarkdownPreview,
        markdown: &MarkdownSource,
    ) -> Self {
        if settings.tab_id.is_some() {
            if let Some(tab_id) = document_map.tab_id.as_deref() {
                write.scope_to_tab(tab_id);
            }
        }
        let mut request_body =
            request_body_with_revision(write.requests, settings.required_revision_id);
        if settings.suggest {
            set_request_body_suggest_write_mode(&mut request_body);
        }
        preview.summary = format!(
            "{}{}: {}",
            preview.summary,
            suggestion_suffix(&request_body),
            markdown.summary()
        );
        Self {
            revision_id: document_map.revision_id.clone(),
            location: None,
            ranges: Vec::new(),
            request_body,
            footnotes: write
                .footnotes
                .iter()
                .map(|fill| FootnotePreview {
                    create_footnote_request_index: fill.request_index,
                    text: fill.preview_text(),
                })
                .collect(),
            preview,
            fills: write.footnotes,
        }
    }

    pub(crate) fn for_new_document(write: MarkdownWrite, markdown: &MarkdownSource) -> Self {
        let request_body = request_body_with_revision(write.requests, None);
        Self {
            revision_id: None,
            location: None,
            ranges: Vec::new(),
            request_body,
            footnotes: Vec::new(),
            preview: MarkdownPreview {
                command: "create".into(),
                summary: markdown.summary(),
                changes: Vec::new(),
            },
            fills: write.footnotes,
        }
    }

    pub(super) fn request_body(&self) -> &Value {
        &self.request_body
    }

    pub(super) fn command_name(&self) -> &str {
        &self.preview.command
    }

    pub(super) fn location_index(&self) -> Option<i64> {
        self.location.as_ref().and_then(|location| location.index)
    }

    pub(super) fn footnote_request_body(&self, response: &Value) -> Result<Option<Value>> {
        if self.fills.is_empty() {
            return Ok(None);
        }
        let replies = response
            .get("replies")
            .and_then(Value::as_array)
            .context("Google Docs Batch Update response did not include replies")?;
        let mut requests = Vec::new();
        for fill in &self.fills {
            let Some(footnote_id) = replies
                .get(fill.request_index)
                .and_then(|reply| reply.get("createFootnote"))
                .and_then(|reply| reply.get("footnoteId"))
                .and_then(Value::as_str)
            else {
                bail!(
                    "Google Docs did not return the ID of footnote {} created by request {}",
                    requests.len() + 1,
                    fill.request_index
                );
            };
            requests.extend(fill.requests(footnote_id));
        }
        if requests.is_empty() {
            return Ok(None);
        }
        let mut body = serde_json::json!({ "requests": requests });
        if let Some(write_mode) = self
            .request_body
            .get("writeControl")
            .and_then(|write_control| write_control.get("writeMode"))
        {
            body["writeControl"] = serde_json::json!({ "writeMode": write_mode });
        }
        Ok(Some(body))
    }

    pub(super) fn write_preview(&self, out: &mut impl Write, json: bool) -> Result<()> {
        if json {
            return write_json_line(out, self, "failed to serialize Docs Markdown dry run");
        }
        writeln!(out, "{}: {}", self.preview.command, self.preview.summary)
            .context("failed to write Docs Markdown preview")?;
        let numbered = self.preview.changes.len() > 1;
        for (position, change) in self.preview.changes.iter().enumerate() {
            if numbered {
                writeln!(out, "Range {} at index {}", position + 1, change.index)
                    .context("failed to write Docs Markdown preview")?;
            }
            writeln!(out, "Before: {}", change.before)
                .context("failed to write Docs Markdown preview")?;
            writeln!(out, "After: {}", change.after)
                .context("failed to write Docs Markdown preview")?;
        }
        if !self.footnotes.is_empty() {
            writeln!(
                out,
                "Footnotes: {} filled in a second Batch Update once Google Docs returns their IDs",
                self.footnotes.len()
            )
            .context("failed to write Docs Markdown preview")?;
        }
        Ok(())
    }
}

fn inserted_preview(markdown: &MarkdownSource) -> String {
    let text = compact_preview(&markdown.preview_text());
    if markdown.is_inline() {
        text
    } else {
        format!(" {text} ")
    }
}

fn ensure_single_tab_content(markdown: &MarkdownSource) -> Result<()> {
    if markdown.has_tab_markers() {
        bail!(
            "the Markdown has Tab Markers, which only docs create --markdown turns into tabs; remove them and pick the tab with --tab-id"
        );
    }
    if markdown.is_empty() {
        bail!("the Markdown has no content to write");
    }
    Ok(())
}

fn write_target(document_map: &DocumentMap, start_index: i64, end_index: i64) -> WriteTarget {
    let spans = paragraph_spans(&document_map.raw_document);
    WriteTarget {
        index: start_index,
        trailing_newline: !spans.iter().any(|span| span.end_index - 1 == end_index),
        clear_bullets: spans.iter().any(|span| {
            span.bulleted && span.start_index <= end_index && span.end_index > start_index
        }),
    }
}
