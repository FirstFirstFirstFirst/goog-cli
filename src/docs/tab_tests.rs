use serde_json::{json, Value};

use super::change::{
    prepare_create_comment_change, prepare_insert_text_change, prepare_replace_text_change,
    write_docs_change_preview, CreateCommentCommand, InsertTextCommand, PreparedDocsChange,
    ReplaceTarget, ReplaceTextCommand,
};
use super::map::{build_document_map, search_document_text, InsertTextSelector, RangeSelector};
use super::tab::scope_document_to_tab;

fn paragraph(start_index: i64, text: &str) -> Value {
    let end_index = start_index + text.encode_utf16().count() as i64;
    json!({
        "startIndex": start_index,
        "endIndex": end_index,
        "paragraph": {
            "elements": [{
                "startIndex": start_index,
                "endIndex": end_index,
                "textRun": { "content": text }
            }],
            "paragraphStyle": { "namedStyleType": "NORMAL_TEXT" }
        }
    })
}

fn tab(tab_id: &str, title: &str, text: &str, children: Vec<Value>) -> Value {
    json!({
        "tabProperties": { "tabId": tab_id, "title": title },
        "documentTab": { "body": { "content": [paragraph(1, text)] } },
        "childTabs": children
    })
}

fn tabbed_document() -> Value {
    json!({
        "documentId": "document-123",
        "title": "Tabs",
        "revisionId": "rev-tabs",
        "tabs": [
            tab("t.overview", "Overview", "Overview shared phrase.\n", vec![]),
            tab(
                "t.plan",
                "Plan",
                "Plan shared phrase.\n",
                vec![
                    tab("t.details", "Details", "Details shared phrase.\n", vec![]),
                    tab("t.appendix", "Appendix", "Appendix shared phrase.\n", vec![]),
                ]
            ),
            tab("t.notes-upper", "Notes", "Upper notes shared phrase.\n", vec![]),
            tab("t.notes-lower", "notes", "Lower notes shared phrase.\n", vec![])
        ]
    })
}

fn scoped_previews(selector: Option<&str>) -> Vec<String> {
    let scoped = scope_document_to_tab(&tabbed_document(), selector).unwrap();
    let document_map = build_document_map(&scoped);
    search_document_text(&document_map, "shared phrase")
        .into_iter()
        .map(|range| range.preview)
        .collect()
}

fn preview_json(change: &PreparedDocsChange) -> Value {
    let mut out = Vec::new();
    write_docs_change_preview(&mut out, change, true).unwrap();
    serde_json::from_slice(&out).unwrap()
}

#[test]
fn without_a_selector_only_the_first_tab_is_mapped() {
    assert_eq!(scoped_previews(None), vec!["Overview shared phrase."]);
}

#[test]
fn selects_a_nested_child_tab_by_id() {
    assert_eq!(
        scoped_previews(Some("t.details")),
        vec!["Details shared phrase."]
    );
}

#[test]
fn selecting_a_parent_tab_leaves_out_its_child_tabs() {
    assert_eq!(scoped_previews(Some("Plan")), vec!["Plan shared phrase."]);
}

#[test]
fn selects_a_tab_by_title_and_prefers_an_exact_title_match() {
    assert_eq!(
        scoped_previews(Some("Appendix")),
        vec!["Appendix shared phrase."]
    );
    assert_eq!(
        scoped_previews(Some("notes")),
        vec!["Lower notes shared phrase."]
    );
    assert_eq!(
        scoped_previews(Some("appendix")),
        vec!["Appendix shared phrase."]
    );
}

#[test]
fn ambiguous_tab_titles_are_refused_with_the_matching_tabs() {
    let error = scope_document_to_tab(&tabbed_document(), Some("NOTES")).unwrap_err();

    assert_eq!(
        error.to_string(),
        "Google Docs tab title \"NOTES\" matches 2 tabs; pass one tab ID with --tab-id:\n  t.notes-upper\tNotes\n  t.notes-lower\tnotes"
    );
}

#[test]
fn unknown_tabs_are_refused_with_every_tab_listed() {
    let error = scope_document_to_tab(&tabbed_document(), Some("Budget")).unwrap_err();

    assert_eq!(
        error.to_string(),
        "Google Docs tab \"Budget\" was not found; tabs in this document:\n  t.overview\tOverview\n  t.plan\tPlan\n  t.details\tPlan > Details\n  t.appendix\tPlan > Appendix\n  t.notes-upper\tNotes\n  t.notes-lower\tnotes"
    );
}

#[test]
fn documents_without_tabs_keep_working_without_a_selector() {
    let document = json!({ "body": { "content": [paragraph(1, "Plain body.\n")] } });

    assert_eq!(scope_document_to_tab(&document, None).unwrap(), document);
    assert_eq!(
        scope_document_to_tab(&document, Some("Plan"))
            .unwrap_err()
            .to_string(),
        "Google Docs response did not include tabs"
    );
}

#[test]
fn selected_tab_edits_and_comments_carry_the_tab_id() {
    let document_map =
        build_document_map(&scope_document_to_tab(&tabbed_document(), Some("Details")).unwrap());
    assert_eq!(document_map.tab_id.as_deref(), Some("t.details"));

    let insert = preview_json(
        &prepare_insert_text_change(
            &document_map,
            &InsertTextCommand {
                document_id: "document-123".into(),
                text: "New ".into(),
                selector: InsertTextSelector::Index(1),
                tab_id: Some("Details".into()),
                suggest: false,
                dry_run: true,
                json: true,
                required_revision_id: None,
            },
        )
        .unwrap(),
    );
    assert_eq!(
        insert["requestBody"]["requests"][0]["insertText"]["location"],
        json!({ "index": 1, "tabId": "t.details" })
    );

    let replace = preview_json(
        &prepare_replace_text_change(
            &document_map,
            &ReplaceTextCommand {
                document_id: "document-123".into(),
                target: ReplaceTarget::Text {
                    old_text: "Details".into(),
                    match_number: None,
                    all: false,
                },
                new_text: "Specifics".into(),
                tab_id: Some("Details".into()),
                suggest: true,
                dry_run: true,
                json: true,
                required_revision_id: None,
            },
        )
        .unwrap(),
    );
    let requests = &replace["requestBody"]["requests"];
    assert_eq!(
        requests[0]["deleteContentRange"]["range"],
        json!({ "startIndex": 1, "endIndex": 8, "tabId": "t.details" })
    );
    assert_eq!(
        requests[1]["insertText"]["location"],
        json!({ "index": 1, "tabId": "t.details" })
    );

    let comment = preview_json(
        &prepare_create_comment_change(
            &document_map,
            &CreateCommentCommand {
                document_id: "document-123".into(),
                content: "Check this".into(),
                selector: RangeSelector::Text {
                    text: "Details".into(),
                    match_number: None,
                },
                tab_id: Some("Details".into()),
                dry_run: true,
                json: true,
                required_revision_id: None,
            },
        )
        .unwrap(),
    );
    assert_eq!(
        comment["requestBody"]["requests"][0]["insertComment"]["range"],
        json!({ "startIndex": 1, "endIndex": 8, "tabId": "t.details" })
    );
}

#[test]
fn edits_without_a_selected_tab_keep_their_request_shape() {
    let document_map =
        build_document_map(&scope_document_to_tab(&tabbed_document(), None).unwrap());

    let insert = preview_json(
        &prepare_insert_text_change(
            &document_map,
            &InsertTextCommand {
                document_id: "document-123".into(),
                text: "New ".into(),
                selector: InsertTextSelector::Index(1),
                tab_id: None,
                suggest: false,
                dry_run: true,
                json: true,
                required_revision_id: None,
            },
        )
        .unwrap(),
    );
    assert_eq!(
        insert["requestBody"]["requests"][0]["insertText"]["location"],
        json!({ "index": 1 })
    );
}
