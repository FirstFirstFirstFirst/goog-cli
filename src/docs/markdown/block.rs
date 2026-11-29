use serde_json::Value;

use super::inline::InlineContext;
use super::render::TabRenderer;
use super::syntax::{
    code_block, escape_table_cell, heading_level, is_code_font, is_ordered_glyph_type,
    BULLET_MARKER, SOFT_LINE_BREAK, SUBTITLE_NAMED_STYLE, TABLE_CELL_BREAK, TITLE_NAMED_STYLE,
};
use super::warning::MarkdownWarning;

const FOOTNOTE_CONTINUATION_INDENT: &str = "    ";

pub(super) enum Block {
    Text(String),
    ListItem { list_id: String, text: String },
    Code(String),
}

pub(super) fn assemble(blocks: Vec<Block>) -> String {
    let mut merged: Vec<Block> = Vec::with_capacity(blocks.len());
    for block in blocks {
        if let (Some(Block::Code(previous)), Block::Code(line)) = (merged.last_mut(), &block) {
            previous.push('\n');
            previous.push_str(line);
            continue;
        }
        merged.push(block);
    }

    let mut out = String::new();
    let mut previous_list_id: Option<String> = None;
    for block in merged {
        let list_id = match &block {
            Block::ListItem { list_id, .. } => Some(list_id.clone()),
            _ => None,
        };
        if !out.is_empty() {
            let same_list = list_id.is_some() && list_id == previous_list_id;
            out.push_str(if same_list { "\n" } else { "\n\n" });
        }
        match block {
            Block::Text(text) | Block::ListItem { text, .. } => out.push_str(&text),
            Block::Code(code) => out.push_str(&code_block(&code)),
        }
        previous_list_id = list_id;
    }
    out
}

impl TabRenderer<'_> {
    pub(super) fn render_body(&mut self, content: &[Value]) -> Vec<Block> {
        let mut blocks = Vec::new();
        for element in content {
            if let Some(paragraph) = element.get("paragraph") {
                if paragraph.get("bullet").is_none() {
                    self.list_indents.clear();
                }
                blocks.extend(self.render_paragraph(paragraph));
            } else if let Some(table) = element.get("table") {
                self.list_indents.clear();
                if let Some(table) = self.render_table(table) {
                    blocks.push(Block::Text(table));
                }
            } else if element.get("tableOfContents").is_some() {
                self.state.warnings.add(MarkdownWarning::TableOfContents);
            }
        }
        blocks
    }

    pub(super) fn render_footnote_definitions(&mut self) -> Vec<Block> {
        let mut blocks = Vec::new();
        for footnote_id in std::mem::take(&mut self.tab_footnotes) {
            let number = self.state.footnote_numbers[&footnote_id];
            let content = self
                .object("footnotes", &footnote_id)
                .and_then(|footnote| footnote.get("content"))
                .and_then(Value::as_array)
                .map(Vec::as_slice)
                .unwrap_or_default();
            let paragraphs = content
                .iter()
                .filter_map(|element| element.get("paragraph"))
                .map(|paragraph| self.render_inline(elements(paragraph), InlineContext::Block))
                .filter(|text| !text.is_empty())
                .collect::<Vec<_>>();
            let body = indent_continuation(&paragraphs.join("\n\n"), FOOTNOTE_CONTINUATION_INDENT);
            blocks.push(Block::Text(format!("[^{number}]: {body}")));
        }
        blocks
    }

    fn render_paragraph(&mut self, paragraph: &Value) -> Vec<Block> {
        let mut blocks = Vec::new();
        let elements = elements(paragraph);
        if let Some(bullet) = paragraph.get("bullet") {
            blocks.extend(self.render_list_item(bullet, elements));
        } else if is_code_paragraph(elements) {
            blocks.push(Block::Code(raw_paragraph_text(elements)));
        } else {
            let has_rule = elements
                .iter()
                .any(|element| element.get("horizontalRule").is_some());
            let named_style = paragraph
                .get("paragraphStyle")
                .and_then(|style| style.get("namedStyleType"))
                .and_then(Value::as_str)
                .unwrap_or_default();
            let level = match named_style {
                TITLE_NAMED_STYLE => {
                    self.state.warnings.add(MarkdownWarning::TitleStyle);
                    Some(1)
                }
                SUBTITLE_NAMED_STYLE => {
                    self.state.warnings.add(MarkdownWarning::SubtitleStyle);
                    None
                }
                other => heading_level(other),
            };
            let context = match level {
                Some(_) => InlineContext::Heading,
                None => InlineContext::Block,
            };
            let text = self.render_inline(elements, context);
            if has_rule {
                blocks.push(Block::Text("---".to_string()));
            }
            if !text.is_empty() {
                blocks.push(Block::Text(match level {
                    Some(level) => format!("{} {text}", "#".repeat(level)),
                    None => text,
                }));
            }
        }
        for object_id in string_array(paragraph, "positionedObjectIds") {
            if let Some(image) =
                self.image_markdown("positionedObjects", "positionedObjectProperties", object_id)
            {
                blocks.push(Block::Text(image));
            }
        }
        blocks
    }

    fn render_list_item(&mut self, bullet: &Value, elements: &[Value]) -> Option<Block> {
        let text = self.render_inline(elements, InlineContext::Block);
        if text.is_empty() {
            return None;
        }
        let list_id = bullet
            .get("listId")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let level = bullet
            .get("nestingLevel")
            .and_then(Value::as_u64)
            .unwrap_or_default() as usize;
        let level_properties = self
            .object("lists", list_id)
            .and_then(|list| list.get("listProperties"))
            .and_then(|properties| properties.get("nestingLevels"))
            .and_then(|levels| levels.get(level));
        let ordered = level_properties
            .and_then(|properties| properties.get("glyphType"))
            .and_then(Value::as_str)
            .is_some_and(is_ordered_glyph_type);
        let marker = if ordered {
            let start = level_properties
                .and_then(|properties| properties.get("startNumber"))
                .and_then(Value::as_u64)
                .unwrap_or(1);
            self.list_counters
                .retain(|(id, counter_level), _| id != list_id || *counter_level <= level);
            let counter = self
                .list_counters
                .entry((list_id.to_string(), level))
                .or_insert(start);
            let number = *counter;
            *counter += 1;
            format!("{number}.")
        } else {
            BULLET_MARKER.to_string()
        };
        let indent = match level {
            0 => 0,
            _ => self
                .list_indents
                .get(level - 1)
                .or(self.list_indents.last())
                .copied()
                .unwrap_or_default(),
        };
        let content_column = indent + marker.len() + 1;
        self.list_indents.truncate(level);
        self.list_indents.push(content_column);
        let continuation = " ".repeat(content_column);
        Some(Block::ListItem {
            list_id: list_id.to_string(),
            text: format!(
                "{}{marker} {}",
                " ".repeat(indent),
                indent_continuation(&text, &continuation)
            ),
        })
    }

    fn render_table(&mut self, table: &Value) -> Option<String> {
        let rows = table
            .get("tableRows")
            .and_then(Value::as_array)?
            .iter()
            .map(|row| {
                row.get("tableCells")
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
                    .map(|cell| self.render_table_cell(cell))
                    .collect::<Vec<_>>()
            })
            .collect::<Vec<_>>();
        let columns = rows.iter().map(Vec::len).max().filter(|count| *count > 0)?;
        let format_row = |cells: &[String]| {
            let padded = (0..columns)
                .map(|column| cells.get(column).map(String::as_str).unwrap_or_default())
                .collect::<Vec<_>>();
            format!("| {} |", padded.join(" | "))
        };
        let mut lines = vec![
            format_row(&rows[0]),
            format!("|{}", " --- |".repeat(columns)),
        ];
        lines.extend(rows[1..].iter().map(|row| format_row(row)));
        Some(lines.join("\n"))
    }

    fn render_table_cell(&mut self, cell: &Value) -> String {
        let style = cell.get("tableCellStyle");
        let spans_more = ["rowSpan", "columnSpan"].iter().any(|field| {
            style
                .and_then(|style| style.get(*field))
                .and_then(Value::as_u64)
                .is_some_and(|span| span > 1)
        });
        if spans_more {
            self.state.warnings.add(MarkdownWarning::MergedTableCell);
        }
        let content = cell
            .get("content")
            .and_then(Value::as_array)
            .map(Vec::as_slice)
            .unwrap_or_default();
        escape_table_cell(&self.table_cell_lines(content).join(TABLE_CELL_BREAK))
    }

    fn table_cell_lines(&mut self, content: &[Value]) -> Vec<String> {
        let mut lines = Vec::new();
        for element in content {
            if let Some(paragraph) = element.get("paragraph") {
                let text = self.render_inline(elements(paragraph), InlineContext::TableCell);
                if text.is_empty() {
                    continue;
                }
                if paragraph.get("bullet").is_some() || is_heading_paragraph(paragraph) {
                    self.state.warnings.add(MarkdownWarning::TableCellBlock);
                }
                lines.push(text);
            } else if let Some(table) = element.get("table") {
                self.state.warnings.add(MarkdownWarning::TableCellBlock);
                let nested = table
                    .get("tableRows")
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
                    .flat_map(|row| {
                        row.get("tableCells")
                            .and_then(Value::as_array)
                            .into_iter()
                            .flatten()
                    })
                    .filter_map(|cell| cell.get("content").and_then(Value::as_array))
                    .flatten()
                    .cloned()
                    .collect::<Vec<_>>();
                lines.extend(self.table_cell_lines(&nested));
            }
        }
        lines
    }
}

fn elements(paragraph: &Value) -> &[Value] {
    paragraph
        .get("elements")
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .unwrap_or_default()
}

fn string_array<'a>(value: &'a Value, field: &str) -> impl Iterator<Item = &'a str> {
    value
        .get(field)
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
}

fn is_heading_paragraph(paragraph: &Value) -> bool {
    paragraph
        .get("paragraphStyle")
        .and_then(|style| style.get("namedStyleType"))
        .and_then(Value::as_str)
        .is_some_and(|style| {
            heading_level(style).is_some()
                || style == TITLE_NAMED_STYLE
                || style == SUBTITLE_NAMED_STYLE
        })
}

fn is_code_paragraph(elements: &[Value]) -> bool {
    let mut has_code = false;
    for element in elements {
        let Some(run) = element.get("textRun") else {
            return false;
        };
        let content = run
            .get("content")
            .and_then(Value::as_str)
            .unwrap_or_default();
        if content.trim().is_empty() {
            continue;
        }
        let code = run
            .get("textStyle")
            .and_then(|style| style.get("weightedFontFamily"))
            .and_then(|font| font.get("fontFamily"))
            .and_then(Value::as_str)
            .is_some_and(is_code_font);
        if !code {
            return false;
        }
        has_code = true;
    }
    has_code
}

fn raw_paragraph_text(elements: &[Value]) -> String {
    let text = elements
        .iter()
        .filter_map(|element| element.get("textRun"))
        .filter_map(|run| run.get("content").and_then(Value::as_str))
        .collect::<String>();
    text.strip_suffix('\n')
        .unwrap_or(&text)
        .replace(SOFT_LINE_BREAK, "\n")
}

fn indent_continuation(text: &str, indent: &str) -> String {
    text.split('\n')
        .enumerate()
        .map(|(position, line)| {
            if position == 0 || line.is_empty() {
                line.to_string()
            } else {
                format!("{indent}{line}")
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}
