use serde_json::{json, Value};

use super::markdown::{parse_markdown, MarkdownWarning, WriteTarget};

const BLOCK_TARGET: WriteTarget = WriteTarget {
    index: 1,
    trailing_newline: false,
    clear_bullets: false,
};

fn requests(markdown: &str, target: WriteTarget) -> Vec<Value> {
    parse_markdown(markdown)
        .unwrap()
        .write_requests(0, target)
        .requests
}

fn requests_of_kind<'a>(requests: &'a [Value], kind: &str) -> Vec<&'a Value> {
    requests
        .iter()
        .filter_map(|request| request.get(kind))
        .collect()
}

#[test]
fn single_plain_paragraph_is_inserted_inline_with_text_styles() {
    let requests = requests(
        "**Bold** and *italic* with `code` and [a link](https://example.com)",
        WriteTarget {
            index: 10,
            trailing_newline: true,
            clear_bullets: true,
        },
    );

    assert_eq!(
        requests[0],
        json!({ "insertText": { "location": { "index": 10 }, "text": "Bold and italic with code and a link" } })
    );
    assert!(requests_of_kind(&requests, "updateParagraphStyle").is_empty());
    assert!(requests_of_kind(&requests, "deleteParagraphBullets").is_empty());
    let styles = requests_of_kind(&requests, "updateTextStyle");
    assert_eq!(
        styles[0]["fields"],
        "bold,italic,underline,strikethrough,baselineOffset,link,weightedFontFamily"
    );
    assert_eq!(
        styles[1]["range"],
        json!({ "startIndex": 10, "endIndex": 14 })
    );
    assert_eq!(styles[1]["textStyle"], json!({ "bold": true }));
    assert_eq!(styles[2]["textStyle"], json!({ "italic": true }));
    assert_eq!(
        styles[3]["textStyle"],
        json!({ "weightedFontFamily": { "fontFamily": "Courier New" } })
    );
    assert_eq!(
        styles[4]["textStyle"],
        json!({ "link": { "url": "https://example.com" } })
    );
    assert_eq!(
        styles[4]["range"],
        json!({ "startIndex": 40, "endIndex": 46 })
    );
}

#[test]
fn blocks_are_written_last_first_at_the_same_index_with_named_styles() {
    let requests = requests("# Title\n\nBody text", BLOCK_TARGET);
    let inserts = requests_of_kind(&requests, "insertText");

    assert_eq!(inserts[0]["text"], "Body text");
    assert_eq!(inserts[1]["text"], "Title\n");
    assert!(inserts
        .iter()
        .all(|insert| insert["location"]["index"] == 1));
    let paragraph_styles = requests_of_kind(&requests, "updateParagraphStyle");
    assert_eq!(
        paragraph_styles[0]["paragraphStyle"]["namedStyleType"],
        "NORMAL_TEXT"
    );
    assert_eq!(
        paragraph_styles[0]["range"],
        json!({ "startIndex": 1, "endIndex": 11 })
    );
    assert_eq!(
        paragraph_styles[1]["paragraphStyle"]["namedStyleType"],
        "HEADING_1"
    );
    let position = |kind: &str| {
        requests
            .iter()
            .position(|request| request.get(kind).is_some())
            .unwrap()
    };
    assert!(position("updateParagraphStyle") < position("updateTextStyle"));
}

#[test]
fn lists_nest_with_tabs_and_paragraphs_before_them_drop_inherited_bullets() {
    let requests = requests(
        "Intro\n\n1. One\n   - Nested\n2. Two\n\n- Other list",
        BLOCK_TARGET,
    );
    let inserts = requests_of_kind(&requests, "insertText");

    assert_eq!(inserts[0]["text"], "Other list");
    assert_eq!(inserts[1]["text"], "One\n\tNested\nTwo\n");
    assert_eq!(inserts[2]["text"], "Intro\n");
    let bullets = requests_of_kind(&requests, "createParagraphBullets");
    assert_eq!(bullets[0]["bulletPreset"], "BULLET_DISC_CIRCLE_SQUARE");
    assert_eq!(bullets[1]["bulletPreset"], "NUMBERED_DECIMAL_ALPHA_ROMAN");
    assert_eq!(
        bullets[1]["range"],
        json!({ "startIndex": 1, "endIndex": 17 })
    );
    let deleted = requests_of_kind(&requests, "deleteParagraphBullets");
    assert_eq!(
        deleted,
        vec![
            &json!({ "range": { "startIndex": 1, "endIndex": 17 } }),
            &json!({ "range": { "startIndex": 1, "endIndex": 7 } })
        ]
    );
}

#[test]
fn tables_fill_cells_last_first_and_the_paragraph_before_takes_its_break() {
    let requests = requests(
        "Before\n\n| A | B |\n| --- | --- |\n| c \\| d | e<br>f |",
        BLOCK_TARGET,
    );

    assert_eq!(
        requests[0],
        json!({ "insertTable": { "location": { "index": 1 }, "rows": 2, "columns": 2 } })
    );
    let inserts = requests_of_kind(&requests, "insertText");
    assert_eq!(
        inserts[0],
        &json!({ "location": { "index": 12 }, "text": "e\nf" })
    );
    assert_eq!(
        inserts[1],
        &json!({ "location": { "index": 10 }, "text": "c | d" })
    );
    assert_eq!(
        inserts[2],
        &json!({ "location": { "index": 7 }, "text": "B" })
    );
    assert_eq!(
        inserts[3],
        &json!({ "location": { "index": 5 }, "text": "A" })
    );
    assert_eq!(
        inserts[4],
        &json!({ "location": { "index": 1 }, "text": "Before" })
    );
}

#[test]
fn code_blocks_are_one_courier_new_paragraph_with_soft_line_breaks() {
    let requests = requests("```\nfn main() {\n\n}\n```", BLOCK_TARGET);

    assert_eq!(
        requests_of_kind(&requests, "insertText")[0]["text"],
        "fn main() {\u{b}\u{b}}"
    );
    let styles = requests_of_kind(&requests, "updateTextStyle");
    assert_eq!(
        styles[1]["textStyle"],
        json!({ "weightedFontFamily": { "fontFamily": "Courier New" } })
    );
}

#[test]
fn footnotes_are_created_inline_and_filled_in_their_own_segment() {
    let source = parse_markdown(
        "Text[^1] and image ![image](https://example.com/a.png)\n\n[^1]: Note **body**",
    )
    .unwrap();
    let write = source.write_requests(0, BLOCK_TARGET);

    let objects = write
        .requests
        .iter()
        .filter(|request| {
            request.get("insertInlineImage").is_some() || request.get("createFootnote").is_some()
        })
        .collect::<Vec<_>>();
    assert_eq!(
        objects,
        vec![
            &json!({ "insertInlineImage": { "location": { "index": 16 }, "uri": "https://example.com/a.png" } }),
            &json!({ "createFootnote": { "location": { "index": 5 } } })
        ]
    );
    assert_eq!(write.footnotes.len(), 1);
    let fill = &write.footnotes[0];
    assert_eq!(fill.request_index, write.requests.len() - 1);
    let fill_requests = fill.requests("footnote-1");
    assert_eq!(
        fill_requests[0],
        json!({ "insertText": { "location": { "index": 1, "segmentId": "footnote-1" }, "text": "Note body" } })
    );
    assert_eq!(
        fill_requests[2]["updateTextStyle"]["range"],
        json!({ "startIndex": 6, "endIndex": 10, "segmentId": "footnote-1" })
    );
}

#[test]
fn scoping_to_a_tab_adds_the_tab_to_requests_and_footnote_fills() {
    let source = parse_markdown("Text[^1]\n\n[^1]: Note").unwrap();
    let mut write = source.write_requests(0, BLOCK_TARGET);
    write.scope_to_tab("t.second");

    assert_eq!(
        write.requests[0]["insertText"]["location"]["tabId"],
        "t.second"
    );
    assert_eq!(
        write.footnotes[0].requests("footnote-1")[0]["insertText"]["location"],
        json!({ "index": 1, "segmentId": "footnote-1", "tabId": "t.second" })
    );
}

#[test]
fn tab_markers_split_the_markdown_into_tabs() {
    let source = parse_markdown(
        "<!-- goog:tab [\"Overview\"] -->\n\nIntro\n\n<!-- goog:tab [\"Overview\",\"Child\"] -->\n\nChild text\n\n<!-- goog:tab [\"Plan\"] -->\n",
    )
    .unwrap();

    assert!(source.has_tab_markers());
    assert_eq!(source.tab_count(), 3);
    assert_eq!(
        source.tab_paths(),
        vec![
            vec!["Overview".to_string()],
            vec!["Overview".to_string(), "Child".to_string()],
            vec!["Plan".to_string()]
        ]
    );
    assert_eq!(
        source.write_requests(1, BLOCK_TARGET).requests[0]["insertText"]["text"],
        "Child text"
    );
    assert!(source.write_requests(2, BLOCK_TARGET).requests.is_empty());
}

#[test]
fn tab_markers_reject_leading_content_and_unknown_parents() {
    let leading = parse_markdown("Intro\n\n<!-- goog:tab [\"Overview\"] -->\n").unwrap_err();
    assert!(leading.to_string().contains("before its first Tab Marker"));

    let orphan = parse_markdown("<!-- goog:tab [\"A\"] -->\n\n<!-- goog:tab [\"B\",\"C\"] -->\n")
        .unwrap_err();
    assert!(orphan.to_string().contains("parent tab"));
}

#[test]
fn images_must_come_from_web_urls() {
    let error = parse_markdown("![chart](./chart.png)").unwrap_err();
    assert!(error.to_string().contains("\"./chart.png\""));
}

#[test]
fn markdown_without_a_docs_form_is_reported() {
    let source = parse_markdown(
        "> quoted\n\n---\n\n3. three\n\n![a chart](https://example.com/c.png) <span>raw</span>",
    )
    .unwrap();

    for warning in [
        MarkdownWarning::BlockQuote,
        MarkdownWarning::HorizontalRule,
        MarkdownWarning::ListStartNumber,
        MarkdownWarning::ImageAltText,
        MarkdownWarning::RawHtml,
    ] {
        assert!(source.warnings.count(warning) > 0, "{warning:?}");
    }
    assert_eq!(source.summary(), "2 paragraphs, 1 list, 1 image");
}

#[test]
fn escaped_markdown_syntax_stays_literal_text() {
    let requests = requests("\\# not a heading with \\*stars\\*", BLOCK_TARGET);

    assert_eq!(
        requests[0]["insertText"]["text"],
        "# not a heading with *stars*"
    );
    assert_eq!(requests_of_kind(&requests, "updateTextStyle").len(), 1);
}
