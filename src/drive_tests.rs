use chrono::{Duration, Utc};
use wiremock::matchers::{body_json, header, method, path, query_param};
use wiremock::{Match, Request};
use wiremock::{Mock, MockServer, ResponseTemplate};

use crate::auth::account::{AccountStore, Token};
use crate::auth::client::AuthClient;
use crate::auth::config::{Config, OAuthAppConfig, OAuthAppType, SettingsConfig};
use crate::auth::testing::MemoryStore;
use crate::drive::*;
use crate::test_support::CurrentDirGuard;

const SINGLE_PAGE_RESPONSE: &str = include_str!("../tests/fixtures/drive/files_page_single.json");
const EMPTY_PAGE_WITH_TOKEN_RESPONSE: &str =
    include_str!("../tests/fixtures/drive/files_page_empty_with_token.json");
const FOLDER_PAGE_RESPONSE: &str = r#"{
  "kind": "drive#fileList",
  "files": [
    {
      "id": "file-1",
      "name": "Roadmap",
      "parents": ["folder-123"],
      "mimeType": "application/vnd.google-apps.document",
      "modifiedTime": "2026-06-24T10:15:00.000Z"
    }
  ]
}"#;
const DRIVE_FOLDER_PAGE_RESPONSE: &str = r#"{
  "kind": "drive#fileList",
  "files": [
    {
      "id": "folder-456",
      "name": "Projects",
      "parents": ["root"],
      "mimeType": "application/vnd.google-apps.folder",
      "modifiedTime": "2026-06-24T11:15:00.000Z"
    }
  ]
}"#;
const DRIVE_BROWSE_PAGE_RESPONSE: &str = r#"{
  "kind": "drive#fileList",
  "files": [
    {
      "id": "folder-456",
      "name": "Projects",
      "parents": ["root"],
      "mimeType": "application/vnd.google-apps.folder",
      "modifiedTime": "2026-06-24T11:15:00.000Z"
    },
    {
      "id": "file-1",
      "name": "Roadmap",
      "parents": ["root"],
      "mimeType": "application/vnd.google-apps.document",
      "modifiedTime": "2026-06-24T10:15:00.000Z"
    }
  ]
}"#;
const SHEETS_PAGE_RESPONSE: &str = r#"{
  "kind": "drive#fileList",
  "files": [
    {
      "id": "sheet-1",
      "name": "Budget",
      "parents": ["folder-123"],
      "mimeType": "application/vnd.google-apps.spreadsheet",
      "modifiedTime": "2026-06-24T12:15:00.000Z"
    }
  ]
}"#;
const SLIDES_PAGE_RESPONSE: &str = r#"{
  "kind": "drive#fileList",
  "files": [
    {
      "id": "presentation-1",
      "name": "Roadshow",
      "parents": ["folder-123"],
      "mimeType": "application/vnd.google-apps.presentation",
      "modifiedTime": "2026-06-24T13:15:00.000Z"
    }
  ]
}"#;

fn test_config() -> Config {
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

fn drive_token() -> Token {
    Token {
        access_token: "drive-access".into(),
        refresh_token: "refresh-123".into(),
        expiry: Utc::now() + Duration::hours(1),
        scopes: vec![DRIVE_SCOPE.into()],
    }
}

fn test_client(store: &MemoryStore) -> AuthClient<'_, MemoryStore> {
    store
        .save_token("alice@example.com", &drive_token())
        .unwrap();
    AuthClient::from_config(test_config(), store, None).unwrap()
}

struct AbsentQueryParam(&'static str);

impl Match for AbsentQueryParam {
    fn matches(&self, request: &Request) -> bool {
        !request.url.query_pairs().any(|(name, _)| name == self.0)
    }
}

#[tokio::test]
async fn list_comments_returns_comment_and_reply_json() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/drive/v3/files/document-123/comments"))
        .and(header("authorization", "Bearer drive-access"))
        .and(query_param("pageSize", "100"))
        .and(query_param("includeDeleted", "false"))
        .and(query_param("fields", DRIVE_COMMENTS_FIELDS))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "comments": [{
                "id": "comment-123",
                "content": "Please clarify this section.",
                "resolved": false,
                "replies": [{
                    "id": "reply-123",
                    "content": "@reviewer@example.com I will update it.",
                    "mentionedEmailAddresses": ["reviewer@example.com"]
                }]
            }]
        })))
        .expect(1)
        .mount(&server)
        .await;

    let store = MemoryStore::default();
    let client = test_client(&store);
    let options = ListCommentsOptions::new("document-123")
        .with_files_url(format!("{}/drive/v3/files", server.uri()));

    let comments = list_comments(&client, &options).await.unwrap();

    assert_eq!(comments.len(), 1);
    assert_eq!(comments[0].id, "comment-123");
    let replies = comments[0].replies.as_ref().unwrap();
    assert_eq!(replies[0].id, "reply-123");
    assert_eq!(
        replies[0].mentioned_email_addresses.as_ref().unwrap()[0],
        "reviewer@example.com"
    );
}

#[tokio::test]
async fn list_comments_fetches_every_page() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/drive/v3/files/document-123/comments"))
        .and(AbsentQueryParam("pageToken"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "comments": [{"id": "comment-1", "resolved": false}],
            "nextPageToken": "page-2"
        })))
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/drive/v3/files/document-123/comments"))
        .and(query_param("pageToken", "page-2"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "comments": [{"id": "comment-2", "resolved": true}]
        })))
        .expect(1)
        .mount(&server)
        .await;

    let store = MemoryStore::default();
    let client = test_client(&store);
    let options = ListCommentsOptions::new("document-123")
        .with_files_url(format!("{}/drive/v3/files", server.uri()));

    let comments = list_comments(&client, &options).await.unwrap();

    assert_eq!(comments.len(), 2);
    assert_eq!(comments[0].id, "comment-1");
    assert_eq!(comments[1].id, "comment-2");
}

#[tokio::test]
async fn list_comments_open_filter_excludes_resolved_comments() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/drive/v3/files/document-123/comments"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "comments": [
                {"id": "comment-open", "resolved": false},
                {"id": "comment-resolved", "resolved": true}
            ]
        })))
        .expect(1)
        .mount(&server)
        .await;

    let store = MemoryStore::default();
    let client = test_client(&store);
    let options = ListCommentsOptions::new("document-123")
        .with_open_only()
        .with_files_url(format!("{}/drive/v3/files", server.uri()));

    let comments = list_comments(&client, &options).await.unwrap();

    assert_eq!(comments.len(), 1);
    assert_eq!(comments[0].id, "comment-open");
}

#[tokio::test]
async fn create_comment_reply_posts_text_and_returns_reply_json() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path(
            "/drive/v3/files/document-123/comments/comment-456/replies",
        ))
        .and(header("authorization", "Bearer drive-access"))
        .and(query_param("fields", DRIVE_COMMENT_REPLY_FIELDS))
        .and(body_json(serde_json::json!({
            "content": "Updated as requested."
        })))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "id": "reply-789",
            "content": "Updated as requested.",
            "createdTime": "2026-07-24T10:00:00.000Z"
        })))
        .expect(1)
        .mount(&server)
        .await;

    let store = MemoryStore::default();
    let client = test_client(&store);
    let options =
        CreateCommentReplyOptions::new("document-123", "comment-456", "Updated as requested.")
            .with_files_url(format!("{}/drive/v3/files", server.uri()));

    let reply = create_comment_reply(&client, &options).await.unwrap();

    assert_eq!(reply.id, "reply-789");
    assert_eq!(reply.content.as_deref(), Some("Updated as requested."));
}

#[tokio::test]
async fn create_comment_posts_content_and_returns_comment_json() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/drive/v3/files/document-123/comments"))
        .and(header("authorization", "Bearer drive-access"))
        .and(query_param("fields", DRIVE_COMMENT_MUTATION_FIELDS))
        .and(body_json(serde_json::json!({
            "content": "@reviewer@example.com 👀 Please review this."
        })))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "id": "comment-789",
            "content": "@reviewer@example.com 👀 Please review this.",
            "htmlContent": "<a href=\"mailto:reviewer@example.com\">reviewer@example.com</a> 👀 Please review this."
        })))
        .expect(1)
        .mount(&server)
        .await;

    let store = MemoryStore::default();
    let client = test_client(&store);
    let options = CreateCommentOptions::new(
        "document-123",
        "@reviewer@example.com 👀 Please review this.",
    )
    .with_files_url(format!("{}/drive/v3/files", server.uri()));

    let comment = create_comment(&client, &options).await.unwrap();

    assert_eq!(comment.id, "comment-789");
    assert_eq!(
        comment.content.as_deref(),
        Some("@reviewer@example.com 👀 Please review this.")
    );
}

#[tokio::test]
async fn update_comment_patches_replacement_content() {
    let server = MockServer::start().await;
    Mock::given(method("PATCH"))
        .and(path("/drive/v3/files/document-123/comments/comment-456"))
        .and(header("authorization", "Bearer drive-access"))
        .and(query_param("fields", DRIVE_COMMENT_MUTATION_FIELDS))
        .and(body_json(serde_json::json!({
            "content": "@reviewer@example.com ✏️ Updated comment."
        })))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "id": "comment-456",
            "content": "@reviewer@example.com ✏️ Updated comment."
        })))
        .expect(1)
        .mount(&server)
        .await;

    let store = MemoryStore::default();
    let client = test_client(&store);
    let options = UpdateCommentOptions::new(
        "document-123",
        "comment-456",
        "@reviewer@example.com ✏️ Updated comment.",
    )
    .with_files_url(format!("{}/drive/v3/files", server.uri()));

    let comment = update_comment(&client, &options).await.unwrap();

    assert_eq!(comment.id, "comment-456");
    assert_eq!(
        comment.content.as_deref(),
        Some("@reviewer@example.com ✏️ Updated comment.")
    );
}

#[tokio::test]
async fn delete_comment_removes_the_comment() {
    let server = MockServer::start().await;
    Mock::given(method("DELETE"))
        .and(path("/drive/v3/files/document-123/comments/comment-456"))
        .and(header("authorization", "Bearer drive-access"))
        .respond_with(ResponseTemplate::new(204))
        .expect(1)
        .mount(&server)
        .await;

    let store = MemoryStore::default();
    let client = test_client(&store);
    let options = DeleteCommentOptions::new("document-123", "comment-456")
        .with_files_url(format!("{}/drive/v3/files", server.uri()));

    delete_comment(&client, &options).await.unwrap();
}

#[tokio::test]
async fn resolve_comment_posts_resolve_action_and_optional_content() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path(
            "/drive/v3/files/document-123/comments/comment-456/replies",
        ))
        .and(header("authorization", "Bearer drive-access"))
        .and(query_param("fields", DRIVE_COMMENT_REPLY_FIELDS))
        .and(body_json(serde_json::json!({
            "action": "resolve",
            "content": "@reviewer@example.com ✅ Addressed."
        })))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "id": "reply-789",
            "action": "resolve",
            "content": "@reviewer@example.com ✅ Addressed."
        })))
        .expect(1)
        .mount(&server)
        .await;

    let store = MemoryStore::default();
    let client = test_client(&store);
    let options = ResolveCommentOptions::new("document-123", "comment-456")
        .with_content("@reviewer@example.com ✅ Addressed.")
        .with_files_url(format!("{}/drive/v3/files", server.uri()));

    let reply = resolve_comment(&client, &options).await.unwrap();

    assert_eq!(reply.action.as_deref(), Some("resolve"));
    assert_eq!(
        reply.content.as_deref(),
        Some("@reviewer@example.com ✅ Addressed.")
    );
}

#[tokio::test]
async fn resolve_comment_omits_content_when_not_provided() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path(
            "/drive/v3/files/document-123/comments/comment-456/replies",
        ))
        .and(body_json(serde_json::json!({"action": "resolve"})))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "id": "reply-789",
            "action": "resolve"
        })))
        .expect(1)
        .mount(&server)
        .await;

    let store = MemoryStore::default();
    let client = test_client(&store);
    let options = ResolveCommentOptions::new("document-123", "comment-456")
        .with_files_url(format!("{}/drive/v3/files", server.uri()));

    let reply = resolve_comment(&client, &options).await.unwrap();

    assert_eq!(reply.action.as_deref(), Some("resolve"));
    assert!(reply.content.is_none());
}

#[test]
fn comment_reply_fields_exclude_google_unsupported_assignee_field() {
    assert!(!DRIVE_COMMENT_REPLY_FIELDS.contains("assigneeEmailAddress"));
}

#[tokio::test]
async fn list_files_deserializes_a_single_page_response() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/drive/v3/files"))
        .and(header("authorization", "Bearer drive-access"))
        .and(query_param("pageSize", "50"))
        .and(query_param("orderBy", "modifiedTime desc"))
        .and(query_param("fields", DRIVE_FILES_FIELDS))
        .and(query_param(
            "q",
            "mimeType != 'application/vnd.google-apps.folder' and trashed = false",
        ))
        .respond_with(ResponseTemplate::new(200).set_body_string(SINGLE_PAGE_RESPONSE))
        .expect(1)
        .mount(&server)
        .await;

    let store = MemoryStore::default();
    let client = test_client(&store);
    let options =
        ListFilesOptions::new(50).with_files_url(format!("{}/drive/v3/files", server.uri()));

    let page = list_files(&client, &options).await.unwrap();

    assert_eq!(page.next_page_token, None);
    assert_eq!(
        page.files,
        vec![DriveFile {
            name: "Roadmap".into(),
            id: "file-1".into(),
            parent_ids: vec![],
            mime_type: "application/vnd.google-apps.document".into(),
            modified_time: "2026-06-24T10:15:00.000Z".into(),
        }]
    );
}

#[tokio::test]
async fn list_files_can_include_soft_deleted_files() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/drive/v3/files"))
        .and(query_param(
            "q",
            "mimeType != 'application/vnd.google-apps.folder'",
        ))
        .respond_with(ResponseTemplate::new(200).set_body_string(SINGLE_PAGE_RESPONSE))
        .expect(1)
        .mount(&server)
        .await;

    let store = MemoryStore::default();
    let client = test_client(&store);
    let options = ListFilesOptions::new(50)
        .with_show_all()
        .with_files_url(format!("{}/drive/v3/files", server.uri()));

    list_files(&client, &options).await.unwrap();
}

#[tokio::test]
async fn list_files_can_filter_to_files_inside_a_folder() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/drive/v3/files"))
        .and(header("authorization", "Bearer drive-access"))
        .and(query_param("pageSize", "50"))
        .and(query_param("orderBy", "modifiedTime desc"))
        .and(query_param("fields", DRIVE_FILES_FIELDS))
        .and(query_param(
            "q",
            "'folder-123' in parents and mimeType != 'application/vnd.google-apps.folder' and trashed = false",
        ))
        .respond_with(ResponseTemplate::new(200).set_body_string(FOLDER_PAGE_RESPONSE))
        .expect(1)
        .mount(&server)
        .await;

    let store = MemoryStore::default();
    let client = test_client(&store);
    let options = ListFilesOptions::new(50)
        .with_folder("folder-123")
        .with_files_url(format!("{}/drive/v3/files", server.uri()));

    let page = list_files(&client, &options).await.unwrap();

    assert_eq!(
        page.files,
        vec![DriveFile {
            name: "Roadmap".into(),
            id: "file-1".into(),
            parent_ids: vec!["folder-123".into()],
            mime_type: "application/vnd.google-apps.document".into(),
            modified_time: "2026-06-24T10:15:00.000Z".into(),
        }]
    );
}

#[tokio::test]
async fn list_folders_defaults_to_folders_in_drive_root() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/drive/v3/files"))
        .and(header("authorization", "Bearer drive-access"))
        .and(query_param("pageSize", "50"))
        .and(query_param("orderBy", "modifiedTime desc"))
        .and(query_param("fields", DRIVE_FILES_FIELDS))
        .and(query_param(
            "q",
            "'root' in parents and mimeType = 'application/vnd.google-apps.folder' and trashed = false",
        ))
        .respond_with(ResponseTemplate::new(200).set_body_string(DRIVE_FOLDER_PAGE_RESPONSE))
        .expect(1)
        .mount(&server)
        .await;

    let store = MemoryStore::default();
    let client = test_client(&store);
    let options =
        ListFilesOptions::folders(50).with_files_url(format!("{}/drive/v3/files", server.uri()));

    let page = list_files(&client, &options).await.unwrap();

    assert_eq!(
        page.files,
        vec![DriveFile {
            name: "Projects".into(),
            id: "folder-456".into(),
            parent_ids: vec!["root".into()],
            mime_type: "application/vnd.google-apps.folder".into(),
            modified_time: "2026-06-24T11:15:00.000Z".into(),
        }]
    );
}

#[tokio::test]
async fn list_folders_can_filter_to_child_folders_inside_a_parent() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/drive/v3/files"))
        .and(header("authorization", "Bearer drive-access"))
        .and(query_param("pageSize", "50"))
        .and(query_param("orderBy", "modifiedTime desc"))
        .and(query_param("fields", DRIVE_FILES_FIELDS))
        .and(query_param(
            "q",
            "'folder-123' in parents and mimeType = 'application/vnd.google-apps.folder' and trashed = false",
        ))
        .respond_with(ResponseTemplate::new(200).set_body_string(DRIVE_FOLDER_PAGE_RESPONSE))
        .expect(1)
        .mount(&server)
        .await;

    let store = MemoryStore::default();
    let client = test_client(&store);
    let options = ListFilesOptions::folders(50)
        .with_folder("folder-123")
        .with_files_url(format!("{}/drive/v3/files", server.uri()));

    let page = list_files(&client, &options).await.unwrap();

    assert_eq!(page.files[0].id, "folder-456");
}

#[tokio::test]
async fn list_docs_filters_to_native_google_docs() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/drive/v3/files"))
        .and(header("authorization", "Bearer drive-access"))
        .and(query_param("pageSize", "50"))
        .and(query_param("orderBy", "modifiedTime desc"))
        .and(query_param("fields", DRIVE_FILES_FIELDS))
        .and(query_param(
            "q",
            "mimeType = 'application/vnd.google-apps.document' and trashed = false",
        ))
        .respond_with(ResponseTemplate::new(200).set_body_string(FOLDER_PAGE_RESPONSE))
        .expect(1)
        .mount(&server)
        .await;

    let store = MemoryStore::default();
    let client = test_client(&store);
    let options =
        ListFilesOptions::docs(50).with_files_url(format!("{}/drive/v3/files", server.uri()));

    let page = list_files(&client, &options).await.unwrap();

    assert_eq!(page.files[0].id, "file-1");
}

#[tokio::test]
async fn list_sheets_can_filter_to_native_google_sheets_inside_a_folder() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/drive/v3/files"))
        .and(header("authorization", "Bearer drive-access"))
        .and(query_param("pageSize", "50"))
        .and(query_param("orderBy", "modifiedTime desc"))
        .and(query_param("fields", DRIVE_FILES_FIELDS))
        .and(query_param(
            "q",
            "'folder-123' in parents and mimeType = 'application/vnd.google-apps.spreadsheet' and trashed = false",
        ))
        .respond_with(ResponseTemplate::new(200).set_body_string(SHEETS_PAGE_RESPONSE))
        .expect(1)
        .mount(&server)
        .await;

    let store = MemoryStore::default();
    let client = test_client(&store);
    let options = ListFilesOptions::sheets(50)
        .with_folder("folder-123")
        .with_files_url(format!("{}/drive/v3/files", server.uri()));

    let page = list_files(&client, &options).await.unwrap();

    assert_eq!(page.files[0].id, "sheet-1");
}

#[tokio::test]
async fn list_slides_can_filter_to_native_google_slides_inside_a_folder() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/drive/v3/files"))
        .and(header("authorization", "Bearer drive-access"))
        .and(query_param("pageSize", "50"))
        .and(query_param("orderBy", "modifiedTime desc"))
        .and(query_param("fields", DRIVE_FILES_FIELDS))
        .and(query_param(
            "q",
            "'folder-123' in parents and mimeType = 'application/vnd.google-apps.presentation' and trashed = false",
        ))
        .respond_with(ResponseTemplate::new(200).set_body_string(SLIDES_PAGE_RESPONSE))
        .expect(1)
        .mount(&server)
        .await;

    let store = MemoryStore::default();
    let client = test_client(&store);
    let options = ListFilesOptions::slides(50)
        .with_folder("folder-123")
        .with_files_url(format!("{}/drive/v3/files", server.uri()));

    let page = list_files(&client, &options).await.unwrap();

    assert_eq!(page.files[0].id, "presentation-1");
}

#[tokio::test]
async fn browse_files_defaults_to_drive_root_without_mime_filter() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/drive/v3/files"))
        .and(header("authorization", "Bearer drive-access"))
        .and(query_param("pageSize", "50"))
        .and(query_param("orderBy", "name"))
        .and(query_param("fields", DRIVE_FILES_FIELDS))
        .and(query_param("q", "'root' in parents and trashed = false"))
        .respond_with(ResponseTemplate::new(200).set_body_string(DRIVE_BROWSE_PAGE_RESPONSE))
        .expect(1)
        .mount(&server)
        .await;

    let store = MemoryStore::default();
    let client = test_client(&store);
    let options =
        ListFilesOptions::browse(50).with_files_url(format!("{}/drive/v3/files", server.uri()));

    let page = list_files(&client, &options).await.unwrap();

    assert_eq!(page.files[0].id, "folder-456");
    assert_eq!(page.files[1].id, "file-1");
}

#[tokio::test]
async fn browse_files_can_filter_to_children_inside_a_folder() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/drive/v3/files"))
        .and(query_param(
            "q",
            "'folder-123' in parents and trashed = false",
        ))
        .respond_with(ResponseTemplate::new(200).set_body_string(DRIVE_BROWSE_PAGE_RESPONSE))
        .expect(1)
        .mount(&server)
        .await;

    let store = MemoryStore::default();
    let client = test_client(&store);
    let options = ListFilesOptions::browse(50)
        .with_folder("folder-123")
        .with_files_url(format!("{}/drive/v3/files", server.uri()));

    list_files(&client, &options).await.unwrap();
}

#[tokio::test]
async fn list_files_escapes_folder_id_in_query_literal() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/drive/v3/files"))
        .and(query_param(
            "q",
            r#"'folder\\\'123' in parents and mimeType != 'application/vnd.google-apps.folder' and trashed = false"#,
        ))
        .respond_with(ResponseTemplate::new(200).set_body_string(FOLDER_PAGE_RESPONSE))
        .expect(1)
        .mount(&server)
        .await;

    let store = MemoryStore::default();
    let client = test_client(&store);
    let options = ListFilesOptions::new(50)
        .with_folder(r#"folder\'123"#)
        .with_files_url(format!("{}/drive/v3/files", server.uri()));

    list_files(&client, &options).await.unwrap();
}

#[tokio::test]
async fn list_folders_escapes_parent_id_in_query_literal() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/drive/v3/files"))
        .and(query_param(
            "q",
            r#"'folder\\\'123' in parents and mimeType = 'application/vnd.google-apps.folder' and trashed = false"#,
        ))
        .respond_with(ResponseTemplate::new(200).set_body_string(DRIVE_FOLDER_PAGE_RESPONSE))
        .expect(1)
        .mount(&server)
        .await;

    let store = MemoryStore::default();
    let client = test_client(&store);
    let options = ListFilesOptions::folders(50)
        .with_folder(r#"folder\'123"#)
        .with_files_url(format!("{}/drive/v3/files", server.uri()));

    list_files(&client, &options).await.unwrap();
}

#[tokio::test]
async fn list_files_sends_next_page_token_and_returns_next_page_token() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/drive/v3/files"))
        .and(header("authorization", "Bearer drive-access"))
        .and(query_param("pageSize", "25"))
        .and(query_param("pageToken", "token-1"))
        .and(query_param(
            "q",
            "mimeType != 'application/vnd.google-apps.folder' and trashed = false",
        ))
        .respond_with(ResponseTemplate::new(200).set_body_string(EMPTY_PAGE_WITH_TOKEN_RESPONSE))
        .expect(1)
        .mount(&server)
        .await;

    let store = MemoryStore::default();
    let client = test_client(&store);
    let options = ListFilesOptions::new(25)
        .with_page_token("token-1")
        .with_files_url(format!("{}/drive/v3/files", server.uri()));

    let page = list_files(&client, &options).await.unwrap();

    assert_eq!(page.next_page_token.as_deref(), Some("token-2"));
    assert!(page.files.is_empty());
}

#[tokio::test]
async fn list_files_returns_drive_error_for_not_found_response() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/drive/v3/files"))
        .respond_with(ResponseTemplate::new(404).set_body_string("not found"))
        .expect(1)
        .mount(&server)
        .await;

    let store = MemoryStore::default();
    let client = test_client(&store);
    let options =
        ListFilesOptions::new(50).with_files_url(format!("{}/drive/v3/files", server.uri()));

    let err = list_files(&client, &options).await.unwrap_err();

    assert!(matches!(err, DriveError::NotFound));
}

#[tokio::test]
async fn list_files_returns_drive_error_for_permission_denied_response() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/drive/v3/files"))
        .respond_with(ResponseTemplate::new(403).set_body_string("forbidden"))
        .expect(1)
        .mount(&server)
        .await;

    let store = MemoryStore::default();
    let client = test_client(&store);
    let options =
        ListFilesOptions::new(50).with_files_url(format!("{}/drive/v3/files", server.uri()));

    let err = list_files(&client, &options).await.unwrap_err();

    assert!(matches!(err, DriveError::PermissionDenied));
}

#[tokio::test]
async fn download_streams_binary_response_to_explicit_output_path() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/drive/v3/files/file-1"))
        .and(header("authorization", "Bearer drive-access"))
        .and(query_param("fields", "name,mimeType"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "name": "download.bin",
            "mimeType": "application/octet-stream"
        })))
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/drive/v3/files/file-1"))
        .and(header("authorization", "Bearer drive-access"))
        .and(query_param("alt", "media"))
        .respond_with(ResponseTemplate::new(200).set_body_bytes(b"hello\x00drive".to_vec()))
        .expect(1)
        .mount(&server)
        .await;

    let temp = tempfile::tempdir().unwrap();
    let output = temp.path().join("download.bin");
    let store = MemoryStore::default();
    let client = test_client(&store);
    let options = DownloadFileOptions::new("file-1")
        .with_output(output.clone())
        .with_files_url(format!("{}/drive/v3/files", server.uri()));
    let mut progress = Vec::new();

    let downloaded = download(&client, &options, |bytes| progress.push(bytes))
        .await
        .unwrap();

    assert_eq!(downloaded.path, output);
    assert_eq!(downloaded.bytes, 11);
    assert_eq!(std::fs::read(downloaded.path).unwrap(), b"hello\x00drive");
    assert_eq!(progress, vec![11]);
}

#[tokio::test]
async fn download_requests_supports_all_drives_for_shared_drive_files() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/drive/v3/files/shared-file-1"))
        .and(query_param("fields", "name,mimeType"))
        .and(query_param("supportsAllDrives", "true"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "name": "shared.bin",
            "mimeType": "application/octet-stream"
        })))
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/drive/v3/files/shared-file-1"))
        .and(query_param("alt", "media"))
        .and(query_param("supportsAllDrives", "true"))
        .respond_with(ResponseTemplate::new(200).set_body_bytes(b"shared".to_vec()))
        .expect(1)
        .mount(&server)
        .await;

    let temp = tempfile::tempdir().unwrap();
    let output = temp.path().join("shared.bin");
    let store = MemoryStore::default();
    let client = test_client(&store);
    let options = DownloadFileOptions::new("shared-file-1")
        .with_output(output.clone())
        .with_files_url(format!("{}/drive/v3/files", server.uri()));

    download(&client, &options, |_| {}).await.unwrap();

    assert_eq!(std::fs::read(output).unwrap(), b"shared");
}

#[tokio::test]
async fn list_files_requests_items_from_all_drives() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/drive/v3/files"))
        .and(query_param("supportsAllDrives", "true"))
        .and(query_param("includeItemsFromAllDrives", "true"))
        .and(query_param("corpora", "allDrives"))
        .respond_with(ResponseTemplate::new(200).set_body_string(SINGLE_PAGE_RESPONSE))
        .expect(1)
        .mount(&server)
        .await;

    let store = MemoryStore::default();
    let client = test_client(&store);
    let options =
        ListFilesOptions::new(50).with_files_url(format!("{}/drive/v3/files", server.uri()));

    list_files(&client, &options).await.unwrap();
}

#[tokio::test]
async fn download_uses_drive_file_name_in_current_directory_by_default() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/drive/v3/files/file-1"))
        .and(header("authorization", "Bearer drive-access"))
        .and(query_param("fields", "name,mimeType"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "name": "report.txt",
            "mimeType": "text/plain"
        })))
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/drive/v3/files/file-1"))
        .and(header("authorization", "Bearer drive-access"))
        .and(query_param("alt", "media"))
        .respond_with(ResponseTemplate::new(200).set_body_string("report contents"))
        .expect(1)
        .mount(&server)
        .await;

    let temp = tempfile::tempdir().unwrap();
    let _current_dir = CurrentDirGuard::enter(temp.path());

    let store = MemoryStore::default();
    let client = test_client(&store);
    let options = DownloadFileOptions::new("file-1")
        .with_files_url(format!("{}/drive/v3/files", server.uri()));

    let downloaded = download(&client, &options, |_| ()).await.unwrap();

    assert_eq!(
        downloaded.path.canonicalize().unwrap(),
        temp.path().join("report.txt").canonicalize().unwrap()
    );
    assert_eq!(
        std::fs::read_to_string(downloaded.path).unwrap(),
        "report contents"
    );
}

#[tokio::test]
async fn download_uses_editable_office_extensions_for_documents_spreadsheets_and_presentations() {
    let server = MockServer::start().await;
    let cases = [
        (
            "document-123",
            "Quarterly plan",
            GOOGLE_DOC_MIME_TYPE,
            "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
            "Quarterly plan.docx",
        ),
        (
            "spreadsheet-123",
            "Financial model",
            GOOGLE_SHEET_MIME_TYPE,
            "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
            "Financial model.xlsx",
        ),
        (
            "presentation-123",
            "Board review",
            GOOGLE_SLIDES_MIME_TYPE,
            "application/vnd.openxmlformats-officedocument.presentationml.presentation",
            "Board review.pptx",
        ),
    ];
    for (file_id, name, google_mime_type, export_mime_type, _) in cases {
        Mock::given(method("GET"))
            .and(path(format!("/drive/v3/files/{file_id}")))
            .and(query_param("fields", "name,mimeType"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "name": name,
                "mimeType": google_mime_type
            })))
            .expect(1)
            .mount(&server)
            .await;
        Mock::given(method("GET"))
            .and(path(format!("/drive/v3/files/{file_id}/export")))
            .and(query_param("mimeType", export_mime_type))
            .respond_with(ResponseTemplate::new(200).set_body_bytes(b"PK\x03\x04office".to_vec()))
            .expect(1)
            .mount(&server)
            .await;
    }

    let temp = tempfile::tempdir().unwrap();
    let _current_dir = CurrentDirGuard::enter(temp.path());
    let store = MemoryStore::default();
    let client = test_client(&store);
    for (file_id, _, _, _, expected_name) in cases {
        let options = DownloadFileOptions::new(file_id)
            .with_files_url(format!("{}/drive/v3/files", server.uri()));

        let downloaded = download(&client, &options, |_| {}).await.unwrap();

        assert_eq!(
            downloaded.path.canonicalize().unwrap(),
            temp.path().join(expected_name).canonicalize().unwrap()
        );
        assert_eq!(std::fs::read(downloaded.path).unwrap(), b"PK\x03\x04office");
    }
}

#[tokio::test]
async fn download_returns_drive_error_for_not_found_response() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/drive/v3/files/missing-file"))
        .and(query_param("fields", "name,mimeType"))
        .respond_with(ResponseTemplate::new(404).set_body_string("not found"))
        .expect(1)
        .mount(&server)
        .await;

    let temp = tempfile::tempdir().unwrap();
    let store = MemoryStore::default();
    let client = test_client(&store);
    let options = DownloadFileOptions::new("missing-file")
        .with_output(temp.path().join("missing.bin"))
        .with_files_url(format!("{}/drive/v3/files", server.uri()));

    let err = download(&client, &options, |_| ()).await.unwrap_err();

    assert!(matches!(err, DriveError::NotFound));
}

#[tokio::test]
async fn download_returns_drive_error_for_permission_denied_response() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/drive/v3/files/private-file"))
        .and(query_param("fields", "name,mimeType"))
        .respond_with(ResponseTemplate::new(403).set_body_string("forbidden"))
        .expect(1)
        .mount(&server)
        .await;

    let temp = tempfile::tempdir().unwrap();
    let store = MemoryStore::default();
    let client = test_client(&store);
    let options = DownloadFileOptions::new("private-file")
        .with_output(temp.path().join("private.bin"))
        .with_files_url(format!("{}/drive/v3/files", server.uri()));

    let err = download(&client, &options, |_| ()).await.unwrap_err();

    assert!(matches!(err, DriveError::PermissionDenied));
}

#[tokio::test]
async fn export_google_file_streams_a_valid_powerpoint_to_the_requested_path() {
    let server = MockServer::start().await;
    let powerpoint = b"PK\x03\x04powerpoint";
    Mock::given(method("GET"))
        .and(path("/drive/v3/files/presentation-1/export"))
        .and(header("authorization", "Bearer drive-access"))
        .and(query_param(
            "mimeType",
            "application/vnd.openxmlformats-officedocument.presentationml.presentation",
        ))
        .respond_with(ResponseTemplate::new(200).set_body_bytes(powerpoint.to_vec()))
        .expect(1)
        .mount(&server)
        .await;

    let temp = tempfile::tempdir().unwrap();
    let output = temp.path().join("presentation.pptx");
    let store = MemoryStore::default();
    let client = test_client(&store);
    let options = ExportGoogleFileOptions::new(
        "presentation-1",
        GoogleFileExportFormat::PowerPoint,
        &output,
    )
    .with_files_url(format!("{}/drive/v3/files", server.uri()));

    let exported = export_google_file(&client, &options, |_| {}).await.unwrap();

    assert_eq!(exported.path, output);
    assert_eq!(exported.bytes, powerpoint.len() as u64);
    assert_eq!(std::fs::read(exported.path).unwrap(), powerpoint);
}

#[tokio::test]
async fn export_google_file_supports_pdf_with_its_native_mime_type() {
    let server = MockServer::start().await;
    let pdf = b"%PDF-1.7\npresentation";
    Mock::given(method("GET"))
        .and(path("/drive/v3/files/presentation-1/export"))
        .and(query_param("mimeType", "application/pdf"))
        .respond_with(ResponseTemplate::new(200).set_body_bytes(pdf.to_vec()))
        .expect(1)
        .mount(&server)
        .await;

    let temp = tempfile::tempdir().unwrap();
    let output = temp.path().join("presentation.pdf");
    let store = MemoryStore::default();
    let client = test_client(&store);
    let options =
        ExportGoogleFileOptions::new("presentation-1", GoogleFileExportFormat::Pdf, &output)
            .with_files_url(format!("{}/drive/v3/files", server.uri()));

    let exported = export_google_file(&client, &options, |_| {}).await.unwrap();

    assert_eq!(exported.path, output);
    assert_eq!(std::fs::read(exported.path).unwrap(), pdf);
}

#[tokio::test]
async fn export_google_file_rejects_an_invalid_signature_without_replacing_the_output() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/drive/v3/files/presentation-1/export"))
        .respond_with(ResponseTemplate::new(200).set_body_string("not a PowerPoint file"))
        .expect(1)
        .mount(&server)
        .await;

    let temp = tempfile::tempdir().unwrap();
    let output = temp.path().join("presentation.pptx");
    std::fs::write(&output, b"previous export").unwrap();
    let store = MemoryStore::default();
    let client = test_client(&store);
    let options = ExportGoogleFileOptions::new(
        "presentation-1",
        GoogleFileExportFormat::PowerPoint,
        &output,
    )
    .with_files_url(format!("{}/drive/v3/files", server.uri()));

    let error = export_google_file(&client, &options, |_| {})
        .await
        .unwrap_err();

    assert!(matches!(error, DriveError::InvalidResponse(_)));
    assert_eq!(std::fs::read(&output).unwrap(), b"previous export");
    assert_eq!(std::fs::read_dir(temp.path()).unwrap().count(), 1);
}

#[tokio::test]
async fn export_google_file_rejects_content_over_the_configured_byte_limit() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/drive/v3/files/presentation-1/export"))
        .respond_with(ResponseTemplate::new(200).set_body_bytes(b"%PDF-1234".to_vec()))
        .expect(1)
        .mount(&server)
        .await;

    let temp = tempfile::tempdir().unwrap();
    let output = temp.path().join("presentation.pdf");
    let store = MemoryStore::default();
    let client = test_client(&store);
    let options =
        ExportGoogleFileOptions::new("presentation-1", GoogleFileExportFormat::Pdf, &output)
            .with_max_download_bytes(8)
            .with_files_url(format!("{}/drive/v3/files", server.uri()));

    let error = export_google_file(&client, &options, |_| {})
        .await
        .unwrap_err();

    assert!(matches!(error, DriveError::InvalidResponse(_)));
    assert!(!output.exists());
    assert_eq!(std::fs::read_dir(temp.path()).unwrap().count(), 0);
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

struct BodyLength(usize);

impl Match for BodyLength {
    fn matches(&self, request: &Request) -> bool {
        request.body.len() == self.0
    }
}

#[tokio::test]
async fn create_folder_sends_drive_folder_metadata_and_returns_its_location() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/drive/v3/files"))
        .and(header("authorization", "Bearer drive-access"))
        .and(query_param("fields", "id,webViewLink"))
        .and(query_param("supportsAllDrives", "true"))
        .and(body_json(serde_json::json!({
            "name": "Candidate CVs",
            "mimeType": DRIVE_FOLDER_MIME_TYPE,
            "parents": ["parent-folder-123"]
        })))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "id": "folder-456",
            "webViewLink": "https://drive.google.com/drive/folders/folder-456"
        })))
        .expect(1)
        .mount(&server)
        .await;

    let store = MemoryStore::default();
    let client = test_client(&store);
    let options = CreateFileOptions::new(
        CreatedFileKind::Folder,
        "Candidate CVs",
        "parent-folder-123",
    )
    .with_files_url(format!("{}/drive/v3/files", server.uri()));

    let folder = create_file(&client, &options).await.unwrap();

    assert_eq!(folder.id, "folder-456");
    assert_eq!(
        folder.web_view_link,
        "https://drive.google.com/drive/folders/folder-456"
    );
}

#[tokio::test]
async fn office_conversion_copies_source_as_a_document_and_returns_its_location() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/drive/v3/files/office-document-123/copy"))
        .and(header("authorization", "Bearer drive-access"))
        .and(query_param("fields", "id,webViewLink"))
        .and(query_param("supportsAllDrives", "true"))
        .and(body_json(serde_json::json!({
            "mimeType": GOOGLE_DOC_MIME_TYPE
        })))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "id": "native-document-456",
            "webViewLink": "https://docs.google.com/document/d/native-document-456/edit"
        })))
        .expect(1)
        .mount(&server)
        .await;

    let store = MemoryStore::default();
    let client = test_client(&store);
    let options =
        OfficeConversionOptions::new("office-document-123", OfficeConversionTarget::Document)
            .with_files_url(format!("{}/drive/v3/files", server.uri()));

    let converted = convert_office_file(&client, &options).await.unwrap();

    assert_eq!(converted.id, "native-document-456");
    assert_eq!(
        converted.web_view_link,
        "https://docs.google.com/document/d/native-document-456/edit"
    );
}

#[tokio::test]
async fn create_file_creates_a_native_spreadsheet_inside_the_folder() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/drive/v3/files"))
        .and(query_param("supportsAllDrives", "true"))
        .and(body_json(serde_json::json!({
            "name": "Quarterly plan",
            "mimeType": GOOGLE_SHEET_MIME_TYPE,
            "parents": ["folder-123"]
        })))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "id": "spreadsheet-456",
            "webViewLink": "https://docs.google.com/spreadsheets/d/spreadsheet-456/edit?usp=drivesdk"
        })))
        .expect(1)
        .mount(&server)
        .await;

    let store = MemoryStore::default();
    let client = test_client(&store);
    let options =
        CreateFileOptions::new(CreatedFileKind::Spreadsheet, "Quarterly plan", "folder-123")
            .with_files_url(format!("{}/drive/v3/files", server.uri()));

    let file = create_file(&client, &options).await.unwrap();

    assert_eq!(
        CreatedFileKind::Spreadsheet.link(&file),
        "https://docs.google.com/spreadsheets/d/spreadsheet-456/edit"
    );
}

#[tokio::test]
async fn office_conversion_places_the_converted_file_in_the_requested_folder() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/drive/v3/files/office-document-123/copy"))
        .and(body_json(serde_json::json!({
            "mimeType": GOOGLE_DOC_MIME_TYPE,
            "parents": ["folder-123"]
        })))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "id": "native-document-456",
            "webViewLink": "https://docs.google.com/document/d/native-document-456/edit"
        })))
        .expect(1)
        .mount(&server)
        .await;

    let store = MemoryStore::default();
    let client = test_client(&store);
    let options =
        OfficeConversionOptions::new("office-document-123", OfficeConversionTarget::Document)
            .with_folder("folder-123")
            .with_files_url(format!("{}/drive/v3/files", server.uri()));

    let converted = convert_office_file(&client, &options).await.unwrap();

    assert_eq!(converted.id, "native-document-456");
}

#[tokio::test]
async fn office_conversion_can_create_a_spreadsheet() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/drive/v3/files/office-spreadsheet-123/copy"))
        .and(BodyContains(
            br#""mimeType":"application/vnd.google-apps.spreadsheet""#,
        ))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "id": "native-spreadsheet-456",
            "webViewLink": "https://docs.google.com/spreadsheets/d/native-spreadsheet-456/edit"
        })))
        .expect(1)
        .mount(&server)
        .await;

    let store = MemoryStore::default();
    let client = test_client(&store);
    let options = OfficeConversionOptions::new(
        "office-spreadsheet-123",
        OfficeConversionTarget::Spreadsheet,
    )
    .with_files_url(format!("{}/drive/v3/files", server.uri()));

    let converted = convert_office_file(&client, &options).await.unwrap();

    assert_eq!(converted.id, "native-spreadsheet-456");
}

#[tokio::test]
async fn upload_small_file_uses_multipart_upload_and_returns_drive_location() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/upload/drive/v3/files"))
        .and(header("authorization", "Bearer drive-access"))
        .and(query_param("uploadType", "multipart"))
        .and(query_param("fields", "id,webViewLink"))
        .and(BodyContains(br#""name":"report.txt""#))
        .and(BodyContains(b"hello drive"))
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
    let options = UploadFileOptions::new(&path)
        .with_upload_url(format!("{}/upload/drive/v3/files", server.uri()));
    let mut progress = Vec::new();

    let uploaded = upload(&client, &options, |bytes| progress.push(bytes))
        .await
        .unwrap();

    assert_eq!(uploaded.id, "file-123");
    assert_eq!(
        uploaded.web_view_link,
        "https://drive.google.com/file/d/file-123/view"
    );
    assert_eq!(progress, vec![11]);
}

#[tokio::test]
async fn upload_small_file_includes_parent_folder_in_metadata() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/upload/drive/v3/files"))
        .and(query_param("uploadType", "multipart"))
        .and(BodyContains(br#""parents":["folder-123"]"#))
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
    let options = UploadFileOptions::new(&path)
        .with_folder("folder-123")
        .with_upload_url(format!("{}/upload/drive/v3/files", server.uri()));

    upload(&client, &options, |_| ()).await.unwrap();
}

#[tokio::test]
async fn upload_large_file_uses_resumable_upload_chunks() {
    let server = MockServer::start().await;
    let session_uri = format!("{}/upload-session", server.uri());
    Mock::given(method("POST"))
        .and(path("/upload/drive/v3/files"))
        .and(header("authorization", "Bearer drive-access"))
        .and(query_param("uploadType", "resumable"))
        .and(query_param("fields", "id,webViewLink"))
        .and(header("x-upload-content-length", "5242883"))
        .and(BodyContains(br#""name":"large.bin""#))
        .respond_with(ResponseTemplate::new(200).insert_header("Location", session_uri.clone()))
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(method("PUT"))
        .and(path("/upload-session"))
        .and(header("authorization", "Bearer drive-access"))
        .and(header("content-range", "bytes 0-5242879/5242883"))
        .and(BodyLength(RESUMABLE_CHUNK_SIZE_BYTES))
        .respond_with(ResponseTemplate::new(308))
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(method("PUT"))
        .and(path("/upload-session"))
        .and(header("authorization", "Bearer drive-access"))
        .and(header("content-range", "bytes 5242880-5242882/5242883"))
        .and(BodyLength(3))
        .and(BodyContains(b"end"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "id": "large-file-123",
            "webViewLink": "https://drive.google.com/file/d/large-file-123/view"
        })))
        .expect(1)
        .mount(&server)
        .await;

    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("large.bin");
    let mut contents = vec![b'a'; MULTIPART_UPLOAD_LIMIT_BYTES as usize];
    contents.extend_from_slice(b"end");
    std::fs::write(&path, contents).unwrap();

    let store = MemoryStore::default();
    let client = test_client(&store);
    let options = UploadFileOptions::new(&path)
        .with_upload_url(format!("{}/upload/drive/v3/files", server.uri()));
    let mut progress = Vec::new();

    let uploaded = upload(&client, &options, |bytes| progress.push(bytes))
        .await
        .unwrap();

    assert_eq!(uploaded.id, "large-file-123");
    assert_eq!(progress, vec![5242880, 5242883]);
}

#[tokio::test]
async fn upload_returns_drive_error_for_permission_denied_response() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/upload/drive/v3/files"))
        .and(query_param("uploadType", "multipart"))
        .respond_with(ResponseTemplate::new(403).set_body_string("forbidden"))
        .expect(1)
        .mount(&server)
        .await;

    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("report.txt");
    std::fs::write(&path, "hello drive").unwrap();

    let store = MemoryStore::default();
    let client = test_client(&store);
    let options = UploadFileOptions::new(&path)
        .with_upload_url(format!("{}/upload/drive/v3/files", server.uri()));

    let err = upload(&client, &options, |_| ()).await.unwrap_err();

    assert!(matches!(err, DriveError::PermissionDenied));
}

#[tokio::test]
async fn upload_uses_explicit_image_mime_type_in_metadata_and_media_part() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/upload/drive/v3/files"))
        .and(query_param("uploadType", "multipart"))
        .and(BodyContains(br#""mimeType":"image/png""#))
        .and(BodyContains(b"Content-Type: image/png"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "id": "image-123",
            "webViewLink": "https://drive.google.com/file/d/image-123/view"
        })))
        .expect(1)
        .mount(&server)
        .await;

    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("image.png");
    std::fs::write(&path, b"png bytes").unwrap();
    let store = MemoryStore::default();
    let client = test_client(&store);
    let options = UploadFileOptions::new(&path)
        .with_mime_type("image/png")
        .with_upload_url(format!("{}/upload/drive/v3/files", server.uri()));

    let uploaded = upload(&client, &options, |_| ()).await.unwrap();

    assert_eq!(uploaded.id, "image-123");
}

#[tokio::test]
async fn create_anyone_reader_permission_preserves_google_policy_reason() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/drive/v3/files/image-123/permissions"))
        .and(query_param("supportsAllDrives", "true"))
        .and(header("authorization", "Bearer drive-access"))
        .and(BodyContains(br#""type":"anyone""#))
        .and(BodyContains(br#""role":"reader""#))
        .respond_with(ResponseTemplate::new(400).set_body_json(serde_json::json!({
            "error": {
                "code": 400,
                "errors": [{"reason": "publishOutNotPermitted"}]
            }
        })))
        .expect(1)
        .mount(&server)
        .await;

    let store = MemoryStore::default();
    let client = test_client(&store);
    let options = DriveFileOperationOptions::new("image-123")
        .with_files_url(format!("{}/drive/v3/files", server.uri()));

    let error = create_anyone_reader_permission(&client, &options)
        .await
        .unwrap_err();

    match error {
        DriveError::Api { status, body } => {
            assert_eq!(status, reqwest::StatusCode::BAD_REQUEST);
            assert!(body.contains("publishOutNotPermitted"));
        }
        other => panic!("expected Drive API error, got {other:?}"),
    }
}

#[tokio::test]
async fn delete_file_removes_the_staged_drive_resource() {
    let server = MockServer::start().await;
    Mock::given(method("DELETE"))
        .and(path("/drive/v3/files/image-123"))
        .and(query_param("supportsAllDrives", "true"))
        .and(header("authorization", "Bearer drive-access"))
        .respond_with(ResponseTemplate::new(204))
        .expect(1)
        .mount(&server)
        .await;

    let store = MemoryStore::default();
    let client = test_client(&store);
    let options = DriveFileOperationOptions::new("image-123")
        .with_files_url(format!("{}/drive/v3/files", server.uri()));

    delete_file(&client, &options).await.unwrap();
}

#[tokio::test]
async fn trash_file_marks_the_drive_resource_as_trashed() {
    let server = MockServer::start().await;
    Mock::given(method("PATCH"))
        .and(path("/drive/v3/files/office-document-123"))
        .and(query_param("supportsAllDrives", "true"))
        .and(header("authorization", "Bearer drive-access"))
        .and(body_json(serde_json::json!({
            "trashed": true
        })))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "id": "office-document-123",
            "trashed": true
        })))
        .expect(1)
        .mount(&server)
        .await;

    let store = MemoryStore::default();
    let client = test_client(&store);
    let options = DriveFileOperationOptions::new("office-document-123")
        .with_files_url(format!("{}/drive/v3/files", server.uri()));

    trash_file(&client, &options).await.unwrap();
}

#[cfg(not(windows))]
#[test]
fn download_names_keep_drive_characters_verbatim_off_windows() {
    for name in ["Q3: plan?.txt", r"a/b\c.txt", "notes...", "nul.txt", "CON"] {
        assert_eq!(portable_file_name(name.to_string()), name);
    }
}

#[cfg(windows)]
#[test]
fn download_names_replace_characters_windows_cannot_create() {
    for (name, expected) in [
        ("Q3: plan?.txt", "Q3_ plan_.txt"),
        (r"a/b\c.txt", "a_b_c.txt"),
        ("<>:\"|?*.txt", "_______.txt"),
        ("notes...", "notes"),
        ("trailing space  ", "trailing space"),
        ("nul.txt", "_nul.txt"),
        ("CON", "_CON"),
        ("com9.log", "_com9.log"),
        ("....", "download"),
        ("Roadmap.docx", "Roadmap.docx"),
        ("console.log", "console.log"),
    ] {
        assert_eq!(portable_file_name(name.to_string()), expected, "{name:?}");
    }
}

#[cfg(windows)]
#[tokio::test]
async fn download_rewrites_drive_names_windows_cannot_create() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/drive/v3/files/file-1"))
        .and(header("authorization", "Bearer drive-access"))
        .and(query_param("fields", "name,mimeType"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "name": "Q3: plan?.txt",
            "mimeType": "text/plain"
        })))
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/drive/v3/files/file-1"))
        .and(header("authorization", "Bearer drive-access"))
        .and(query_param("alt", "media"))
        .respond_with(ResponseTemplate::new(200).set_body_string("plan contents"))
        .expect(1)
        .mount(&server)
        .await;

    let temp = tempfile::tempdir().unwrap();
    let _current_dir = CurrentDirGuard::enter(temp.path());

    let store = MemoryStore::default();
    let client = test_client(&store);
    let options = DownloadFileOptions::new("file-1")
        .with_files_url(format!("{}/drive/v3/files", server.uri()));

    let downloaded = download(&client, &options, |_| ()).await.unwrap();

    assert_eq!(
        downloaded.path.canonicalize().unwrap(),
        temp.path().join("Q3_ plan_.txt").canonicalize().unwrap()
    );
    assert_eq!(
        std::fs::read_to_string(downloaded.path).unwrap(),
        "plan contents"
    );
}

fn updated_file_json(
    mime_type: &str,
    modified_time: &str,
    md5_checksum: &str,
) -> serde_json::Value {
    serde_json::json!({
        "id": "file-123",
        "name": "deck.pptx",
        "mimeType": mime_type,
        "modifiedTime": modified_time,
        "version": "7",
        "md5Checksum": md5_checksum,
        "size": "11",
        "headRevisionId": "revision-7",
        "webViewLink": "https://drive.google.com/file/d/file-123/view"
    })
}

const PPTX_MIME_TYPE: &str =
    "application/vnd.openxmlformats-officedocument.presentationml.presentation";

async fn mount_current_file(server: &MockServer, file: serde_json::Value, times: u64) {
    Mock::given(method("GET"))
        .and(path("/drive/v3/files/file-123"))
        .and(header("authorization", "Bearer drive-access"))
        .and(query_param("supportsAllDrives", "true"))
        .respond_with(ResponseTemplate::new(200).set_body_json(file))
        .up_to_n_times(times)
        .expect(times)
        .mount(server)
        .await;
}

fn update_options(server: &MockServer, path: &std::path::Path) -> UpdateFileContentOptions {
    UpdateFileContentOptions::new("file-123", path)
        .with_files_url(format!("{}/drive/v3/files", server.uri()))
        .with_upload_url(format!("{}/upload/drive/v3/files", server.uri()))
}

#[tokio::test]
async fn update_file_content_patches_media_in_place_and_reads_the_new_version_back() {
    let server = MockServer::start().await;
    mount_current_file(
        &server,
        updated_file_json(PPTX_MIME_TYPE, "2026-06-24T10:00:00.000Z", "old-md5"),
        1,
    )
    .await;
    Mock::given(method("PATCH"))
        .and(path("/upload/drive/v3/files/file-123"))
        .and(header("authorization", "Bearer drive-access"))
        .and(query_param("uploadType", "multipart"))
        .and(query_param("supportsAllDrives", "true"))
        .and(BodyContains(
            br#"{"mimeType":"application/vnd.openxmlformats-officedocument.presentationml.presentation"}"#,
        ))
        .and(BodyContains(
            b"Content-Type: application/vnd.openxmlformats-officedocument.presentationml.presentation",
        ))
        .and(BodyContains(b"new content"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({})))
        .expect(1)
        .mount(&server)
        .await;
    mount_current_file(
        &server,
        updated_file_json(PPTX_MIME_TYPE, "2026-06-24T11:00:00.000Z", "new-md5"),
        1,
    )
    .await;

    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("local-name.pptx");
    std::fs::write(&path, "new content").unwrap();
    let store = MemoryStore::default();
    let client = test_client(&store);
    let mut progress = Vec::new();

    let updated = update_file_content(&client, &update_options(&server, &path), |bytes| {
        progress.push(bytes)
    })
    .await
    .unwrap();

    assert_eq!(updated.id, "file-123");
    assert_eq!(updated.modified_time, "2026-06-24T11:00:00.000Z");
    assert_eq!(updated.md5_checksum.as_deref(), Some("new-md5"));
    assert_eq!(progress, vec![11]);
}

#[tokio::test]
async fn update_file_content_sends_requested_name_and_mime_type() {
    let server = MockServer::start().await;
    mount_current_file(
        &server,
        updated_file_json(PPTX_MIME_TYPE, "2026-06-24T10:00:00.000Z", "old-md5"),
        2,
    )
    .await;
    Mock::given(method("PATCH"))
        .and(path("/upload/drive/v3/files/file-123"))
        .and(BodyContains(
            br#"{"name":"renamed.pdf","mimeType":"application/pdf"}"#,
        ))
        .and(BodyContains(b"Content-Type: application/pdf"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({})))
        .expect(1)
        .mount(&server)
        .await;

    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("report.pdf");
    std::fs::write(&path, "new content").unwrap();
    let store = MemoryStore::default();
    let client = test_client(&store);
    let options = update_options(&server, &path)
        .with_name("renamed.pdf")
        .with_mime_type("application/pdf");

    update_file_content(&client, &options, |_| ())
        .await
        .unwrap();
}

#[tokio::test]
async fn update_file_content_accepts_the_same_modified_time_in_another_offset() {
    let server = MockServer::start().await;
    mount_current_file(
        &server,
        updated_file_json(PPTX_MIME_TYPE, "2026-06-24T10:00:00.000Z", "ABC123"),
        2,
    )
    .await;
    Mock::given(method("PATCH"))
        .and(path("/upload/drive/v3/files/file-123"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({})))
        .expect(1)
        .mount(&server)
        .await;

    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("deck.pptx");
    std::fs::write(&path, "new content").unwrap();
    let store = MemoryStore::default();
    let client = test_client(&store);
    let options = update_options(&server, &path)
        .with_expected_modified_time("2026-06-24T17:00:00+07:00")
        .with_expected_md5_checksum("abc123");

    update_file_content(&client, &options, |_| ())
        .await
        .unwrap();
}

#[tokio::test]
async fn update_file_content_refuses_when_the_drive_file_changed_after_the_expected_version() {
    let server = MockServer::start().await;
    mount_current_file(
        &server,
        updated_file_json(PPTX_MIME_TYPE, "2026-06-24T12:00:00.000Z", "newer-md5"),
        2,
    )
    .await;
    Mock::given(method("PATCH"))
        .respond_with(ResponseTemplate::new(200))
        .expect(0)
        .mount(&server)
        .await;

    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("deck.pptx");
    std::fs::write(&path, "new content").unwrap();
    let store = MemoryStore::default();
    let client = test_client(&store);

    let stale_time =
        update_options(&server, &path).with_expected_modified_time("2026-06-24T10:00:00.000Z");
    let err = update_file_content(&client, &stale_time, |_| ())
        .await
        .unwrap_err();
    assert!(matches!(err, DriveError::VersionMismatch(_)));

    let stale_checksum = update_options(&server, &path).with_expected_md5_checksum("old-md5");
    let err = update_file_content(&client, &stale_checksum, |_| ())
        .await
        .unwrap_err();
    assert!(matches!(err, DriveError::VersionMismatch(_)));
}

#[tokio::test]
async fn update_file_content_refuses_native_google_files() {
    let server = MockServer::start().await;
    mount_current_file(
        &server,
        serde_json::json!({
            "id": "file-123",
            "name": "Roadmap",
            "mimeType": "application/vnd.google-apps.document",
            "modifiedTime": "2026-06-24T10:00:00.000Z",
            "version": "3",
            "webViewLink": "https://docs.google.com/document/d/file-123/edit"
        }),
        1,
    )
    .await;
    Mock::given(method("PATCH"))
        .respond_with(ResponseTemplate::new(200))
        .expect(0)
        .mount(&server)
        .await;

    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("roadmap.docx");
    std::fs::write(&path, "new content").unwrap();
    let store = MemoryStore::default();
    let client = test_client(&store);

    let err = update_file_content(&client, &update_options(&server, &path), |_| ())
        .await
        .unwrap_err();

    assert!(matches!(err, DriveError::NativeGoogleFile(_)));
}

#[tokio::test]
async fn update_file_content_uses_a_resumable_patch_for_large_files() {
    let server = MockServer::start().await;
    let session_uri = format!("{}/upload-session", server.uri());
    mount_current_file(
        &server,
        updated_file_json(PPTX_MIME_TYPE, "2026-06-24T10:00:00.000Z", "old-md5"),
        2,
    )
    .await;
    Mock::given(method("PATCH"))
        .and(path("/upload/drive/v3/files/file-123"))
        .and(query_param("uploadType", "resumable"))
        .and(header("x-upload-content-length", "5242883"))
        .and(header("x-upload-content-type", PPTX_MIME_TYPE))
        .respond_with(ResponseTemplate::new(200).insert_header("Location", session_uri.clone()))
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(method("PUT"))
        .and(path("/upload-session"))
        .and(header("content-range", "bytes 0-5242879/5242883"))
        .respond_with(ResponseTemplate::new(308))
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(method("PUT"))
        .and(path("/upload-session"))
        .and(header("content-range", "bytes 5242880-5242882/5242883"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({})))
        .expect(1)
        .mount(&server)
        .await;

    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("large.pptx");
    let mut contents = vec![b'a'; MULTIPART_UPLOAD_LIMIT_BYTES as usize];
    contents.extend_from_slice(b"end");
    std::fs::write(&path, contents).unwrap();
    let store = MemoryStore::default();
    let client = test_client(&store);
    let mut progress = Vec::new();

    update_file_content(&client, &update_options(&server, &path), |bytes| {
        progress.push(bytes)
    })
    .await
    .unwrap();

    assert_eq!(progress, vec![5242880, 5242883]);
}

#[tokio::test]
async fn list_revisions_returns_every_page_oldest_first() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/drive/v3/files/file-123/revisions"))
        .and(header("authorization", "Bearer drive-access"))
        .and(AbsentQueryParam("pageToken"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "nextPageToken": "token-2",
            "revisions": [{
                "id": "revision-1",
                "modifiedTime": "2026-06-24T10:00:00.000Z",
                "originalFilename": "deck.pptx",
                "size": "10",
                "md5Checksum": "md5-1"
            }]
        })))
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/drive/v3/files/file-123/revisions"))
        .and(query_param("pageToken", "token-2"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "revisions": [{
                "id": "revision-2",
                "modifiedTime": "2026-06-24T11:00:00.000Z",
                "keepForever": true
            }]
        })))
        .expect(1)
        .mount(&server)
        .await;

    let store = MemoryStore::default();
    let client = test_client(&store);
    let options = DriveFileOperationOptions::new("file-123")
        .with_files_url(format!("{}/drive/v3/files", server.uri()));

    let revisions = list_revisions(&client, &options).await.unwrap();

    assert_eq!(
        revisions
            .iter()
            .map(|revision| revision.id.as_str())
            .collect::<Vec<_>>(),
        vec!["revision-1", "revision-2"]
    );
    assert_eq!(revisions[0].md5_checksum.as_deref(), Some("md5-1"));
    assert!(revisions[1].keep_forever);
}

fn folder_upload_tree() -> tempfile::TempDir {
    let temp = tempfile::tempdir().unwrap();
    let project = temp.path().join("project");
    std::fs::create_dir_all(project.join("sub")).unwrap();
    std::fs::write(project.join("a.txt"), "aaa").unwrap();
    std::fs::write(project.join("b.txt"), "bbbb").unwrap();
    std::fs::write(project.join("sub").join("c.txt"), "cc").unwrap();
    temp
}

fn children_page(files: serde_json::Value) -> ResponseTemplate {
    ResponseTemplate::new(200).set_body_json(serde_json::json!({ "files": files }))
}

async fn mount_children(server: &MockServer, folder_id: &str, files: serde_json::Value) {
    Mock::given(method("GET"))
        .and(path("/drive/v3/files"))
        .and(query_param(
            "q",
            format!("'{folder_id}' in parents and trashed = false"),
        ))
        .respond_with(children_page(files))
        .expect(1)
        .mount(server)
        .await;
}

fn drive_child(id: &str, name: &str, mime_type: &str) -> serde_json::Value {
    serde_json::json!({
        "id": id,
        "name": name,
        "parents": ["placeholder-parent"],
        "mimeType": mime_type,
        "modifiedTime": "2026-11-29T00:00:00.000Z"
    })
}

fn folder_upload_options(server: &MockServer, root: &std::path::Path) -> FolderUploadOptions {
    let folder = scan_local_folder(&root.join("project")).unwrap();
    FolderUploadOptions::new(folder, "dest-1")
        .with_files_url(format!("{}/drive/v3/files", server.uri()))
        .with_upload_url(format!("{}/upload/drive/v3/files", server.uri()))
}

fn item_summary(items: &[FolderUploadItem]) -> Vec<(String, FolderUploadStatus, Option<String>)> {
    items
        .iter()
        .map(|item| (item.path.clone(), item.status, item.id.clone()))
        .collect()
}

#[tokio::test]
async fn upload_folder_reuses_existing_folders_skips_existing_files_and_uploads_the_rest() {
    let server = MockServer::start().await;
    mount_children(
        &server,
        "dest-1",
        serde_json::json!([drive_child(
            "existing-project",
            "project",
            DRIVE_FOLDER_MIME_TYPE
        )]),
    )
    .await;
    mount_children(
        &server,
        "existing-project",
        serde_json::json!([
            drive_child("existing-a", "a.txt", "text/plain"),
            drive_child("other-sub", "sub", "text/plain")
        ]),
    )
    .await;
    Mock::given(method("POST"))
        .and(path("/drive/v3/files"))
        .and(body_json(serde_json::json!({
            "name": "sub",
            "mimeType": DRIVE_FOLDER_MIME_TYPE,
            "parents": ["existing-project"]
        })))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "id": "new-sub",
            "webViewLink": "https://drive.google.com/drive/folders/new-sub"
        })))
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path("/upload/drive/v3/files"))
        .and(BodyContains(br#""name":"b.txt""#))
        .and(BodyContains(br#""parents":["existing-project"]"#))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "id": "new-b",
            "webViewLink": "https://drive.google.com/file/d/new-b/view"
        })))
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path("/upload/drive/v3/files"))
        .and(BodyContains(br#""name":"c.txt""#))
        .and(BodyContains(br#""parents":["new-sub"]"#))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "id": "new-c",
            "webViewLink": "https://drive.google.com/file/d/new-c/view"
        })))
        .expect(1)
        .mount(&server)
        .await;

    let temp = folder_upload_tree();
    let store = MemoryStore::default();
    let client = test_client(&store);
    let options = folder_upload_options(&server, temp.path());
    let mut finished = Vec::new();

    let items = upload_folder(&client, &options, |event| {
        if let FolderUploadEvent::Item(item) = event {
            finished.push(item.path.clone());
        }
    })
    .await
    .unwrap();

    use FolderUploadStatus::{Created, Skipped};
    assert_eq!(
        item_summary(&items),
        vec![
            ("project".into(), Skipped, Some("existing-project".into())),
            ("project/a.txt".into(), Skipped, Some("existing-a".into())),
            ("project/b.txt".into(), Created, Some("new-b".into())),
            ("project/sub".into(), Created, Some("new-sub".into())),
            ("project/sub/c.txt".into(), Created, Some("new-c".into())),
        ]
    );
    assert_eq!(items[2].size, Some(4));
    assert_eq!(finished.len(), items.len());
}

#[tokio::test]
async fn upload_folder_dry_run_reads_drive_but_writes_nothing() {
    let server = MockServer::start().await;
    mount_children(
        &server,
        "dest-1",
        serde_json::json!([drive_child(
            "existing-project",
            "project",
            DRIVE_FOLDER_MIME_TYPE
        )]),
    )
    .await;
    mount_children(
        &server,
        "existing-project",
        serde_json::json!([drive_child("existing-a", "a.txt", "text/plain")]),
    )
    .await;
    Mock::given(method("POST"))
        .respond_with(ResponseTemplate::new(500))
        .expect(0)
        .mount(&server)
        .await;

    let temp = folder_upload_tree();
    let store = MemoryStore::default();
    let client = test_client(&store);
    let options = folder_upload_options(&server, temp.path()).with_dry_run(true);

    let items = upload_folder(&client, &options, |_| {}).await.unwrap();

    use FolderUploadStatus::{Skipped, WouldCreate};
    assert_eq!(
        item_summary(&items),
        vec![
            ("project".into(), Skipped, Some("existing-project".into())),
            ("project/a.txt".into(), Skipped, Some("existing-a".into())),
            ("project/b.txt".into(), WouldCreate, None),
            ("project/sub".into(), WouldCreate, None),
            ("project/sub/c.txt".into(), WouldCreate, None),
        ]
    );
}

#[tokio::test]
async fn upload_folder_fails_a_folder_with_duplicate_drive_names_and_its_contents() {
    let server = MockServer::start().await;
    mount_children(
        &server,
        "dest-1",
        serde_json::json!([
            drive_child("project-1", "project", DRIVE_FOLDER_MIME_TYPE),
            drive_child("project-2", "project", DRIVE_FOLDER_MIME_TYPE)
        ]),
    )
    .await;
    Mock::given(method("POST"))
        .respond_with(ResponseTemplate::new(500))
        .expect(0)
        .mount(&server)
        .await;

    let temp = folder_upload_tree();
    let store = MemoryStore::default();
    let client = test_client(&store);
    let options = folder_upload_options(&server, temp.path());

    let items = upload_folder(&client, &options, |_| {}).await.unwrap();

    assert_eq!(items.len(), 5);
    assert!(items
        .iter()
        .all(|item| item.status == FolderUploadStatus::Failed));
    assert_eq!(
        items[0].error.as_deref(),
        Some("2 Drive folders have this name; rename or remove all but one")
    );
    assert_eq!(
        items[4].error.as_deref(),
        Some("parent folder was not uploaded")
    );
}

#[tokio::test]
async fn upload_folder_keeps_going_after_a_file_fails() {
    let server = MockServer::start().await;
    mount_children(&server, "dest-1", serde_json::json!([])).await;
    Mock::given(method("POST"))
        .and(path("/drive/v3/files"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "id": "new-folder",
            "webViewLink": "https://drive.google.com/drive/folders/new-folder"
        })))
        .expect(2)
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path("/upload/drive/v3/files"))
        .and(BodyContains(br#""name":"a.txt""#))
        .respond_with(ResponseTemplate::new(500).set_body_string("backend error"))
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path("/upload/drive/v3/files"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "id": "new-file",
            "webViewLink": "https://drive.google.com/file/d/new-file/view"
        })))
        .expect(2)
        .mount(&server)
        .await;

    let temp = folder_upload_tree();
    let store = MemoryStore::default();
    let client = test_client(&store);
    let options = folder_upload_options(&server, temp.path());

    let items = upload_folder(&client, &options, |_| {}).await.unwrap();

    let statuses = items.iter().map(|item| item.status).collect::<Vec<_>>();
    use FolderUploadStatus::{Created, Failed};
    assert_eq!(statuses, vec![Created, Failed, Created, Created, Created]);
    assert!(items[1].error.as_deref().unwrap().contains("backend error"));
}

#[cfg(unix)]
#[test]
fn scan_local_folder_sorts_entries_and_marks_unreadable_ones() {
    use std::os::unix::fs::PermissionsExt;

    let temp = folder_upload_tree();
    let project = temp.path().join("project");
    let locked = project.join("locked.txt");
    std::fs::write(&locked, "secret").unwrap();
    std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o000)).unwrap();

    let folder = scan_local_folder(&project).unwrap();
    std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o644)).unwrap();

    let names = folder
        .entries
        .iter()
        .map(|entry| entry.name().to_string())
        .collect::<Vec<_>>();
    assert_eq!(names, vec!["a.txt", "b.txt", "locked.txt", "sub"]);
    assert!(matches!(folder.entries[2], LocalEntry::Unreadable(_)));
    assert_eq!(folder.file_count(), 3);
    assert_eq!(folder.total_bytes(), 9);
}
