use serde_json::{json, Value};

use super::markdown::{
    escape_text, heading_level, heading_named_style, is_code_font, protect_line_start,
    render_markdown, tab_marker, MarkdownWarning,
};

fn run(content: &str, style: Value) -> Value {
    json!({ "textRun": { "content": content, "textStyle": style } })
}

fn paragraph(elements: Vec<Value>) -> Value {
    json!({ "paragraph": { "elements": elements, "paragraphStyle": { "namedStyleType": "NORMAL_TEXT" } } })
}

fn styled_paragraph(named_style: &str, text: &str) -> Value {
    json!({ "paragraph": {
        "elements": [run(text, json!({}))],
        "paragraphStyle": { "namedStyleType": named_style }
    } })
}

fn list_paragraph(list_id: &str, level: u64, text: &str) -> Value {
    json!({ "paragraph": {
        "elements": [run(text, json!({}))],
        "paragraphStyle": { "namedStyleType": "NORMAL_TEXT" },
        "bullet": { "listId": list_id, "nestingLevel": level }
    } })
}

fn cell(text: &str) -> Value {
    json!({ "content": [paragraph(vec![run(&format!("{text}\n"), json!({}))])] })
}

fn document_tab(content: Vec<Value>, extra: Value) -> Value {
    let mut tab = json!({ "body": { "content": content } });
    if let (Some(tab), Some(extra)) = (tab.as_object_mut(), extra.as_object()) {
        tab.extend(extra.clone());
    }
    tab
}

fn single_tab(content: Vec<Value>, extra: Value) -> Value {
    json!({ "tabs": [{
        "tabProperties": { "tabId": "t.0", "title": "Tab 1" },
        "documentTab": document_tab(content, extra)
    }] })
}

fn markdown(content: Vec<Value>) -> String {
    render_markdown(&single_tab(content, json!({}))).markdown
}

#[test]
fn headings_map_to_hash_levels_and_title_is_reported() {
    let exported = render_markdown(&single_tab(
        vec![
            json!({ "sectionBreak": {} }),
            styled_paragraph("TITLE", "Plan\n"),
            styled_paragraph("SUBTITLE", "Draft\n"),
            styled_paragraph("HEADING_1", "One\n"),
            styled_paragraph("HEADING_6", "Six\n"),
        ],
        json!({}),
    ));

    assert_eq!(
        exported.markdown,
        "# Plan\n\nDraft\n\n# One\n\n###### Six\n"
    );
    assert_eq!(exported.warnings.count(MarkdownWarning::TitleStyle), 1);
    assert_eq!(exported.warnings.count(MarkdownWarning::SubtitleStyle), 1);
}

#[test]
fn text_styles_nest_without_ambiguous_markers() {
    let output = markdown(vec![paragraph(vec![
        run("plain ", json!({})),
        run("bold", json!({ "bold": true })),
        run(" both", json!({ "bold": true, "italic": true })),
        run(" italic", json!({ "italic": true })),
        run(" ", json!({})),
        run("gone", json!({ "strikethrough": true })),
        run("\n", json!({})),
    ])]);

    assert_eq!(output, "plain **bold *both*** *italic* ~~gone~~\n");
}

#[test]
fn italic_then_bold_italic_keeps_the_open_marker() {
    let output = markdown(vec![paragraph(vec![
        run("a", json!({ "italic": true })),
        run("b\n", json!({ "italic": true, "bold": true })),
    ])]);

    assert_eq!(output, "*a**b***\n");
}

#[test]
fn links_wrap_styled_runs_and_internal_links_are_reported() {
    let link = json!({ "url": "https://example.com/a b" });
    let exported = render_markdown(&single_tab(
        vec![paragraph(vec![
            run("see ", json!({ "link": link, "underline": true })),
            run(
                "docs",
                json!({ "link": link, "underline": true, "bold": true }),
            ),
            run(" and ", json!({})),
            run("section", json!({ "link": { "headingId": "h.1" } })),
            run(" ", json!({})),
            run("under", json!({ "underline": true })),
            run("\n", json!({})),
        ])],
        json!({}),
    ));

    assert_eq!(
        exported.markdown,
        "[see **docs**](<https://example.com/a b>) and section under\n"
    );
    assert_eq!(exported.warnings.count(MarkdownWarning::InternalLink), 1);
    assert_eq!(exported.warnings.count(MarkdownWarning::Underline), 1);
}

#[test]
fn monospace_runs_become_code_spans_and_code_paragraphs_merge_into_one_fence() {
    let mono = json!({ "weightedFontFamily": { "fontFamily": "Roboto Mono" } });
    let output = markdown(vec![
        paragraph(vec![
            run("Run ", json!({})),
            run(
                "a `tick`",
                json!({ "weightedFontFamily": { "fontFamily": "Courier New" } }),
            ),
            run(" now\n", json!({})),
        ]),
        paragraph(vec![run("fn main() {\n", mono.clone())]),
        paragraph(vec![run("    *x*\n", mono.clone())]),
        paragraph(vec![run("}\n", mono)]),
    ]);

    assert_eq!(
        output,
        "Run `` a `tick` `` now\n\n```\nfn main() {\n    *x*\n}\n```\n"
    );
}

#[test]
fn lists_keep_nesting_numbers_and_separate_different_lists() {
    let exported = render_markdown(&single_tab(
        vec![
            list_paragraph("bullets", 0, "one\n"),
            list_paragraph("bullets", 1, "nested\n"),
            list_paragraph("bullets", 2, "deeper\n"),
            list_paragraph("bullets", 0, "two\n"),
            list_paragraph("numbers", 0, "first\n"),
            list_paragraph("numbers", 1, "inner\n"),
            list_paragraph("numbers", 1, "inner again\n"),
            list_paragraph("numbers", 0, "second\n"),
            list_paragraph("numbers", 1, "restarted\n"),
            styled_paragraph("NORMAL_TEXT", "between\n"),
            list_paragraph("numbers", 0, "third\n"),
        ],
        json!({ "lists": {
            "bullets": { "listProperties": { "nestingLevels": [
                { "glyphSymbol": "●" }, { "glyphSymbol": "○" }, { "glyphSymbol": "■" }
            ] } },
            "numbers": { "listProperties": { "nestingLevels": [
                { "glyphType": "DECIMAL", "startNumber": 1 },
                { "glyphType": "ALPHA", "startNumber": 1 }
            ] } }
        } }),
    ));

    assert_eq!(
        exported.markdown,
        "- one\n  - nested\n    - deeper\n- two\n\n\
         1. first\n   1. inner\n   2. inner again\n2. second\n   1. restarted\n\n\
         between\n\n3. third\n"
    );
}

#[test]
fn tables_become_pipe_tables_with_escaped_cells() {
    let exported = render_markdown(&single_tab(
        vec![json!({ "table": { "tableRows": [
            { "tableCells": [
                { "content": [paragraph(vec![run("Name\n", json!({}))])], "tableCellStyle": { "columnSpan": 2 } },
                cell("")
            ] },
            { "tableCells": [cell("a | b"), cell("1")] },
            { "tableCells": [
                { "content": [
                    paragraph(vec![run("line one\n", json!({}))]),
                    list_paragraph("missing", 0, "item\n")
                ] },
                cell("2")
            ] }
        ] } })],
        json!({}),
    ));

    assert_eq!(
        exported.markdown,
        "| Name |  |\n| --- | --- |\n| a \\| b | 1 |\n| line one<br>item | 2 |\n"
    );
    assert_eq!(exported.warnings.count(MarkdownWarning::MergedTableCell), 1);
    assert_eq!(exported.warnings.count(MarkdownWarning::TableCellBlock), 1);
}

#[test]
fn images_and_footnotes_become_links_and_definitions() {
    let exported = render_markdown(&single_tab(
        vec![paragraph(vec![
            run("Logo ", json!({})),
            json!({ "inlineObjectElement": { "inlineObjectId": "image-1" } }),
            run(" note", json!({})),
            json!({ "footnoteReference": { "footnoteId": "footnote-1", "footnoteNumber": "1" } }),
            run(".\n", json!({})),
        ])],
        json!({
            "inlineObjects": { "image-1": { "inlineObjectProperties": { "embeddedObject": {
                "title": "Company [logo]",
                "imageProperties": { "contentUri": "https://images.example.com/logo" }
            } } } },
            "footnotes": { "footnote-1": { "content": [
                paragraph(vec![run(" Source text\n", json!({}))])
            ] } }
        }),
    ));

    assert_eq!(
        exported.markdown,
        "Logo ![Company \\[logo\\]](https://images.example.com/logo) note[^1].\n\n[^1]: Source text\n"
    );
    assert_eq!(
        exported.warnings.count(MarkdownWarning::ImageUrlLifetime),
        1
    );
}

#[test]
fn soft_line_breaks_become_hard_breaks_and_line_starts_are_protected() {
    let output = markdown(vec![
        paragraph(vec![run("# hash\u{b}2. two\u{b}- dash\n", json!({}))]),
        paragraph(vec![run("snake_case _x_ *y* & &amp;\n", json!({}))]),
    ]);

    assert_eq!(
        output,
        "\\# hash\\\n2\\. two\\\n\\- dash\n\nsnake_case \\_x\\_ \\*y\\* & \\&amp;\n"
    );
}

#[test]
fn breaks_equations_and_tables_of_contents_are_reported() {
    let exported = render_markdown(&single_tab(
        vec![
            json!({ "tableOfContents": {} }),
            paragraph(vec![
                run("Before", json!({})),
                json!({ "pageBreak": {} }),
                json!({ "equation": {} }),
                run("\n", json!({})),
            ]),
            paragraph(vec![json!({ "horizontalRule": {} }), run("\n", json!({}))]),
        ],
        json!({}),
    ));

    assert_eq!(exported.markdown, "Before\n\n---\n");
    assert_eq!(exported.warnings.count(MarkdownWarning::Break), 1);
    assert_eq!(exported.warnings.count(MarkdownWarning::Equation), 1);
    assert_eq!(exported.warnings.count(MarkdownWarning::TableOfContents), 1);
}

#[test]
fn multi_tab_documents_mark_each_tab_with_its_path() {
    let document = json!({ "tabs": [
        {
            "tabProperties": { "tabId": "t.0", "title": "Plan" },
            "documentTab": document_tab(vec![styled_paragraph("NORMAL_TEXT", "Plan body\n")], json!({})),
            "childTabs": [{
                "tabProperties": { "tabId": "t.1", "title": "Details -->" },
                "documentTab": document_tab(vec![styled_paragraph("NORMAL_TEXT", "Detail body\n")], json!({}))
            }]
        },
        {
            "tabProperties": { "tabId": "t.2", "title": "Empty" },
            "documentTab": document_tab(vec![styled_paragraph("NORMAL_TEXT", "\n")], json!({}))
        }
    ] });

    assert_eq!(
        render_markdown(&document).markdown,
        "<!-- goog:tab [\"Plan\"] -->\n\nPlan body\n\n\
         <!-- goog:tab [\"Plan\",\"Details --\\u003e\"] -->\n\nDetail body\n\n\
         <!-- goog:tab [\"Empty\"] -->\n"
    );
}

#[test]
fn single_tab_and_legacy_documents_have_no_tab_marker() {
    let legacy = json!({ "body": { "content": [styled_paragraph("NORMAL_TEXT", "Body\n")] } });

    assert_eq!(render_markdown(&legacy).markdown, "Body\n");
    assert_eq!(
        markdown(vec![styled_paragraph("NORMAL_TEXT", "Body\n")]),
        "Body\n"
    );
    assert_eq!(markdown(vec![]), "");
}

#[test]
fn shared_syntax_helpers_round_trip_the_mapping() {
    assert_eq!(heading_level("HEADING_3"), Some(3));
    assert_eq!(heading_named_style(3), Some("HEADING_3"));
    assert_eq!(heading_named_style(7), None);
    assert!(is_code_font("Courier New"));
    assert!(is_code_font("Source Code Pro"));
    assert!(!is_code_font("Arial"));
    assert_eq!(escape_text("a*b"), "a\\*b");
    assert_eq!(protect_line_start("10) x"), "10\\) x");
    assert_eq!(
        tab_marker(&["A".to_string(), "B".to_string()]),
        "<!-- goog:tab [\"A\",\"B\"] -->"
    );
}
