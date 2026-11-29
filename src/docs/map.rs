use anyhow::{bail, Context, Result};
use serde::Serialize;
use serde_json::Value;

use super::tab::first_tab_id;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DocumentMap {
    pub document_id: Option<String>,
    pub title: Option<String>,
    pub revision_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tab_id: Option<String>,
    pub document_styles: Vec<DocumentTabStyle>,
    pub named_styles: Vec<DocumentTabNamedStyles>,
    pub breaks: Vec<DocumentBreak>,
    pub blank_paragraphs: Vec<DocumentBlankParagraph>,
    pub segments: Vec<DocumentSegment>,
    pub lists: Vec<DocumentList>,
    pub entries: Vec<DocumentMapEntry>,
    pub document_locations: Vec<DocumentLocation>,
    #[serde(skip)]
    pub text_blocks: Vec<DocumentTextBlock>,
    #[serde(skip)]
    pub insertion_locations: Vec<DocumentLocation>,
    #[serde(skip)]
    pub raw_document: Value,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DocumentTabStyle {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tab_id: Option<String>,
    pub document_style: Value,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DocumentTabNamedStyles {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tab_id: Option<String>,
    pub named_styles: Value,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DocumentBreak {
    pub kind: DocumentBreakKind,
    pub location: DocumentLocation,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub section_type: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub section_style: Option<Value>,
    pub preview: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum DocumentBreakKind {
    PageBreak,
    SectionBreak,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DocumentBlankParagraph {
    pub location: DocumentLocation,
    pub start_index: Option<i64>,
    pub end_index: Option<i64>,
    pub content: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub paragraph_style: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bullet: Option<Value>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub text_runs: Vec<DocumentTextRun>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DocumentList {
    pub list_id: String,
    pub start_index: Option<i64>,
    pub end_index: Option<i64>,
    pub item_count: usize,
    pub nesting_levels: Vec<i64>,
    pub glyphs: Vec<DocumentListGlyph>,
    pub preview: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DocumentListGlyph {
    pub nesting_level: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub glyph_type: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub glyph_symbol: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub glyph_format: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub start_number: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DocumentSegment {
    pub kind: DocumentSegmentKind,
    pub segment_id: String,
    pub start_index: i64,
    pub end_index: i64,
    pub preview: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub auto_text_types: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub auto_texts: Vec<DocumentAutoText>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub text_runs: Vec<DocumentTextRun>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub paragraphs: Vec<DocumentParagraph>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DocumentAutoText {
    pub start_index: Option<i64>,
    pub end_index: Option<i64>,
    pub type_: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text_style: Option<Value>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum DocumentSegmentKind {
    Header,
    Footer,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DocumentMapEntry {
    pub entry: usize,
    pub location: DocumentLocation,
    pub kind: DocumentMapEntryKind,
    pub style: Option<String>,
    pub preview: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub paragraph_style: Option<Value>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub text_runs: Vec<DocumentTextRun>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub paragraphs: Vec<DocumentParagraph>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub heading_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub image_handle: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub object_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub layout_metadata: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub image_alt_text: Option<DocumentImageAltText>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rows: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub columns: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub table_handle: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub table_cells: Vec<Vec<DocumentRange>>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub table_cell_text_runs: Vec<Vec<Vec<DocumentTextRun>>>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub table_cell_paragraphs: Vec<Vec<Vec<DocumentTableCellParagraph>>>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DocumentTextRun {
    pub start_index: Option<i64>,
    pub end_index: Option<i64>,
    pub content: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text_style: Option<Value>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DocumentParagraph {
    pub start_index: Option<i64>,
    pub end_index: Option<i64>,
    pub content: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub paragraph_style: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bullet: Option<Value>,
}

pub type DocumentTableCellParagraph = DocumentParagraph;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DocumentImageAltText {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DocumentTextBlock {
    pub location: DocumentLocation,
    pub start_index: i64,
    pub text: String,
    pub preview: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DocumentRange {
    pub start_index: i64,
    pub end_index: i64,
    pub location: DocumentLocation,
    pub preview: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DocumentLocation {
    pub index: Option<i64>,
    pub page: Option<usize>,
    pub content_line: usize,
    pub confidence: LocationConfidence,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum LocationConfidence {
    ExplicitPageBreak,
    TableOfContents,
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum DocumentMapEntryKind {
    Heading,
    Paragraph,
    TableOfContents,
    Table,
    InlineImage,
    PositionedImage,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ContentSelector {
    Index(i64),
    Entry(usize),
    PageLine { page: usize, line: usize },
    Heading(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InsertTextSelector {
    Index(i64),
    Entry(usize),
    PageLine { page: usize, line: usize },
    AfterHeading(String),
    BeforeHeading(String),
    AfterText(String),
    BeforeText(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RangeSelector {
    IndexRange {
        start_index: i64,
        end_index: i64,
    },
    Entry(usize),
    PageLine {
        page: usize,
        line: usize,
    },
    Text {
        text: String,
        match_number: Option<usize>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedInsertLocation {
    pub location: DocumentLocation,
    pub preview_before: String,
    pub preview_offset: usize,
}

pub fn build_document_map(document: &Value) -> DocumentMap {
    let inline_objects = document_object_maps(document, "inlineObjects");
    let positioned_objects = document_object_maps(document, "positionedObjects");
    let mut builder = DocumentMapBuilder::new(
        collect_table_of_contents_page_hints(document),
        inline_objects.clone(),
        positioned_objects.clone(),
    );

    for content in document_content(document) {
        builder.push_structural_element(content);
    }
    builder.push_non_body_images(&inline_objects, &positioned_objects);

    let breaks = builder.breaks;
    let blank_paragraphs = builder.blank_paragraphs;
    let entries = builder.entries;
    DocumentMap {
        document_id: string_field(document, "documentId"),
        title: string_field(document, "title"),
        revision_id: string_field(document, "revisionId"),
        tab_id: first_tab_id(document),
        document_styles: document_styles(document),
        named_styles: document_named_styles(document),
        breaks,
        blank_paragraphs,
        segments: document_segments(document),
        lists: document_lists(document),
        document_locations: entries.iter().map(|entry| entry.location.clone()).collect(),
        entries,
        text_blocks: builder.text_blocks,
        insertion_locations: builder.insertion_locations,
        raw_document: document.clone(),
    }
}

fn document_named_styles(document: &Value) -> Vec<DocumentTabNamedStyles> {
    let tab_named_styles = document
        .get("tabs")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|tab| {
            let named_styles = tab.get("documentTab")?.get("namedStyles")?.clone();
            let tab_id = tab
                .get("tabProperties")
                .and_then(|properties| properties.get("tabId"))
                .and_then(Value::as_str)
                .map(str::to_string);
            Some(DocumentTabNamedStyles {
                tab_id,
                named_styles,
            })
        })
        .collect::<Vec<_>>();

    if !tab_named_styles.is_empty() {
        return tab_named_styles;
    }

    document
        .get("namedStyles")
        .cloned()
        .map(|named_styles| DocumentTabNamedStyles {
            tab_id: None,
            named_styles,
        })
        .into_iter()
        .collect()
}

fn document_styles(document: &Value) -> Vec<DocumentTabStyle> {
    let tab_styles = document
        .get("tabs")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|tab| {
            let document_style = tab.get("documentTab")?.get("documentStyle")?.clone();
            let tab_id = tab
                .get("tabProperties")
                .and_then(|properties| properties.get("tabId"))
                .and_then(Value::as_str)
                .map(str::to_string);
            Some(DocumentTabStyle {
                tab_id,
                document_style,
            })
        })
        .collect::<Vec<_>>();

    if !tab_styles.is_empty() {
        return tab_styles;
    }

    document
        .get("documentStyle")
        .cloned()
        .map(|document_style| DocumentTabStyle {
            tab_id: None,
            document_style,
        })
        .into_iter()
        .collect()
}

fn document_lists(document: &Value) -> Vec<DocumentList> {
    let mut accumulators = Vec::<DocumentListAccumulator>::new();
    collect_list_items(document, &mut accumulators);
    let list_maps = document_list_maps(document);

    accumulators
        .into_iter()
        .map(|list| {
            let glyphs = list
                .nesting_levels
                .iter()
                .filter_map(|nesting_level| list_glyph(&list_maps, &list.list_id, *nesting_level))
                .collect();
            DocumentList {
                list_id: list.list_id,
                start_index: list.start_index,
                end_index: list.end_index,
                item_count: list.item_count,
                nesting_levels: list.nesting_levels,
                glyphs,
                preview: preview(&list.previews.join(" | ")),
            }
        })
        .collect()
}

#[derive(Debug)]
struct DocumentListAccumulator {
    list_id: String,
    start_index: Option<i64>,
    end_index: Option<i64>,
    item_count: usize,
    nesting_levels: Vec<i64>,
    previews: Vec<String>,
}

fn collect_list_items(value: &Value, lists: &mut Vec<DocumentListAccumulator>) {
    if let Some(paragraph) = value.get("paragraph") {
        if let Some(bullet) = paragraph.get("bullet") {
            if let Some(list_id) = bullet.get("listId").and_then(Value::as_str) {
                let nesting_level = bullet
                    .get("nestingLevel")
                    .and_then(Value::as_i64)
                    .unwrap_or_default();
                let start_index = value.get("startIndex").and_then(Value::as_i64);
                let end_index = value.get("endIndex").and_then(Value::as_i64);
                let text = preview(&paragraph_text(paragraph));
                if let Some(list) = lists.iter_mut().find(|list| list.list_id == list_id) {
                    list.start_index = min_optional(list.start_index, start_index);
                    list.end_index = max_optional(list.end_index, end_index);
                    list.item_count += 1;
                    if !list.nesting_levels.contains(&nesting_level) {
                        list.nesting_levels.push(nesting_level);
                        list.nesting_levels.sort_unstable();
                    }
                    if !text.is_empty() && list.previews.len() < 3 {
                        list.previews.push(text);
                    }
                } else {
                    lists.push(DocumentListAccumulator {
                        list_id: list_id.to_string(),
                        start_index,
                        end_index,
                        item_count: 1,
                        nesting_levels: vec![nesting_level],
                        previews: (!text.is_empty()).then_some(text).into_iter().collect(),
                    });
                }
            }
        }
    }

    match value {
        Value::Array(values) => {
            for value in values {
                collect_list_items(value, lists);
            }
        }
        Value::Object(values) => {
            for value in values.values() {
                collect_list_items(value, lists);
            }
        }
        _ => {}
    }
}

fn min_optional(left: Option<i64>, right: Option<i64>) -> Option<i64> {
    left.into_iter().chain(right).min()
}

fn max_optional(left: Option<i64>, right: Option<i64>) -> Option<i64> {
    left.into_iter().chain(right).max()
}

fn document_list_maps(document: &Value) -> Vec<&Value> {
    document
        .get("lists")
        .into_iter()
        .chain(
            document
                .get("tabs")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .filter_map(|tab| tab.get("documentTab"))
                .filter_map(|document_tab| document_tab.get("lists")),
        )
        .collect()
}

fn list_glyph(
    list_maps: &[&Value],
    list_id: &str,
    nesting_level: i64,
) -> Option<DocumentListGlyph> {
    let glyph = list_maps
        .iter()
        .find_map(|lists| lists.get(list_id))?
        .get("listProperties")?
        .get("nestingLevels")?
        .as_array()?
        .get(usize::try_from(nesting_level).ok()?)?;
    Some(DocumentListGlyph {
        nesting_level,
        glyph_type: string_field(glyph, "glyphType"),
        glyph_symbol: string_field(glyph, "glyphSymbol"),
        glyph_format: string_field(glyph, "glyphFormat"),
        start_number: glyph.get("startNumber").and_then(Value::as_i64),
    })
}

fn document_segments(document: &Value) -> Vec<DocumentSegment> {
    let mut segments = Vec::new();
    for (kind, field) in [
        (DocumentSegmentKind::Header, "headers"),
        (DocumentSegmentKind::Footer, "footers"),
    ] {
        for segment_map in document_segment_maps(document, field) {
            let Some(segment_map) = segment_map.as_object() else {
                continue;
            };
            for (segment_id, segment) in segment_map {
                let mut text = String::new();
                collect_text_run_content(segment, &mut text);
                let mut auto_text_types = Vec::new();
                collect_auto_text_types(segment, &mut auto_text_types);
                auto_text_types.sort();
                auto_text_types.dedup();
                let mut auto_texts = Vec::new();
                collect_auto_texts(segment, &mut auto_texts);
                let mut text_runs = Vec::new();
                collect_text_runs(segment, &mut text_runs);
                let mut paragraphs = Vec::new();
                collect_paragraphs(segment, &mut paragraphs);
                let end_index = max_i64_field(segment, "endIndex").unwrap_or_default();
                let preview = segment_preview(kind, &text, &auto_text_types);
                segments.push(DocumentSegment {
                    kind,
                    segment_id: segment_id.clone(),
                    start_index: 0,
                    end_index,
                    preview,
                    auto_text_types,
                    auto_texts,
                    text_runs,
                    paragraphs,
                });
            }
        }
    }
    segments.sort_by(|left, right| {
        (left.kind, left.segment_id.as_str()).cmp(&(right.kind, right.segment_id.as_str()))
    });
    segments.dedup_by(|left, right| left.kind == right.kind && left.segment_id == right.segment_id);
    segments
}

fn collect_auto_texts(value: &Value, auto_texts: &mut Vec<DocumentAutoText>) {
    if let Some(auto_text) = value.get("autoText") {
        if let Some(type_) = auto_text.get("type").and_then(Value::as_str) {
            auto_texts.push(DocumentAutoText {
                start_index: value.get("startIndex").and_then(Value::as_i64),
                end_index: value.get("endIndex").and_then(Value::as_i64),
                type_: type_.to_string(),
                text_style: auto_text.get("textStyle").cloned(),
            });
        }
        return;
    }
    match value {
        Value::Array(values) => {
            for value in values {
                collect_auto_texts(value, auto_texts);
            }
        }
        Value::Object(values) => {
            for value in values.values() {
                collect_auto_texts(value, auto_texts);
            }
        }
        _ => {}
    }
}

fn document_segment_maps<'a>(document: &'a Value, field: &str) -> Vec<&'a Value> {
    document
        .get(field)
        .into_iter()
        .chain(
            document
                .get("tabs")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .filter_map(|tab| tab.get("documentTab"))
                .filter_map(|document_tab| document_tab.get(field)),
        )
        .collect()
}

fn collect_text_run_content(value: &Value, text: &mut String) {
    if let Some(content) = value
        .get("textRun")
        .and_then(|text_run| text_run.get("content"))
        .and_then(Value::as_str)
    {
        text.push_str(content);
        return;
    }
    match value {
        Value::Array(values) => {
            for value in values {
                collect_text_run_content(value, text);
            }
        }
        Value::Object(values) => {
            for value in values.values() {
                collect_text_run_content(value, text);
            }
        }
        _ => {}
    }
}

fn collect_auto_text_types(value: &Value, types: &mut Vec<String>) {
    if let Some(auto_text_type) = value
        .get("autoText")
        .and_then(|auto_text| auto_text.get("type"))
        .and_then(Value::as_str)
    {
        types.push(auto_text_type.to_string());
    }
    match value {
        Value::Array(values) => {
            for value in values {
                collect_auto_text_types(value, types);
            }
        }
        Value::Object(values) => {
            for value in values.values() {
                collect_auto_text_types(value, types);
            }
        }
        _ => {}
    }
}

fn collect_text_runs(value: &Value, text_runs: &mut Vec<DocumentTextRun>) {
    if value.get("textRun").is_some() {
        if let Some(text_run) = document_text_run(value) {
            text_runs.push(text_run);
        }
        return;
    }
    match value {
        Value::Array(values) => {
            for value in values {
                collect_text_runs(value, text_runs);
            }
        }
        Value::Object(values) => {
            for value in values.values() {
                collect_text_runs(value, text_runs);
            }
        }
        _ => {}
    }
}

fn collect_paragraphs(value: &Value, paragraphs: &mut Vec<DocumentParagraph>) {
    if let Some(paragraph) = value.get("paragraph") {
        paragraphs.push(document_paragraph(value, paragraph));
        return;
    }
    match value {
        Value::Array(values) => {
            for value in values {
                collect_paragraphs(value, paragraphs);
            }
        }
        Value::Object(values) => {
            for value in values.values() {
                collect_paragraphs(value, paragraphs);
            }
        }
        _ => {}
    }
}

fn document_paragraph(element: &Value, paragraph: &Value) -> DocumentParagraph {
    DocumentParagraph {
        start_index: min_i64_field(element, "startIndex"),
        end_index: max_i64_field(element, "endIndex"),
        content: paragraph_text(paragraph),
        paragraph_style: paragraph.get("paragraphStyle").cloned(),
        bullet: paragraph.get("bullet").cloned(),
    }
}

fn max_i64_field(value: &Value, field: &str) -> Option<i64> {
    let own = value.get(field).and_then(Value::as_i64);
    let descendant = match value {
        Value::Array(values) => values
            .iter()
            .filter_map(|value| max_i64_field(value, field))
            .max(),
        Value::Object(values) => values
            .values()
            .filter_map(|value| max_i64_field(value, field))
            .max(),
        _ => None,
    };
    own.into_iter().chain(descendant).max()
}

fn min_i64_field(value: &Value, field: &str) -> Option<i64> {
    let own = value.get(field).and_then(Value::as_i64);
    let descendant = match value {
        Value::Array(values) => values
            .iter()
            .filter_map(|value| min_i64_field(value, field))
            .min(),
        Value::Object(values) => values
            .values()
            .filter_map(|value| min_i64_field(value, field))
            .min(),
        _ => None,
    };
    own.into_iter().chain(descendant).min()
}

fn segment_preview(kind: DocumentSegmentKind, text: &str, auto_text_types: &[String]) -> String {
    let text_preview = preview(text);
    let auto_text_preview = auto_text_types
        .iter()
        .map(|auto_text_type| auto_text_type.to_ascii_lowercase().replace('_', " "))
        .collect::<Vec<_>>()
        .join(", ");
    match (text_preview.is_empty(), auto_text_preview.is_empty()) {
        (false, true) => text_preview,
        (false, false) => format!("{text_preview} [{auto_text_preview}]"),
        (true, false) => format!("[{auto_text_preview}]"),
        (true, true) => format!(
            "[empty {}]",
            match kind {
                DocumentSegmentKind::Header => "header",
                DocumentSegmentKind::Footer => "footer",
            }
        ),
    }
}

pub fn search_document_text(document_map: &DocumentMap, needle: &str) -> Vec<DocumentRange> {
    if needle.is_empty() {
        return Vec::new();
    }

    document_map
        .text_blocks
        .iter()
        .flat_map(|block| text_matches(block, needle))
        .collect()
}

pub fn resolve_content_entry<'a>(
    document_map: &'a DocumentMap,
    selector: &ContentSelector,
) -> Result<&'a DocumentMapEntry> {
    match selector {
        ContentSelector::Index(index) => document_map
            .entries
            .iter()
            .filter(|entry| {
                entry
                    .location
                    .index
                    .is_some_and(|entry_index| entry_index <= *index)
            })
            .max_by_key(|entry| entry.location.index)
            .with_context(|| format!("no content found at Google Docs index {index}")),
        ContentSelector::Entry(entry_number) => document_map
            .entries
            .iter()
            .find(|entry| entry.entry == *entry_number)
            .with_context(|| format!("Document Map entry {entry_number} was not found")),
        ContentSelector::PageLine { page, line } => document_map
            .entries
            .iter()
            .find(|entry| {
                entry.location.page == Some(*page) && entry.location.content_line == *line
            })
            .with_context(|| format!("no content found at page {page}, line {line}")),
        ContentSelector::Heading(heading) => resolve_heading(document_map, heading),
    }
}

pub fn resolve_range_selector(
    document_map: &DocumentMap,
    selector: &RangeSelector,
) -> Result<DocumentRange> {
    match selector {
        RangeSelector::IndexRange {
            start_index,
            end_index,
        } => Ok(DocumentRange {
            start_index: *start_index,
            end_index: *end_index,
            location: DocumentLocation {
                index: Some(*start_index),
                page: None,
                content_line: 0,
                confidence: LocationConfidence::Unknown,
            },
            preview: format!("range {start_index}..{end_index}"),
        }),
        RangeSelector::Entry(entry_number) => {
            let entry =
                resolve_content_entry(document_map, &ContentSelector::Entry(*entry_number))?;
            range_for_entry(document_map, entry)
        }
        RangeSelector::PageLine { page, line } => {
            let entry = resolve_content_entry(
                document_map,
                &ContentSelector::PageLine {
                    page: *page,
                    line: *line,
                },
            )?;
            range_for_entry(document_map, entry)
        }
        RangeSelector::Text { text, match_number } => {
            let ranges = resolve_text_ranges(document_map, text, *match_number, false)?;
            ranges
                .into_iter()
                .next()
                .context("text range selector did not resolve a match")
        }
    }
}

pub fn resolve_insert_text_location(
    document_map: &DocumentMap,
    selector: &InsertTextSelector,
) -> Result<ResolvedInsertLocation> {
    match selector {
        InsertTextSelector::Index(index) => resolved_for_index(document_map, *index),
        InsertTextSelector::Entry(entry_number) => {
            let entry =
                resolve_content_entry(document_map, &ContentSelector::Entry(*entry_number))?;
            resolved_for_entry_start(entry)
        }
        InsertTextSelector::PageLine { page, line } => {
            let entry = resolve_content_entry(
                document_map,
                &ContentSelector::PageLine {
                    page: *page,
                    line: *line,
                },
            )?;
            resolved_for_entry_start(entry)
        }
        InsertTextSelector::BeforeHeading(heading) => {
            let entry = resolve_heading(document_map, heading)?;
            resolved_for_entry_start(entry)
        }
        InsertTextSelector::AfterHeading(heading) => {
            let entry = resolve_heading(document_map, heading)?;
            resolved_for_entry_end(document_map, entry)
        }
        InsertTextSelector::BeforeText(text) => {
            let range = resolve_text_anchor(document_map, text)?;
            let preview_offset =
                text_anchor_preview_offset(document_map, &range, range.start_index);
            Ok(ResolvedInsertLocation {
                location: DocumentLocation {
                    index: Some(range.start_index),
                    ..range.location.clone()
                },
                preview_before: range.preview.clone(),
                preview_offset,
            })
        }
        InsertTextSelector::AfterText(text) => {
            let range = resolve_text_anchor(document_map, text)?;
            let preview_offset = text_anchor_preview_offset(document_map, &range, range.end_index);
            Ok(ResolvedInsertLocation {
                location: DocumentLocation {
                    index: Some(range.end_index),
                    ..range.location.clone()
                },
                preview_before: range.preview.clone(),
                preview_offset,
            })
        }
    }
}

pub fn resolve_replace_text_ranges(
    document_map: &DocumentMap,
    old_text: &str,
    match_number: Option<usize>,
    all: bool,
) -> Result<Vec<DocumentRange>> {
    resolve_text_ranges(document_map, old_text, match_number, all)
}

fn range_for_entry(document_map: &DocumentMap, entry: &DocumentMapEntry) -> Result<DocumentRange> {
    let start_index = entry
        .location
        .index
        .context("selected Document Map entry has no Google Docs index")?;
    let end_index = paragraph_spans(&document_map.raw_document)
        .iter()
        .find(|span| span.start_index == start_index)
        .map(|span| span.end_index)
        .or_else(|| text_block_starting_at(document_map, start_index).map(text_block_end_index))
        .or_else(|| next_entry_index_after(document_map, start_index))
        .unwrap_or(start_index + 1);
    Ok(DocumentRange {
        start_index,
        end_index,
        location: entry.location.clone(),
        preview: entry.preview.clone(),
    })
}

fn resolve_heading<'a>(
    document_map: &'a DocumentMap,
    heading: &str,
) -> Result<&'a DocumentMapEntry> {
    let matches = document_map
        .entries
        .iter()
        .filter(|entry| entry.kind == DocumentMapEntryKind::Heading && entry.preview == heading)
        .collect::<Vec<_>>();

    match matches.as_slice() {
        [entry] => Ok(entry),
        [] => bail!("heading selector {heading:?} did not match any Document Map entries"),
        candidates => {
            let candidate_list = candidates
                .iter()
                .map(|entry| {
                    format!(
                        "entry {} index {} page {} line {} preview {}",
                        entry.entry,
                        display_optional(entry.location.index),
                        display_optional(entry.location.page),
                        entry.location.content_line,
                        entry.preview
                    )
                })
                .collect::<Vec<_>>()
                .join("; ");
            bail!("ambiguous heading selector {heading:?}; candidates: {candidate_list}")
        }
    }
}

fn resolved_for_index(document_map: &DocumentMap, index: i64) -> Result<ResolvedInsertLocation> {
    if let Ok(entry) = resolve_content_entry(document_map, &ContentSelector::Index(index)) {
        let preview_offset = entry
            .location
            .index
            .map(|start| preview_offset_for_index(&entry.preview, start, index))
            .unwrap_or(0);
        return Ok(ResolvedInsertLocation {
            location: DocumentLocation {
                index: Some(index),
                ..entry.location.clone()
            },
            preview_before: entry.preview.clone(),
            preview_offset,
        });
    }

    let location = document_map
        .insertion_locations
        .iter()
        .find(|location| location.index == Some(index))
        .cloned()
        .with_context(|| format!("no content found at Google Docs index {index}"))?;

    Ok(ResolvedInsertLocation {
        location,
        preview_before: String::new(),
        preview_offset: 0,
    })
}

fn resolved_for_entry_start(entry: &DocumentMapEntry) -> Result<ResolvedInsertLocation> {
    let Some(index) = entry.location.index else {
        bail!(
            "Document Map entry {} does not have a Google Docs index",
            entry.entry
        );
    };
    Ok(ResolvedInsertLocation {
        location: DocumentLocation {
            index: Some(index),
            ..entry.location.clone()
        },
        preview_before: entry.preview.clone(),
        preview_offset: 0,
    })
}

fn resolved_for_entry_end(
    document_map: &DocumentMap,
    entry: &DocumentMapEntry,
) -> Result<ResolvedInsertLocation> {
    let Some(start_index) = entry.location.index else {
        bail!(
            "Document Map entry {} does not have a Google Docs index",
            entry.entry
        );
    };
    let end_index = text_block_starting_at(document_map, start_index)
        .map(text_block_end_index)
        .unwrap_or(start_index);
    Ok(ResolvedInsertLocation {
        location: DocumentLocation {
            index: Some(end_index),
            ..entry.location.clone()
        },
        preview_before: entry.preview.clone(),
        preview_offset: entry.preview.chars().count(),
    })
}

fn text_anchor_preview_offset(
    document_map: &DocumentMap,
    range: &DocumentRange,
    insertion_index: i64,
) -> usize {
    let block_start_index = document_map
        .text_blocks
        .iter()
        .find(|block| text_block_contains_range(block, range))
        .map(|block| block.start_index)
        .unwrap_or(range.start_index);

    preview_offset_for_index(&range.preview, block_start_index, insertion_index)
}

pub(crate) fn text_block_contains_range(block: &DocumentTextBlock, range: &DocumentRange) -> bool {
    block.start_index <= range.start_index && range.end_index <= text_block_end_index(block)
}

fn text_block_starting_at(
    document_map: &DocumentMap,
    start_index: i64,
) -> Option<&DocumentTextBlock> {
    document_map
        .text_blocks
        .iter()
        .find(|block| block.start_index == start_index)
}

fn next_entry_index_after(document_map: &DocumentMap, start_index: i64) -> Option<i64> {
    document_map
        .entries
        .iter()
        .filter_map(|candidate| candidate.location.index)
        .find(|candidate_index| *candidate_index > start_index)
}

fn text_block_end_index(block: &DocumentTextBlock) -> i64 {
    block.start_index + block.text.encode_utf16().count() as i64
}

fn resolve_text_anchor(document_map: &DocumentMap, text: &str) -> Result<DocumentRange> {
    let matches = search_document_text(document_map, text);
    match matches.as_slice() {
        [range] => Ok(range.clone()),
        [] => bail!("text selector {text:?} did not match any Document Map entries"),
        candidates => {
            let candidate_list = format_range_candidates(candidates);
            bail!("ambiguous text selector {text:?}; candidates: {candidate_list}")
        }
    }
}

fn resolve_text_ranges(
    document_map: &DocumentMap,
    text: &str,
    match_number: Option<usize>,
    all: bool,
) -> Result<Vec<DocumentRange>> {
    if text.is_empty() {
        bail!("text to match must not be empty");
    }
    if all && match_number.is_some() {
        bail!("provide only one text match disambiguator: --match or --all");
    }
    if match_number == Some(0) {
        bail!("--match must be 1 or greater");
    }

    let matches = search_document_text(document_map, text);
    if matches.is_empty() {
        bail!("no document text matched {text:?}");
    }
    if all {
        return Ok(matches);
    }
    if let Some(match_number) = match_number {
        return matches
            .get(match_number - 1)
            .cloned()
            .map(|range| vec![range])
            .with_context(|| {
                format!(
                    "text match {match_number} was not found; {} matches available",
                    matches.len()
                )
            });
    }

    match matches.as_slice() {
        [range] => Ok(vec![range.clone()]),
        candidates => {
            let candidate_list = format_range_candidates(candidates);
            bail!("ambiguous text match {text:?}; pass --match N to choose one; candidates: {candidate_list}")
        }
    }
}

fn format_range_candidates(candidates: &[DocumentRange]) -> String {
    candidates
        .iter()
        .enumerate()
        .map(|(index, range)| {
            format!(
                "match {} index {} page {} line {} preview {}",
                index + 1,
                range.start_index,
                display_optional(range.location.page),
                range.location.content_line,
                range.preview
            )
        })
        .collect::<Vec<_>>()
        .join("; ")
}

fn preview_offset_for_index(preview: &str, block_start_index: i64, insertion_index: i64) -> usize {
    let offset = insertion_index.saturating_sub(block_start_index) as usize;
    preview.chars().take(offset).count()
}

fn display_optional<T: ToString>(value: Option<T>) -> String {
    value
        .map(|value| value.to_string())
        .unwrap_or_else(|| "-".into())
}

struct DocumentMapBuilder<'a> {
    breaks: Vec<DocumentBreak>,
    blank_paragraphs: Vec<DocumentBlankParagraph>,
    entries: Vec<DocumentMapEntry>,
    text_blocks: Vec<DocumentTextBlock>,
    insertion_locations: Vec<DocumentLocation>,
    current_page: Option<usize>,
    current_confidence: LocationConfidence,
    content_line: usize,
    table_count: usize,
    image_count: usize,
    toc_page_hints: Vec<TableOfContentsPageHint>,
    inline_objects: Vec<&'a Value>,
    positioned_objects: Vec<&'a Value>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct DocumentMapEntryMetadata {
    paragraph_style: Option<Value>,
    text_runs: Vec<DocumentTextRun>,
    paragraphs: Vec<DocumentParagraph>,
    heading_id: Option<String>,
    image_handle: Option<String>,
    object_id: Option<String>,
    layout_metadata: Option<Value>,
    image_alt_text: Option<DocumentImageAltText>,
    rows: Option<usize>,
    columns: Option<usize>,
    table_handle: Option<String>,
    table_cells: Vec<Vec<DocumentRange>>,
    table_cell_text_runs: Vec<Vec<Vec<DocumentTextRun>>>,
    table_cell_paragraphs: Vec<Vec<Vec<DocumentTableCellParagraph>>>,
}

impl<'a> DocumentMapBuilder<'a> {
    fn new(
        toc_page_hints: Vec<TableOfContentsPageHint>,
        inline_objects: Vec<&'a Value>,
        positioned_objects: Vec<&'a Value>,
    ) -> Self {
        Self {
            breaks: Vec::new(),
            blank_paragraphs: Vec::new(),
            entries: Vec::new(),
            text_blocks: Vec::new(),
            insertion_locations: Vec::new(),
            current_page: None,
            current_confidence: LocationConfidence::Unknown,
            content_line: 0,
            table_count: 0,
            image_count: 0,
            toc_page_hints,
            inline_objects,
            positioned_objects,
        }
    }

    fn push_structural_element(&mut self, element: &Value) {
        if contains_page_break(element) {
            self.advance_explicit_page();
        }

        self.push_insertion_location(element);

        if let Some(paragraph) = element.get("paragraph") {
            self.push_page_breaks(paragraph);
            self.push_paragraph(element, paragraph);
        } else if let Some(section_break) = element.get("sectionBreak") {
            self.push_section_break(element, section_break);
        } else if let Some(table_of_contents) = element.get("tableOfContents") {
            self.push_table_of_contents(element, table_of_contents);
        } else if let Some(table) = element.get("table") {
            self.push_table(element, table);
        }
    }

    fn push_page_breaks(&mut self, paragraph: &Value) {
        let Some(elements) = paragraph.get("elements").and_then(Value::as_array) else {
            return;
        };
        for element in elements
            .iter()
            .filter(|element| element.get("pageBreak").is_some())
        {
            self.breaks.push(DocumentBreak {
                kind: DocumentBreakKind::PageBreak,
                location: self.current_location(element),
                section_type: None,
                section_style: None,
                preview: "[page break]".into(),
            });
        }
    }

    fn push_section_break(&mut self, element: &Value, section_break: &Value) {
        let section_style = section_break.get("sectionStyle").cloned();
        let section_type = section_style
            .as_ref()
            .and_then(|style| style.get("sectionType"))
            .and_then(Value::as_str)
            .unwrap_or("UNSPECIFIED")
            .to_string();
        let mut location = self.current_location(element);
        if location.index.is_none() {
            location.index = element
                .get("endIndex")
                .and_then(Value::as_i64)
                .map(|end_index| end_index.saturating_sub(1));
        }
        self.breaks.push(DocumentBreak {
            kind: DocumentBreakKind::SectionBreak,
            location,
            section_type: Some(section_type.clone()),
            section_style,
            preview: format!(
                "[section break: {}]",
                section_type.to_ascii_lowercase().replace('_', " ")
            ),
        });
    }

    fn push_paragraph(&mut self, element: &Value, paragraph: &Value) {
        let text = paragraph_text(paragraph);
        let trimmed_text = text.trim();
        let inline_images = paragraph_inline_images(paragraph);
        let positioned_object_ids = paragraph_positioned_object_ids(paragraph);
        let style = paragraph_style(paragraph);
        let paragraph_style = paragraph.get("paragraphStyle").cloned();
        let text_runs = paragraph_text_runs(paragraph);
        let is_heading = style.as_deref().is_some_and(is_heading_style);

        if trimmed_text.is_empty() {
            let paragraph_metadata = document_paragraph(element, paragraph);
            self.blank_paragraphs.push(DocumentBlankParagraph {
                location: self.current_location(element),
                start_index: paragraph_metadata.start_index,
                end_index: paragraph_metadata.end_index,
                content: paragraph_metadata.content,
                paragraph_style: paragraph_metadata.paragraph_style,
                bullet: paragraph_metadata.bullet,
                text_runs: text_runs.clone(),
            });
        }

        if !trimmed_text.is_empty() {
            self.push_content_line();
            let location = self.text_location(element, is_heading, trimmed_text);
            let kind = if is_heading {
                DocumentMapEntryKind::Heading
            } else {
                DocumentMapEntryKind::Paragraph
            };
            let preview = preview(&text);
            if let Some(start_index) = location.index {
                self.text_blocks.push(DocumentTextBlock {
                    location: location.clone(),
                    start_index,
                    text: text.clone(),
                    preview: preview.clone(),
                });
            }
            let heading_id = paragraph
                .get("paragraphStyle")
                .and_then(|style| style.get("headingId"))
                .and_then(Value::as_str)
                .map(str::to_string);
            self.push_entry_with_metadata(
                location,
                kind,
                style.clone(),
                preview,
                DocumentMapEntryMetadata {
                    paragraph_style: paragraph_style.clone(),
                    text_runs,
                    heading_id,
                    ..DocumentMapEntryMetadata::default()
                },
            );
        } else if !inline_images.is_empty() || !positioned_object_ids.is_empty() {
            self.push_content_line();
        }

        let inline_image_count = inline_images.len();
        for (image_index, image) in inline_images.into_iter().enumerate() {
            let image_handle = self.next_image_handle();
            let mut location = self.current_location(element);
            location.index = image.start_index;
            let layout_metadata =
                inline_image_layout_metadata(&self.inline_objects, &image.object_id);
            let image_alt_text = inline_image_alt_text(&self.inline_objects, &image.object_id);
            self.push_entry_with_metadata(
                location,
                DocumentMapEntryKind::InlineImage,
                style.clone(),
                inline_image_preview(image_index, inline_image_count),
                DocumentMapEntryMetadata {
                    paragraph_style: paragraph_style.clone(),
                    image_handle: Some(image_handle),
                    object_id: Some(image.object_id),
                    layout_metadata,
                    image_alt_text,
                    ..DocumentMapEntryMetadata::default()
                },
            );
        }

        for (object_index, object_id) in positioned_object_ids.into_iter().enumerate() {
            let image_handle = self.next_image_handle();
            let layout_metadata =
                positioned_image_layout_metadata(&self.positioned_objects, &object_id);
            let image_alt_text = positioned_image_alt_text(&self.positioned_objects, &object_id);
            self.push_entry_with_metadata(
                self.current_location(element),
                DocumentMapEntryKind::PositionedImage,
                style.clone(),
                format!("[positioned image {}]", object_index + 1),
                DocumentMapEntryMetadata {
                    paragraph_style: paragraph_style.clone(),
                    image_handle: Some(image_handle),
                    object_id: Some(object_id),
                    layout_metadata,
                    image_alt_text,
                    ..DocumentMapEntryMetadata::default()
                },
            );
        }
    }

    fn push_table(&mut self, element: &Value, table: &Value) {
        self.push_content_line();
        self.table_count += 1;
        let (rows, columns) = table_dimensions(table);
        let location = self.current_location(element);
        let table_cells = table_cell_ranges(table, &location);
        let table_cell_text_runs = table_cell_text_runs(table);
        let table_cell_paragraphs = table_cell_paragraphs(table);
        let layout_metadata = table_layout_metadata(table);
        let table_handle = format!("table-{}", self.table_count);
        self.push_entry_with_metadata(
            location,
            DocumentMapEntryKind::Table,
            None,
            preview(&table_preview(table)),
            DocumentMapEntryMetadata {
                rows: Some(rows),
                columns: Some(columns),
                table_handle: Some(table_handle),
                table_cells,
                table_cell_text_runs,
                table_cell_paragraphs,
                layout_metadata,
                ..DocumentMapEntryMetadata::default()
            },
        );
    }

    fn push_table_of_contents(&mut self, element: &Value, table_of_contents: &Value) {
        self.push_content_line();
        let content = table_of_contents.get("content").and_then(Value::as_array);
        let entry_count = content
            .map(|content| {
                content
                    .iter()
                    .filter(|element| element.get("paragraph").is_some())
                    .count()
            })
            .unwrap_or_default();
        let text_runs = content
            .into_iter()
            .flatten()
            .filter_map(|element| element.get("paragraph"))
            .flat_map(paragraph_text_runs)
            .collect();
        let paragraphs = content
            .into_iter()
            .flatten()
            .filter_map(|element| {
                let paragraph = element.get("paragraph")?;
                Some(document_paragraph(element, paragraph))
            })
            .collect();
        let label = if entry_count == 1 { "entry" } else { "entries" };
        self.push_entry_with_metadata(
            self.current_location(element),
            DocumentMapEntryKind::TableOfContents,
            None,
            format!("[table of contents: {entry_count} {label}]"),
            DocumentMapEntryMetadata {
                text_runs,
                paragraphs,
                ..DocumentMapEntryMetadata::default()
            },
        );
    }

    fn advance_explicit_page(&mut self) {
        self.current_page = Some(self.current_page.unwrap_or(1) + 1);
        self.current_confidence = LocationConfidence::ExplicitPageBreak;
        self.content_line = 0;
    }

    fn push_content_line(&mut self) {
        self.content_line += 1;
    }

    fn push_insertion_location(&mut self, element: &Value) {
        let location = self.current_location(element);
        if location.index.is_some() {
            self.insertion_locations.push(location);
        }
    }

    fn next_image_handle(&mut self) -> String {
        self.image_count += 1;
        format!("image-{}", self.image_count)
    }

    fn push_non_body_images(&mut self, inline_objects: &[&Value], positioned_objects: &[&Value]) {
        let body_object_ids = self
            .entries
            .iter()
            .filter_map(|entry| entry.object_id.as_deref())
            .collect::<std::collections::HashSet<_>>();
        let non_body_inline_ids = object_ids_not_in_body(inline_objects, &body_object_ids);
        let non_body_positioned_ids = object_ids_not_in_body(positioned_objects, &body_object_ids);

        for object_id in non_body_inline_ids {
            let image_handle = self.next_image_handle();
            let layout_metadata = inline_image_layout_metadata(inline_objects, &object_id);
            let image_alt_text = inline_image_alt_text(inline_objects, &object_id);
            self.push_entry_with_metadata(
                non_body_image_location(),
                DocumentMapEntryKind::InlineImage,
                None,
                "[non-body inline image]".into(),
                DocumentMapEntryMetadata {
                    image_handle: Some(image_handle),
                    object_id: Some(object_id),
                    layout_metadata,
                    image_alt_text,
                    ..DocumentMapEntryMetadata::default()
                },
            );
        }

        for object_id in non_body_positioned_ids {
            let image_handle = self.next_image_handle();
            let layout_metadata = positioned_image_layout_metadata(positioned_objects, &object_id);
            let image_alt_text = positioned_image_alt_text(positioned_objects, &object_id);
            self.push_entry_with_metadata(
                non_body_image_location(),
                DocumentMapEntryKind::PositionedImage,
                None,
                "[non-body positioned image]".into(),
                DocumentMapEntryMetadata {
                    image_handle: Some(image_handle),
                    object_id: Some(object_id),
                    layout_metadata,
                    image_alt_text,
                    ..DocumentMapEntryMetadata::default()
                },
            );
        }
    }

    fn push_entry_with_metadata(
        &mut self,
        location: DocumentLocation,
        kind: DocumentMapEntryKind,
        style: Option<String>,
        preview: String,
        metadata: DocumentMapEntryMetadata,
    ) {
        self.entries.push(DocumentMapEntry {
            entry: self.entries.len() + 1,
            location,
            kind,
            style,
            preview,
            paragraph_style: metadata.paragraph_style,
            text_runs: metadata.text_runs,
            paragraphs: metadata.paragraphs,
            heading_id: metadata.heading_id,
            image_handle: metadata.image_handle,
            object_id: metadata.object_id,
            layout_metadata: metadata.layout_metadata,
            image_alt_text: metadata.image_alt_text,
            rows: metadata.rows,
            columns: metadata.columns,
            table_handle: metadata.table_handle,
            table_cells: metadata.table_cells,
            table_cell_text_runs: metadata.table_cell_text_runs,
            table_cell_paragraphs: metadata.table_cell_paragraphs,
        });
    }

    fn text_location(
        &self,
        element: &Value,
        is_heading: bool,
        trimmed_text: &str,
    ) -> DocumentLocation {
        if !is_heading {
            return self.current_location(element);
        }

        if let Some(hint) = self
            .toc_page_hints
            .iter()
            .find(|hint| hint.heading == trimmed_text)
        {
            return self.location_for(
                element,
                Some(hint.page),
                LocationConfidence::TableOfContents,
            );
        }

        self.current_location(element)
    }

    fn current_location(&self, element: &Value) -> DocumentLocation {
        self.location_for(element, self.current_page, self.current_confidence)
    }

    fn location_for(
        &self,
        element: &Value,
        page: Option<usize>,
        confidence: LocationConfidence,
    ) -> DocumentLocation {
        DocumentLocation {
            index: element.get("startIndex").and_then(Value::as_i64),
            page,
            content_line: self.content_line,
            confidence,
        }
    }
}

fn is_heading_style(style: &str) -> bool {
    style == "TITLE" || style.starts_with("HEADING")
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct TableOfContentsPageHint {
    heading: String,
    page: usize,
}

fn collect_table_of_contents_page_hints(document: &Value) -> Vec<TableOfContentsPageHint> {
    let mut hints = Vec::new();
    for element in document_content(document) {
        let Some(toc_content) = element
            .get("tableOfContents")
            .and_then(|toc| toc.get("content"))
            .and_then(Value::as_array)
        else {
            continue;
        };

        for toc_element in toc_content {
            let Some(paragraph) = toc_element.get("paragraph") else {
                continue;
            };
            if let Some(hint) = parse_table_of_contents_hint(&paragraph_text(paragraph)) {
                hints.push(hint);
            }
        }
    }
    hints
}

fn parse_table_of_contents_hint(text: &str) -> Option<TableOfContentsPageHint> {
    let trimmed = text.trim();
    let page_number_start = trimmed
        .char_indices()
        .rev()
        .find(|(_, c)| !c.is_ascii_digit())
        .map(|(index, c)| index + c.len_utf8())?;
    let page_number = &trimmed[page_number_start..];
    if page_number_start >= trimmed.len() || !page_number.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }

    let page = page_number.parse().ok()?;
    let heading = trimmed[..page_number_start]
        .trim_end_matches(|c: char| c.is_whitespace() || c == '.')
        .trim()
        .to_string();
    if heading.is_empty() {
        return None;
    }

    Some(TableOfContentsPageHint { heading, page })
}

pub fn extract_document_text(document: &Value) -> String {
    let mut text = String::new();
    append_structural_text(&mut text, document_content(document));
    text
}

fn append_structural_text<'a>(text: &mut String, elements: impl Iterator<Item = &'a Value>) {
    for element in elements {
        if let Some(paragraph) = element.get("paragraph") {
            let paragraph_text = paragraph_text(paragraph);
            if paragraph_text.trim().is_empty() {
                continue;
            }
            if paragraph.get("bullet").is_some() {
                text.push_str("- ");
            }
            text.push_str(&paragraph_text);
            if !paragraph_text.ends_with('\n') {
                text.push('\n');
            }
        } else if let Some(table) = element.get("table") {
            let Some(rows) = table.get("tableRows").and_then(Value::as_array) else {
                continue;
            };
            for row in rows {
                let cells = row
                    .get("tableCells")
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
                    .map(|cell| {
                        let mut cell_text = String::new();
                        append_structural_text(
                            &mut cell_text,
                            cell.get("content")
                                .and_then(Value::as_array)
                                .into_iter()
                                .flatten(),
                        );
                        cell_text.trim_end().replace('\n', " ")
                    })
                    .collect::<Vec<_>>();
                text.push_str(&cells.join("\t"));
                text.push('\n');
            }
        }
    }
}

pub(crate) fn document_content(document: &Value) -> impl Iterator<Item = &Value> {
    document
        .get("body")
        .and_then(|body| body.get("content"))
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .chain(
            document
                .get("tabs")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .flat_map(tab_content),
        )
}

pub(crate) fn tab_content(tab: &Value) -> impl Iterator<Item = &Value> {
    tab.get("documentTab")
        .and_then(|document_tab| document_tab.get("body"))
        .and_then(|body| body.get("content"))
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
}

fn paragraph_text(paragraph: &Value) -> String {
    paragraph
        .get("elements")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|element| {
            element
                .get("textRun")
                .and_then(|run| run.get("content"))
                .and_then(Value::as_str)
        })
        .collect::<String>()
}

fn paragraph_text_runs(paragraph: &Value) -> Vec<DocumentTextRun> {
    paragraph
        .get("elements")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(document_text_run)
        .collect()
}

fn document_text_run(element: &Value) -> Option<DocumentTextRun> {
    let text_run = element.get("textRun")?;
    Some(DocumentTextRun {
        start_index: element.get("startIndex").and_then(Value::as_i64),
        end_index: element.get("endIndex").and_then(Value::as_i64),
        content: text_run.get("content")?.as_str()?.to_string(),
        text_style: text_run.get("textStyle").cloned(),
    })
}

fn paragraph_style(paragraph: &Value) -> Option<String> {
    paragraph
        .get("paragraphStyle")
        .and_then(|style| style.get("namedStyleType"))
        .and_then(Value::as_str)
        .map(str::to_string)
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct InlineImageElement {
    start_index: Option<i64>,
    object_id: String,
}

fn paragraph_inline_images(paragraph: &Value) -> Vec<InlineImageElement> {
    paragraph
        .get("elements")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|element| {
            let object_id = element
                .get("inlineObjectElement")
                .and_then(|inline| inline.get("inlineObjectId"))
                .and_then(Value::as_str)?;
            Some(InlineImageElement {
                start_index: element.get("startIndex").and_then(Value::as_i64),
                object_id: object_id.to_string(),
            })
        })
        .collect()
}

fn inline_image_preview(image_index: usize, inline_image_count: usize) -> String {
    if inline_image_count == 1 {
        "[inline image]".into()
    } else {
        format!("[inline image {}]", image_index + 1)
    }
}

fn paragraph_positioned_object_ids(paragraph: &Value) -> Vec<String> {
    paragraph
        .get("positionedObjectIds")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(str::to_string)
        .collect()
}

const POSITIONED_IMAGE_EMBEDDED_METADATA_FIELDS: [&str; 5] = [
    "size",
    "marginLeft",
    "marginRight",
    "marginTop",
    "marginBottom",
];

fn inline_image_layout_metadata(inline_objects: &[&Value], object_id: &str) -> Option<Value> {
    let embedded_object = inline_objects
        .iter()
        .find_map(|objects| objects.get(object_id))?
        .get("inlineObjectProperties")?
        .get("embeddedObject")?;
    embedded_image_layout_metadata(embedded_object)
}

fn inline_image_alt_text(
    inline_objects: &[&Value],
    object_id: &str,
) -> Option<DocumentImageAltText> {
    let embedded_object = inline_objects
        .iter()
        .find_map(|objects| objects.get(object_id))?
        .get("inlineObjectProperties")?
        .get("embeddedObject")?;
    embedded_image_alt_text(embedded_object)
}

fn embedded_image_layout_metadata(embedded_object: &Value) -> Option<Value> {
    let mut metadata = serde_json::Map::new();
    for field in POSITIONED_IMAGE_EMBEDDED_METADATA_FIELDS {
        if let Some(value) = embedded_object.get(field) {
            metadata.insert(field.into(), value.clone());
        }
    }
    if let Some(crop_properties) = embedded_object
        .get("imageProperties")
        .and_then(|properties| properties.get("cropProperties"))
    {
        metadata.insert("cropProperties".into(), crop_properties.clone());
    }

    if metadata.is_empty() {
        None
    } else {
        Some(Value::Object(metadata))
    }
}

fn positioned_image_layout_metadata(
    positioned_objects: &[&Value],
    object_id: &str,
) -> Option<Value> {
    let properties = positioned_objects
        .iter()
        .find_map(|objects| objects.get(object_id))?
        .get("positionedObjectProperties")?;
    let mut metadata = serde_json::Map::new();

    if let Some(positioning) = properties.get("positioning") {
        metadata.insert("positioning".into(), positioning.clone());
    }

    if let Some(Value::Object(embedded_metadata)) = properties
        .get("embeddedObject")
        .and_then(embedded_image_layout_metadata)
    {
        for (field, value) in embedded_metadata {
            metadata.insert(field, value);
        }
    }

    if metadata.is_empty() {
        None
    } else {
        Some(Value::Object(metadata))
    }
}

fn positioned_image_alt_text(
    positioned_objects: &[&Value],
    object_id: &str,
) -> Option<DocumentImageAltText> {
    let embedded_object = positioned_objects
        .iter()
        .find_map(|objects| objects.get(object_id))?
        .get("positionedObjectProperties")?
        .get("embeddedObject")?;
    embedded_image_alt_text(embedded_object)
}

fn embedded_image_alt_text(embedded_object: &Value) -> Option<DocumentImageAltText> {
    let title = nonempty_string_field(embedded_object, "title");
    let description = nonempty_string_field(embedded_object, "description");
    if title.is_none() && description.is_none() {
        None
    } else {
        Some(DocumentImageAltText { title, description })
    }
}

fn nonempty_string_field(value: &Value, field: &str) -> Option<String> {
    value
        .get(field)
        .and_then(Value::as_str)
        .filter(|value| !value.is_empty())
        .map(str::to_string)
}

fn object_ids_not_in_body(
    objects: &[&Value],
    body_object_ids: &std::collections::HashSet<&str>,
) -> Vec<String> {
    objects
        .iter()
        .filter_map(|objects| objects.as_object())
        .flat_map(|objects| objects.keys())
        .filter(|object_id| !body_object_ids.contains(object_id.as_str()))
        .cloned()
        .collect()
}

fn document_object_maps<'a>(document: &'a Value, field: &str) -> Vec<&'a Value> {
    document
        .get(field)
        .filter(|objects| {
            objects
                .as_object()
                .is_some_and(|objects| !objects.is_empty())
        })
        .into_iter()
        .chain(
            document
                .get("tabs")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .filter_map(|tab| tab.get("documentTab"))
                .filter_map(|document_tab| document_tab.get(field)),
        )
        .collect()
}

fn non_body_image_location() -> DocumentLocation {
    DocumentLocation {
        index: None,
        page: None,
        content_line: 0,
        confidence: LocationConfidence::Unknown,
    }
}

fn contains_page_break(element: &Value) -> bool {
    element
        .get("paragraph")
        .and_then(|paragraph| paragraph.get("elements"))
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .any(|paragraph_element| paragraph_element.get("pageBreak").is_some())
}

fn table_preview(table: &Value) -> String {
    let mut cells = Vec::new();
    if let Some(rows) = table.get("tableRows").and_then(Value::as_array) {
        for row in rows.iter().take(2) {
            let Some(table_cells) = row.get("tableCells").and_then(Value::as_array) else {
                continue;
            };
            let row_text = table_cells
                .iter()
                .take(3)
                .map(table_cell_text)
                .collect::<Vec<_>>()
                .join(" | ");
            if !row_text.trim().is_empty() {
                cells.push(row_text);
            }
        }
    }

    if cells.is_empty() {
        "[table]".into()
    } else {
        cells.join(" / ")
    }
}

fn table_dimensions(table: &Value) -> (usize, usize) {
    let Some(rows) = table.get("tableRows").and_then(Value::as_array) else {
        return (0, 0);
    };
    let columns = rows
        .iter()
        .filter_map(|row| {
            row.get("tableCells")
                .and_then(Value::as_array)
                .map(Vec::len)
        })
        .max()
        .unwrap_or(0);
    (rows.len(), columns)
}

fn table_layout_metadata(table: &Value) -> Option<Value> {
    let mut metadata = table
        .get("tableStyle")
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    let table_cell_styles = table
        .get("tableRows")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .map(|row| {
            row.get("tableCells")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .map(|cell| {
                    cell.get("tableCellStyle")
                        .cloned()
                        .unwrap_or_else(|| Value::Object(serde_json::Map::new()))
                })
                .collect::<Vec<_>>()
        })
        .collect::<Vec<_>>();
    metadata.insert("tableCellStyles".into(), Value::from(table_cell_styles));
    let pinned_header_rows_count = table
        .get("tableRows")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .take_while(|row| {
            row.get("tableRowStyle")
                .and_then(|style| style.get("tableHeader"))
                .and_then(Value::as_bool)
                == Some(true)
        })
        .count();
    metadata.insert(
        "pinnedHeaderRowsCount".into(),
        Value::from(pinned_header_rows_count),
    );
    Some(Value::Object(metadata))
}

fn table_cell_text(cell: &Value) -> String {
    cell.get("content")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|element| element.get("paragraph"))
        .map(paragraph_text)
        .collect::<String>()
        .trim()
        .to_string()
}

fn table_cell_text_runs(table: &Value) -> Vec<Vec<Vec<DocumentTextRun>>> {
    table
        .get("tableRows")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .map(|row| {
            row.get("tableCells")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .map(|cell| {
                    cell.get("content")
                        .and_then(Value::as_array)
                        .into_iter()
                        .flatten()
                        .filter_map(|element| element.get("paragraph"))
                        .flat_map(paragraph_text_runs)
                        .collect::<Vec<_>>()
                })
                .collect::<Vec<_>>()
        })
        .collect()
}

fn table_cell_paragraphs(table: &Value) -> Vec<Vec<Vec<DocumentTableCellParagraph>>> {
    table
        .get("tableRows")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .map(|row| {
            row.get("tableCells")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .map(|cell| {
                    cell.get("content")
                        .and_then(Value::as_array)
                        .into_iter()
                        .flatten()
                        .filter_map(|element| {
                            let paragraph = element.get("paragraph")?;
                            Some(document_paragraph(element, paragraph))
                        })
                        .collect::<Vec<_>>()
                })
                .collect::<Vec<_>>()
        })
        .collect()
}

fn table_cell_ranges(table: &Value, table_location: &DocumentLocation) -> Vec<Vec<DocumentRange>> {
    table
        .get("tableRows")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .map(|row| {
            row.get("tableCells")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .map(|cell| table_cell_range(cell, table_location))
                .collect::<Vec<_>>()
        })
        .collect()
}

fn table_cell_range(cell: &Value, table_location: &DocumentLocation) -> DocumentRange {
    let text = table_cell_text(cell);
    let mut start_index = None;
    let mut end_index = None;
    for element in cell
        .get("content")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|element| element.get("paragraph"))
        .filter_map(|paragraph| paragraph.get("elements").and_then(Value::as_array))
        .flatten()
        .filter(|element| element.get("textRun").is_some())
    {
        if start_index.is_none() {
            start_index = element.get("startIndex").and_then(Value::as_i64);
        }
        end_index = element.get("endIndex").and_then(Value::as_i64);
    }
    let start_index = start_index.unwrap_or(0);
    let mut end_index = end_index.unwrap_or(start_index);
    if end_index > start_index {
        end_index -= 1;
    }
    DocumentRange {
        start_index,
        end_index,
        location: DocumentLocation {
            index: Some(start_index),
            ..table_location.clone()
        },
        preview: text,
    }
}

fn text_matches(block: &DocumentTextBlock, needle: &str) -> Vec<DocumentRange> {
    block
        .text
        .match_indices(needle)
        .map(|(byte_offset, _)| {
            let start_index = block.start_index + utf16_len(&block.text[..byte_offset]);
            let end_index = start_index + utf16_len(needle);
            DocumentRange {
                start_index,
                end_index,
                location: DocumentLocation {
                    index: Some(start_index),
                    ..block.location.clone()
                },
                preview: block.preview.clone(),
            }
        })
        .collect()
}

fn utf16_len(text: &str) -> i64 {
    text.encode_utf16().count() as i64
}

fn preview(text: &str) -> String {
    let compact = text.split_whitespace().collect::<Vec<_>>().join(" ");
    const MAX_PREVIEW_CHARS: usize = 80;
    if compact.chars().count() <= MAX_PREVIEW_CHARS {
        compact
    } else {
        let mut truncated = compact
            .chars()
            .take(MAX_PREVIEW_CHARS - 3)
            .collect::<String>();
        truncated.push_str("...");
        truncated
    }
}

fn string_field(value: &Value, field: &str) -> Option<String> {
    value.get(field).and_then(Value::as_str).map(str::to_string)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::build_document_map;

    #[test]
    fn build_document_map_preserves_legacy_named_styles() {
        let document_map = build_document_map(&json!({
            "documentId": "legacy-document",
            "namedStyles": {
                "styles": [{
                    "namedStyleType": "TITLE",
                    "textStyle": { "fontSize": { "magnitude": 26, "unit": "PT" } }
                }]
            },
            "body": { "content": [] }
        }));

        assert_eq!(document_map.named_styles.len(), 1);
        assert_eq!(document_map.named_styles[0].tab_id, None);
        assert_eq!(
            document_map.named_styles[0].named_styles["styles"][0]["namedStyleType"],
            "TITLE"
        );
    }

    #[test]
    fn build_document_map_preserves_blank_paragraph_text_runs_without_adding_entries() {
        let document_map = build_document_map(&json!({
            "documentId": "blank-paragraph-document",
            "body": {
                "content": [
                    {
                        "startIndex": 1,
                        "endIndex": 2,
                        "paragraph": {
                            "paragraphStyle": {
                                "namedStyleType": "NORMAL_TEXT",
                                "spaceBelow": { "magnitude": 10, "unit": "PT" }
                            },
                            "elements": [{
                                "startIndex": 1,
                                "endIndex": 2,
                                "textRun": {
                                    "content": "\n",
                                    "textStyle": {
                                        "weightedFontFamily": { "fontFamily": "Bai Jamjuree" },
                                        "fontSize": { "magnitude": 14, "unit": "PT" }
                                    }
                                }
                            }]
                        }
                    },
                    {
                        "startIndex": 2,
                        "endIndex": 10,
                        "paragraph": {
                            "elements": [{
                                "startIndex": 2,
                                "endIndex": 10,
                                "textRun": { "content": "Visible\n" }
                            }]
                        }
                    }
                ]
            }
        }));

        assert_eq!(document_map.blank_paragraphs.len(), 1);
        assert_eq!(document_map.blank_paragraphs[0].start_index, Some(1));
        assert_eq!(document_map.blank_paragraphs[0].end_index, Some(2));
        assert_eq!(document_map.blank_paragraphs[0].content, "\n");
        assert_eq!(
            document_map.blank_paragraphs[0]
                .paragraph_style
                .as_ref()
                .unwrap()["spaceBelow"]["magnitude"],
            10
        );
        assert_eq!(document_map.blank_paragraphs[0].text_runs.len(), 1);
        assert_eq!(
            document_map.blank_paragraphs[0].text_runs[0]
                .text_style
                .as_ref()
                .unwrap()["weightedFontFamily"]["fontFamily"],
            "Bai Jamjuree"
        );
        assert_eq!(document_map.entries.len(), 1);
        assert_eq!(document_map.entries[0].entry, 1);
        assert_eq!(document_map.entries[0].preview, "Visible");
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ParagraphSpan {
    pub start_index: i64,
    pub end_index: i64,
    pub bulleted: bool,
}

pub(crate) fn paragraph_spans(document: &Value) -> Vec<ParagraphSpan> {
    let mut spans = Vec::new();
    let content = document_content(document).collect::<Vec<_>>();
    collect_paragraph_spans(&content, &mut spans);
    spans
}

fn collect_paragraph_spans(content: &[&Value], spans: &mut Vec<ParagraphSpan>) {
    for element in content {
        if let Some(paragraph) = element.get("paragraph") {
            let (Some(start_index), Some(end_index)) = (
                element.get("startIndex").and_then(Value::as_i64),
                element.get("endIndex").and_then(Value::as_i64),
            ) else {
                continue;
            };
            spans.push(ParagraphSpan {
                start_index,
                end_index,
                bulleted: paragraph.get("bullet").is_some(),
            });
        } else if let Some(table) = element.get("table") {
            let cells = table
                .get("tableRows")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .filter_map(|row| row.get("tableCells").and_then(Value::as_array))
                .flatten()
                .filter_map(|cell| cell.get("content").and_then(Value::as_array))
                .flatten()
                .collect::<Vec<_>>();
            collect_paragraph_spans(&cells, spans);
        }
    }
}
