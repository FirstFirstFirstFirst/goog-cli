use std::collections::HashMap;

use serde_json::Value;

use super::syntax::tab_marker;
use super::warning::{MarkdownWarning, MarkdownWarnings};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MarkdownExport {
    pub markdown: String,
    pub warnings: MarkdownWarnings,
}

#[derive(Default)]
pub(super) struct ExportState {
    pub(super) warnings: MarkdownWarnings,
    pub(super) footnote_numbers: HashMap<String, usize>,
    pub(super) image_count: usize,
}

pub(super) struct TabRenderer<'a> {
    pub(super) document_tab: &'a Value,
    pub(super) state: &'a mut ExportState,
    pub(super) list_indents: Vec<usize>,
    pub(super) list_counters: HashMap<(String, usize), u64>,
    pub(super) tab_footnotes: Vec<String>,
}

pub fn render_markdown(document: &Value) -> MarkdownExport {
    let tabs = document_tabs(document);
    let mut state = ExportState::default();
    let mut sections = Vec::new();
    let marked = tabs.len() > 1;
    for (path, document_tab) in tabs {
        if marked {
            sections.push(tab_marker(&path));
        }
        let body = TabRenderer::new(document_tab, &mut state).render();
        if !body.is_empty() {
            sections.push(body);
        }
    }
    if state.image_count > 0 {
        state.warnings.add(MarkdownWarning::ImageUrlLifetime);
    }
    let mut markdown = sections.join("\n\n");
    if !markdown.is_empty() {
        markdown.push('\n');
    }
    MarkdownExport {
        markdown,
        warnings: state.warnings,
    }
}

impl<'a> TabRenderer<'a> {
    fn new(document_tab: &'a Value, state: &'a mut ExportState) -> Self {
        Self {
            document_tab,
            state,
            list_indents: Vec::new(),
            list_counters: HashMap::new(),
            tab_footnotes: Vec::new(),
        }
    }

    fn render(mut self) -> String {
        let content = self
            .document_tab
            .get("body")
            .and_then(|body| body.get("content"))
            .and_then(Value::as_array)
            .map(Vec::as_slice)
            .unwrap_or_default();
        let mut blocks = self.render_body(content);
        blocks.extend(self.render_footnote_definitions());
        super::block::assemble(blocks)
    }

    pub(super) fn object<'v>(&'v self, collection: &str, object_id: &str) -> Option<&'a Value> {
        self.document_tab
            .get(collection)
            .and_then(|objects| objects.get(object_id))
    }
}

fn document_tabs(document: &Value) -> Vec<(Vec<String>, &Value)> {
    let mut tabs = Vec::new();
    match document.get("tabs").and_then(Value::as_array) {
        Some(top_level) if !top_level.is_empty() => collect_tabs(top_level, &[], &mut tabs),
        _ => tabs.push((Vec::new(), document)),
    }
    tabs
}

fn collect_tabs<'a>(
    tabs: &'a [Value],
    parent_path: &[String],
    out: &mut Vec<(Vec<String>, &'a Value)>,
) {
    for tab in tabs {
        let title = tab
            .get("tabProperties")
            .and_then(|properties| properties.get("title"))
            .and_then(Value::as_str)
            .unwrap_or_default();
        let mut path = parent_path.to_vec();
        path.push(title.to_string());
        if let Some(document_tab) = tab.get("documentTab") {
            out.push((path.clone(), document_tab));
        }
        if let Some(children) = tab.get("childTabs").and_then(Value::as_array) {
            collect_tabs(children, &path, out);
        }
    }
}
