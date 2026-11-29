use crate::commands::CommandContext;
use chrono::{Duration, Utc};
use wiremock::matchers::{header, method, path, query_param};
use wiremock::{Match, Mock, MockServer, Request, ResponseTemplate};

use crate::auth::account::{AccountStore, Token};
use crate::auth::client::AuthClient;
use crate::auth::config::{Config, OAuthAppConfig, OAuthAppType, SettingsConfig};
use crate::auth::state::{
    load_runtime_state_from_path, resource_key, save_runtime_state_to_path, RuntimeState,
};
use crate::auth::testing::MemoryStore;
use crate::drive::{
    CreateCommentOptions, CreateCommentReplyOptions, CreateFileOptions, CreatedFileKind,
    DeleteCommentOptions, DriveFile, ListCommentsOptions, OfficeConversionOptions,
    OfficeConversionTarget, ResolveCommentOptions, UpdateCommentOptions, UpdateFileContentOptions,
    DRIVE_SCOPE,
};

use super::drive::*;
use super::drive_folder_upload::{run_folder_upload_to, FolderUploadRequest};
use crate::drive::DRIVE_FOLDER_MIME_TYPE;

const SINGLE_PAGE_RESPONSE: &str =
    include_str!("../../tests/fixtures/drive/files_page_single.json");
const FIRST_PAGE_RESPONSE: &str = include_str!("../../tests/fixtures/drive/files_page_first.json");
const SECOND_PAGE_RESPONSE: &str =
    include_str!("../../tests/fixtures/drive/files_page_second.json");
const FOLDER_SINGLE_PAGE_RESPONSE: &str = r#"{
  "kind": "drive#fileList",
  "files": [
    {
      "id": "folder-1",
      "name": "Projects",
      "parents": ["root"],
      "mimeType": "application/vnd.google-apps.folder",
      "modifiedTime": "2026-06-24T11:15:00.000Z"
    }
  ]
}"#;
const FOLDER_FIRST_PAGE_RESPONSE: &str = r#"{
  "kind": "drive#fileList",
  "nextPageToken": "token-2",
  "files": [
    {
      "id": "folder-1",
      "name": "First",
      "parents": ["root"],
      "mimeType": "application/vnd.google-apps.folder",
      "modifiedTime": "2026-06-24T11:15:00.000Z"
    }
  ]
}"#;
const FOLDER_SECOND_PAGE_RESPONSE: &str = r#"{
  "kind": "drive#fileList",
  "files": [
    {
      "id": "folder-2",
      "name": "Second",
      "parents": ["root"],
      "mimeType": "application/vnd.google-apps.folder",
      "modifiedTime": "2026-06-24T11:16:00.000Z"
    }
  ]
}"#;
const BROWSE_MIXED_RESPONSE: &str = r#"{
  "kind": "drive#fileList",
  "files": [
    {
      "id": "file-z",
      "name": "Zeta",
      "parents": ["root"],
      "mimeType": "text/plain",
      "modifiedTime": "2026-06-24T12:00:00.000Z"
    },
    {
      "id": "folder-b",
      "name": "Beta",
      "parents": ["root"],
      "mimeType": "application/vnd.google-apps.folder",
      "modifiedTime": "2026-06-24T11:00:00.000Z"
    },
    {
      "id": "folder-a",
      "name": "Alpha",
      "parents": ["root"],
      "mimeType": "application/vnd.google-apps.folder",
      "modifiedTime": "2026-06-24T10:00:00.000Z"
    },
    {
      "id": "file-a",
      "name": "Archive",
      "parents": ["root"],
      "mimeType": "application/pdf",
      "modifiedTime": "2026-06-24T09:00:00.000Z"
    }
  ]
}"#;
const BROWSE_FIRST_PAGE_RESPONSE: &str = r#"{
  "kind": "drive#fileList",
  "nextPageToken": "token-2",
  "files": [
    {
      "id": "folder-1",
      "name": "Projects",
      "parents": ["root"],
      "mimeType": "application/vnd.google-apps.folder",
      "modifiedTime": "2026-06-24T11:15:00.000Z"
    }
  ]
}"#;
const BROWSE_SECOND_PAGE_RESPONSE: &str = r#"{
  "kind": "drive#fileList",
  "files": [
    {
      "id": "file-2",
      "name": "Notes",
      "parents": ["root"],
      "mimeType": "text/plain",
      "modifiedTime": "2026-06-24T11:16:00.000Z"
    }
  ]
}"#;

pub(super) fn test_config() -> Config {
    Config {
        oauth_app: Some(OAuthAppConfig {
            client_id: "client-123".into(),
            client_secret: "secret-456".into(),
            app_type: OAuthAppType::Desktop,
        }),
        settings: Some(SettingsConfig {
            active_account: Some("alice@example.com".into()),
            output: None,
            telemetry: None,
            send_mail: None,
        }),
        accounts: vec!["alice@example.com".into()],
    }
}

pub(super) fn drive_token() -> Token {
    Token {
        access_token: "drive-access".into(),
        refresh_token: "refresh-123".into(),
        expiry: Utc::now() + Duration::hours(1),
        scopes: vec![DRIVE_SCOPE.into()],
    }
}

pub(super) fn test_client(store: &MemoryStore) -> AuthClient<'_, MemoryStore> {
    store
        .save_token("alice@example.com", &drive_token())
        .unwrap();
    AuthClient::from_config(test_config(), store, None).unwrap()
}

fn scoped_drive_token(access_token: &str) -> Token {
    Token {
        access_token: access_token.into(),
        refresh_token: "refresh-123".into(),
        expiry: Utc::now() + Duration::hours(1),
        scopes: vec![DRIVE_SCOPE.into()],
    }
}

fn multi_account_config() -> Config {
    Config {
        oauth_app: Some(OAuthAppConfig {
            client_id: "client-123".into(),
            client_secret: "secret-456".into(),
            app_type: OAuthAppType::Desktop,
        }),
        settings: Some(SettingsConfig {
            active_account: Some("alice@example.com".into()),
            output: None,
            telemetry: None,
            send_mail: None,
        }),
        accounts: vec![
            "alice@example.com".into(),
            "bob@example.com".into(),
            "carol@example.com".into(),
        ],
    }
}

fn multi_account_store() -> MemoryStore {
    let store = MemoryStore::default();
    store
        .save_token("alice@example.com", &scoped_drive_token("alice-access"))
        .unwrap();
    store
        .save_token("bob@example.com", &scoped_drive_token("bob-access"))
        .unwrap();
    store
        .save_token("carol@example.com", &scoped_drive_token("carol-access"))
        .unwrap();
    store
}

struct BodyContains(&'static [u8]);

impl Match for BodyContains {
    fn matches(&self, request: &Request) -> bool {
        request
            .body
            .windows(self.0.len())
            .any(|chunk| chunk == self.0)
    }
}

#[test]
fn write_ndjson_uses_drive_api_field_names() {
    let mut out = Vec::new();
    write_ndjson(
        &[DriveFile {
            name: "Roadmap".into(),
            id: "file-1".into(),
            parent_ids: vec!["folder-123".into(), "folder-456".into()],
            mime_type: "application/vnd.google-apps.document".into(),
            modified_time: "2026-06-24T10:15:00.000Z".into(),
        }],
        &mut out,
    )
    .unwrap();

    let rendered = String::from_utf8(out).unwrap();
    assert_eq!(
        rendered,
        "{\"name\":\"Roadmap\",\"id\":\"file-1\",\"parentIds\":[\"folder-123\",\"folder-456\"],\"mimeType\":\"application/vnd.google-apps.document\",\"modifiedTime\":\"2026-06-24T10:15:00.000Z\"}\n"
    );
}

#[test]
fn compose_comment_content_prefixes_mentions() {
    assert_eq!(
        compose_comment_content(
            "👀 Please review this.",
            &[
                "reviewer@example.com".to_string(),
                "owner@example.com".to_string(),
            ],
        ),
        "@reviewer@example.com @owner@example.com 👀 Please review this."
    );
}

#[tokio::test]
async fn run_comment_create_outputs_the_created_comment_json() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/drive/v3/files/document-123/comments"))
        .and(BodyContains(
            "\"content\":\"@reviewer@example.com 👀 Please review this.\"".as_bytes(),
        ))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "id": "comment-789",
            "content": "@reviewer@example.com 👀 Please review this."
        })))
        .expect(1)
        .mount(&server)
        .await;

    let store = MemoryStore::default();
    store
        .save_token("alice@example.com", &drive_token())
        .unwrap();
    let options = CreateCommentOptions::new(
        "document-123",
        "@reviewer@example.com 👀 Please review this.",
    )
    .with_files_url(format!("{}/drive/v3/files", server.uri()));
    let mut out = Vec::new();

    run_comment_create_unified_to(
        &CommandContext::new(&test_config(), &store, None, None),
        options,
        &mut out,
    )
    .await
    .unwrap();

    assert_eq!(
        String::from_utf8(out).unwrap(),
        "{\"content\":\"@reviewer@example.com 👀 Please review this.\",\"id\":\"comment-789\"}\n"
    );
}

#[tokio::test]
async fn run_comment_edit_outputs_the_updated_comment_json() {
    let server = MockServer::start().await;
    Mock::given(method("PATCH"))
        .and(path("/drive/v3/files/document-123/comments/comment-456"))
        .and(BodyContains(
            "\"content\":\"@reviewer@example.com ✏️ Updated comment.\"".as_bytes(),
        ))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "id": "comment-456",
            "content": "@reviewer@example.com ✏️ Updated comment."
        })))
        .expect(1)
        .mount(&server)
        .await;

    let store = MemoryStore::default();
    store
        .save_token("alice@example.com", &drive_token())
        .unwrap();
    let options = UpdateCommentOptions::new(
        "document-123",
        "comment-456",
        "@reviewer@example.com ✏️ Updated comment.",
    )
    .with_files_url(format!("{}/drive/v3/files", server.uri()));
    let mut out = Vec::new();

    run_comment_edit_unified_to(
        &CommandContext::new(&test_config(), &store, None, None),
        options,
        &mut out,
    )
    .await
    .unwrap();

    assert_eq!(
        String::from_utf8(out).unwrap(),
        "{\"content\":\"@reviewer@example.com ✏️ Updated comment.\",\"id\":\"comment-456\"}\n"
    );
}

#[tokio::test]
async fn run_comment_delete_outputs_machine_readable_confirmation() {
    let server = MockServer::start().await;
    Mock::given(method("DELETE"))
        .and(path("/drive/v3/files/document-123/comments/comment-456"))
        .respond_with(ResponseTemplate::new(204))
        .expect(1)
        .mount(&server)
        .await;

    let store = MemoryStore::default();
    store
        .save_token("alice@example.com", &drive_token())
        .unwrap();
    let options = DeleteCommentOptions::new("document-123", "comment-456")
        .with_files_url(format!("{}/drive/v3/files", server.uri()));
    let mut out = Vec::new();

    run_comment_delete_unified_to(
        &CommandContext::new(&test_config(), &store, None, None),
        options,
        &mut out,
    )
    .await
    .unwrap();

    assert_eq!(
        String::from_utf8(out).unwrap(),
        "{\"commentId\":\"comment-456\",\"deleted\":true}\n"
    );
}

#[tokio::test]
async fn run_comment_resolve_outputs_the_resolution_reply_json() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path(
            "/drive/v3/files/document-123/comments/comment-456/replies",
        ))
        .and(BodyContains(
            "\"action\":\"resolve\",\"content\":\"✅ Addressed.\"".as_bytes(),
        ))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "id": "reply-789",
            "action": "resolve",
            "content": "✅ Addressed."
        })))
        .expect(1)
        .mount(&server)
        .await;

    let store = MemoryStore::default();
    store
        .save_token("alice@example.com", &drive_token())
        .unwrap();
    let options = ResolveCommentOptions::new("document-123", "comment-456")
        .with_content("✅ Addressed.")
        .with_files_url(format!("{}/drive/v3/files", server.uri()));
    let mut out = Vec::new();

    run_comment_resolve_unified_to(
        &CommandContext::new(&test_config(), &store, None, None),
        options,
        &mut out,
    )
    .await
    .unwrap();

    assert_eq!(
        String::from_utf8(out).unwrap(),
        "{\"action\":\"resolve\",\"content\":\"✅ Addressed.\",\"id\":\"reply-789\"}\n"
    );
}

#[tokio::test]
async fn run_comments_outputs_one_json_document_with_nested_replies() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/drive/v3/files/document-123/comments"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "comments": [{
                "id": "comment-123",
                "resolved": false,
                "replies": [{"id": "reply-123", "content": "Done."}]
            }]
        })))
        .expect(1)
        .mount(&server)
        .await;

    let store = MemoryStore::default();
    store
        .save_token("alice@example.com", &drive_token())
        .unwrap();
    let options = ListCommentsOptions::new("document-123")
        .with_files_url(format!("{}/drive/v3/files", server.uri()));
    let mut out = Vec::new();

    run_comments_unified_to(
        &CommandContext::new(&test_config(), &store, None, None),
        options,
        &mut out,
    )
    .await
    .unwrap();

    assert_eq!(
        String::from_utf8(out).unwrap(),
        "{\"comments\":[{\"id\":\"comment-123\",\"replies\":[{\"content\":\"Done.\",\"id\":\"reply-123\"}],\"resolved\":false}]}\n"
    );
}

#[tokio::test]
async fn run_comments_preserves_empty_reply_and_mention_arrays() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/drive/v3/files/document-123/comments"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "comments": [{
                "id": "comment-123",
                "mentionedEmailAddresses": [],
                "replies": []
            }]
        })))
        .expect(1)
        .mount(&server)
        .await;

    let store = MemoryStore::default();
    store
        .save_token("alice@example.com", &drive_token())
        .unwrap();
    let options = ListCommentsOptions::new("document-123")
        .with_files_url(format!("{}/drive/v3/files", server.uri()));
    let mut out = Vec::new();

    run_comments_unified_to(
        &CommandContext::new(&test_config(), &store, None, None),
        options,
        &mut out,
    )
    .await
    .unwrap();

    assert_eq!(
        String::from_utf8(out).unwrap(),
        "{\"comments\":[{\"id\":\"comment-123\",\"mentionedEmailAddresses\":[],\"replies\":[]}]}\n"
    );
}

#[tokio::test]
async fn run_comments_falls_back_and_maps_the_file_account() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/drive/v3/files/document-123/comments"))
        .and(header("authorization", "Bearer alice-access"))
        .respond_with(ResponseTemplate::new(403).set_body_string("denied for alice"))
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/drive/v3/files/document-123/comments"))
        .and(header("authorization", "Bearer bob-access"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "comments": [{"id": "comment-123", "resolved": false}]
        })))
        .expect(1)
        .mount(&server)
        .await;

    let config = multi_account_config();
    let store = multi_account_store();
    let temp_dir = tempfile::tempdir().unwrap();
    let state_path = temp_dir.path().join("state.toml");
    let options = ListCommentsOptions::new("document-123")
        .with_files_url(format!("{}/drive/v3/files", server.uri()));
    let mut out = Vec::new();

    run_comments_unified_to(
        &CommandContext::new(&config, &store, None, Some(&state_path)),
        options,
        &mut out,
    )
    .await
    .unwrap();

    assert_eq!(
        load_runtime_state_from_path(&state_path)
            .unwrap()
            .account_for_resource(&resource_key("drive", "document-123")),
        Some("bob@example.com")
    );
}

#[tokio::test]
async fn run_comment_reply_outputs_the_created_reply_json() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path(
            "/drive/v3/files/document-123/comments/comment-456/replies",
        ))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "id": "reply-789",
            "content": "Updated as requested."
        })))
        .expect(1)
        .mount(&server)
        .await;

    let store = MemoryStore::default();
    store
        .save_token("alice@example.com", &drive_token())
        .unwrap();
    let options =
        CreateCommentReplyOptions::new("document-123", "comment-456", "Updated as requested.")
            .with_files_url(format!("{}/drive/v3/files", server.uri()));
    let mut out = Vec::new();

    run_comment_reply_unified_to(
        &CommandContext::new(&test_config(), &store, None, None),
        options,
        &mut out,
    )
    .await
    .unwrap();

    assert_eq!(
        String::from_utf8(out).unwrap(),
        "{\"content\":\"Updated as requested.\",\"id\":\"reply-789\"}\n"
    );
}

#[test]
fn write_table_includes_expected_columns() {
    let mut out = Vec::new();
    let mut wrote_header = false;
    write_table(
        &[DriveFile {
            name: "Roadmap".into(),
            id: "file-1".into(),
            parent_ids: vec!["folder-123".into(), "folder-456".into()],
            mime_type: "application/vnd.google-apps.document".into(),
            modified_time: "2026-06-24T10:15:00.000Z".into(),
        }],
        &mut out,
        &mut wrote_header,
    )
    .unwrap();

    let rendered = String::from_utf8(out).unwrap();
    assert!(rendered.contains("NAME\tFILE ID\tPARENT FOLDER IDS\tMIME TYPE\tMODIFIED"));
    assert!(rendered
        .contains("Roadmap\tfile-1\tfolder-123,folder-456\tapplication/vnd.google-apps.document"));
}

#[test]
fn write_folder_table_includes_expected_columns() {
    let mut out = Vec::new();
    let mut wrote_header = false;
    write_folder_table(
        &[DriveFile {
            name: "Projects".into(),
            id: "folder-1".into(),
            parent_ids: vec!["root".into()],
            mime_type: "application/vnd.google-apps.folder".into(),
            modified_time: "2026-06-24T11:15:00.000Z".into(),
        }],
        &mut out,
        &mut wrote_header,
    )
    .unwrap();

    let rendered = String::from_utf8(out).unwrap();
    assert!(rendered.contains("NAME\tFOLDER ID\tPARENT FOLDER IDS\tMODIFIED"));
    assert!(rendered.contains("Projects\tfolder-1\troot\t2026-06-24T11:15:00.000Z"));
    assert!(!rendered.contains("MIME TYPE"));
}

#[test]
fn write_docs_table_uses_document_id_header() {
    let mut out = Vec::new();
    let mut wrote_header = false;
    write_docs_table(
        &[DriveFile {
            name: "Roadmap".into(),
            id: "doc-1".into(),
            parent_ids: vec!["folder-123".into()],
            mime_type: "application/vnd.google-apps.document".into(),
            modified_time: "2026-06-24T10:15:00.000Z".into(),
        }],
        &mut out,
        &mut wrote_header,
    )
    .unwrap();

    let rendered = String::from_utf8(out).unwrap();
    assert_eq!(
        rendered,
        "NAME\tDOCUMENT ID\tPARENT FOLDER IDS\tMODIFIED\nRoadmap\tdoc-1\tfolder-123\t2026-06-24T10:15:00.000Z\n"
    );
}

#[test]
fn write_sheets_table_uses_spreadsheet_id_header() {
    let mut out = Vec::new();
    let mut wrote_header = false;
    write_sheets_table(
        &[DriveFile {
            name: "Budget".into(),
            id: "sheet-1".into(),
            parent_ids: vec!["folder-123".into()],
            mime_type: "application/vnd.google-apps.spreadsheet".into(),
            modified_time: "2026-06-24T12:15:00.000Z".into(),
        }],
        &mut out,
        &mut wrote_header,
    )
    .unwrap();

    let rendered = String::from_utf8(out).unwrap();
    assert_eq!(
        rendered,
        "NAME\tSPREADSHEET ID\tPARENT FOLDER IDS\tMODIFIED\nBudget\tsheet-1\tfolder-123\t2026-06-24T12:15:00.000Z\n"
    );
}

#[test]
fn write_browse_table_includes_type_and_blanks_folder_mime_type() {
    let mut out = Vec::new();
    let mut wrote_header = false;
    write_browse_table(
        &[
            DriveFile {
                name: "Projects".into(),
                id: "folder-1".into(),
                parent_ids: vec!["root".into()],
                mime_type: "application/vnd.google-apps.folder".into(),
                modified_time: "2026-06-24T11:15:00.000Z".into(),
            },
            DriveFile {
                name: "Roadmap".into(),
                id: "file-1".into(),
                parent_ids: vec!["root".into()],
                mime_type: "application/vnd.google-apps.document".into(),
                modified_time: "2026-06-24T10:15:00.000Z".into(),
            },
        ],
        &mut out,
        &mut wrote_header,
    )
    .unwrap();

    let rendered = String::from_utf8(out).unwrap();
    assert!(rendered.contains("TYPE\tNAME\tID\tMIME TYPE\tMODIFIED"));
    assert!(rendered.contains("folder\tProjects\tfolder-1\t\t2026-06-24T11:15:00.000Z"));
    assert!(rendered.contains(
        "file\tRoadmap\tfile-1\tapplication/vnd.google-apps.document\t2026-06-24T10:15:00.000Z"
    ));
}

#[test]
fn sort_browse_items_orders_folders_first_then_files_by_name() {
    let mut files = vec![
        DriveFile {
            name: "Zeta".into(),
            id: "file-z".into(),
            parent_ids: vec![],
            mime_type: "text/plain".into(),
            modified_time: "2026-06-24T12:00:00.000Z".into(),
        },
        DriveFile {
            name: "Beta".into(),
            id: "folder-b".into(),
            parent_ids: vec![],
            mime_type: "application/vnd.google-apps.folder".into(),
            modified_time: "2026-06-24T11:00:00.000Z".into(),
        },
        DriveFile {
            name: "Alpha".into(),
            id: "folder-a".into(),
            parent_ids: vec![],
            mime_type: "application/vnd.google-apps.folder".into(),
            modified_time: "2026-06-24T10:00:00.000Z".into(),
        },
        DriveFile {
            name: "Archive".into(),
            id: "file-a".into(),
            parent_ids: vec![],
            mime_type: "application/pdf".into(),
            modified_time: "2026-06-24T09:00:00.000Z".into(),
        },
    ];

    sort_browse_items(&mut files);

    let ordered_ids: Vec<_> = files.iter().map(|file| file.id.as_str()).collect();
    assert_eq!(
        ordered_ids,
        vec!["folder-a", "folder-b", "file-a", "file-z"]
    );
}

#[test]
fn json_flag_overrides_table_default() {
    assert!(should_emit_json(true, false));
}

#[test]
fn config_output_json_flips_default_output() {
    assert!(should_emit_json(false, true));
}

#[tokio::test]
async fn run_ls_defaults_to_drive_root_and_renders_mixed_table() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/drive/v3/files"))
        .and(header("authorization", "Bearer drive-access"))
        .and(query_param("pageSize", "50"))
        .and(query_param("q", "'root' in parents and trashed = false"))
        .respond_with(ResponseTemplate::new(200).set_body_string(BROWSE_MIXED_RESPONSE))
        .expect(1)
        .mount(&server)
        .await;

    let store = MemoryStore::default();
    let client = test_client(&store);
    let mut out = Vec::new();
    let mut err = Vec::new();
    let files_url = format!("{}/drive/v3/files", server.uri());

    run_list_items_to(
        &client,
        &DriveListRequest::in_folder(DriveListKind::Browse, None, false, None),
        false,
        false,
        &mut out,
        &mut err,
        Some(&files_url),
    )
    .await
    .unwrap();

    let rendered = String::from_utf8(out).unwrap();
    assert_eq!(
        rendered,
        "TYPE\tNAME\tID\tMIME TYPE\tMODIFIED\nfolder\tAlpha\tfolder-a\t\t2026-06-24T10:00:00.000Z\nfolder\tBeta\tfolder-b\t\t2026-06-24T11:00:00.000Z\nfile\tArchive\tfile-a\tapplication/pdf\t2026-06-24T09:00:00.000Z\nfile\tZeta\tfile-z\ttext/plain\t2026-06-24T12:00:00.000Z\n"
    );
    assert!(err.is_empty());
}

#[tokio::test]
async fn run_ls_filters_to_folder_when_requested() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/drive/v3/files"))
        .and(header("authorization", "Bearer drive-access"))
        .and(query_param("pageSize", "50"))
        .and(query_param(
            "q",
            "'folder-123' in parents and trashed = false",
        ))
        .respond_with(ResponseTemplate::new(200).set_body_string(BROWSE_MIXED_RESPONSE))
        .expect(1)
        .mount(&server)
        .await;

    let store = MemoryStore::default();
    let client = test_client(&store);
    let mut out = Vec::new();
    let mut err = Vec::new();
    let files_url = format!("{}/drive/v3/files", server.uri());

    run_list_items_to(
        &client,
        &DriveListRequest::in_folder(
            DriveListKind::Browse,
            None,
            false,
            Some("folder-123".into()),
        ),
        false,
        false,
        &mut out,
        &mut err,
        Some(&files_url),
    )
    .await
    .unwrap();

    let rendered = String::from_utf8(out).unwrap();
    assert!(rendered.contains("folder\tAlpha\tfolder-a\t\t"));
    assert!(rendered.contains("file\tArchive\tfile-a\tapplication/pdf"));
    assert!(err.is_empty());
}

#[tokio::test]
async fn run_ls_emits_ndjson_with_drive_native_mime_type_field() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/drive/v3/files"))
        .and(query_param("q", "'root' in parents and trashed = false"))
        .respond_with(ResponseTemplate::new(200).set_body_string(BROWSE_MIXED_RESPONSE))
        .expect(1)
        .mount(&server)
        .await;

    let store = MemoryStore::default();
    let client = test_client(&store);
    let mut out = Vec::new();
    let mut err = Vec::new();
    let files_url = format!("{}/drive/v3/files", server.uri());

    run_list_items_to(
        &client,
        &DriveListRequest::in_folder(DriveListKind::Browse, None, false, None),
        true,
        false,
        &mut out,
        &mut err,
        Some(&files_url),
    )
    .await
    .unwrap();

    let rendered = String::from_utf8(out).unwrap();
    assert!(rendered.contains("\"parents\":[\"root\"]"));
    assert!(!rendered.contains("\"parentIds\""));
    assert!(rendered.contains("\"mimeType\":\"application/vnd.google-apps.folder\""));
    assert!(rendered.contains("\"mimeType\":\"application/pdf\""));
    assert!(rendered.starts_with(
        "{\"name\":\"Alpha\",\"id\":\"folder-a\",\"parents\":[\"root\"],\"mimeType\""
    ));
    assert!(err.is_empty());
}

#[tokio::test]
async fn run_ls_all_lists_following_pages_and_reports_progress() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/drive/v3/files"))
        .and(query_param("pageSize", "2"))
        .and(query_param("q", "'root' in parents and trashed = false"))
        .respond_with(ResponseTemplate::new(200).set_body_string(BROWSE_FIRST_PAGE_RESPONSE))
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/drive/v3/files"))
        .and(query_param("pageSize", "1"))
        .and(query_param("pageToken", "token-2"))
        .and(query_param("q", "'root' in parents and trashed = false"))
        .respond_with(ResponseTemplate::new(200).set_body_string(BROWSE_SECOND_PAGE_RESPONSE))
        .expect(1)
        .mount(&server)
        .await;

    let store = MemoryStore::default();
    let client = test_client(&store);
    let mut out = Vec::new();
    let mut err = Vec::new();
    let files_url = format!("{}/drive/v3/files", server.uri());

    run_list_items_to(
        &client,
        &DriveListRequest::in_folder(DriveListKind::Browse, Some(2), true, None),
        false,
        false,
        &mut out,
        &mut err,
        Some(&files_url),
    )
    .await
    .unwrap();

    let rendered = String::from_utf8(out).unwrap();
    assert!(rendered.contains("folder\tProjects\tfolder-1\t\t"));
    assert!(rendered.contains("file\tNotes\tfile-2\ttext/plain"));
    assert_eq!(
        String::from_utf8(err).unwrap(),
        "Listed 1 items...\nListed 2 items...\n"
    );
}

#[tokio::test]
async fn run_list_uses_json_when_config_default_requests_json() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/drive/v3/files"))
        .and(header("authorization", "Bearer drive-access"))
        .and(query_param("pageSize", "50"))
        .respond_with(ResponseTemplate::new(200).set_body_string(SINGLE_PAGE_RESPONSE))
        .expect(1)
        .mount(&server)
        .await;

    let store = MemoryStore::default();
    let client = test_client(&store);
    let mut out = Vec::new();
    let mut err = Vec::new();
    let files_url = format!("{}/drive/v3/files", server.uri());

    run_list_items_to(
        &client,
        &DriveListRequest::in_folder(DriveListKind::Files, None, false, None),
        true,
        false,
        &mut out,
        &mut err,
        Some(&files_url),
    )
    .await
    .unwrap();

    assert_eq!(
        String::from_utf8(out).unwrap(),
        "{\"name\":\"Roadmap\",\"id\":\"file-1\",\"parentIds\":[],\"mimeType\":\"application/vnd.google-apps.document\",\"modifiedTime\":\"2026-06-24T10:15:00.000Z\"}\n"
    );
    assert!(err.is_empty());
}

#[tokio::test]
async fn run_list_filters_to_folder_when_requested() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/drive/v3/files"))
        .and(header("authorization", "Bearer drive-access"))
        .and(query_param("pageSize", "50"))
        .and(query_param(
            "q",
            "'folder-123' in parents and mimeType != 'application/vnd.google-apps.folder' and trashed = false",
        ))
        .respond_with(ResponseTemplate::new(200).set_body_string(SINGLE_PAGE_RESPONSE))
        .expect(1)
        .mount(&server)
        .await;

    let store = MemoryStore::default();
    let client = test_client(&store);
    let mut out = Vec::new();
    let mut err = Vec::new();
    let files_url = format!("{}/drive/v3/files", server.uri());

    run_list_items_to(
        &client,
        &DriveListRequest::in_folder(DriveListKind::Files, None, false, Some("folder-123".into())),
        false,
        false,
        &mut out,
        &mut err,
        Some(&files_url),
    )
    .await
    .unwrap();

    let rendered = String::from_utf8(out).unwrap();
    assert!(rendered.contains("Roadmap\tfile-1\t"));
    assert!(err.is_empty());
}

#[tokio::test]
async fn run_folder_list_defaults_to_drive_root() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/drive/v3/files"))
        .and(header("authorization", "Bearer drive-access"))
        .and(query_param("pageSize", "50"))
        .and(query_param(
            "q",
            "'root' in parents and mimeType = 'application/vnd.google-apps.folder' and trashed = false",
        ))
        .respond_with(ResponseTemplate::new(200).set_body_string(FOLDER_SINGLE_PAGE_RESPONSE))
        .expect(1)
        .mount(&server)
        .await;

    let store = MemoryStore::default();
    let client = test_client(&store);
    let mut out = Vec::new();
    let mut err = Vec::new();
    let files_url = format!("{}/drive/v3/files", server.uri());

    run_list_items_to(
        &client,
        &DriveListRequest::in_folder(DriveListKind::Folders, None, false, None),
        false,
        false,
        &mut out,
        &mut err,
        Some(&files_url),
    )
    .await
    .unwrap();

    let rendered = String::from_utf8(out).unwrap();
    assert!(rendered.contains("NAME\tFOLDER ID\tPARENT FOLDER IDS\tMODIFIED"));
    assert!(rendered.contains("Projects\tfolder-1\troot\t2026-06-24T11:15:00.000Z"));
    assert!(err.is_empty());
}

#[tokio::test]
async fn run_folder_list_filters_to_parent_when_requested() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/drive/v3/files"))
        .and(header("authorization", "Bearer drive-access"))
        .and(query_param("pageSize", "50"))
        .and(query_param(
            "q",
            "'folder-123' in parents and mimeType = 'application/vnd.google-apps.folder' and trashed = false",
        ))
        .respond_with(ResponseTemplate::new(200).set_body_string(FOLDER_SINGLE_PAGE_RESPONSE))
        .expect(1)
        .mount(&server)
        .await;

    let store = MemoryStore::default();
    let client = test_client(&store);
    let mut out = Vec::new();
    let mut err = Vec::new();
    let files_url = format!("{}/drive/v3/files", server.uri());

    run_list_items_to(
        &client,
        &DriveListRequest::in_folder(
            DriveListKind::Folders,
            None,
            false,
            Some("folder-123".into()),
        ),
        false,
        false,
        &mut out,
        &mut err,
        Some(&files_url),
    )
    .await
    .unwrap();

    let rendered = String::from_utf8(out).unwrap();
    assert!(rendered.contains("Projects\tfolder-1\troot\t"));
    assert!(err.is_empty());
}

#[tokio::test]
async fn run_folder_list_emits_ndjson_with_parent_ids() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/drive/v3/files"))
        .and(header("authorization", "Bearer drive-access"))
        .and(query_param("pageSize", "50"))
        .and(query_param(
            "q",
            "'root' in parents and mimeType = 'application/vnd.google-apps.folder' and trashed = false",
        ))
        .respond_with(ResponseTemplate::new(200).set_body_string(FOLDER_SINGLE_PAGE_RESPONSE))
        .expect(1)
        .mount(&server)
        .await;

    let store = MemoryStore::default();
    let client = test_client(&store);
    let mut out = Vec::new();
    let mut err = Vec::new();
    let files_url = format!("{}/drive/v3/files", server.uri());

    run_list_items_to(
        &client,
        &DriveListRequest::in_folder(DriveListKind::Folders, None, false, None),
        true,
        false,
        &mut out,
        &mut err,
        Some(&files_url),
    )
    .await
    .unwrap();

    assert_eq!(
        String::from_utf8(out).unwrap(),
        "{\"name\":\"Projects\",\"id\":\"folder-1\",\"parentIds\":[\"root\"],\"mimeType\":\"application/vnd.google-apps.folder\",\"modifiedTime\":\"2026-06-24T11:15:00.000Z\"}\n"
    );
    assert!(err.is_empty());
}

#[tokio::test]
async fn run_folder_list_all_lists_following_pages_and_reports_progress() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/drive/v3/files"))
        .and(query_param("pageSize", "2"))
        .and(query_param(
            "q",
            "'root' in parents and mimeType = 'application/vnd.google-apps.folder' and trashed = false",
        ))
        .respond_with(ResponseTemplate::new(200).set_body_string(FOLDER_FIRST_PAGE_RESPONSE))
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/drive/v3/files"))
        .and(query_param("pageSize", "1"))
        .and(query_param("pageToken", "token-2"))
        .and(query_param(
            "q",
            "'root' in parents and mimeType = 'application/vnd.google-apps.folder' and trashed = false",
        ))
        .respond_with(ResponseTemplate::new(200).set_body_string(FOLDER_SECOND_PAGE_RESPONSE))
        .expect(1)
        .mount(&server)
        .await;

    let store = MemoryStore::default();
    let client = test_client(&store);
    let mut out = Vec::new();
    let mut err = Vec::new();
    let files_url = format!("{}/drive/v3/files", server.uri());

    run_list_items_to(
        &client,
        &DriveListRequest::in_folder(DriveListKind::Folders, Some(2), true, None),
        false,
        false,
        &mut out,
        &mut err,
        Some(&files_url),
    )
    .await
    .unwrap();

    let rendered = String::from_utf8(out).unwrap();
    assert!(rendered.contains("First\tfolder-1\troot\t"));
    assert!(rendered.contains("Second\tfolder-2\troot\t"));
    assert_eq!(
        String::from_utf8(err).unwrap(),
        "Listed 1 folders...\nListed 2 folders...\n"
    );
}

#[tokio::test]
async fn run_list_all_lists_following_pages_and_reports_progress() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/drive/v3/files"))
        .and(query_param("pageSize", "2"))
        .and(query_param(
            "q",
            "mimeType != 'application/vnd.google-apps.folder' and trashed = false",
        ))
        .respond_with(ResponseTemplate::new(200).set_body_string(FIRST_PAGE_RESPONSE))
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/drive/v3/files"))
        .and(query_param("pageSize", "1"))
        .and(query_param("pageToken", "token-2"))
        .and(query_param(
            "q",
            "mimeType != 'application/vnd.google-apps.folder' and trashed = false",
        ))
        .respond_with(ResponseTemplate::new(200).set_body_string(SECOND_PAGE_RESPONSE))
        .expect(1)
        .mount(&server)
        .await;

    let store = MemoryStore::default();
    let client = test_client(&store);
    let mut out = Vec::new();
    let mut err = Vec::new();
    let files_url = format!("{}/drive/v3/files", server.uri());

    run_list_items_to(
        &client,
        &DriveListRequest::in_folder(DriveListKind::Files, Some(2), true, None),
        false,
        false,
        &mut out,
        &mut err,
        Some(&files_url),
    )
    .await
    .unwrap();

    let rendered = String::from_utf8(out).unwrap();
    assert!(rendered.contains("First\tfile-1\t\ttext/plain"));
    assert!(rendered.contains("Second\tfile-2\t\ttext/plain"));
    assert_eq!(
        String::from_utf8(err).unwrap(),
        "Listed 1 files...\nListed 2 files...\n"
    );
}

#[tokio::test]
async fn run_list_limit_can_span_multiple_pages_without_all() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/drive/v3/files"))
        .and(query_param("pageSize", "2"))
        .and(query_param(
            "q",
            "mimeType != 'application/vnd.google-apps.folder' and trashed = false",
        ))
        .respond_with(ResponseTemplate::new(200).set_body_string(FIRST_PAGE_RESPONSE))
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/drive/v3/files"))
        .and(query_param("pageSize", "1"))
        .and(query_param("pageToken", "token-2"))
        .and(query_param(
            "q",
            "mimeType != 'application/vnd.google-apps.folder' and trashed = false",
        ))
        .respond_with(ResponseTemplate::new(200).set_body_string(SECOND_PAGE_RESPONSE))
        .expect(1)
        .mount(&server)
        .await;

    let store = MemoryStore::default();
    let client = test_client(&store);
    let mut out = Vec::new();
    let mut err = Vec::new();
    let files_url = format!("{}/drive/v3/files", server.uri());

    run_list_items_to(
        &client,
        &DriveListRequest::in_folder(DriveListKind::Files, Some(2), false, None),
        false,
        false,
        &mut out,
        &mut err,
        Some(&files_url),
    )
    .await
    .unwrap();

    let rendered = String::from_utf8(out).unwrap();
    assert!(rendered.contains("First\tfile-1\t\ttext/plain"));
    assert!(rendered.contains("Second\tfile-2\t\ttext/plain"));
    assert!(err.is_empty());
}

#[tokio::test]
async fn run_list_returns_clear_error_for_not_found_response() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/drive/v3/files"))
        .respond_with(ResponseTemplate::new(404).set_body_string("not found"))
        .expect(1)
        .mount(&server)
        .await;

    let store = MemoryStore::default();
    let client = test_client(&store);
    let mut out = Vec::new();
    let mut err = Vec::new();
    let files_url = format!("{}/drive/v3/files", server.uri());

    let result = run_list_items_to(
        &client,
        &DriveListRequest::in_folder(DriveListKind::Files, None, false, None),
        false,
        false,
        &mut out,
        &mut err,
        Some(&files_url),
    )
    .await;

    let message = format!("{:#}", result.unwrap_err());
    assert!(message.contains("failed to list Google Drive files"));
    assert!(message.contains("Google Drive resource was not found"));
    assert!(out.is_empty());
}

#[tokio::test]
async fn run_list_returns_clear_error_for_permission_denied_response() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/drive/v3/files"))
        .respond_with(ResponseTemplate::new(403).set_body_string("forbidden"))
        .expect(1)
        .mount(&server)
        .await;

    let store = MemoryStore::default();
    let client = test_client(&store);
    let mut out = Vec::new();
    let mut err = Vec::new();
    let files_url = format!("{}/drive/v3/files", server.uri());

    let result = run_list_items_to(
        &client,
        &DriveListRequest::in_folder(DriveListKind::Files, None, false, None),
        false,
        false,
        &mut out,
        &mut err,
        Some(&files_url),
    )
    .await;

    let message = format!("{:#}", result.unwrap_err());
    assert!(message.contains("failed to list Google Drive files"));
    assert!(message.contains("Google Drive permission denied"));
    assert!(out.is_empty());
}

#[tokio::test]
async fn run_move_replaces_existing_parents_and_prints_updated_parents() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/drive/v3/files/file-123"))
        .and(header("authorization", "Bearer drive-access"))
        .and(query_param("fields", "parents"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "parents": ["old-folder"]
        })))
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(method("PATCH"))
        .and(path("/drive/v3/files/file-123"))
        .and(query_param("addParents", "folder-456"))
        .and(query_param("removeParents", "old-folder"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "id": "file-123",
            "parents": ["folder-456"]
        })))
        .expect(1)
        .mount(&server)
        .await;

    let store = MemoryStore::default();
    let client = test_client(&store);
    let mut out = Vec::new();
    let files_url = format!("{}/drive/v3/files", server.uri());
    run_move_to(
        &client,
        "file-123".into(),
        "folder-456".into(),
        &mut out,
        Some(&files_url),
    )
    .await
    .unwrap();

    assert_eq!(String::from_utf8(out).unwrap(), "file-123\tfolder-456\n");
}

#[tokio::test]
async fn run_upload_prints_uploaded_file_id_and_url() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/upload/drive/v3/files"))
        .and(header("authorization", "Bearer drive-access"))
        .and(query_param("uploadType", "multipart"))
        .and(BodyContains(br#""name":"report.txt""#))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "id": "file-123",
            "webViewLink": "https://drive.google.com/file/d/file-123/view"
        })))
        .expect(1)
        .mount(&server)
        .await;

    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("report.txt");
    std::fs::write(&path, "hello drive").unwrap();
    let store = MemoryStore::default();
    let client = test_client(&store);
    let mut out = Vec::new();
    let upload_url = format!("{}/upload/drive/v3/files", server.uri());

    run_upload_to(&client, path, None, true, &mut out, Some(&upload_url))
        .await
        .unwrap();

    assert_eq!(
        String::from_utf8(out).unwrap(),
        "file-123\thttps://drive.google.com/file/d/file-123/view\n"
    );
}

#[tokio::test]
async fn run_mkdir_uses_parent_folder_account_and_prints_folder_location() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/drive/v3/files"))
        .and(header("authorization", "Bearer alice-access"))
        .and(query_param("supportsAllDrives", "true"))
        .and(BodyContains(br#""parents":["parent-folder-123"]"#))
        .respond_with(ResponseTemplate::new(403).set_body_string("denied for alice"))
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path("/drive/v3/files"))
        .and(header("authorization", "Bearer bob-access"))
        .and(query_param("supportsAllDrives", "true"))
        .and(BodyContains(br#""name":"Candidate CVs""#))
        .and(BodyContains(
            br#""mimeType":"application/vnd.google-apps.folder""#,
        ))
        .and(BodyContains(br#""parents":["parent-folder-123"]"#))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "id": "folder-456",
            "webViewLink": "https://drive.google.com/drive/folders/folder-456"
        })))
        .expect(1)
        .mount(&server)
        .await;

    let config = multi_account_config();
    let store = multi_account_store();
    let temp_dir = tempfile::tempdir().unwrap();
    let state_path = temp_dir.path().join("state.toml");
    let mut out = Vec::new();
    let options = CreateFileOptions::new(
        CreatedFileKind::Folder,
        "Candidate CVs",
        "parent-folder-123",
    )
    .with_files_url(format!("{}/drive/v3/files", server.uri()));

    run_create_file_unified_to(
        &CommandContext::new(&config, &store, None, Some(&state_path)),
        options,
        &mut out,
    )
    .await
    .unwrap();

    assert_eq!(
        String::from_utf8(out).unwrap(),
        "folder-456\thttps://drive.google.com/drive/folders/folder-456\n"
    );
    assert_eq!(
        load_runtime_state_from_path(&state_path)
            .unwrap()
            .account_for_resource(&resource_key("drive", "parent-folder-123")),
        Some("bob@example.com")
    );
}

#[tokio::test]
async fn run_create_file_prints_the_native_edit_url_for_a_document() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/drive/v3/files"))
        .and(BodyContains(
            br#""mimeType":"application/vnd.google-apps.document""#,
        ))
        .and(BodyContains(br#""parents":["parent-folder-123"]"#))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "id": "document-456",
            "webViewLink": "https://docs.google.com/document/d/document-456/edit?usp=drivesdk"
        })))
        .expect(1)
        .mount(&server)
        .await;

    let config = multi_account_config();
    let store = multi_account_store();
    let temp_dir = tempfile::tempdir().unwrap();
    let state_path = temp_dir.path().join("state.toml");
    let mut out = Vec::new();
    let options = CreateFileOptions::new(CreatedFileKind::Document, "Plan", "parent-folder-123")
        .with_files_url(format!("{}/drive/v3/files", server.uri()));

    run_create_file_unified_to(
        &CommandContext::new(&config, &store, None, Some(&state_path)),
        options,
        &mut out,
    )
    .await
    .unwrap();

    assert_eq!(
        String::from_utf8(out).unwrap(),
        "document-456\thttps://docs.google.com/document/d/document-456/edit\n"
    );
}

#[tokio::test]
async fn run_convert_uses_source_file_account_and_prints_document_id_and_url() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/drive/v3/files/office-document-123/copy"))
        .and(header("authorization", "Bearer alice-access"))
        .respond_with(ResponseTemplate::new(403).set_body_string("denied for alice"))
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path("/drive/v3/files/office-document-123/copy"))
        .and(header("authorization", "Bearer bob-access"))
        .and(query_param("supportsAllDrives", "true"))
        .and(BodyContains(
            br#""mimeType":"application/vnd.google-apps.document""#,
        ))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "id": "native-document-456",
            "webViewLink": "https://docs.google.com/document/d/native-document-456/edit"
        })))
        .expect(1)
        .mount(&server)
        .await;

    let config = multi_account_config();
    let store = multi_account_store();
    let temp_dir = tempfile::tempdir().unwrap();
    let state_path = temp_dir.path().join("state.toml");
    let mut out = Vec::new();
    let options =
        OfficeConversionOptions::new("office-document-123", OfficeConversionTarget::Document)
            .with_files_url(format!("{}/drive/v3/files", server.uri()));

    run_convert_unified_to(
        &CommandContext::new(&config, &store, None, Some(&state_path)),
        options,
        &mut out,
    )
    .await
    .unwrap();

    assert_eq!(
        String::from_utf8(out).unwrap(),
        "native-document-456\thttps://docs.google.com/document/d/native-document-456/edit\n"
    );
    assert_eq!(
        load_runtime_state_from_path(&state_path)
            .unwrap()
            .account_for_resource(&resource_key("drive", "office-document-123")),
        Some("bob@example.com")
    );
}

#[tokio::test]
async fn run_trash_uses_source_file_account_and_confirms_its_id() {
    let server = MockServer::start().await;
    Mock::given(method("PATCH"))
        .and(path("/drive/v3/files/office-document-123"))
        .and(header("authorization", "Bearer alice-access"))
        .respond_with(ResponseTemplate::new(403).set_body_string("denied for alice"))
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(method("PATCH"))
        .and(path("/drive/v3/files/office-document-123"))
        .and(header("authorization", "Bearer bob-access"))
        .and(query_param("supportsAllDrives", "true"))
        .and(BodyContains(br#""trashed":true"#))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "id": "office-document-123",
            "trashed": true
        })))
        .expect(1)
        .mount(&server)
        .await;

    let config = multi_account_config();
    let store = multi_account_store();
    let temp_dir = tempfile::tempdir().unwrap();
    let state_path = temp_dir.path().join("state.toml");
    let files_url = format!("{}/drive/v3/files", server.uri());
    let mut out = Vec::new();

    run_trash_unified_to(
        &CommandContext::new(&config, &store, None, Some(&state_path)),
        "office-document-123".into(),
        &mut out,
        Some(&files_url),
    )
    .await
    .unwrap();

    assert_eq!(
        String::from_utf8(out).unwrap(),
        "Trashed\toffice-document-123\n"
    );
    assert_eq!(
        load_runtime_state_from_path(&state_path)
            .unwrap()
            .account_for_resource(&resource_key("drive", "office-document-123")),
        Some("bob@example.com")
    );
}

#[tokio::test]
async fn run_download_unified_falls_back_on_target_access_failure_and_maps_success() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/drive/v3/files/file-123"))
        .and(header("authorization", "Bearer alice-access"))
        .and(query_param("fields", "name,mimeType"))
        .respond_with(ResponseTemplate::new(403).set_body_string("denied for alice"))
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/drive/v3/files/file-123"))
        .and(header("authorization", "Bearer bob-access"))
        .and(query_param("fields", "name,mimeType"))
        .respond_with(ResponseTemplate::new(404).set_body_string("missing for bob"))
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/drive/v3/files/file-123"))
        .and(header("authorization", "Bearer carol-access"))
        .and(query_param("fields", "name,mimeType"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "name": "download.txt",
            "mimeType": "text/plain"
        })))
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/drive/v3/files/file-123"))
        .and(header("authorization", "Bearer carol-access"))
        .and(query_param("alt", "media"))
        .respond_with(ResponseTemplate::new(200).set_body_bytes(b"hello drive".to_vec()))
        .expect(1)
        .mount(&server)
        .await;

    let config = multi_account_config();
    let store = multi_account_store();
    let temp_dir = tempfile::tempdir().unwrap();
    let state_path = temp_dir.path().join("state.toml");
    let output = temp_dir.path().join("download.txt");
    let files_url = format!("{}/drive/v3/files", server.uri());

    run_download_unified_to(
        &CommandContext::new(&config, &store, None, Some(&state_path)),
        "file-123".into(),
        Some(output.clone()),
        true,
        Some(&files_url),
    )
    .await
    .unwrap();

    assert_eq!(std::fs::read(output).unwrap(), b"hello drive");
    assert_eq!(
        load_runtime_state_from_path(&state_path)
            .unwrap()
            .account_for_resource(&resource_key("drive", "file-123")),
        Some("carol@example.com")
    );
}

#[tokio::test]
async fn run_download_unified_exports_a_native_google_document_as_word() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/drive/v3/files/document-123"))
        .and(query_param("fields", "name,mimeType"))
        .and(query_param("supportsAllDrives", "true"))
        .and(header("authorization", "Bearer drive-access"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "name": "Quarterly plan",
            "mimeType": "application/vnd.google-apps.document"
        })))
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/drive/v3/files/document-123/export"))
        .and(query_param(
            "mimeType",
            "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
        ))
        .and(header("authorization", "Bearer drive-access"))
        .respond_with(ResponseTemplate::new(200).set_body_bytes(b"PK\x03\x04word".to_vec()))
        .expect(1)
        .mount(&server)
        .await;

    let config = test_config();
    let store = MemoryStore::default();
    store
        .save_token("alice@example.com", &drive_token())
        .unwrap();
    let temp_dir = tempfile::tempdir().unwrap();
    let output = temp_dir.path().join("quarterly-plan.docx");
    let files_url = format!("{}/drive/v3/files", server.uri());

    run_download_unified_to(
        &CommandContext::new(&config, &store, None, None),
        "document-123".into(),
        Some(output.clone()),
        true,
        Some(&files_url),
    )
    .await
    .unwrap();

    assert_eq!(std::fs::read(output).unwrap(), b"PK\x03\x04word");
}

#[tokio::test]
async fn run_download_unified_exports_a_native_google_spreadsheet_as_excel() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/drive/v3/files/spreadsheet-123"))
        .and(query_param("fields", "name,mimeType"))
        .and(query_param("supportsAllDrives", "true"))
        .and(header("authorization", "Bearer drive-access"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "name": "Financial model",
            "mimeType": "application/vnd.google-apps.spreadsheet"
        })))
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/drive/v3/files/spreadsheet-123/export"))
        .and(query_param(
            "mimeType",
            "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        ))
        .and(header("authorization", "Bearer drive-access"))
        .respond_with(ResponseTemplate::new(200).set_body_bytes(b"PK\x03\x04excel".to_vec()))
        .expect(1)
        .mount(&server)
        .await;

    let config = test_config();
    let store = MemoryStore::default();
    store
        .save_token("alice@example.com", &drive_token())
        .unwrap();
    let temp_dir = tempfile::tempdir().unwrap();
    let output = temp_dir.path().join("financial-model.xlsx");
    let files_url = format!("{}/drive/v3/files", server.uri());

    run_download_unified_to(
        &CommandContext::new(&config, &store, None, None),
        "spreadsheet-123".into(),
        Some(output.clone()),
        true,
        Some(&files_url),
    )
    .await
    .unwrap();

    assert_eq!(std::fs::read(output).unwrap(), b"PK\x03\x04excel");
}

#[tokio::test]
async fn run_ls_files_without_target_stays_on_active_account_and_defaults_to_root() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/drive/v3/files"))
        .and(header("authorization", "Bearer alice-access"))
        .and(query_param(
            "q",
            "'root' in parents and mimeType != 'application/vnd.google-apps.folder' and trashed = false",
        ))
        .respond_with(ResponseTemplate::new(200).set_body_string(SINGLE_PAGE_RESPONSE))
        .expect(1)
        .mount(&server)
        .await;

    let config = multi_account_config();
    let store = multi_account_store();
    let mut out = Vec::new();
    let mut err = Vec::new();
    let files_url = format!("{}/drive/v3/files", server.uri());

    run_ls_command_to(
        &CommandContext::new(&config, &store, None, None),
        DriveListRequest {
            kind: DriveListKind::Files,
            limit: None,
            all: false,
            query: ListQuery {
                parent: None,
                name: None,
                show_all: false,
            },
        },
        false,
        true,
        &mut out,
        &mut err,
        Some(&files_url),
    )
    .await
    .unwrap();

    assert_eq!(
        String::from_utf8(out).unwrap(),
        "NAME\tFILE ID\tPARENT FOLDER IDS\tMIME TYPE\tMODIFIED\nRoadmap\tfile-1\t\tapplication/vnd.google-apps.document\t2026-06-24T10:15:00.000Z\n"
    );
    assert!(err.is_empty());
}

#[tokio::test]
async fn run_ls_show_all_includes_soft_deleted_items() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/drive/v3/files"))
        .and(header("authorization", "Bearer alice-access"))
        .and(query_param(
            "q",
            "'root' in parents and mimeType != 'application/vnd.google-apps.folder'",
        ))
        .respond_with(ResponseTemplate::new(200).set_body_string(SINGLE_PAGE_RESPONSE))
        .expect(1)
        .mount(&server)
        .await;

    let config = multi_account_config();
    let store = multi_account_store();
    let mut out = Vec::new();
    let mut err = Vec::new();
    let files_url = format!("{}/drive/v3/files", server.uri());

    run_ls_command_to(
        &CommandContext::new(&config, &store, None, None),
        DriveListRequest {
            kind: DriveListKind::Files,
            limit: None,
            all: false,
            query: ListQuery {
                parent: None,
                name: None,
                show_all: true,
            },
        },
        false,
        true,
        &mut out,
        &mut err,
        Some(&files_url),
    )
    .await
    .unwrap();

    assert!(String::from_utf8(out).unwrap().contains("Roadmap\tfile-1"));
    assert!(err.is_empty());
}

async fn mount_trashed_false_list(server: &MockServer, expected_query: &str) {
    Mock::given(method("GET"))
        .and(path("/drive/v3/files"))
        .and(header("authorization", "Bearer alice-access"))
        .and(query_param("q", expected_query))
        .respond_with(ResponseTemplate::new(200).set_body_string(SINGLE_PAGE_RESPONSE))
        .expect(1)
        .mount(server)
        .await;
}

#[tokio::test]
async fn run_docs_list_excludes_trashed_documents() {
    let server = MockServer::start().await;
    mount_trashed_false_list(
        &server,
        "mimeType = 'application/vnd.google-apps.document' and trashed = false",
    )
    .await;
    let files_url = format!("{}/drive/v3/files", server.uri());
    let mut out = Vec::new();
    let mut err = Vec::new();

    run_list_unified_to(
        &CommandContext::new(&multi_account_config(), &multi_account_store(), None, None),
        DriveListRequest::in_folder(DriveListKind::Docs, None, false, None),
        false,
        true,
        &mut out,
        &mut err,
        Some(&files_url),
    )
    .await
    .unwrap();

    assert!(String::from_utf8(out).unwrap().contains("Roadmap\tfile-1"));
}

#[tokio::test]
async fn run_sheets_list_excludes_trashed_spreadsheets() {
    let server = MockServer::start().await;
    mount_trashed_false_list(
        &server,
        "mimeType = 'application/vnd.google-apps.spreadsheet' and trashed = false",
    )
    .await;
    let files_url = format!("{}/drive/v3/files", server.uri());
    let mut out = Vec::new();
    let mut err = Vec::new();

    run_list_unified_to(
        &CommandContext::new(&multi_account_config(), &multi_account_store(), None, None),
        DriveListRequest::in_folder(DriveListKind::Sheets, None, false, None),
        false,
        true,
        &mut out,
        &mut err,
        Some(&files_url),
    )
    .await
    .unwrap();

    assert!(String::from_utf8(out).unwrap().contains("Roadmap\tfile-1"));
}

#[tokio::test]
async fn run_slides_list_in_folder_excludes_trashed_presentations() {
    let server = MockServer::start().await;
    mount_trashed_false_list(
        &server,
        "'folder-123' in parents and mimeType = 'application/vnd.google-apps.presentation' and trashed = false",
    )
    .await;
    let files_url = format!("{}/drive/v3/files", server.uri());
    let mut out = Vec::new();
    let mut err = Vec::new();

    run_list_unified_to(
        &CommandContext::new(
            &multi_account_config(),
            &multi_account_store(),
            Some("alice@example.com"),
            None,
        ),
        DriveListRequest::in_folder(
            DriveListKind::Slides,
            None,
            false,
            Some("folder-123".into()),
        ),
        false,
        true,
        &mut out,
        &mut err,
        Some(&files_url),
    )
    .await
    .unwrap();

    assert!(String::from_utf8(out).unwrap().contains("Roadmap\tfile-1"));
}

#[tokio::test]
async fn run_list_unified_tries_mapped_folder_before_active_account() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/drive/v3/files"))
        .and(header("authorization", "Bearer bob-access"))
        .and(query_param(
            "q",
            "'folder-123' in parents and mimeType != 'application/vnd.google-apps.folder' and trashed = false",
        ))
        .respond_with(ResponseTemplate::new(200).set_body_string(SINGLE_PAGE_RESPONSE))
        .expect(1)
        .mount(&server)
        .await;

    let config = multi_account_config();
    let store = multi_account_store();
    let temp_dir = tempfile::tempdir().unwrap();
    let state_path = temp_dir.path().join("state.toml");
    let mut state = RuntimeState::default();
    state.set_resource_account(resource_key("drive", "folder-123"), "bob@example.com");
    save_runtime_state_to_path(&state, &state_path).unwrap();
    let mut out = Vec::new();
    let mut err = Vec::new();
    let files_url = format!("{}/drive/v3/files", server.uri());

    run_list_unified_to(
        &CommandContext::new(&config, &store, None, Some(&state_path)),
        DriveListRequest {
            kind: DriveListKind::Files,
            limit: None,
            all: false,
            query: ListQuery {
                parent: Some("folder-123".into()),
                name: None,
                show_all: false,
            },
        },
        false,
        true,
        &mut out,
        &mut err,
        Some(&files_url),
    )
    .await
    .unwrap();

    let rendered = String::from_utf8(out).unwrap();
    assert!(rendered.contains("Roadmap\tfile-1\t"));
    assert!(err.is_empty());
}

#[tokio::test]
async fn run_ls_unified_browses_target_folder_with_mapped_account() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/drive/v3/files"))
        .and(header("authorization", "Bearer bob-access"))
        .and(query_param(
            "q",
            "'folder-123' in parents and trashed = false",
        ))
        .respond_with(ResponseTemplate::new(200).set_body_string(BROWSE_MIXED_RESPONSE))
        .expect(1)
        .mount(&server)
        .await;

    let config = multi_account_config();
    let store = multi_account_store();
    let temp_dir = tempfile::tempdir().unwrap();
    let state_path = temp_dir.path().join("state.toml");
    let mut state = RuntimeState::default();
    state.set_resource_account(resource_key("drive", "folder-123"), "bob@example.com");
    save_runtime_state_to_path(&state, &state_path).unwrap();
    let mut out = Vec::new();
    let mut err = Vec::new();
    let files_url = format!("{}/drive/v3/files", server.uri());

    run_list_unified_to(
        &CommandContext::new(&config, &store, None, Some(&state_path)),
        DriveListRequest {
            kind: DriveListKind::Browse,
            limit: None,
            all: false,
            query: ListQuery {
                parent: Some("folder-123".into()),
                name: None,
                show_all: false,
            },
        },
        false,
        true,
        &mut out,
        &mut err,
        Some(&files_url),
    )
    .await
    .unwrap();

    let rendered = String::from_utf8(out).unwrap();
    assert!(rendered.contains("folder\tAlpha\tfolder-a\t\t"));
    assert!(rendered.contains("file\tArchive\tfile-a\tapplication/pdf"));
    assert!(err.is_empty());
}

#[tokio::test]
async fn run_folder_list_unified_does_not_fallback_for_explicit_account_but_maps_success() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/drive/v3/files"))
        .and(header("authorization", "Bearer alice-access"))
        .and(query_param(
            "q",
            "'folder-123' in parents and mimeType = 'application/vnd.google-apps.folder' and trashed = false",
        ))
        .respond_with(ResponseTemplate::new(403).set_body_string("denied for alice"))
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/drive/v3/files"))
        .and(header("authorization", "Bearer bob-access"))
        .and(query_param(
            "q",
            "'folder-456' in parents and mimeType = 'application/vnd.google-apps.folder' and trashed = false",
        ))
        .respond_with(ResponseTemplate::new(200).set_body_string(FOLDER_SINGLE_PAGE_RESPONSE))
        .expect(1)
        .mount(&server)
        .await;

    let config = multi_account_config();
    let store = multi_account_store();
    let temp_dir = tempfile::tempdir().unwrap();
    let state_path = temp_dir.path().join("state.toml");
    let files_url = format!("{}/drive/v3/files", server.uri());

    let mut denied_out = Vec::new();
    let mut denied_err = Vec::new();
    let denied = run_list_unified_to(
        &CommandContext::new(
            &config,
            &store,
            Some("alice@example.com"),
            Some(&state_path),
        ),
        DriveListRequest {
            kind: DriveListKind::Folders,
            limit: None,
            all: false,
            query: ListQuery {
                parent: Some("folder-123".into()),
                name: None,
                show_all: false,
            },
        },
        false,
        true,
        &mut denied_out,
        &mut denied_err,
        Some(&files_url),
    )
    .await;

    let message = format!("{:#}", denied.unwrap_err());
    assert!(message.contains("failed to list Google Drive files"));
    assert!(message.contains("Google Drive permission denied"));
    assert!(denied_out.is_empty());

    let mut mapped_out = Vec::new();
    let mut mapped_err = Vec::new();
    run_list_unified_to(
        &CommandContext::new(&config, &store, Some("bob@example.com"), Some(&state_path)),
        DriveListRequest {
            kind: DriveListKind::Folders,
            limit: None,
            all: false,
            query: ListQuery {
                parent: Some("folder-456".into()),
                name: None,
                show_all: false,
            },
        },
        false,
        true,
        &mut mapped_out,
        &mut mapped_err,
        Some(&files_url),
    )
    .await
    .unwrap();

    assert_eq!(
        load_runtime_state_from_path(&state_path)
            .unwrap()
            .account_for_resource(&resource_key("drive", "folder-456")),
        Some("bob@example.com")
    );
}

#[tokio::test]
async fn run_upload_unified_uses_target_folder_for_account_mapping() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/upload/drive/v3/files"))
        .and(header("authorization", "Bearer alice-access"))
        .and(query_param("uploadType", "multipart"))
        .and(BodyContains(br#""parents":["folder-123"]"#))
        .respond_with(ResponseTemplate::new(403).set_body_string("denied for alice"))
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path("/upload/drive/v3/files"))
        .and(header("authorization", "Bearer bob-access"))
        .and(query_param("uploadType", "multipart"))
        .and(BodyContains(br#""parents":["folder-123"]"#))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "id": "uploaded-123",
            "webViewLink": "https://drive.google.com/file/d/uploaded-123/view"
        })))
        .expect(1)
        .mount(&server)
        .await;

    let config = multi_account_config();
    let store = multi_account_store();
    let temp_dir = tempfile::tempdir().unwrap();
    let state_path = temp_dir.path().join("state.toml");
    let path = temp_dir.path().join("report.txt");
    std::fs::write(&path, "hello drive").unwrap();
    let mut out = Vec::new();
    let upload_url = format!("{}/upload/drive/v3/files", server.uri());

    run_upload_unified_to(
        &CommandContext::new(&config, &store, None, Some(&state_path)),
        path,
        Some("folder-123".into()),
        true,
        &mut out,
        Some(&upload_url),
    )
    .await
    .unwrap();

    assert_eq!(
        String::from_utf8(out).unwrap(),
        "uploaded-123\thttps://drive.google.com/file/d/uploaded-123/view\n"
    );
    assert_eq!(
        load_runtime_state_from_path(&state_path)
            .unwrap()
            .account_for_resource(&resource_key("drive", "folder-123")),
        Some("bob@example.com")
    );
}

#[tokio::test]
async fn run_update_uses_the_file_account_and_prints_the_new_version() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/drive/v3/files/office-deck-123"))
        .and(header("authorization", "Bearer alice-access"))
        .respond_with(ResponseTemplate::new(404).set_body_string("not found for alice"))
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/drive/v3/files/office-deck-123"))
        .and(header("authorization", "Bearer bob-access"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "id": "office-deck-123",
            "name": "deck.pptx",
            "mimeType": "application/vnd.openxmlformats-officedocument.presentationml.presentation",
            "modifiedTime": "2026-06-24T11:00:00.000Z",
            "version": "8",
            "md5Checksum": "new-md5",
            "webViewLink": "https://docs.google.com/presentation/d/office-deck-123/edit"
        })))
        .expect(2)
        .mount(&server)
        .await;
    Mock::given(method("PATCH"))
        .and(path("/upload/drive/v3/files/office-deck-123"))
        .and(header("authorization", "Bearer bob-access"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({})))
        .expect(1)
        .mount(&server)
        .await;

    let config = multi_account_config();
    let store = multi_account_store();
    let temp_dir = tempfile::tempdir().unwrap();
    let state_path = temp_dir.path().join("state.toml");
    let path = temp_dir.path().join("deck.pptx");
    std::fs::write(&path, "new deck").unwrap();
    let options = UpdateFileContentOptions::new("office-deck-123", path)
        .with_files_url(format!("{}/drive/v3/files", server.uri()))
        .with_upload_url(format!("{}/upload/drive/v3/files", server.uri()));
    let mut out = Vec::new();

    run_update_unified_to(
        &CommandContext::new(&config, &store, None, Some(&state_path)),
        options,
        false,
        true,
        &mut out,
    )
    .await
    .unwrap();

    assert_eq!(
        String::from_utf8(out).unwrap(),
        "office-deck-123\thttps://docs.google.com/presentation/d/office-deck-123/edit\t2026-06-24T11:00:00.000Z\t8\tnew-md5\n"
    );
    assert_eq!(
        load_runtime_state_from_path(&state_path)
            .unwrap()
            .account_for_resource(&resource_key("drive", "office-deck-123")),
        Some("bob@example.com")
    );
}

#[tokio::test]
async fn run_revisions_prints_a_table_of_stored_versions() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/drive/v3/files/office-deck-123/revisions"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "revisions": [
                {
                    "id": "revision-1",
                    "modifiedTime": "2026-06-24T10:00:00.000Z",
                    "originalFilename": "deck.pptx",
                    "size": "10",
                    "md5Checksum": "md5-1"
                },
                {
                    "id": "revision-2",
                    "modifiedTime": "2026-06-24T11:00:00.000Z",
                    "keepForever": true
                }
            ]
        })))
        .expect(1)
        .mount(&server)
        .await;

    let store = MemoryStore::default();
    store
        .save_token("alice@example.com", &drive_token())
        .unwrap();
    let temp_dir = tempfile::tempdir().unwrap();
    let state_path = temp_dir.path().join("state.toml");
    let files_url = format!("{}/drive/v3/files", server.uri());
    let mut out = Vec::new();

    run_revisions_unified_to(
        &CommandContext::new(&test_config(), &store, None, Some(&state_path)),
        "office-deck-123".into(),
        false,
        &mut out,
        Some(&files_url),
    )
    .await
    .unwrap();

    assert_eq!(
        String::from_utf8(out).unwrap(),
        "REVISION ID\tMODIFIED\tSIZE\tMD5\tKEEP FOREVER\tFILE NAME\n\
         revision-1\t2026-06-24T10:00:00.000Z\t10\tmd5-1\tfalse\tdeck.pptx\n\
         revision-2\t2026-06-24T11:00:00.000Z\t-\t-\ttrue\t-\n"
    );
}

#[derive(Clone, Default)]
struct SharedErrBuffer(std::sync::Arc<std::sync::Mutex<Vec<u8>>>);

impl SharedErrBuffer {
    fn snapshot(&self) -> String {
        String::from_utf8(self.0.lock().unwrap().clone()).unwrap()
    }
}

impl std::io::Write for SharedErrBuffer {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(buf);
        Ok(buf.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

#[tokio::test]
async fn run_list_unified_all_streams_progress_live_instead_of_buffering_until_done() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/drive/v3/files"))
        .and(query_param("pageSize", "2"))
        .and(query_param("q", "'root' in parents and trashed = false"))
        .respond_with(ResponseTemplate::new(200).set_body_string(BROWSE_FIRST_PAGE_RESPONSE))
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/drive/v3/files"))
        .and(query_param("pageSize", "1"))
        .and(query_param("pageToken", "token-2"))
        .and(query_param("q", "'root' in parents and trashed = false"))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_string(BROWSE_SECOND_PAGE_RESPONSE)
                .set_delay(std::time::Duration::from_millis(200)),
        )
        .expect(1)
        .mount(&server)
        .await;

    let config = test_config();
    let store = MemoryStore::default();
    store
        .save_token("alice@example.com", &drive_token())
        .unwrap();
    let temp_dir = tempfile::tempdir().unwrap();
    let state_path = temp_dir.path().join("state.toml");
    let mut out = Vec::new();
    let mut err = SharedErrBuffer::default();
    let err_probe = err.clone();
    let files_url = format!("{}/drive/v3/files", server.uri());

    let ctx = CommandContext::new(&config, &store, None, Some(&state_path));
    let run_future = run_list_unified_to(
        &ctx,
        DriveListRequest {
            kind: DriveListKind::Browse,
            limit: Some(2),
            all: true,
            query: ListQuery {
                parent: Some("root".into()),
                name: None,
                show_all: false,
            },
        },
        false,
        false,
        &mut out,
        &mut err,
        Some(&files_url),
    );
    tokio::pin!(run_future);

    tokio::select! {
        _ = &mut run_future => panic!("expected the second page to still be in flight"),
        _ = tokio::time::sleep(std::time::Duration::from_millis(80)) => {}
    }

    assert_eq!(
        err_probe.snapshot(),
        "Listed 1 items...\n",
        "progress for the first page must reach the real writer before the second page finishes"
    );

    run_future.await.unwrap();

    assert_eq!(
        err_probe.snapshot(),
        "Listed 1 items...\nListed 2 items...\n"
    );
}

#[tokio::test]
async fn run_list_unified_all_keeps_progress_monotonic_after_mid_pagination_fallback() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/drive/v3/files"))
        .and(header("authorization", "Bearer alice-access"))
        .and(query_param("pageSize", "2"))
        .and(query_param("q", "'root' in parents and trashed = false"))
        .respond_with(ResponseTemplate::new(200).set_body_string(BROWSE_FIRST_PAGE_RESPONSE))
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/drive/v3/files"))
        .and(header("authorization", "Bearer alice-access"))
        .and(query_param("pageSize", "1"))
        .and(query_param("pageToken", "token-2"))
        .and(query_param("q", "'root' in parents and trashed = false"))
        .respond_with(ResponseTemplate::new(404).set_body_string("missing for alice"))
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/drive/v3/files"))
        .and(header("authorization", "Bearer bob-access"))
        .and(query_param("pageSize", "2"))
        .and(query_param("q", "'root' in parents and trashed = false"))
        .respond_with(ResponseTemplate::new(200).set_body_string(BROWSE_FIRST_PAGE_RESPONSE))
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/drive/v3/files"))
        .and(header("authorization", "Bearer bob-access"))
        .and(query_param("pageSize", "1"))
        .and(query_param("pageToken", "token-2"))
        .and(query_param("q", "'root' in parents and trashed = false"))
        .respond_with(ResponseTemplate::new(200).set_body_string(BROWSE_SECOND_PAGE_RESPONSE))
        .expect(1)
        .mount(&server)
        .await;

    let config = multi_account_config();
    let store = multi_account_store();
    let temp_dir = tempfile::tempdir().unwrap();
    let state_path = temp_dir.path().join("state.toml");
    let mut out = Vec::new();
    let mut err = Vec::new();
    let files_url = format!("{}/drive/v3/files", server.uri());

    run_list_unified_to(
        &CommandContext::new(&config, &store, None, Some(&state_path)),
        DriveListRequest {
            kind: DriveListKind::Browse,
            limit: Some(2),
            all: true,
            query: ListQuery {
                parent: Some("root".into()),
                name: None,
                show_all: false,
            },
        },
        false,
        false,
        &mut out,
        &mut err,
        Some(&files_url),
    )
    .await
    .unwrap();

    assert_eq!(
        String::from_utf8(err).unwrap(),
        "Listed 1 items...\nListed 2 items...\n"
    );
    assert_eq!(
        load_runtime_state_from_path(&state_path)
            .unwrap()
            .account_for_resource(&resource_key("drive", "root")),
        Some("bob@example.com")
    );
}

#[tokio::test]
async fn run_ls_name_search_without_folder_searches_every_drive() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/drive/v3/files"))
        .and(query_param(
            "q",
            "name contains 'Client\\'s notes' and mimeType = 'application/vnd.google-apps.folder' and trashed = false",
        ))
        .and(query_param("corpora", "allDrives"))
        .and(query_param("includeItemsFromAllDrives", "true"))
        .respond_with(ResponseTemplate::new(200).set_body_string(FOLDER_SINGLE_PAGE_RESPONSE))
        .expect(1)
        .mount(&server)
        .await;

    let store = MemoryStore::default();
    store
        .save_token("alice@example.com", &drive_token())
        .unwrap();
    let files_url = format!("{}/drive/v3/files", server.uri());
    let mut out = Vec::new();
    let mut err = Vec::new();

    run_ls_command_to(
        &CommandContext::new(&test_config(), &store, None, None),
        DriveListRequest {
            kind: DriveListKind::Folders,
            limit: None,
            all: false,
            query: ListQuery {
                parent: None,
                name: Some("Client's notes".into()),
                show_all: false,
            },
        },
        false,
        true,
        &mut out,
        &mut err,
        Some(&files_url),
    )
    .await
    .unwrap();

    assert!(String::from_utf8(out)
        .unwrap()
        .contains("Projects\tfolder-1\troot\t"));
}

#[tokio::test]
async fn run_ls_name_search_with_folder_stays_in_that_folder() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/drive/v3/files"))
        .and(query_param(
            "q",
            "'shared-drive-123' in parents and name contains 'Projects' and trashed = false",
        ))
        .respond_with(ResponseTemplate::new(200).set_body_string(FOLDER_SINGLE_PAGE_RESPONSE))
        .expect(1)
        .mount(&server)
        .await;

    let store = MemoryStore::default();
    store
        .save_token("alice@example.com", &drive_token())
        .unwrap();
    let temp_dir = tempfile::tempdir().unwrap();
    let state_path = temp_dir.path().join("state.toml");
    let files_url = format!("{}/drive/v3/files", server.uri());
    let mut out = Vec::new();
    let mut err = Vec::new();

    run_list_unified_to(
        &CommandContext::new(&test_config(), &store, None, Some(&state_path)),
        DriveListRequest {
            kind: DriveListKind::Browse,
            limit: None,
            all: false,
            query: ListQuery {
                parent: Some("shared-drive-123".into()),
                name: Some("Projects".into()),
                show_all: false,
            },
        },
        false,
        true,
        &mut out,
        &mut err,
        Some(&files_url),
    )
    .await
    .unwrap();

    assert!(String::from_utf8(out).unwrap().contains("folder-1"));
}

fn folder_upload_request(root: &std::path::Path, dry_run: bool) -> FolderUploadRequest {
    let project = root.join("project");
    std::fs::create_dir_all(project.join("sub")).unwrap();
    std::fs::write(project.join("a.txt"), "aaa").unwrap();
    std::fs::write(project.join("sub").join("b.txt"), "bb").unwrap();
    FolderUploadRequest {
        folder: crate::drive::scan_local_folder(&project).unwrap(),
        destination: Some("dest-1".into()),
        dry_run,
        json: false,
        quiet: false,
    }
}

async fn mount_destination(server: &MockServer, mime_type: &str, children: serde_json::Value) {
    Mock::given(method("GET"))
        .and(path("/drive/v3/files/dest-1"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "id": "dest-1",
            "name": "Destination",
            "mimeType": mime_type,
            "modifiedTime": "2026-11-29T00:00:00.000Z"
        })))
        .mount(server)
        .await;
    Mock::given(method("GET"))
        .and(path("/drive/v3/files"))
        .and(query_param("q", "'dest-1' in parents and trashed = false"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "files": children
        })))
        .mount(server)
        .await;
}

async fn run_folder_upload(
    server: &MockServer,
    request: FolderUploadRequest,
    state_path: &std::path::Path,
) -> (anyhow::Result<()>, String, String) {
    let store = MemoryStore::default();
    store
        .save_token("alice@example.com", &drive_token())
        .unwrap();
    let mut out = Vec::new();
    let mut err = Vec::new();
    let files_url = format!("{}/drive/v3/files", server.uri());
    let upload_url = format!("{}/upload/drive/v3/files", server.uri());
    let result = run_folder_upload_to(
        &CommandContext::new(&test_config(), &store, None, Some(state_path)),
        request,
        &mut out,
        &mut err,
        Some(&files_url),
        Some(&upload_url),
    )
    .await;
    (
        result,
        String::from_utf8(out).unwrap(),
        String::from_utf8(err).unwrap(),
    )
}

#[tokio::test]
async fn run_folder_upload_dry_run_prints_a_table_and_a_summary() {
    let server = MockServer::start().await;
    mount_destination(&server, DRIVE_FOLDER_MIME_TYPE, serde_json::json!([])).await;
    let temp = tempfile::tempdir().unwrap();

    let (result, out, err) = run_folder_upload(
        &server,
        folder_upload_request(temp.path(), true),
        &temp.path().join("state.json"),
    )
    .await;

    result.unwrap();
    assert_eq!(
        out,
        "STATUS\tTYPE\tPATH\tDETAIL\n\
         would-create\tfolder\tproject\t\n\
         would-create\tfile\tproject/a.txt\t\n\
         would-create\tfolder\tproject/sub\t\n\
         would-create\tfile\tproject/sub/b.txt\t\n"
    );
    assert_eq!(err, "Would create 4, skipped 0, failed 0\n");
}

#[tokio::test]
async fn run_folder_upload_fails_when_any_item_failed() {
    let server = MockServer::start().await;
    mount_destination(
        &server,
        DRIVE_FOLDER_MIME_TYPE,
        serde_json::json!([
            {"id": "project-1", "name": "project", "mimeType": DRIVE_FOLDER_MIME_TYPE, "modifiedTime": "2026-11-29T00:00:00.000Z"},
            {"id": "project-2", "name": "project", "mimeType": DRIVE_FOLDER_MIME_TYPE, "modifiedTime": "2026-11-29T00:00:00.000Z"}
        ]),
    )
    .await;
    let temp = tempfile::tempdir().unwrap();

    let (result, out, err) = run_folder_upload(
        &server,
        folder_upload_request(temp.path(), false),
        &temp.path().join("state.json"),
    )
    .await;

    assert_eq!(result.unwrap_err().to_string(), "4 of 4 items failed");
    assert_eq!(out.lines().count(), 5);
    assert_eq!(err, "Created 0, skipped 0, failed 4\n");
}

#[tokio::test]
async fn run_folder_upload_refuses_a_destination_that_is_not_a_folder() {
    let server = MockServer::start().await;
    mount_destination(&server, "application/pdf", serde_json::json!([])).await;
    let temp = tempfile::tempdir().unwrap();

    let (result, out, _) = run_folder_upload(
        &server,
        folder_upload_request(temp.path(), false),
        &temp.path().join("state.json"),
    )
    .await;

    assert_eq!(
        result.unwrap_err().to_string(),
        "Google Drive item dest-1 is not a folder (application/pdf)"
    );
    assert!(out.is_empty());
}
