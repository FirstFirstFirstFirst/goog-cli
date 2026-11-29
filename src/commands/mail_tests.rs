use crate::commands::CommandContext;
use base64::Engine;
use chrono::{Duration, Utc};
use serde_json::Value;
use std::io::Cursor;
use wiremock::matchers::{body_json, body_string_contains, header, method, path, query_param};
use wiremock::{Match, Mock, MockServer, Request, ResponseTemplate};

use crate::auth::account::{AccountStore, Token};
use crate::auth::client::AuthClient;
use crate::auth::config::{Config, OAuthAppConfig, OAuthAppType, SettingsConfig};
use crate::auth::state::{load_runtime_state_from_path, resource_key};
use crate::auth::testing::MemoryStore;
use crate::mail::{
    draft_web_link, DraftAttachment, DraftBody, DraftBodyFormat, DraftEdit, DraftMessage,
    GMAIL_SCOPE,
};
use crate::test_support::CurrentDirGuard;

use super::mail::*;

#[test]
fn resolve_draft_body_supports_literal_file_and_stdin_sources() {
    let temp = tempfile::tempdir().unwrap();
    let body_path = temp.path().join("message.txt");
    std::fs::write(&body_path, "Body from file").unwrap();

    let mut empty_stdin = Cursor::new(Vec::<u8>::new());
    assert_eq!(
        resolve_draft_body_from_reader(Some("Literal body".into()), &mut empty_stdin)
            .unwrap()
            .as_deref(),
        Some("Literal body")
    );

    assert_eq!(
        resolve_draft_body_from_reader(Some(format!("@{}", body_path.display())), &mut empty_stdin)
            .unwrap()
            .as_deref(),
        Some("Body from file")
    );

    let mut stdin = Cursor::new("Body from stdin".as_bytes());
    assert_eq!(
        resolve_draft_body_from_reader(Some("-".into()), &mut stdin)
            .unwrap()
            .as_deref(),
        Some("Body from stdin")
    );

    assert_eq!(
        resolve_draft_body_from_reader(None, &mut empty_stdin).unwrap(),
        None
    );
}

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

fn mail_token() -> Token {
    scoped_mail_token("mail-access")
}

fn scoped_mail_token(access_token: &str) -> Token {
    Token {
        access_token: access_token.into(),
        refresh_token: "refresh-123".into(),
        expiry: Utc::now() + Duration::hours(1),
        scopes: vec![GMAIL_SCOPE.into()],
    }
}

fn draft_link() -> String {
    draft_web_link("alice@example.com", THREAD_ID, "draft-123").unwrap()
}

/// Gmail API Thread IDs are hex, which the Gmail link encodes in decimal.
const THREAD_ID: &str = "1234abcd";

fn test_client(store: &MemoryStore) -> AuthClient<'_, MemoryStore> {
    store
        .save_token("alice@example.com", &mail_token())
        .unwrap();
    AuthClient::from_config(test_config(), store, None).unwrap()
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
        .save_token("alice@example.com", &scoped_mail_token("alice-access"))
        .unwrap();
    store
        .save_token("bob@example.com", &scoped_mail_token("bob-access"))
        .unwrap();
    store
        .save_token("carol@example.com", &scoped_mail_token("carol-access"))
        .unwrap();
    store
}

struct AbsentQueryParam(&'static str);

impl Match for AbsentQueryParam {
    fn matches(&self, request: &Request) -> bool {
        !request.url.query_pairs().any(|(name, _)| name == self.0)
    }
}

struct DraftRawMessageMatcher {
    expected: &'static str,
}

impl Match for DraftRawMessageMatcher {
    fn matches(&self, request: &Request) -> bool {
        let Ok(body) = serde_json::from_slice::<Value>(&request.body) else {
            return false;
        };
        let Some(raw) = body
            .get("message")
            .and_then(|message| message.get("raw"))
            .and_then(Value::as_str)
        else {
            return false;
        };
        let Ok(decoded) = base64::engine::general_purpose::URL_SAFE_NO_PAD.decode(raw) else {
            return false;
        };
        String::from_utf8(decoded)
            .map(|message| message == self.expected)
            .unwrap_or(false)
    }
}

#[tokio::test]
async fn run_list_defaults_to_inbox_limit_10_and_renders_summary_table() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/gmail/v1/users/me/messages"))
        .and(header("authorization", "Bearer mail-access"))
        .and(query_param("maxResults", "10"))
        .and(query_param("labelIds", "INBOX"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "messages": [
                { "id": "message-1" }
            ]
        })))
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/gmail/v1/users/me/messages/message-1"))
        .and(query_param("format", "metadata"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "id": "message-1",
            "payload": {
                "headers": [
                    { "name": "Date", "value": "Wed, 24 Jun 2026 10:00:00 +0000" },
                    { "name": "From", "value": "Alice <alice@example.com>" },
                    { "name": "Subject", "value": "Roadmap" }
                ]
            }
        })))
        .expect(1)
        .mount(&server)
        .await;

    let store = MemoryStore::default();
    let client = test_client(&store);
    let mut out = Vec::new();
    let messages_url = format!("{}/gmail/v1/users/me/messages", server.uri());

    run_list_to(&client, None, None, false, &mut out, Some(&messages_url))
        .await
        .unwrap();

    assert_eq!(
        String::from_utf8(out).unwrap(),
        "DATE\tFROM\tSUBJECT\tMESSAGE ID\nWed, 24 Jun 2026 10:00:00 +0000\tAlice <alice@example.com>\tRoadmap\tmessage-1\n"
    );
}

#[tokio::test]
async fn run_list_uses_explicit_limit_for_inbox_messages() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/gmail/v1/users/me/messages"))
        .and(header("authorization", "Bearer mail-access"))
        .and(query_param("maxResults", "25"))
        .and(query_param("labelIds", "INBOX"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "messages": []
        })))
        .expect(1)
        .mount(&server)
        .await;

    let store = MemoryStore::default();
    let client = test_client(&store);
    let mut out = Vec::new();
    let messages_url = format!("{}/gmail/v1/users/me/messages", server.uri());

    run_list_to(
        &client,
        None,
        Some(25),
        false,
        &mut out,
        Some(&messages_url),
    )
    .await
    .unwrap();

    assert_eq!(
        String::from_utf8(out).unwrap(),
        "DATE\tFROM\tSUBJECT\tMESSAGE ID\n"
    );
}

#[tokio::test]
async fn run_list_with_query_emits_ndjson_summary_rows() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/gmail/v1/users/me/messages"))
        .and(query_param("maxResults", "25"))
        .and(query_param("q", "has:attachment"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "messages": [
                { "id": "message-1" }
            ]
        })))
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/gmail/v1/users/me/messages/message-1"))
        .and(query_param("format", "metadata"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "id": "message-1",
            "payload": {
                "headers": [
                    { "name": "Date", "value": "Wed, 24 Jun 2026 10:00:00 +0000" },
                    { "name": "From", "value": "Alice <alice@example.com>" },
                    { "name": "Subject", "value": "Roadmap" }
                ]
            }
        })))
        .expect(1)
        .mount(&server)
        .await;

    let store = MemoryStore::default();
    let client = test_client(&store);
    let mut out = Vec::new();
    let messages_url = format!("{}/gmail/v1/users/me/messages", server.uri());

    run_list_to(
        &client,
        Some("has:attachment".into()),
        Some(25),
        true,
        &mut out,
        Some(&messages_url),
    )
    .await
    .unwrap();

    assert_eq!(
        String::from_utf8(out).unwrap(),
        "{\"messageId\":\"message-1\",\"date\":\"Wed, 24 Jun 2026 10:00:00 +0000\",\"from\":\"Alice <alice@example.com>\",\"subject\":\"Roadmap\"}\n"
    );
}

#[tokio::test]
async fn run_list_with_query_defaults_to_limit_10_without_forcing_inbox_and_renders_table() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/gmail/v1/users/me/messages"))
        .and(header("authorization", "Bearer mail-access"))
        .and(query_param("maxResults", "10"))
        .and(query_param("q", "from:alice@example.com"))
        .and(query_param("fields", "messages(id),nextPageToken"))
        .and(AbsentQueryParam("labelIds"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "messages": [
                { "id": "message-1" }
            ]
        })))
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/gmail/v1/users/me/messages/message-1"))
        .and(query_param("format", "metadata"))
        .and(query_param("metadataHeaders", "Date"))
        .and(query_param("metadataHeaders", "From"))
        .and(query_param("metadataHeaders", "Subject"))
        .and(query_param("fields", "id,payload(headers(name,value))"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "id": "message-1",
            "payload": {
                "headers": [
                    { "name": "Date", "value": "Wed, 24 Jun 2026 10:00:00 +0000" },
                    { "name": "From", "value": "Alice <alice@example.com>" },
                    { "name": "Subject", "value": "Roadmap" }
                ]
            }
        })))
        .expect(1)
        .mount(&server)
        .await;

    let store = MemoryStore::default();
    let client = test_client(&store);
    let mut out = Vec::new();
    let messages_url = format!("{}/gmail/v1/users/me/messages", server.uri());

    run_list_to(
        &client,
        Some("from:alice@example.com".into()),
        None,
        false,
        &mut out,
        Some(&messages_url),
    )
    .await
    .unwrap();

    assert_eq!(
        String::from_utf8(out).unwrap(),
        "DATE\tFROM\tSUBJECT\tMESSAGE ID\nWed, 24 Jun 2026 10:00:00 +0000\tAlice <alice@example.com>\tRoadmap\tmessage-1\n"
    );
}

#[tokio::test]
async fn run_list_with_query_prints_no_matches_message_for_empty_table_results() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/gmail/v1/users/me/messages"))
        .and(header("authorization", "Bearer mail-access"))
        .and(query_param("maxResults", "10"))
        .and(query_param("q", "zzzzxyqqqnotexist12345"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "resultSizeEstimate": 0
        })))
        .expect(1)
        .mount(&server)
        .await;

    let store = MemoryStore::default();
    let client = test_client(&store);
    let mut out = Vec::new();
    let messages_url = format!("{}/gmail/v1/users/me/messages", server.uri());

    run_list_to(
        &client,
        Some("zzzzxyqqqnotexist12345".into()),
        None,
        false,
        &mut out,
        Some(&messages_url),
    )
    .await
    .unwrap();

    assert_eq!(
        String::from_utf8(out).unwrap(),
        "No matching messages found.\n"
    );
}

#[tokio::test]
async fn run_list_with_query_prints_empty_json_array_for_empty_json_results() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/gmail/v1/users/me/messages"))
        .and(header("authorization", "Bearer mail-access"))
        .and(query_param("maxResults", "10"))
        .and(query_param("q", "zzzzxyqqqnotexist12345"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "resultSizeEstimate": 0
        })))
        .expect(1)
        .mount(&server)
        .await;

    let store = MemoryStore::default();
    let client = test_client(&store);
    let mut out = Vec::new();
    let messages_url = format!("{}/gmail/v1/users/me/messages", server.uri());

    run_list_to(
        &client,
        Some("zzzzxyqqqnotexist12345".into()),
        None,
        true,
        &mut out,
        Some(&messages_url),
    )
    .await
    .unwrap();

    assert_eq!(String::from_utf8(out).unwrap(), "[]\n");
}

#[tokio::test]
async fn run_draft_create_posts_rfc_2822_message_and_renders_summary() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/gmail/v1/users/me/drafts"))
        .and(header("authorization", "Bearer mail-access"))
        .and(DraftRawMessageMatcher {
            expected: "To: Alice <alice@example.com>, bob@example.com\r\n\
Cc: Carol <carol@example.com>\r\n\
Bcc: Dave <dave@example.com>\r\n\
Subject: Status update\r\n\
MIME-Version: 1.0\r\n\
Content-Type: text/plain; charset=UTF-8\r\n\
Content-Transfer-Encoding: 8bit\r\n\
\r\n\
Hello Bob,\r\n\
\r\n\
Draft body.\r\n",
        })
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "id": "draft-123",
            "message": { "id": "message-123", "threadId": "1234abcd" }
        })))
        .expect(1)
        .mount(&server)
        .await;

    let store = MemoryStore::default();
    let client = test_client(&store);
    let mut out = Vec::new();
    let drafts_url = format!("{}/gmail/v1/users/me/drafts", server.uri());

    run_draft_create_to(
        &client,
        DraftMessage {
            to: vec!["Alice <alice@example.com>".into(), "bob@example.com".into()],
            cc: vec!["Carol <carol@example.com>".into()],
            bcc: vec!["Dave <dave@example.com>".into()],
            subject: "Status update".into(),
            body: DraftBody::new("Hello Bob,\n\nDraft body.", DraftBodyFormat::PlainText),
            attachments: vec![],
            thread: None,
        },
        MessageSource::New,
        false,
        &mut out,
        Some(&drafts_url),
    )
    .await
    .unwrap();

    assert_eq!(
        String::from_utf8(out).unwrap(),
        format!(
            "DRAFT ID\tMESSAGE ID\tTHREAD ID\tLINK\ndraft-123\tmessage-123\t1234abcd\t{}\n",
            draft_link()
        )
    );
}

#[tokio::test]
async fn run_draft_create_posts_html_message() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/gmail/v1/users/me/drafts"))
        .and(header("authorization", "Bearer mail-access"))
        .and(DraftRawMessageMatcher {
            expected: "To: alice@example.com\r\n\
Subject: Rich draft\r\n\
MIME-Version: 1.0\r\n\
Content-Type: text/html; charset=UTF-8\r\n\
Content-Transfer-Encoding: 8bit\r\n\
\r\n\
<p>Hello <strong>Alice</strong>.</p>\r\n",
        })
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "id": "draft-123",
            "message": { "id": "message-123", "threadId": "1234abcd" }
        })))
        .expect(1)
        .mount(&server)
        .await;

    let store = MemoryStore::default();
    let client = test_client(&store);
    let mut out = Vec::new();
    let drafts_url = format!("{}/gmail/v1/users/me/drafts", server.uri());

    run_draft_create_to(
        &client,
        DraftMessage {
            to: vec!["alice@example.com".into()],
            cc: vec![],
            bcc: vec![],
            subject: "Rich draft".into(),
            body: DraftBody::new(
                "<p>Hello <strong>Alice</strong>.</p>",
                DraftBodyFormat::Html,
            ),
            attachments: vec![],
            thread: None,
        },
        MessageSource::New,
        false,
        &mut out,
        Some(&drafts_url),
    )
    .await
    .unwrap();

    assert_eq!(
        String::from_utf8(out).unwrap(),
        format!(
            "DRAFT ID\tMESSAGE ID\tTHREAD ID\tLINK\ndraft-123\tmessage-123\t1234abcd\t{}\n",
            draft_link()
        )
    );
}

#[tokio::test]
async fn run_draft_create_posts_html_multipart_message_with_attachment() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/gmail/v1/users/me/drafts"))
        .and(header("authorization", "Bearer mail-access"))
        .and(DraftRawMessageMatcher {
            expected: "To: alice@example.com\r\n\
Subject: Attached draft\r\n\
MIME-Version: 1.0\r\n\
Content-Type: multipart/mixed; boundary=\"goog-cli-draft-boundary\"\r\n\
\r\n\
--goog-cli-draft-boundary\r\n\
Content-Type: text/html; charset=UTF-8\r\n\
Content-Transfer-Encoding: 8bit\r\n\
\r\n\
<p>See <mark>attached</mark>.</p>\r\n\
--goog-cli-draft-boundary\r\n\
Content-Type: application/pdf; name=\"invoice.pdf\"\r\n\
Content-Disposition: attachment; filename=\"invoice.pdf\"\r\n\
Content-Transfer-Encoding: base64\r\n\
\r\n\
aGVsbG8gYXR0YWNobWVudA==\r\n\
--goog-cli-draft-boundary--\r\n",
        })
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "id": "draft-123",
            "message": { "id": "message-123", "threadId": "1234abcd" }
        })))
        .expect(1)
        .mount(&server)
        .await;

    let store = MemoryStore::default();
    let client = test_client(&store);
    let mut out = Vec::new();
    let drafts_url = format!("{}/gmail/v1/users/me/drafts", server.uri());

    run_draft_create_to(
        &client,
        DraftMessage {
            to: vec!["alice@example.com".into()],
            cc: vec![],
            bcc: vec![],
            subject: "Attached draft".into(),
            body: DraftBody::new("<p>See <mark>attached</mark>.</p>", DraftBodyFormat::Html),
            attachments: vec![DraftAttachment {
                filename: "invoice.pdf".into(),
                content_type: "application/pdf".into(),
                data: b"hello attachment".to_vec(),
                content_id: None,
            }],
            thread: None,
        },
        MessageSource::New,
        false,
        &mut out,
        Some(&drafts_url),
    )
    .await
    .unwrap();

    assert_eq!(
        String::from_utf8(out).unwrap(),
        format!(
            "DRAFT ID\tMESSAGE ID\tTHREAD ID\tLINK\ndraft-123\tmessage-123\t1234abcd\t{}\n",
            draft_link()
        )
    );
}

#[test]
fn resolve_draft_attachments_reads_file_and_infers_content_type() {
    let temp = tempfile::tempdir().unwrap();
    let attachment = temp.path().join("evidence.txt");
    std::fs::write(&attachment, b"hello attachment").unwrap();

    let attachments =
        resolve_draft_attachments(vec![attachment.to_string_lossy().into_owned()]).unwrap();

    assert_eq!(attachments.len(), 1);
    assert_eq!(attachments[0].filename, "evidence.txt");
    assert_eq!(attachments[0].content_type, "text/plain");
    assert_eq!(attachments[0].data, b"hello attachment");
}

#[tokio::test]
async fn run_draft_create_emits_json_response() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/gmail/v1/users/me/drafts"))
        .and(body_json(serde_json::json!({
            "message": {
                "raw": "VG86IGFsaWNlQGV4YW1wbGUuY29tDQpTdWJqZWN0OiBIZWxsbyBhbGljZQ0KTUlNRS1WZXJzaW9uOiAxLjANCkNvbnRlbnQtVHlwZTogdGV4dC9wbGFpbjsgY2hhcnNldD1VVEYtOA0KQ29udGVudC1UcmFuc2Zlci1FbmNvZGluZzogOGJpdA0KDQpCb2R5DQo"
            }
        })))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "id": "draft-123",
            "message": { "id": "message-123", "threadId": "1234abcd" }
        })))
        .expect(1)
        .mount(&server)
        .await;

    let store = MemoryStore::default();
    let client = test_client(&store);
    let mut out = Vec::new();
    let drafts_url = format!("{}/gmail/v1/users/me/drafts", server.uri());

    run_draft_create_to(
        &client,
        DraftMessage {
            to: vec!["alice@example.com".into()],
            cc: vec![],
            bcc: vec![],
            subject: "Hello alice".into(),
            body: DraftBody::new("Body", DraftBodyFormat::PlainText),
            attachments: vec![],
            thread: None,
        },
        MessageSource::New,
        true,
        &mut out,
        Some(&drafts_url),
    )
    .await
    .unwrap();

    assert_eq!(
        String::from_utf8(out).unwrap(),
        format!(
            "{{\"id\":\"draft-123\",\"link\":\"{}\",\"message\":{{\"id\":\"message-123\",\"threadId\":\"1234abcd\"}}}}\n",
            draft_link()
        )
    );
}

#[tokio::test]
async fn run_attachment_download_writes_bytes_to_output_path() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path(
            "/gmail/v1/users/me/messages/message-1/attachments/attachment-1",
        ))
        .and(header("authorization", "Bearer mail-access"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "data": "aGVsbG8gbWFpbA"
        })))
        .expect(1)
        .mount(&server)
        .await;

    let temp = tempfile::tempdir().unwrap();
    let output = temp.path().join("mail.txt");
    let store = MemoryStore::default();
    let client = test_client(&store);
    let messages_url = format!("{}/gmail/v1/users/me/messages", server.uri());

    run_attachment_download_to(
        &client,
        "message-1".into(),
        "attachment-1".into(),
        Some(output.clone()),
        true,
        Some(&messages_url),
    )
    .await
    .unwrap();

    assert_eq!(std::fs::read(output).unwrap(), b"hello mail");
}

#[tokio::test]
async fn run_attachment_download_uses_part_filename_when_output_is_omitted() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/gmail/v1/users/me/messages/message-1"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "payload": {
                "parts": [
                    {
                        "filename": "",
                        "parts": [
                            {
                                "filename": "invoice.pdf",
                                "body": { "attachmentId": "attachment-1" }
                            }
                        ]
                    }
                ]
            }
        })))
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path(
            "/gmail/v1/users/me/messages/message-1/attachments/attachment-1",
        ))
        .and(header("authorization", "Bearer mail-access"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "data": "cGRm"
        })))
        .expect(1)
        .mount(&server)
        .await;

    let temp = tempfile::tempdir().unwrap();
    let _current_dir = CurrentDirGuard::enter(temp.path());
    let store = MemoryStore::default();
    let client = test_client(&store);
    let messages_url = format!("{}/gmail/v1/users/me/messages", server.uri());

    run_attachment_download_to(
        &client,
        "message-1".into(),
        "attachment-1".into(),
        None,
        true,
        Some(&messages_url),
    )
    .await
    .unwrap();

    assert_eq!(
        std::fs::read(temp.path().join("invoice.pdf")).unwrap(),
        b"pdf"
    );
}

#[tokio::test]
async fn run_read_prints_message_json_to_stdout() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/gmail/v1/users/me/messages/message-123"))
        .and(header("authorization", "Bearer mail-access"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "id": "message-123",
            "snippet": "Hello from Gmail"
        })))
        .expect(1)
        .mount(&server)
        .await;

    let store = MemoryStore::default();
    let client = test_client(&store);
    let mut out = Vec::new();
    let messages_url = format!("{}/gmail/v1/users/me/messages", server.uri());

    run_read_to(
        &client,
        "message-123".into(),
        true,
        &mut out,
        Some(&messages_url),
    )
    .await
    .unwrap();

    assert_eq!(
        String::from_utf8(out).unwrap(),
        "{\"id\":\"message-123\",\"snippet\":\"Hello from Gmail\"}\n"
    );
}

#[tokio::test]
async fn run_read_resolves_gmail_sent_url_before_fetching_message() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path(
            "/gmail/v1/users/me/threads/thread-a:r-3377742391388691132",
        ))
        .and(header("authorization", "Bearer mail-access"))
        .and(query_param("fields", "messages(id,labelIds)"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "messages": [
                { "id": "received-message", "labelIds": ["INBOX"] },
                { "id": "sent-message", "labelIds": ["SENT"] }
            ]
        })))
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/gmail/v1/users/me/messages/sent-message"))
        .and(header("authorization", "Bearer mail-access"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "id": "sent-message",
            "snippet": "Hello from sent mail"
        })))
        .expect(1)
        .mount(&server)
        .await;

    let store = MemoryStore::default();
    let client = test_client(&store);
    let mut out = Vec::new();
    let messages_url = format!("{}/gmail/v1/users/me/messages", server.uri());

    run_read_to(
        &client,
        "https://mail.google.com/mail/u/0/#sent/QgrcJHrtrSpwscndncKKjbRWDtfFSrMtdrq".into(),
        true,
        &mut out,
        Some(&messages_url),
    )
    .await
    .unwrap();

    assert_eq!(
        String::from_utf8(out).unwrap(),
        "{\"id\":\"sent-message\",\"snippet\":\"Hello from sent mail\"}\n"
    );
}

#[tokio::test]
async fn run_read_prints_message_markdown_to_stdout_by_default() {
    let server = MockServer::start().await;
    let body_data =
        base64::engine::general_purpose::URL_SAFE_NO_PAD.encode("Hi there,\n\nSee you soon.");
    Mock::given(method("GET"))
        .and(path("/gmail/v1/users/me/messages/message-123"))
        .and(header("authorization", "Bearer mail-access"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "id": "message-123",
            "payload": {
                "headers": [
                    {"name": "From", "value": "Alice <alice@example.com>"},
                    {"name": "To", "value": "Bob <bob@example.com>"},
                    {"name": "Subject", "value": "Lunch"},
                    {"name": "Date", "value": "Fri, 3 Jul 2026 05:29:49 +0000"},
                ],
                "mimeType": "text/plain",
                "body": {"data": body_data},
            }
        })))
        .expect(1)
        .mount(&server)
        .await;

    let store = MemoryStore::default();
    let client = test_client(&store);
    let mut out = Vec::new();
    let messages_url = format!("{}/gmail/v1/users/me/messages", server.uri());

    run_read_to(
        &client,
        "message-123".into(),
        false,
        &mut out,
        Some(&messages_url),
    )
    .await
    .unwrap();

    assert_eq!(
        String::from_utf8(out).unwrap(),
        "# Lunch\n\n\
**From:** Alice <alice@example.com>\n\
**To:** Bob <bob@example.com>\n\
**Date:** Fri, 3 Jul 2026 05:29:49 +0000\n\
\n\
---\n\
\n\
Hi there,\n\n\
See you soon.\n"
    );
}

#[tokio::test]
async fn run_read_renders_html_tables_formatting_links_and_attachments() {
    let server = MockServer::start().await;
    let html = "<html><head><style>p {margin:0;}</style></head><body>\
<p>Hi <b>Bob</b>, see the <a href=\"https://example.com/report\">report</a>.</p>\
<table>\
<tr><th>Name</th><th>Status</th></tr>\
<tr><td>Alice</td><td><i>Pending</i></td></tr>\
</table>\
</body></html>";
    let body_data = base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(html);
    Mock::given(method("GET"))
        .and(path("/gmail/v1/users/me/messages/message-123"))
        .and(header("authorization", "Bearer mail-access"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "id": "message-123",
            "payload": {
                "headers": [
                    {"name": "Subject", "value": "Status update"},
                ],
                "mimeType": "multipart/mixed",
                "parts": [
                    {
                        "mimeType": "text/html",
                        "body": {"data": body_data},
                    },
                    {
                        "filename": "report.pdf",
                        "mimeType": "application/pdf",
                        "body": {"attachmentId": "attachment-1", "size": 42},
                    },
                    {
                        "filename": "logo.png",
                        "mimeType": "image/png",
                        "headers": [
                            {"name": "Content-Disposition", "value": "inline; filename=\"logo.png\""},
                        ],
                        "body": {"attachmentId": "attachment-2", "size": 7},
                    }
                ],
            }
        })))
        .expect(1)
        .mount(&server)
        .await;

    let store = MemoryStore::default();
    let client = test_client(&store);
    let mut out = Vec::new();
    let messages_url = format!("{}/gmail/v1/users/me/messages", server.uri());

    run_read_to(
        &client,
        "message-123".into(),
        false,
        &mut out,
        Some(&messages_url),
    )
    .await
    .unwrap();

    let rendered = String::from_utf8(out).unwrap();
    assert!(rendered.contains("Hi **Bob**, see the [report](https://example.com/report)."));
    assert!(rendered.contains("| Name | Status |\n| --- | --- |\n| Alice | *Pending* |"));
    assert!(!rendered.contains("margin:0"));

    let attachments_section = rendered
        .split("**Attachments:**\n")
        .nth(1)
        .unwrap()
        .split("**Inline images**")
        .next()
        .unwrap();
    let inline_section = rendered.split("**Inline images**").nth(1).unwrap();
    assert!(attachments_section
        .contains("- report.pdf (application/pdf, 42 bytes) — attachment ID: `attachment-1`"));
    assert!(!attachments_section.contains("logo.png"));
    assert!(
        inline_section.contains("- logo.png (image/png, 7 bytes) — attachment ID: `attachment-2`")
    );
}

#[tokio::test]
async fn run_read_unified_falls_back_for_account_local_message_ids_and_maps_success() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/gmail/v1/users/me/messages/message-123"))
        .and(header("authorization", "Bearer alice-access"))
        .respond_with(ResponseTemplate::new(404).set_body_string("missing for alice"))
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/gmail/v1/users/me/messages/message-123"))
        .and(header("authorization", "Bearer bob-access"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "id": "message-123",
            "snippet": "Hello from Bob"
        })))
        .expect(1)
        .mount(&server)
        .await;

    let config = multi_account_config();
    let store = multi_account_store();
    let temp_dir = tempfile::tempdir().unwrap();
    let state_path = temp_dir.path().join("state.toml");
    let mut out = Vec::new();
    let messages_url = format!("{}/gmail/v1/users/me/messages", server.uri());

    run_read_unified_to(
        &CommandContext::new(&config, &store, None, Some(&state_path)),
        "message-123".into(),
        true,
        &mut out,
        Some(&messages_url),
    )
    .await
    .unwrap();

    assert_eq!(
        load_runtime_state_from_path(&state_path)
            .unwrap()
            .account_for_resource(&resource_key("mail", "message-123")),
        Some("bob@example.com")
    );
    assert_eq!(
        String::from_utf8(out).unwrap(),
        "{\"id\":\"message-123\",\"snippet\":\"Hello from Bob\"}\n"
    );
}

#[tokio::test]
async fn run_read_unified_does_not_fallback_for_explicit_account_but_maps_success() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/gmail/v1/users/me/messages/message-123"))
        .and(header("authorization", "Bearer alice-access"))
        .respond_with(ResponseTemplate::new(404).set_body_string("missing for alice"))
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/gmail/v1/users/me/messages/message-456"))
        .and(header("authorization", "Bearer bob-access"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "id": "message-456",
            "snippet": "Hello from Bob"
        })))
        .expect(1)
        .mount(&server)
        .await;

    let config = multi_account_config();
    let store = multi_account_store();
    let temp_dir = tempfile::tempdir().unwrap();
    let state_path = temp_dir.path().join("state.toml");
    let messages_url = format!("{}/gmail/v1/users/me/messages", server.uri());

    let mut denied_out = Vec::new();
    let denied = run_read_unified_to(
        &CommandContext::new(
            &config,
            &store,
            Some("alice@example.com"),
            Some(&state_path),
        ),
        "message-123".into(),
        true,
        &mut denied_out,
        Some(&messages_url),
    )
    .await;

    let message = format!("{:#}", denied.unwrap_err());
    assert!(message.contains("failed to read Gmail message"));
    assert!(message.contains("Gmail message was not found"));
    assert!(denied_out.is_empty());

    let mut mapped_out = Vec::new();
    run_read_unified_to(
        &CommandContext::new(&config, &store, Some("bob@example.com"), Some(&state_path)),
        "message-456".into(),
        true,
        &mut mapped_out,
        Some(&messages_url),
    )
    .await
    .unwrap();

    assert_eq!(
        load_runtime_state_from_path(&state_path)
            .unwrap()
            .account_for_resource(&resource_key("mail", "message-456")),
        Some("bob@example.com")
    );
}

#[tokio::test]
async fn run_attachment_download_unified_uses_message_target_fallback_and_maps_success() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path(
            "/gmail/v1/users/me/messages/message-123/attachments/attachment-1",
        ))
        .and(header("authorization", "Bearer alice-access"))
        .respond_with(ResponseTemplate::new(403).set_body_string("denied for alice"))
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path(
            "/gmail/v1/users/me/messages/message-123/attachments/attachment-1",
        ))
        .and(header("authorization", "Bearer bob-access"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "data": "aGVsbG8gbWFpbA"
        })))
        .expect(1)
        .mount(&server)
        .await;

    let config = multi_account_config();
    let store = multi_account_store();
    let temp_dir = tempfile::tempdir().unwrap();
    let state_path = temp_dir.path().join("state.toml");
    let output = temp_dir.path().join("mail.txt");
    let messages_url = format!("{}/gmail/v1/users/me/messages", server.uri());

    run_attachment_download_unified_to(
        &CommandContext::new(&config, &store, None, Some(&state_path)),
        "message-123".into(),
        Some("attachment-1".into()),
        Some(output.clone()),
        true,
        Some(&messages_url),
    )
    .await
    .unwrap();

    assert_eq!(std::fs::read(output).unwrap(), b"hello mail");
    assert_eq!(
        load_runtime_state_from_path(&state_path)
            .unwrap()
            .account_for_resource(&resource_key("mail", "message-123")),
        Some("bob@example.com")
    );
}

fn base64url(value: &str) -> String {
    base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(value)
}

/// A Gmail editor reply Draft: To, Cc, Bcc, reply headers, a
/// multipart/alternative body, an inline image and a file attachment.
fn existing_reply_draft() -> Value {
    serde_json::json!({
        "id": "draft-123",
        "message": {
            "id": "message-123",
            "threadId": "1234abcd",
            "payload": {
                "mimeType": "multipart/mixed",
                "headers": [
                    { "name": "To", "value": "Alice <alice@example.com>" },
                    { "name": "Cc", "value": "carol@example.com" },
                    { "name": "Bcc", "value": "dave@example.com" },
                    { "name": "Subject", "value": "Re: Plan" },
                    { "name": "In-Reply-To", "value": "<original@example.com>" },
                    { "name": "References", "value": "<root@example.com> <original@example.com>" }
                ],
                "parts": [
                    {
                        "mimeType": "multipart/related",
                        "parts": [
                            {
                                "mimeType": "multipart/alternative",
                                "parts": [
                                    { "mimeType": "text/plain", "body": { "data": base64url("Old text") } },
                                    { "mimeType": "text/html", "body": { "data": base64url("<p>Old html</p>") } }
                                ]
                            },
                            {
                                "mimeType": "image/png",
                                "filename": "logo.png",
                                "headers": [
                                    { "name": "Content-Disposition", "value": "inline; filename=\"logo.png\"" },
                                    { "name": "Content-ID", "value": "<logo@example.com>" }
                                ],
                                "body": { "data": base64url("png") }
                            }
                        ]
                    },
                    {
                        "mimeType": "application/pdf",
                        "filename": "plan.pdf",
                        "headers": [
                            { "name": "Content-Disposition", "value": "attachment; filename=\"plan.pdf\"" },
                            { "name": "Content-ID", "value": "<plan@example.com>" }
                        ],
                        "body": { "attachmentId": "attachment-1" }
                    }
                ]
            }
        }
    })
}

async fn mount_existing_reply_draft(server: &MockServer, attachment_fetches: u64) {
    Mock::given(method("GET"))
        .and(path("/gmail/v1/users/me/drafts/draft-123"))
        .and(query_param("format", "full"))
        .respond_with(ResponseTemplate::new(200).set_body_json(existing_reply_draft()))
        .mount(server)
        .await;
    Mock::given(method("GET"))
        .and(path(
            "/gmail/v1/users/me/messages/message-123/attachments/attachment-1",
        ))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_json(serde_json::json!({ "data": base64url("pdf") })),
        )
        .expect(attachment_fetches)
        .mount(server)
        .await;
}

const EDITED_REPLY_DRAFT: &str = "To: Alice <alice@example.com>, bob@example.com\r\n\
Cc: carol@example.com\r\n\
Bcc: dave@example.com\r\n\
Subject: Re: Plan\r\n\
In-Reply-To: <original@example.com>\r\n\
References: <root@example.com> <original@example.com>\r\n\
MIME-Version: 1.0\r\n\
Content-Type: multipart/mixed; boundary=\"goog-cli-draft-boundary\"\r\n\
\r\n\
--goog-cli-draft-boundary\r\n\
Content-Type: multipart/related; boundary=\"goog-cli-draft-related\"\r\n\
\r\n\
--goog-cli-draft-related\r\n\
Content-Type: multipart/alternative; boundary=\"goog-cli-draft-alternative\"\r\n\
\r\n\
--goog-cli-draft-alternative\r\n\
Content-Type: text/plain; charset=UTF-8\r\n\
Content-Transfer-Encoding: 8bit\r\n\
\r\n\
Old text\r\n\
--goog-cli-draft-alternative\r\n\
Content-Type: text/html; charset=UTF-8\r\n\
Content-Transfer-Encoding: 8bit\r\n\
\r\n\
<p>Old html</p>\r\n\
--goog-cli-draft-alternative--\r\n\
--goog-cli-draft-related\r\n\
Content-Type: image/png; name=\"logo.png\"\r\n\
Content-Disposition: inline; filename=\"logo.png\"\r\n\
Content-ID: <logo@example.com>\r\n\
Content-Transfer-Encoding: base64\r\n\
\r\n\
cG5n\r\n\
--goog-cli-draft-related--\r\n\
--goog-cli-draft-boundary\r\n\
Content-Type: application/pdf; name=\"plan.pdf\"\r\n\
Content-Disposition: attachment; filename=\"plan.pdf\"\r\n\
Content-Transfer-Encoding: base64\r\n\
\r\n\
cGRm\r\n\
--goog-cli-draft-boundary--\r\n";

#[tokio::test]
async fn run_draft_edit_adds_one_recipient_and_keeps_everything_else() {
    let server = MockServer::start().await;
    mount_existing_reply_draft(&server, 1).await;
    Mock::given(method("PUT"))
        .and(path("/gmail/v1/users/me/drafts/draft-123"))
        .and(body_string_contains("\"id\":\"draft-123\""))
        .and(body_string_contains("\"threadId\":\"1234abcd\""))
        .and(DraftRawMessageMatcher {
            expected: EDITED_REPLY_DRAFT,
        })
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "id": "draft-123",
            "message": { "id": "message-456", "threadId": "1234abcd" }
        })))
        .expect(1)
        .mount(&server)
        .await;

    let store = MemoryStore::default();
    let client = test_client(&store);
    let mut out = Vec::new();
    let drafts_url = format!("{}/gmail/v1/users/me/drafts", server.uri());

    run_draft_edit_to(
        &client,
        "draft-123".into(),
        DraftEdit {
            add_to: vec!["bob@example.com".into()],
            ..DraftEdit::default()
        },
        false,
        &mut out,
        Some(&drafts_url),
    )
    .await
    .unwrap();

    assert_eq!(
        String::from_utf8(out).unwrap(),
        format!(
            "DRAFT ID\tMESSAGE ID\tTHREAD ID\tLINK\ndraft-123\tmessage-456\t1234abcd\t{}\n",
            draft_link()
        )
    );
}

#[tokio::test]
async fn run_draft_edit_replaces_body_and_removes_attachment_only() {
    let server = MockServer::start().await;
    mount_existing_reply_draft(&server, 1).await;
    Mock::given(method("PUT"))
        .and(path("/gmail/v1/users/me/drafts/draft-123"))
        .and(DraftRawMessageMatcher {
            expected: "To: Alice <alice@example.com>\r\n\
Cc: carol@example.com\r\n\
Bcc: dave@example.com\r\n\
Subject: Re: Plan\r\n\
In-Reply-To: <original@example.com>\r\n\
References: <root@example.com> <original@example.com>\r\n\
MIME-Version: 1.0\r\n\
Content-Type: multipart/related; boundary=\"goog-cli-draft-related\"\r\n\
\r\n\
--goog-cli-draft-related\r\n\
Content-Type: text/plain; charset=UTF-8\r\n\
Content-Transfer-Encoding: 8bit\r\n\
\r\n\
New text\r\n\
--goog-cli-draft-related\r\n\
Content-Type: image/png; name=\"logo.png\"\r\n\
Content-Disposition: inline; filename=\"logo.png\"\r\n\
Content-ID: <logo@example.com>\r\n\
Content-Transfer-Encoding: base64\r\n\
\r\n\
cG5n\r\n\
--goog-cli-draft-related--\r\n",
        })
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "id": "draft-123",
            "message": { "id": "message-456", "threadId": "1234abcd" }
        })))
        .expect(1)
        .mount(&server)
        .await;

    let store = MemoryStore::default();
    let client = test_client(&store);
    let mut out = Vec::new();
    let drafts_url = format!("{}/gmail/v1/users/me/drafts", server.uri());

    run_draft_edit_to(
        &client,
        "draft-123".into(),
        DraftEdit {
            body: Some(DraftBody::new("New text", DraftBodyFormat::PlainText)),
            remove_attachments: vec!["plan.pdf".into()],
            ..DraftEdit::default()
        },
        true,
        &mut out,
        Some(&drafts_url),
    )
    .await
    .unwrap();
}

#[tokio::test]
async fn run_draft_edit_resolves_gmail_compose_url_to_draft_id() {
    let server = MockServer::start().await;
    mount_existing_reply_draft(&server, 1).await;
    Mock::given(method("PUT"))
        .and(path("/gmail/v1/users/me/drafts/draft-123"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "id": "draft-123",
            "message": { "id": "message-456", "threadId": "1234abcd" }
        })))
        .expect(1)
        .mount(&server)
        .await;

    let store = MemoryStore::default();
    let client = test_client(&store);
    let mut out = Vec::new();
    let drafts_url = format!("{}/gmail/v1/users/me/drafts", server.uri());

    run_draft_edit_to(
        &client,
        draft_link(),
        DraftEdit {
            subject: Some("Re: Plan".into()),
            ..DraftEdit::default()
        },
        false,
        &mut out,
        Some(&drafts_url),
    )
    .await
    .unwrap();
}

#[tokio::test]
async fn run_draft_edit_resolves_legacy_message_url_by_listing_drafts() {
    let server = MockServer::start().await;
    mount_existing_reply_draft(&server, 1).await;
    Mock::given(method("GET"))
        .and(path("/gmail/v1/users/me/drafts"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "drafts": [
                { "id": "draft-other", "message": { "id": "message-other", "threadId": "thread-other" } },
                { "id": "draft-123", "message": { "id": "message-123", "threadId": "1234abcd" } }
            ]
        })))
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(method("PUT"))
        .and(path("/gmail/v1/users/me/drafts/draft-123"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "id": "draft-123",
            "message": { "id": "message-456", "threadId": "1234abcd" }
        })))
        .expect(1)
        .mount(&server)
        .await;

    let store = MemoryStore::default();
    let client = test_client(&store);
    let mut out = Vec::new();
    let drafts_url = format!("{}/gmail/v1/users/me/drafts", server.uri());

    run_draft_edit_to(
        &client,
        "https://mail.google.com/mail/u/0/#drafts?compose=message-123".into(),
        DraftEdit {
            add_cc: vec!["erin@example.com".into()],
            ..DraftEdit::default()
        },
        false,
        &mut out,
        Some(&drafts_url),
    )
    .await
    .unwrap();
}

#[tokio::test]
async fn run_read_draft_renders_recipients_body_attachments_and_link() {
    let server = MockServer::start().await;
    mount_existing_reply_draft(&server, 0).await;

    let store = MemoryStore::default();
    let client = test_client(&store);
    let mut out = Vec::new();
    let drafts_url = format!("{}/gmail/v1/users/me/drafts", server.uri());

    run_read_draft_to(
        &client,
        "draft-123".into(),
        false,
        &mut out,
        Some(&drafts_url),
    )
    .await
    .unwrap();

    let rendered = String::from_utf8(out).unwrap();
    assert!(
        rendered.starts_with("# Re: Plan\n\n**Draft ID:** draft-123\n**Thread ID:** 1234abcd\n")
    );
    assert!(rendered.contains(&format!("**Link:** {}\n", draft_link())));
    assert!(rendered.contains("**To:** Alice <alice@example.com>\n**Cc:** carol@example.com\n**Bcc:** dave@example.com\n**In-Reply-To:** <original@example.com>\n"));
    assert!(rendered.contains("Old html"));
    assert!(rendered.contains("- plan.pdf (application/pdf"));
}

#[tokio::test]
async fn run_discard_draft_deletes_the_draft() {
    let server = MockServer::start().await;
    Mock::given(method("DELETE"))
        .and(path("/gmail/v1/users/me/drafts/draft-123"))
        .respond_with(ResponseTemplate::new(204))
        .expect(1)
        .mount(&server)
        .await;

    let store = MemoryStore::default();
    let client = test_client(&store);
    let mut out = Vec::new();
    let drafts_url = format!("{}/gmail/v1/users/me/drafts", server.uri());

    run_discard_draft_to(&client, "draft-123".into(), &mut out, Some(&drafts_url))
        .await
        .unwrap();

    assert_eq!(String::from_utf8(out).unwrap(), "Discarded\tdraft-123\n");
}

#[tokio::test]
async fn run_discard_draft_reports_a_missing_draft() {
    let server = MockServer::start().await;
    Mock::given(method("DELETE"))
        .and(path("/gmail/v1/users/me/drafts/draft-404"))
        .respond_with(ResponseTemplate::new(404))
        .expect(1)
        .mount(&server)
        .await;

    let store = MemoryStore::default();
    let client = test_client(&store);
    let mut out = Vec::new();
    let drafts_url = format!("{}/gmail/v1/users/me/drafts", server.uri());

    let error = run_discard_draft_to(&client, "draft-404".into(), &mut out, Some(&drafts_url))
        .await
        .unwrap_err();

    assert!(format!("{error:#}").contains("failed to discard Gmail draft"));
    assert!(out.is_empty());
}

#[tokio::test]
async fn run_drafts_lists_draft_summaries() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/gmail/v1/users/me/drafts"))
        .and(query_param("maxResults", "5"))
        .and(query_param("q", "subject:plan"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "drafts": [{ "id": "draft-123", "message": { "id": "message-123", "threadId": "1234abcd" } }]
        })))
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/gmail/v1/users/me/drafts/draft-123"))
        .and(query_param("format", "metadata"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "id": "draft-123",
            "message": {
                "id": "message-123",
                "threadId": "1234abcd",
                "payload": { "headers": [
                    { "name": "To", "value": "alice@example.com" },
                    { "name": "Subject", "value": "Plan" },
                    { "name": "Date", "value": "Mon, 1 Jan 2026 09:00:00 +0000" }
                ] }
            }
        })))
        .expect(1)
        .mount(&server)
        .await;

    let store = MemoryStore::default();
    let client = test_client(&store);
    let mut out = Vec::new();
    let drafts_url = format!("{}/gmail/v1/users/me/drafts", server.uri());

    run_drafts_to(
        &client,
        Some("subject:plan".into()),
        Some(5),
        false,
        &mut out,
        Some(&drafts_url),
    )
    .await
    .unwrap();

    assert_eq!(
        String::from_utf8(out).unwrap(),
        "DATE\tTO\tSUBJECT\tDRAFT ID\n\
Mon, 1 Jan 2026 09:00:00 +0000\talice@example.com\tPlan\tdraft-123\n"
    );
}

#[tokio::test]
async fn run_drafts_reports_empty_results() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/gmail/v1/users/me/drafts"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "resultSizeEstimate": 0
        })))
        .mount(&server)
        .await;

    let store = MemoryStore::default();
    let client = test_client(&store);
    let drafts_url = format!("{}/gmail/v1/users/me/drafts", server.uri());

    let mut table = Vec::new();
    run_drafts_to(&client, None, None, false, &mut table, Some(&drafts_url))
        .await
        .unwrap();
    let mut json = Vec::new();
    run_drafts_to(&client, None, None, true, &mut json, Some(&drafts_url))
        .await
        .unwrap();

    assert_eq!(String::from_utf8(table).unwrap(), "No drafts found.\n");
    assert_eq!(String::from_utf8(json).unwrap(), "[]\n");
}

#[tokio::test]
async fn run_draft_create_with_reply_to_joins_thread_and_defaults_headers() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/gmail/v1/users/me/messages/message-original"))
        .and(query_param("format", "metadata"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "threadId": "1234abcd",
            "payload": { "headers": [
                { "name": "Message-ID", "value": "<original@example.com>" },
                { "name": "References", "value": "<root@example.com>" },
                { "name": "Subject", "value": "Plan" },
                { "name": "From", "value": "Alice <alice@example.com>" }
            ] }
        })))
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path("/gmail/v1/users/me/drafts"))
        .and(body_string_contains("\"threadId\":\"1234abcd\""))
        .and(DraftRawMessageMatcher {
            expected: "To: Alice <alice@example.com>\r\n\
Subject: Re: Plan\r\n\
In-Reply-To: <original@example.com>\r\n\
References: <root@example.com> <original@example.com>\r\n\
MIME-Version: 1.0\r\n\
Content-Type: text/plain; charset=UTF-8\r\n\
Content-Transfer-Encoding: 8bit\r\n\
\r\n\
Sounds good.\r\n",
        })
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "id": "draft-123",
            "message": { "id": "message-123", "threadId": "1234abcd" }
        })))
        .expect(1)
        .mount(&server)
        .await;

    let store = MemoryStore::default();
    let client = test_client(&store);
    let mut out = Vec::new();
    let drafts_url = format!("{}/gmail/v1/users/me/drafts", server.uri());

    run_draft_create_to(
        &client,
        DraftMessage {
            body: DraftBody::new("Sounds good.", DraftBodyFormat::PlainText),
            ..DraftMessage::default()
        },
        MessageSource::Reply {
            message: "message-original".into(),
            all: false,
        },
        false,
        &mut out,
        Some(&drafts_url),
    )
    .await
    .unwrap();
}
