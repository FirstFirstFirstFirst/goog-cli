use base64::Engine;
use chrono::{Duration, Utc};
use serde_json::Value;
use wiremock::matchers::{body_json, header, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

use crate::auth::account::{AccountStore, Token};
use crate::auth::client::AuthClient;
use crate::auth::config::{Config, OAuthAppConfig, OAuthAppType, SettingsConfig};
use crate::auth::testing::MemoryStore;
use crate::mail::*;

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
            send_mail: Some(true),
        }),
        accounts: vec!["alice@example.com".into()],
    }
}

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
    AuthClient::from_config(test_config(), store, None).unwrap()
}

#[test]
fn sending_is_off_unless_the_setting_turns_it_on() {
    assert!(matches!(
        ensure_sending_allowed(None, None),
        Err(MailError::SendingOff)
    ));
    assert!(matches!(
        ensure_sending_allowed(Some(false), None),
        Err(MailError::SendingOff)
    ));
    assert!(ensure_sending_allowed(Some(true), None).is_ok());
    assert!(ensure_sending_allowed(Some(true), Some("on")).is_ok());
}

#[test]
fn the_environment_blocks_sending_even_when_the_setting_is_on() {
    for value in ["off", "OFF", "0", "false", "no"] {
        assert!(
            matches!(
                ensure_sending_allowed(Some(true), Some(value)),
                Err(MailError::SendingBlocked)
            ),
            "{value}"
        );
    }
}

#[test]
fn the_refusal_says_how_to_turn_sending_on() {
    let off = MailError::SendingOff.to_string();
    assert!(off.contains("send_mail = true"));
    assert!(off.contains("[settings]"));
    assert!(off.contains("~/.goog/config.toml"));
    let blocked = MailError::SendingBlocked.to_string();
    assert!(blocked.contains("GOOG_SEND_MAIL"));
}

#[tokio::test]
async fn send_message_posts_raw_message_and_thread_to_messages_send() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/gmail/v1/users/me/messages/send"))
        .and(header("authorization", "Bearer mail-access"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "id": "message-sent",
            "threadId": "thread-123",
            "labelIds": ["SENT"]
        })))
        .expect(1)
        .mount(&server)
        .await;

    let store = MemoryStore::default();
    let client = test_client(&store);
    let options = SendMessageOptions::new(DraftMessage {
        to: vec!["bob@example.com".into()],
        subject: "Re: Plan".into(),
        body: DraftBody::new("Thanks", DraftBodyFormat::PlainText),
        thread: Some(DraftThread {
            thread_id: "thread-123".into(),
            in_reply_to: Some("<original@example.com>".into()),
            references: Some("<original@example.com>".into()),
        }),
        ..DraftMessage::default()
    })
    .with_messages_url(format!("{}/gmail/v1/users/me/messages", server.uri()));

    let sent = send_message(&client, &options).await.unwrap();

    assert_eq!(sent["id"], "message-sent");
    let requests = server.received_requests().await.unwrap();
    let body: Value = serde_json::from_slice(&requests[0].body).unwrap();
    assert_eq!(body["threadId"], "thread-123");
    let raw = base64::engine::general_purpose::URL_SAFE_NO_PAD
        .decode(body["raw"].as_str().unwrap())
        .unwrap();
    let raw = String::from_utf8(raw).unwrap();
    assert!(raw.starts_with(
        "To: bob@example.com\r\nSubject: Re: Plan\r\nIn-Reply-To: <original@example.com>\r\n"
    ));
}

#[tokio::test]
async fn send_draft_posts_the_draft_id_to_drafts_send() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/gmail/v1/users/me/drafts/send"))
        .and(body_json(serde_json::json!({ "id": "draft-123" })))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "id": "message-sent",
            "threadId": "thread-123"
        })))
        .expect(1)
        .mount(&server)
        .await;

    let store = MemoryStore::default();
    let client = test_client(&store);
    let options = SendDraftOptions::new("draft-123")
        .with_drafts_url(format!("{}/gmail/v1/users/me/drafts", server.uri()));

    let sent = send_draft(&client, &options).await.unwrap();

    assert_eq!(sent["threadId"], "thread-123");
}
