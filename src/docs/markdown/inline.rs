use serde_json::Value;

use super::render::TabRenderer;
use super::syntax::{
    code_span, escape_text, is_code_font, link_destination, protect_line_start, HARD_BREAK,
    SOFT_LINE_BREAK, TABLE_CELL_BREAK,
};
use super::warning::MarkdownWarning;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum InlineContext {
    Block,
    Heading,
    TableCell,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Mark {
    Link(String),
    Strike,
    Bold,
    Italic,
}

impl Mark {
    fn opener(&self) -> &'static str {
        match self {
            Self::Link(_) => "[",
            Self::Strike => "~~",
            Self::Bold => "**",
            Self::Italic => "*",
        }
    }

    fn closer(&self) -> String {
        match self {
            Self::Link(url) => format!("]({})", link_destination(url)),
            other => other.opener().to_string(),
        }
    }
}

enum Piece {
    Text {
        text: String,
        marks: Vec<Mark>,
        code: bool,
    },
    Raw(String),
}

impl TabRenderer<'_> {
    pub(super) fn render_inline(&mut self, elements: &[Value], context: InlineContext) -> String {
        let pieces = elements
            .iter()
            .filter_map(|element| self.piece(element))
            .collect::<Vec<_>>();
        finish_lines(&write_pieces(merge_pieces(pieces)), context)
    }

    pub(super) fn image_markdown(
        &mut self,
        collection: &str,
        properties_field: &str,
        object_id: &str,
    ) -> Option<String> {
        let embedded = self
            .object(collection, object_id)?
            .get(properties_field)?
            .get("embeddedObject")?;
        let Some(uri) = embedded
            .get("imageProperties")
            .and_then(|image| image.get("contentUri"))
            .and_then(Value::as_str)
        else {
            self.state.warnings.add(MarkdownWarning::UnsupportedObject);
            return None;
        };
        let alt = ["title", "description"]
            .iter()
            .filter_map(|field| embedded.get(*field).and_then(Value::as_str))
            .map(str::trim)
            .find(|text| !text.is_empty())
            .unwrap_or("image");
        self.state.image_count += 1;
        Some(format!(
            "![{}]({})",
            escape_text(&alt.replace(['\n', SOFT_LINE_BREAK], " ")),
            link_destination(uri)
        ))
    }

    fn piece(&mut self, element: &Value) -> Option<Piece> {
        if let Some(run) = element.get("textRun") {
            return Some(self.text_piece(run));
        }
        if let Some(object_id) = element
            .get("inlineObjectElement")
            .and_then(|object| object.get("inlineObjectId"))
            .and_then(Value::as_str)
        {
            return self
                .image_markdown("inlineObjects", "inlineObjectProperties", object_id)
                .map(Piece::Raw);
        }
        if let Some(footnote_id) = element
            .get("footnoteReference")
            .and_then(|reference| reference.get("footnoteId"))
            .and_then(Value::as_str)
        {
            return Some(Piece::Raw(format!(
                "[^{}]",
                self.footnote_number(footnote_id)
            )));
        }
        if let Some(person) = element
            .get("person")
            .and_then(|person| person.get("personProperties"))
        {
            let name = ["name", "email"]
                .iter()
                .find_map(|field| person.get(*field).and_then(Value::as_str))
                .unwrap_or_default();
            return Some(plain_piece(name));
        }
        if let Some(rich_link) = element
            .get("richLink")
            .and_then(|link| link.get("richLinkProperties"))
        {
            let uri = rich_link.get("uri").and_then(Value::as_str)?;
            let title = rich_link
                .get("title")
                .and_then(Value::as_str)
                .filter(|title| !title.trim().is_empty())
                .unwrap_or(uri);
            return Some(Piece::Text {
                text: title.to_string(),
                marks: vec![Mark::Link(uri.to_string())],
                code: false,
            });
        }
        if element.get("pageBreak").is_some() || element.get("columnBreak").is_some() {
            self.state.warnings.add(MarkdownWarning::Break);
        }
        if element.get("equation").is_some() {
            self.state.warnings.add(MarkdownWarning::Equation);
        }
        None
    }

    fn text_piece(&mut self, run: &Value) -> Piece {
        let content = run
            .get("content")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let style = run.get("textStyle").unwrap_or(&Value::Null);
        let flag = |field: &str| style.get(field).and_then(Value::as_bool) == Some(true);
        let visible = !content.trim().is_empty();
        let mut marks = Vec::new();
        match style.get("link") {
            Some(link) => match link.get("url").and_then(Value::as_str) {
                Some(url) => marks.push(Mark::Link(url.to_string())),
                None if visible => self.state.warnings.add(MarkdownWarning::InternalLink),
                None => {}
            },
            None if visible && flag("underline") => {
                self.state.warnings.add(MarkdownWarning::Underline);
            }
            None => {}
        }
        if flag("strikethrough") {
            marks.push(Mark::Strike);
        }
        if flag("bold") {
            marks.push(Mark::Bold);
        }
        if flag("italic") {
            marks.push(Mark::Italic);
        }
        if visible {
            match style.get("baselineOffset").and_then(Value::as_str) {
                Some("SUPERSCRIPT") => self.state.warnings.add(MarkdownWarning::Superscript),
                Some("SUBSCRIPT") => self.state.warnings.add(MarkdownWarning::Subscript),
                _ => {}
            }
            if has_suggestions(run) {
                self.state.warnings.add(MarkdownWarning::PendingSuggestion);
            }
        }
        let code = style
            .get("weightedFontFamily")
            .and_then(|font| font.get("fontFamily"))
            .and_then(Value::as_str)
            .is_some_and(is_code_font);
        Piece::Text {
            text: content.replace(SOFT_LINE_BREAK, "\n"),
            marks,
            code,
        }
    }

    fn footnote_number(&mut self, footnote_id: &str) -> usize {
        if let Some(number) = self.state.footnote_numbers.get(footnote_id) {
            return *number;
        }
        let number = self.state.footnote_numbers.len() + 1;
        self.state
            .footnote_numbers
            .insert(footnote_id.to_string(), number);
        self.tab_footnotes.push(footnote_id.to_string());
        number
    }
}

fn has_suggestions(run: &Value) -> bool {
    ["suggestedInsertionIds", "suggestedDeletionIds"]
        .iter()
        .any(|field| {
            run.get(*field)
                .and_then(Value::as_array)
                .is_some_and(|ids| !ids.is_empty())
        })
}

fn plain_piece(text: &str) -> Piece {
    Piece::Text {
        text: text.to_string(),
        marks: Vec::new(),
        code: false,
    }
}

fn merge_pieces(pieces: Vec<Piece>) -> Vec<Piece> {
    let mut merged: Vec<Piece> = Vec::with_capacity(pieces.len());
    for piece in pieces {
        if let (
            Some(Piece::Text {
                text: previous_text,
                marks: previous_marks,
                code: previous_code,
            }),
            Piece::Text { text, marks, code },
        ) = (merged.last_mut(), &piece)
        {
            if previous_marks == marks && previous_code == code {
                previous_text.push_str(text);
                continue;
            }
        }
        merged.push(piece);
    }
    merged
}

fn write_pieces(pieces: Vec<Piece>) -> String {
    let mut out = String::new();
    let mut open: Vec<Mark> = Vec::new();
    let mut pending_space = String::new();
    for piece in pieces {
        match piece {
            Piece::Raw(markdown) => {
                close_marks(&mut out, &mut open, 0);
                out.push_str(&pending_space);
                pending_space.clear();
                out.push_str(&markdown);
            }
            Piece::Text { text, marks, code } => {
                let Some(start) = text.find(|c: char| !c.is_whitespace()) else {
                    pending_space.push_str(&text);
                    continue;
                };
                let end = text.trim_end().len();
                let keep = kept_mark_count(&open, &marks);
                close_marks(&mut out, &mut open, keep);
                out.push_str(&pending_space);
                out.push_str(&text[..start]);
                pending_space.clear();
                for mark in marks {
                    if !open.contains(&mark) {
                        out.push_str(mark.opener());
                        open.push(mark);
                    }
                }
                let core = &text[start..end];
                if code {
                    out.push_str(&code_span(&core.replace('\n', " ")));
                } else {
                    out.push_str(&escape_text(core));
                }
                pending_space.push_str(&text[end..]);
            }
        }
    }
    close_marks(&mut out, &mut open, 0);
    out.push_str(&pending_space);
    out
}

fn kept_mark_count(open: &[Mark], wanted: &[Mark]) -> usize {
    let wanted_link = wanted.iter().find(|mark| matches!(mark, Mark::Link(_)));
    if wanted_link.is_some() && open.first() != wanted_link {
        return 0;
    }
    open.iter().take_while(|mark| wanted.contains(mark)).count()
}

fn close_marks(out: &mut String, open: &mut Vec<Mark>, keep: usize) {
    while open.len() > keep {
        if let Some(mark) = open.pop() {
            out.push_str(&mark.closer());
        }
    }
}

fn finish_lines(raw: &str, context: InlineContext) -> String {
    let lines = raw
        .split('\n')
        .map(str::trim)
        .filter(|line| !line.is_empty());
    match context {
        InlineContext::Block => lines
            .map(protect_line_start)
            .collect::<Vec<_>>()
            .join(HARD_BREAK),
        InlineContext::Heading => lines.collect::<Vec<_>>().join(" "),
        InlineContext::TableCell => lines.collect::<Vec<_>>().join(TABLE_CELL_BREAK),
    }
}
