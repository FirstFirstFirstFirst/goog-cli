use base64::Engine;
use chrono::{Duration, Utc};
use serde_json::Value;
use wiremock::matchers::{method, path, query_param};
use wiremock::{Mock, MockServer, ResponseTemplate};

use crate::auth::account::{AccountStore, Token};
use crate::auth::client::AuthClient;
use crate::auth::config::{Config, OAuthAppConfig, OAuthAppType, SettingsConfig};
use crate::auth::testing::MemoryStore;
use crate::mail::{DraftBody, DraftBodyFormat, DraftMessage, GMAIL_SCOPE};

use super::mail::MessageSource;
use super::mail_send::{run_send_draft_to, run_send_to};

fn test_client(store: &MemoryStore) -> AuthClient<'_, MemoryStore> {
    store
        .save_token(
            "alice@example.com",
            &Token {
                access_token: "mail-access".into(),
                refresh_token: "refresh-123".into(),
                expiry: Utc::now() + Duration::hours(1),
                scopes: vec![GMAIL_SCOPE.into()],
            },
        )
        .unwrap();
    let config = Config {
        oauth_app: Some(OAuthAppConfig {
            client_id: "client-123".into(),
            client_secret: "secret-456".into(),
            app_type: OAuthAppType::Desktop,
        }),
        settings: Some(SettingsConfig {
            active_account: Some("alice@example.com".into()),
            output: None,
            telemetry: None,
            send_mail: Some(true),
        }),
        accounts: vec!["alice@example.com".into()],
    };
    AuthClient::from_config(config, store, None).unwrap()
}

fn messages_url(server: &MockServer) -> String {
    format!("{}/gmail/v1/users/me/messages", server.uri())
}

fn base64url(value: &[u8]) -> String {
    base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(value)
}

async fn sent_raw_message(server: &MockServer) -> (Value, String) {
    let requests = server.received_requests().await.unwrap();
    let send = requests
        .iter()
        .find(|request| request.url.path().ends_with("/messages/send"))
        .expect("a messages.send request");
    let body: Value = serde_json::from_slice(&send.body).unwrap();
    let raw = base64::engine::general_purpose::URL_SAFE_NO_PAD
        .decode(body["raw"].as_str().unwrap())
        .unwrap();
    (body, String::from_utf8(raw).unwrap())
}

async fn mount_replied_message(server: &MockServer) {
    Mock::given(method("GET"))
        .and(path("/gmail/v1/users/me/messages/message-original"))
        .and(query_param("format", "metadata"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "threadId": "thread-123",
            "payload": { "headers": [
                { "name": "Message-ID", "value": "<original@example.com>" },
                { "name": "Subject", "value": "Plan" },
                { "name": "From", "value": "Bob <bob@example.com>" },
                { "name": "To", "value": "alice@example.com, carol@example.com" },
                { "name": "Cc", "value": "Dave <dave@example.com>" }
            ] }
        })))
        .expect(1)
        .mount(server)
        .await;
}

async fn mount_send(server: &MockServer, expected_calls: u64) {
    Mock::given(method("POST"))
        .and(path("/gmail/v1/users/me/messages/send"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "id": "message-sent",
            "threadId": "thread-123",
            "labelIds": ["SENT"]
        })))
        .expect(expected_calls)
        .mount(server)
        .await;
}

fn reply_body() -> DraftMessage {
    DraftMessage {
        body: DraftBody::new("Sounds good.", DraftBodyFormat::PlainText),
        ..DraftMessage::default()
    }
}

#[tokio::test]
async fn run_send_reply_all_sends_in_thread_to_everyone_but_the_account() {
    let server = MockServer::start().await;
    mount_replied_message(&server).await;
    mount_send(&server, 1).await;
    let store = MemoryStore::default();
    let client = test_client(&store);
    let mut out = Vec::new();

    run_send_to(
        &client,
        reply_body(),
        MessageSource::Reply {
            message: "message-original".into(),
            all: true,
        },
        false,
        false,
        &mut out,
        Some(&messages_url(&server)),
    )
    .await
    .unwrap();

    assert_eq!(
        String::from_utf8(out).unwrap(),
        "MESSAGE ID\tTHREAD ID\nmessage-sent\tthread-123\n"
    );
    let (body, raw) = sent_raw_message(&server).await;
    assert_eq!(body["threadId"], "thread-123");
    assert!(raw.starts_with(
        "To: Bob <bob@example.com>\r\n\
Cc: carol@example.com, Dave <dave@example.com>\r\n\
Subject: Re: Plan\r\n\
In-Reply-To: <original@example.com>\r\n\
References: <original@example.com>\r\n"
    ));
    assert!(raw.ends_with("\r\n\r\nSounds good.\r\n"));
}

#[tokio::test]
async fn run_send_dry_run_previews_without_sending() {
    let server = MockServer::start().await;
    mount_replied_message(&server).await;
    mount_send(&server, 0).await;
    let store = MemoryStore::default();
    let client = test_client(&store);
    let mut out = Vec::new();

    run_send_to(
        &client,
        reply_body(),
        MessageSource::Reply {
            message: "message-original".into(),
            all: false,
        },
        true,
        false,
        &mut out,
        Some(&messages_url(&server)),
    )
    .await
    .unwrap();

    assert_eq!(
        String::from_utf8(out).unwrap(),
        "To: Bob <bob@example.com>\nSubject: Re: Plan\nThread ID: thread-123\n"
    );
}

#[tokio::test]
async fn run_send_forward_quotes_the_message_and_carries_its_attachment() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/gmail/v1/users/me/messages/message-original"))
        .and(query_param("format", "full"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "threadId": "thread-123",
            "payload": {
                "mimeType": "multipart/mixed",
                "headers": [
                    { "name": "From", "value": "bob@example.com" },
                    { "name": "Subject", "value": "Plan" },
                    { "name": "Message-ID", "value": "<original@example.com>" }
                ],
                "parts": [
                    {
                        "mimeType": "text/plain",
                        "body": { "data": base64url(b"Original text") }
                    },
                    {
                        "mimeType": "application/pdf",
                        "filename": "plan.pdf",
                        "headers": [
                            { "name": "Content-Disposition", "value": "attachment; filename=\"plan.pdf\"" }
                        ],
                        "body": { "attachmentId": "attachment-1" }
                    }
                ]
            }
        })))
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path(
            "/gmail/v1/users/me/messages/message-original/attachments/attachment-1",
        ))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_json(serde_json::json!({ "data": base64url(b"pdf bytes") })),
        )
        .expect(1)
        .mount(&server)
        .await;
    mount_send(&server, 1).await;
    let store = MemoryStore::default();
    let client = test_client(&store);
    let mut out = Vec::new();

    run_send_to(
        &client,
        DraftMessage {
            to: vec!["carol@example.com".into()],
            body: DraftBody::new("FYI", DraftBodyFormat::PlainText),
            ..DraftMessage::default()
        },
        MessageSource::Forward("message-original".into()),
        false,
        true,
        &mut out,
        Some(&messages_url(&server)),
    )
    .await
    .unwrap();

    let printed: Value = serde_json::from_slice(&out).unwrap();
    assert_eq!(printed["id"], "message-sent");
    let (body, raw) = sent_raw_message(&server).await;
    assert_eq!(body["threadId"], "thread-123");
    assert!(raw.starts_with("To: carol@example.com\r\nSubject: Fwd: Plan\r\n"));
    assert!(raw.contains(
        "FYI\r\n\r\n---------- Forwarded message ---------\r\nFrom: bob@example.com\r\nSubject: Plan\r\n\r\n\r\nOriginal text\r\n"
    ));
    assert!(raw.contains("Content-Disposition: attachment; filename=\"plan.pdf\"\r\n"));
    assert!(raw.contains(&base64::engine::general_purpose::STANDARD.encode(b"pdf bytes")));
}

#[tokio::test]
async fn run_send_draft_sends_the_draft_by_id() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/gmail/v1/users/me/drafts/send"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "id": "message-sent",
            "threadId": "thread-123"
        })))
        .expect(1)
        .mount(&server)
        .await;
    let store = MemoryStore::default();
    let client = test_client(&store);
    let mut out = Vec::new();

    run_send_draft_to(
        &client,
        "r-123".into(),
        false,
        &mut out,
        Some(&format!("{}/gmail/v1/users/me/drafts", server.uri())),
    )
    .await
    .unwrap();

    assert_eq!(
        String::from_utf8(out).unwrap(),
        "MESSAGE ID\tTHREAD ID\nmessage-sent\tthread-123\n"
    );
}
