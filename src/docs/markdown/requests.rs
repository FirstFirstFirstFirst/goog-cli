use serde_json::{json, Value};

use crate::docs::change::add_tab_id_to_requests;

use super::rich_text::{InlineObjectKind, Marks, RichText};
use super::source::{MarkdownSource, WriteBlock};
use super::syntax::{
    heading_named_style, BULLET_LIST_PRESET, CODE_FONT_FAMILY, NUMBERED_LIST_PRESET,
    SOFT_LINE_BREAK,
};

const RESET_TEXT_STYLE_FIELDS: &str =
    "bold,italic,underline,strikethrough,baselineOffset,link,weightedFontFamily";
const NORMAL_TEXT_NAMED_STYLE: &str = "NORMAL_TEXT";
const FOOTNOTE_CONTENT_INDEX: i64 = 1;
const TABLE_FIRST_CELL_OFFSET: i64 = 4;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WriteTarget {
    pub index: i64,
    pub trailing_newline: bool,
    pub clear_bullets: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MarkdownWrite {
    pub requests: Vec<Value>,
    pub footnotes: Vec<FootnoteFill>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FootnoteFill {
    pub request_index: usize,
    tab_id: Option<String>,
    content: RichText,
}

impl FootnoteFill {
    pub fn preview_text(&self) -> String {
        plain_text(&self.content)
    }

    pub fn requests(&self, footnote_id: &str) -> Vec<Value> {
        let mut emitter = Emitter::new(None, Some(footnote_id));
        emitter.inline(FOOTNOTE_CONTENT_INDEX, &self.content);
        let mut requests = emitter.write.requests;
        if let Some(tab_id) = &self.tab_id {
            add_tab_id_to_requests(&mut requests, tab_id);
        }
        requests
    }
}

impl MarkdownWrite {
    pub fn new(requests: Vec<Value>) -> Self {
        Self {
            requests,
            footnotes: Vec::new(),
        }
    }

    pub fn append(&mut self, other: MarkdownWrite) {
        let offset = self.requests.len();
        self.requests.extend(other.requests);
        self.footnotes
            .extend(other.footnotes.into_iter().map(|fill| FootnoteFill {
                request_index: fill.request_index + offset,
                ..fill
            }));
    }

    pub fn scope_to_tab(&mut self, tab_id: &str) {
        add_tab_id_to_requests(&mut self.requests, tab_id);
        for fill in &mut self.footnotes {
            fill.tab_id = Some(tab_id.to_string());
        }
    }
}

impl MarkdownSource {
    pub fn has_tab_markers(&self) -> bool {
        self.tabs.iter().any(|tab| tab.path.is_some())
    }

    pub fn tab_paths(&self) -> Vec<Vec<String>> {
        self.tabs
            .iter()
            .filter_map(|tab| tab.path.clone())
            .collect()
    }

    pub fn tab_count(&self) -> usize {
        self.tabs.len()
    }

    pub fn is_empty(&self) -> bool {
        self.tabs.iter().all(|tab| tab.blocks.is_empty())
    }

    pub fn write_requests(&self, tab: usize, target: WriteTarget) -> MarkdownWrite {
        let blocks = self
            .tabs
            .get(tab)
            .map(|tab| tab.blocks.as_slice())
            .unwrap_or_default();
        let mut emitter = Emitter::new(Some(self), None);
        if let Some(text) = inline_paragraph(blocks) {
            emitter.inline(target.index, text);
            return emitter.write;
        }
        let mut bulleted_at_cursor = target.clear_bullets;
        for (position, block) in blocks.iter().enumerate().rev() {
            let next = blocks.get(position + 1);
            let newline = match next {
                Some(WriteBlock::Table(_)) => false,
                Some(_) => true,
                None => target.trailing_newline,
            };
            let placement = BlockPlacement {
                at: target.index,
                newline,
                clear_bullets: bulleted_at_cursor,
                first_of_several: position == 0 && next.is_some(),
            };
            emitter.block(block, placement);
            bulleted_at_cursor = matches!(block, WriteBlock::List { .. });
        }
        emitter.write
    }

    pub fn is_inline(&self) -> bool {
        self.tabs.len() == 1 && inline_paragraph(&self.tabs[0].blocks).is_some()
    }

    pub fn summary(&self) -> String {
        let mut counts = BlockCounts::default();
        for block in self.tabs.iter().flat_map(|tab| &tab.blocks) {
            counts.add(block);
        }
        counts.describe()
    }

    pub fn preview_text(&self) -> String {
        self.tabs
            .iter()
            .flat_map(|tab| &tab.blocks)
            .map(block_plain_text)
            .collect::<Vec<_>>()
            .join("\n")
    }
}

fn inline_paragraph(blocks: &[WriteBlock]) -> Option<&RichText> {
    match blocks {
        [WriteBlock::Paragraph {
            heading: None,
            text,
        }] => Some(text),
        _ => None,
    }
}

struct BlockPlacement {
    at: i64,
    newline: bool,
    clear_bullets: bool,
    first_of_several: bool,
}

struct ParagraphFormat {
    named_style: &'static str,
    clear_bullets: bool,
    preset: Option<&'static str>,
}

struct Emitter<'a> {
    source: Option<&'a MarkdownSource>,
    segment_id: Option<&'a str>,
    write: MarkdownWrite,
}

impl<'a> Emitter<'a> {
    fn new(source: Option<&'a MarkdownSource>, segment_id: Option<&'a str>) -> Self {
        Self {
            source,
            segment_id,
            write: MarkdownWrite::default(),
        }
    }

    fn block(&mut self, block: &WriteBlock, placement: BlockPlacement) {
        let BlockPlacement {
            at,
            newline,
            clear_bullets,
            first_of_several,
        } = placement;
        match block {
            WriteBlock::Paragraph { heading, text } => {
                let named_style = heading
                    .and_then(heading_named_style)
                    .unwrap_or(NORMAL_TEXT_NAMED_STYLE);
                self.paragraphs(
                    at,
                    text,
                    newline,
                    ParagraphFormat {
                        named_style,
                        clear_bullets,
                        preset: None,
                    },
                );
            }
            WriteBlock::Code(code) => {
                let mut text = RichText::default();
                text.push(
                    &code.replace('\n', &SOFT_LINE_BREAK.to_string()),
                    &Marks::code(),
                );
                self.paragraphs(
                    at,
                    &text,
                    newline,
                    ParagraphFormat {
                        named_style: NORMAL_TEXT_NAMED_STYLE,
                        clear_bullets,
                        preset: None,
                    },
                );
            }
            WriteBlock::List { ordered, items } => {
                let mut text = RichText::default();
                for (position, item) in items.iter().enumerate() {
                    if position > 0 {
                        text.push("\n", &Marks::default());
                    }
                    text.push(&"\t".repeat(item.level), &Marks::default());
                    text.append(&item.text);
                }
                let preset = if *ordered {
                    NUMBERED_LIST_PRESET
                } else {
                    BULLET_LIST_PRESET
                };
                self.paragraphs(
                    at,
                    &text,
                    newline,
                    ParagraphFormat {
                        named_style: NORMAL_TEXT_NAMED_STYLE,
                        clear_bullets,
                        preset: Some(preset),
                    },
                );
            }
            WriteBlock::Table(rows) => {
                self.table(at, rows);
                if first_of_several {
                    self.paragraph_style(at, at + 1, NORMAL_TEXT_NAMED_STYLE);
                }
                if clear_bullets {
                    self.push(json!({
                        "deleteParagraphBullets": { "range": self.range(at, at + 1) }
                    }));
                }
            }
        }
    }

    fn paragraphs(&mut self, at: i64, text: &RichText, newline: bool, format: ParagraphFormat) {
        let suffix = if newline { "\n" } else { "" };
        self.insert_text(at, text, suffix);
        let length = text.len() as i64;
        self.paragraph_style(at, at + length + 1, format.named_style);
        if format.clear_bullets {
            self.push(json!({
                "deleteParagraphBullets": { "range": self.range(at, at + length + 1) }
            }));
        }
        self.text_style(at, text);
        self.objects(at, text);
        if let Some(preset) = format.preset {
            let end = at + length + text.objects.len() as i64 + 1;
            self.push(json!({
                "createParagraphBullets": {
                    "range": self.range(at, end),
                    "bulletPreset": preset
                }
            }));
        }
    }

    fn table(&mut self, at: i64, rows: &[Vec<Vec<RichText>>]) {
        let columns = rows.iter().map(Vec::len).max().unwrap_or_default();
        if rows.is_empty() || columns == 0 {
            return;
        }
        self.push(json!({
            "insertTable": {
                "location": self.location(at),
                "rows": rows.len(),
                "columns": columns
            }
        }));
        let row_length = 2 * columns as i64 + 1;
        for (row_index, row) in rows.iter().enumerate().rev() {
            for column_index in (0..columns).rev() {
                let Some(cell) = row.get(column_index) else {
                    continue;
                };
                let text = RichText::joined(cell, "\n");
                if text.is_blank() {
                    continue;
                }
                let cell_index = at
                    + TABLE_FIRST_CELL_OFFSET
                    + row_index as i64 * row_length
                    + 2 * column_index as i64;
                self.insert_text(cell_index, &text, "");
                self.paragraph_style(
                    cell_index,
                    cell_index + text.len() as i64 + 1,
                    NORMAL_TEXT_NAMED_STYLE,
                );
                self.text_style(cell_index, &text);
                self.objects(cell_index, &text);
            }
        }
    }

    fn inline(&mut self, at: i64, text: &RichText) {
        self.insert_text(at, text, "");
        self.text_style(at, text);
        self.objects(at, text);
    }

    fn insert_text(&mut self, at: i64, text: &RichText, suffix: &str) {
        let inserted = format!("{}{suffix}", text.text);
        if inserted.is_empty() {
            return;
        }
        self.push(json!({
            "insertText": { "location": self.location(at), "text": inserted }
        }));
    }

    fn paragraph_style(&mut self, start: i64, end: i64, named_style: &str) {
        self.push(json!({
            "updateParagraphStyle": {
                "range": self.range(start, end),
                "paragraphStyle": { "namedStyleType": named_style },
                "fields": "namedStyleType"
            }
        }));
    }

    fn text_style(&mut self, at: i64, text: &RichText) {
        let length = text.len() as i64;
        if length == 0 {
            return;
        }
        self.push(json!({
            "updateTextStyle": {
                "range": self.range(at, at + length),
                "textStyle": {},
                "fields": RESET_TEXT_STYLE_FIELDS
            }
        }));
        for run in &text.runs {
            let (style, fields) = marks_text_style(&run.marks);
            self.push(json!({
                "updateTextStyle": {
                    "range": self.range(at + run.start as i64, at + run.end as i64),
                    "textStyle": style,
                    "fields": fields.join(",")
                }
            }));
        }
    }

    fn objects(&mut self, at: i64, text: &RichText) {
        for object in text.objects.iter().rev() {
            let location = self.location(at + object.offset as i64);
            match &object.kind {
                InlineObjectKind::Image(uri) => self.push(json!({
                    "insertInlineImage": { "location": location, "uri": uri }
                })),
                InlineObjectKind::Footnote(label) => {
                    let Some(source) = self.source else {
                        continue;
                    };
                    let paragraphs = source
                        .footnotes
                        .get(label)
                        .map(|paragraphs| {
                            paragraphs
                                .iter()
                                .filter(|paragraph| !paragraph.is_blank())
                                .cloned()
                                .collect::<Vec<_>>()
                        })
                        .unwrap_or_default();
                    self.push(json!({ "createFootnote": { "location": location } }));
                    self.write.footnotes.push(FootnoteFill {
                        request_index: self.write.requests.len() - 1,
                        tab_id: None,
                        content: RichText::joined(&paragraphs, "\n"),
                    });
                }
            }
        }
    }

    fn push(&mut self, request: Value) {
        self.write.requests.push(request);
    }

    fn location(&self, index: i64) -> Value {
        let mut location = json!({ "index": index });
        if let Some(segment_id) = self.segment_id {
            location["segmentId"] = json!(segment_id);
        }
        location
    }

    fn range(&self, start: i64, end: i64) -> Value {
        let mut range = json!({ "startIndex": start, "endIndex": end });
        if let Some(segment_id) = self.segment_id {
            range["segmentId"] = json!(segment_id);
        }
        range
    }
}

fn marks_text_style(marks: &Marks) -> (Value, Vec<&'static str>) {
    let mut style = serde_json::Map::new();
    let mut fields = Vec::new();
    for (enabled, field) in [
        (marks.bold, "bold"),
        (marks.italic, "italic"),
        (marks.strikethrough, "strikethrough"),
    ] {
        if enabled {
            style.insert(field.into(), Value::Bool(true));
            fields.push(field);
        }
    }
    if marks.code {
        style.insert(
            "weightedFontFamily".into(),
            json!({ "fontFamily": CODE_FONT_FAMILY }),
        );
        fields.push("weightedFontFamily");
    }
    if let Some(url) = &marks.link {
        style.insert("link".into(), json!({ "url": url }));
        fields.push("link");
    }
    (Value::Object(style), fields)
}

fn plain_text(text: &RichText) -> String {
    text.text.replace(SOFT_LINE_BREAK, " ")
}

fn block_plain_text(block: &WriteBlock) -> String {
    match block {
        WriteBlock::Paragraph { text, .. } => plain_text(text),
        WriteBlock::Code(code) => code.clone(),
        WriteBlock::List { items, .. } => items
            .iter()
            .map(|item| plain_text(&item.text))
            .collect::<Vec<_>>()
            .join("\n"),
        WriteBlock::Table(rows) => rows
            .iter()
            .map(|row| {
                row.iter()
                    .map(|cell| plain_text(&RichText::joined(cell, " ")))
                    .collect::<Vec<_>>()
                    .join(" | ")
            })
            .collect::<Vec<_>>()
            .join("\n"),
    }
}

#[derive(Default)]
struct BlockCounts {
    headings: usize,
    paragraphs: usize,
    lists: usize,
    code_blocks: usize,
    tables: usize,
    images: usize,
    footnotes: usize,
}

impl BlockCounts {
    fn add(&mut self, block: &WriteBlock) {
        let texts: Vec<&RichText> = match block {
            WriteBlock::Paragraph { heading, text } => {
                match heading {
                    Some(_) => self.headings += 1,
                    None => self.paragraphs += 1,
                }
                vec![text]
            }
            WriteBlock::Code(_) => {
                self.code_blocks += 1;
                Vec::new()
            }
            WriteBlock::List { items, .. } => {
                self.lists += 1;
                items.iter().map(|item| &item.text).collect()
            }
            WriteBlock::Table(rows) => {
                self.tables += 1;
                rows.iter().flatten().flatten().collect()
            }
        };
        for object in texts.into_iter().flat_map(|text| &text.objects) {
            match object.kind {
                InlineObjectKind::Image(_) => self.images += 1,
                InlineObjectKind::Footnote(_) => self.footnotes += 1,
            }
        }
    }

    fn describe(&self) -> String {
        let parts = [
            (self.headings, "heading", "headings"),
            (self.paragraphs, "paragraph", "paragraphs"),
            (self.lists, "list", "lists"),
            (self.code_blocks, "code block", "code blocks"),
            (self.tables, "table", "tables"),
            (self.images, "image", "images"),
            (self.footnotes, "footnote", "footnotes"),
        ]
        .into_iter()
        .filter(|(count, _, _)| *count > 0)
        .map(|(count, singular, plural)| {
            format!("{count} {}", if count == 1 { singular } else { plural })
        })
        .collect::<Vec<_>>();
        if parts.is_empty() {
            "no content".to_string()
        } else {
            parts.join(", ")
        }
    }
}
