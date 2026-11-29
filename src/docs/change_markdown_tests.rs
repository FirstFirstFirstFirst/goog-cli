use serde_json::{json, Value};

use super::change::{
    prepare_insert_markdown_change, prepare_replace_markdown_change, write_docs_change_preview,
    InsertMarkdownCommand, PreparedDocsChange, ReplaceMarkdownCommand, ReplaceTarget,
};
use super::map::{build_document_map, DocumentMap, InsertTextSelector, RangeSelector};
use super::markdown::parse_markdown;

fn paragraph(start: i64, text: &str, style: &str, bullet: bool) -> Value {
    let end = start + text.encode_utf16().count() as i64;
    let mut paragraph = json!({
        "startIndex": start,
        "endIndex": end,
        "paragraph": {
            "elements": [{ "startIndex": start, "endIndex": end, "textRun": { "content": text, "textStyle": {} } }],
            "paragraphStyle": { "namedStyleType": style }
        }
    });
    if bullet {
        paragraph["paragraph"]["bullet"] = json!({ "listId": "list-1", "nestingLevel": 0 });
    }
    paragraph
}

fn document_map() -> DocumentMap {
    build_document_map(&json!({
        "documentId": "document-123",
        "revisionId": "rev-1",
        "body": { "content": [
            { "startIndex": 0, "endIndex": 1, "sectionBreak": {} },
            paragraph(1, "Heading\n", "HEADING_1", false),
            paragraph(9, "Item\n", "NORMAL_TEXT", true),
            paragraph(14, "Closing words\n", "NORMAL_TEXT", false)
        ] }
    }))
}

fn insert_command(markdown: &str, selector: InsertTextSelector) -> InsertMarkdownCommand {
    InsertMarkdownCommand {
        document_id: "document-123".into(),
        markdown: parse_markdown(markdown).unwrap(),
        selector,
        tab_id: None,
        suggest: false,
        dry_run: true,
        json: true,
        required_revision_id: None,
    }
}

fn preview_json(change: &PreparedDocsChange) -> Value {
    let mut out = Vec::new();
    write_docs_change_preview(&mut out, change, true).unwrap();
    serde_json::from_slice(&out).unwrap()
}

#[test]
fn markdown_insert_previews_location_summary_and_guarded_suggestion() {
    let mut command = insert_command("# New\n\nBody", InsertTextSelector::Index(14));
    command.suggest = true;
    command.required_revision_id = Some("rev-1".into());

    let preview = preview_json(&prepare_insert_markdown_change(&document_map(), &command).unwrap());

    assert_eq!(preview["location"]["index"], 14);
    assert_eq!(
        preview["requestBody"]["writeControl"],
        json!({ "requiredRevisionId": "rev-1", "writeMode": "SUGGEST" })
    );
    assert_eq!(
        preview["preview"]["summary"],
        "Insert Markdown at index 14 as a suggestion: 1 heading, 1 paragraph"
    );
    assert_eq!(
        preview["preview"]["changes"][0]["after"],
        "New Body Closing words"
    );
    assert_eq!(
        preview["requestBody"]["requests"][0]["insertText"]["text"],
        "Body\n"
    );
}

#[test]
fn markdown_insert_into_a_list_item_removes_the_inherited_bullet() {
    let command = insert_command("# New\n\nBody", InsertTextSelector::Index(9));

    let preview = preview_json(&prepare_insert_markdown_change(&document_map(), &command).unwrap());

    let requests = preview["requestBody"]["requests"].as_array().unwrap();
    let deleted = requests
        .iter()
        .filter(|request| request.get("deleteParagraphBullets").is_some())
        .count();
    assert_eq!(deleted, 1);
}

#[test]
fn markdown_replace_of_an_entry_keeps_its_paragraph_break() {
    let command = ReplaceMarkdownCommand {
        document_id: "document-123".into(),
        markdown: parse_markdown("## Renamed\n\nWith body").unwrap(),
        target: ReplaceTarget::Range(RangeSelector::Entry(1)),
        tab_id: None,
        suggest: false,
        dry_run: true,
        json: true,
        required_revision_id: None,
    };

    let preview =
        preview_json(&prepare_replace_markdown_change(&document_map(), &command).unwrap());

    let requests = &preview["requestBody"]["requests"];
    assert_eq!(
        requests[0],
        json!({ "deleteContentRange": { "range": { "startIndex": 1, "endIndex": 8 } } })
    );
    assert_eq!(requests[1]["insertText"]["text"], "With body");
    assert_eq!(preview["ranges"][0]["endIndex"], 8);
    assert_eq!(
        preview["preview"]["summary"],
        "Replace range 1..8 with Markdown: 1 heading, 1 paragraph"
    );
}

#[test]
fn markdown_footnotes_are_filled_from_the_created_footnote_ids() {
    let mut command = insert_command(
        "Note[^a] here\n\n[^a]: Footnote text",
        InsertTextSelector::Index(14),
    );
    command.suggest = true;
    let change = prepare_insert_markdown_change(&document_map(), &command).unwrap();
    let preview = preview_json(&change);
    let index = preview["footnotes"][0]["createFootnoteRequestIndex"]
        .as_u64()
        .unwrap() as usize;
    assert_eq!(preview["footnotes"][0]["text"], "Footnote text");

    let mut replies = vec![json!({}); index + 1];
    replies[index] = json!({ "createFootnote": { "footnoteId": "footnote-9" } });
    let body = change
        .follow_up_request_body(&json!({ "replies": replies }))
        .unwrap()
        .unwrap();

    assert_eq!(body["writeControl"], json!({ "writeMode": "SUGGEST" }));
    assert_eq!(
        body["requests"][0],
        json!({ "insertText": { "location": { "index": 1, "segmentId": "footnote-9" }, "text": "Footnote text" } })
    );
    let missing = change
        .follow_up_request_body(&json!({ "replies": [] }))
        .unwrap_err();
    assert!(missing.to_string().contains("footnote"));
}

#[test]
fn markdown_insert_refuses_tab_markers_and_empty_markdown() {
    let markers = insert_command(
        "<!-- goog:tab [\"One\"] -->\n\nText",
        InsertTextSelector::Index(14),
    );
    let error = prepare_insert_markdown_change(&document_map(), &markers).unwrap_err();
    assert!(error.to_string().contains("Tab Markers"));

    let empty = insert_command("   \n", InsertTextSelector::Index(14));
    let error = prepare_insert_markdown_change(&document_map(), &empty).unwrap_err();
    assert!(error.to_string().contains("no content"));
}

#[test]
fn replacing_an_entry_with_inline_objects_covers_the_whole_paragraph() {
    let document_map = build_document_map(&json!({
        "documentId": "document-123",
        "body": { "content": [
            { "startIndex": 0, "endIndex": 1, "sectionBreak": {} },
            {
                "startIndex": 1,
                "endIndex": 10,
                "paragraph": {
                    "elements": [
                        { "startIndex": 1, "endIndex": 7, "textRun": { "content": "Image ", "textStyle": {} } },
                        { "startIndex": 7, "endIndex": 8, "inlineObjectElement": { "inlineObjectId": "image-1" } },
                        { "startIndex": 8, "endIndex": 9, "inlineObjectElement": { "inlineObjectId": "image-2" } },
                        { "startIndex": 9, "endIndex": 10, "textRun": { "content": "\n", "textStyle": {} } }
                    ],
                    "paragraphStyle": { "namedStyleType": "NORMAL_TEXT" }
                }
            },
            paragraph(10, "After\n", "NORMAL_TEXT", false)
        ] }
    }));
    let command = ReplaceMarkdownCommand {
        document_id: "document-123".into(),
        markdown: parse_markdown("Plain").unwrap(),
        target: ReplaceTarget::Range(RangeSelector::Entry(1)),
        tab_id: None,
        suggest: false,
        dry_run: true,
        json: true,
        required_revision_id: None,
    };

    let preview = preview_json(&prepare_replace_markdown_change(&document_map, &command).unwrap());

    assert_eq!(
        preview["requestBody"]["requests"][0],
        json!({ "deleteContentRange": { "range": { "startIndex": 1, "endIndex": 9 } } })
    );
}
