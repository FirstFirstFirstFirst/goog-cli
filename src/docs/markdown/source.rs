use std::collections::HashMap;

use anyhow::{bail, Result};
use pulldown_cmark::{Event, Options, Parser, Tag, TagEnd};

use super::rich_text::{InlineObjectKind, Marks, RichText};
use super::syntax::{is_line_break_html, parse_tab_marker, SOFT_LINE_BREAK};
use super::warning::{MarkdownWarning, MarkdownWarnings};

const DEFAULT_IMAGE_ALT: &str = "image";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MarkdownSource {
    pub(super) tabs: Vec<SourceTab>,
    pub(super) footnotes: HashMap<String, Vec<RichText>>,
    pub warnings: MarkdownWarnings,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct SourceTab {
    pub(super) path: Option<Vec<String>>,
    pub(super) blocks: Vec<WriteBlock>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum WriteBlock {
    Paragraph {
        heading: Option<usize>,
        text: RichText,
    },
    Code(String),
    List {
        ordered: bool,
        items: Vec<ListItem>,
    },
    Table(Vec<Vec<Vec<RichText>>>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct ListItem {
    pub(super) level: usize,
    pub(super) text: RichText,
}

pub fn parse_markdown(markdown: &str) -> Result<MarkdownSource> {
    let options =
        Options::ENABLE_TABLES | Options::ENABLE_STRIKETHROUGH | Options::ENABLE_FOOTNOTES;
    let mut parser = SourceParser::default();
    for event in Parser::new_ext(markdown, options) {
        parser.event(event)?;
    }
    Ok(MarkdownSource {
        tabs: parser.tabs,
        footnotes: parser.footnotes,
        warnings: parser.warnings,
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum MarkKind {
    Bold,
    Italic,
    Strikethrough,
    Link(String),
}

struct ListBuilder {
    ordered: bool,
    items: Vec<ListItem>,
}

struct FootnoteBuilder {
    label: String,
    paragraphs: Vec<RichText>,
}

#[derive(Default)]
struct TableBuilder {
    rows: Vec<Vec<Vec<RichText>>>,
    cell: Vec<RichText>,
}

struct ImageBuilder {
    url: String,
    alt: String,
}

#[derive(Default)]
struct SourceParser {
    tabs: Vec<SourceTab>,
    footnotes: HashMap<String, Vec<RichText>>,
    warnings: MarkdownWarnings,
    text: RichText,
    marks: Vec<MarkKind>,
    lists: Vec<bool>,
    items: Vec<usize>,
    list: Option<ListBuilder>,
    footnote: Option<FootnoteBuilder>,
    table: Option<TableBuilder>,
    code: Option<String>,
    html: Option<String>,
    image: Option<ImageBuilder>,
}

impl SourceParser {
    fn event(&mut self, event: Event<'_>) -> Result<()> {
        match event {
            Event::Start(tag) => self.start(tag)?,
            Event::End(tag) => self.end(tag)?,
            Event::Text(text) => self.text(&text),
            Event::Code(code) => {
                let marks = Marks {
                    code: true,
                    ..self.current_marks()
                };
                self.text.push(&code, &marks);
            }
            Event::Html(html) => match &mut self.html {
                Some(block) => block.push_str(&html),
                None => self.inline_html(&html),
            },
            Event::InlineHtml(html) => self.inline_html(&html),
            Event::FootnoteReference(label) => self
                .text
                .push_object(InlineObjectKind::Footnote(label.to_string())),
            Event::SoftBreak => self.text(" "),
            Event::HardBreak => self.line_break(),
            Event::Rule => self.warnings.add(MarkdownWarning::HorizontalRule),
            Event::TaskListMarker(checked) => self.text(if checked { "[x] " } else { "[ ] " }),
            Event::InlineMath(math) | Event::DisplayMath(math) => self.text(&math),
        }
        Ok(())
    }

    fn start(&mut self, tag: Tag<'_>) -> Result<()> {
        match tag {
            Tag::Paragraph => {
                if self.in_item() && !self.text.is_blank() {
                    self.line_break();
                }
            }
            Tag::Heading { .. } => {
                if self.in_item() || self.footnote.is_some() {
                    self.warnings.add(MarkdownWarning::NestedBlock);
                }
                if self.in_item() && !self.text.is_blank() {
                    self.line_break();
                }
            }
            Tag::BlockQuote(_) => self.warnings.add(MarkdownWarning::BlockQuote),
            Tag::CodeBlock(_) => self.code = Some(String::new()),
            Tag::HtmlBlock => self.html = Some(String::new()),
            Tag::List(start) => self.start_list(start),
            Tag::Item => self.items.push(self.lists.len().saturating_sub(1)),
            Tag::FootnoteDefinition(label) => {
                self.footnote = Some(FootnoteBuilder {
                    label: label.to_string(),
                    paragraphs: Vec::new(),
                });
            }
            Tag::Table(_) => self.table = Some(TableBuilder::default()),
            Tag::TableHead | Tag::TableRow => {
                if let Some(table) = &mut self.table {
                    table.rows.push(Vec::new());
                }
            }
            Tag::TableCell => self.text = RichText::default(),
            Tag::Emphasis => self.marks.push(MarkKind::Italic),
            Tag::Strong => self.marks.push(MarkKind::Bold),
            Tag::Strikethrough => self.marks.push(MarkKind::Strikethrough),
            Tag::Link { dest_url, .. } => self.marks.push(MarkKind::Link(dest_url.to_string())),
            Tag::Image { dest_url, .. } => {
                if !is_web_url(&dest_url) {
                    let dest_url = dest_url.as_ref();
                    bail!(
                        "image {dest_url:?} is not an http or https URL; Google Docs inserts images only from public web URLs (use docs image insert --file for a local image)"
                    );
                }
                self.image = Some(ImageBuilder {
                    url: dest_url.to_string(),
                    alt: String::new(),
                });
            }
            Tag::Superscript
            | Tag::Subscript
            | Tag::DefinitionList
            | Tag::DefinitionListTitle
            | Tag::DefinitionListDefinition
            | Tag::MetadataBlock(_) => {}
        }
        Ok(())
    }

    fn end(&mut self, tag: TagEnd) -> Result<()> {
        match tag {
            TagEnd::Paragraph => self.finish_paragraph(None),
            TagEnd::Heading(level) => self.finish_paragraph(Some(level as usize)),
            TagEnd::CodeBlock => self.finish_code(),
            TagEnd::HtmlBlock => self.finish_html()?,
            TagEnd::List(_) => self.finish_list(),
            TagEnd::Item => {
                self.flush_item();
                self.items.pop();
            }
            TagEnd::FootnoteDefinition => {
                if let Some(footnote) = self.footnote.take() {
                    self.footnotes.insert(footnote.label, footnote.paragraphs);
                }
            }
            TagEnd::TableCell => {
                let paragraph = std::mem::take(&mut self.text);
                if let Some(table) = &mut self.table {
                    table.cell.push(paragraph);
                    let cell = std::mem::take(&mut table.cell);
                    if let Some(row) = table.rows.last_mut() {
                        row.push(cell);
                    }
                }
            }
            TagEnd::Table => {
                if let Some(table) = self.table.take() {
                    self.push_block(WriteBlock::Table(table.rows));
                }
            }
            TagEnd::Emphasis | TagEnd::Strong | TagEnd::Strikethrough | TagEnd::Link => {
                self.marks.pop();
            }
            TagEnd::Image => {
                if let Some(image) = self.image.take() {
                    let alt = image.alt.trim();
                    if !alt.is_empty() && alt != DEFAULT_IMAGE_ALT {
                        self.warnings.add(MarkdownWarning::ImageAltText);
                    }
                    self.text.push_object(InlineObjectKind::Image(image.url));
                }
            }
            TagEnd::BlockQuote(_)
            | TagEnd::TableHead
            | TagEnd::TableRow
            | TagEnd::Superscript
            | TagEnd::Subscript
            | TagEnd::DefinitionList
            | TagEnd::DefinitionListTitle
            | TagEnd::DefinitionListDefinition
            | TagEnd::MetadataBlock(_) => {}
        }
        Ok(())
    }

    fn text(&mut self, text: &str) {
        if let Some(code) = &mut self.code {
            code.push_str(text);
        } else if let Some(image) = &mut self.image {
            image.alt.push_str(text);
        } else {
            let marks = self.current_marks();
            self.text.push(text, &marks);
        }
    }

    fn line_break(&mut self) {
        let marks = self.current_marks();
        self.text.push(&SOFT_LINE_BREAK.to_string(), &marks);
    }

    fn inline_html(&mut self, html: &str) {
        if !is_line_break_html(html) {
            self.warnings.add(MarkdownWarning::RawHtml);
            self.text(html);
            return;
        }
        match &mut self.table {
            Some(table) => table.cell.push(std::mem::take(&mut self.text)),
            None => self.line_break(),
        }
    }

    fn current_marks(&self) -> Marks {
        let mut marks = Marks::default();
        for mark in &self.marks {
            match mark {
                MarkKind::Bold => marks.bold = true,
                MarkKind::Italic => marks.italic = true,
                MarkKind::Strikethrough => marks.strikethrough = true,
                MarkKind::Link(url) => marks.link = Some(url.clone()),
            }
        }
        marks
    }

    fn in_item(&self) -> bool {
        !self.items.is_empty()
    }

    fn finish_paragraph(&mut self, heading: Option<usize>) {
        if self.in_item() {
            return;
        }
        let text = std::mem::take(&mut self.text);
        if let Some(footnote) = &mut self.footnote {
            footnote.paragraphs.push(text);
            return;
        }
        if !text.is_blank() {
            self.push_block(WriteBlock::Paragraph { heading, text });
        }
    }

    fn finish_code(&mut self) {
        let Some(code) = self.code.take() else {
            return;
        };
        let code = code.strip_suffix('\n').unwrap_or(&code).to_string();
        if self.in_item() || self.footnote.is_some() {
            self.warnings.add(MarkdownWarning::NestedBlock);
            if !self.text.is_blank() {
                self.line_break();
            }
            self.text.push(
                &code.replace('\n', &SOFT_LINE_BREAK.to_string()),
                &Marks::code(),
            );
            let in_item = self.in_item();
            if let Some(footnote) = &mut self.footnote {
                if !in_item {
                    footnote.paragraphs.push(std::mem::take(&mut self.text));
                }
            }
            return;
        }
        if !code.trim().is_empty() {
            self.push_block(WriteBlock::Code(code));
        }
    }

    fn finish_html(&mut self) -> Result<()> {
        let Some(html) = self.html.take() else {
            return Ok(());
        };
        if let Some(path) = parse_tab_marker(&html) {
            if self.in_item() || self.footnote.is_some() {
                bail!("a Tab Marker must stand on its own line outside lists and footnotes");
            }
            return self.start_tab(path);
        }
        self.warnings.add(MarkdownWarning::RawHtml);
        let text = RichText::plain(html.trim_end());
        if self.in_item() {
            self.text.append(&text);
        } else if let Some(footnote) = &mut self.footnote {
            footnote.paragraphs.push(text);
        } else if !text.is_blank() {
            self.push_block(WriteBlock::Paragraph {
                heading: None,
                text,
            });
        }
        Ok(())
    }

    fn start_list(&mut self, start: Option<u64>) {
        if self.in_item() {
            self.flush_item();
        }
        if self.footnote.is_some() {
            self.warnings.add(MarkdownWarning::NestedBlock);
        } else if self.lists.is_empty() {
            if start.is_some_and(|number| number != 1) {
                self.warnings.add(MarkdownWarning::ListStartNumber);
            }
            self.list = Some(ListBuilder {
                ordered: start.is_some(),
                items: Vec::new(),
            });
        }
        self.lists.push(start.is_some());
    }

    fn finish_list(&mut self) {
        self.lists.pop();
        if !self.lists.is_empty() {
            return;
        }
        if let Some(list) = self.list.take() {
            if !list.items.is_empty() {
                self.push_block(WriteBlock::List {
                    ordered: list.ordered,
                    items: list.items,
                });
            }
        }
    }

    fn flush_item(&mut self) {
        let text = std::mem::take(&mut self.text);
        if text.is_blank() {
            return;
        }
        if let Some(footnote) = &mut self.footnote {
            footnote.paragraphs.push(text);
            return;
        }
        let Some(&level) = self.items.last() else {
            return;
        };
        let item_ordered = self.lists.get(level).copied().unwrap_or_default();
        let Some(list) = &mut self.list else {
            return;
        };
        if item_ordered != list.ordered {
            self.warnings.add(MarkdownWarning::MixedListKinds);
        }
        list.items.push(ListItem { level, text });
    }

    fn push_block(&mut self, block: WriteBlock) {
        if self.tabs.is_empty() {
            self.tabs.push(SourceTab {
                path: None,
                blocks: Vec::new(),
            });
        }
        if let Some(tab) = self.tabs.last_mut() {
            tab.blocks.push(block);
        }
    }

    fn start_tab(&mut self, path: Vec<String>) -> Result<()> {
        if self.tabs.iter().any(|tab| tab.path.is_none()) {
            bail!("Markdown has content before its first Tab Marker; start the file with a Tab Marker or remove them all");
        }
        match path.as_slice() {
            [] => bail!("a Tab Marker must name at least one tab title"),
            [_] => {}
            [parent @ .., _] => {
                if self.tabs.is_empty() {
                    bail!("the first Tab Marker must name a top-level tab, not {path:?}");
                }
                let known = self
                    .tabs
                    .iter()
                    .any(|tab| tab.path.as_deref() == Some(parent));
                if !known {
                    bail!(
                        "Tab Marker {path:?} names a parent tab that no earlier Tab Marker created"
                    );
                }
            }
        }
        self.tabs.push(SourceTab {
            path: Some(path),
            blocks: Vec::new(),
        });
        Ok(())
    }
}

fn is_web_url(url: &str) -> bool {
    let lower = url.trim().to_ascii_lowercase();
    lower.starts_with("https://") || lower.starts_with("http://")
}
