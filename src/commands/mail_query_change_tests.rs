use chrono::{Duration, Utc};
use clap::Parser;
use serde_json::{json, Value};
use wiremock::matchers::{body_json, method, path, query_param, query_param_is_missing};
use wiremock::{Mock, MockServer, ResponseTemplate};

use crate::auth::account::{AccountStore, Token};
use crate::auth::client::AuthClient;
use crate::auth::config::{Config, OAuthAppConfig, OAuthAppType, SettingsConfig};
use crate::auth::testing::MemoryStore;
use crate::cli::{Cli, Command, MailCommand, MailboxCommand, MailboxTargetArgs};
use crate::mail::{MailboxAction, GMAIL_SCOPE};

use super::mail_mailbox::run_change_to;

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
            send_mail: None,
        }),
        accounts: vec!["alice@example.com".into()],
    };
    AuthClient::from_config(config, store, None).unwrap()
}

fn user_url(server: &MockServer) -> String {
    format!("{}/gmail/v1/users/me", server.uri())
}

fn query_args(query: &str, max_messages: Option<u32>, dry_run: bool) -> MailboxTargetArgs {
    MailboxTargetArgs {
        id: None,
        thread: false,
        query: Some(query.into()),
        max_messages,
        dry_run,
        json: false,
    }
}

async fn mount_labels(server: &MockServer) {
    Mock::given(method("GET"))
        .and(path("/gmail/v1/users/me/labels"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({ "labels": [
            { "id": "INBOX", "name": "INBOX", "type": "system" },
            { "id": "UNREAD", "name": "UNREAD", "type": "system" },
            { "id": "TRASH", "name": "TRASH", "type": "system" },
            { "id": "Label_1", "name": "Projects/Alpha", "type": "user" }
        ]})))
        .mount(server)
        .await;
}

async fn mount_search(server: &MockServer, query: &str, pages: &[(&[&str], Option<&str>)]) {
    let mut page_token: Option<String> = None;
    for (ids, next_page_token) in pages {
        let mut body = json!({
            "messages": ids.iter().map(|id| json!({ "id": id })).collect::<Vec<Value>>()
        });
        if let Some(next) = next_page_token {
            body["nextPageToken"] = json!(next);
        }
        let mock = Mock::given(method("GET"))
            .and(path("/gmail/v1/users/me/messages"))
            .and(query_param("q", query))
            .and(query_param("maxResults", "500"));
        let mock = match &page_token {
            Some(token) => mock.and(query_param("pageToken", token.as_str())),
            None => mock.and(query_param_is_missing("pageToken")),
        };
        mock.respond_with(ResponseTemplate::new(200).set_body_json(body))
            .expect(1)
            .mount(server)
            .await;
        page_token = next_page_token.map(str::to_string);
    }
}

async fn mount_summary(server: &MockServer, id: &str, subject: &str) {
    Mock::given(method("GET"))
        .and(path(format!("/gmail/v1/users/me/messages/{id}")))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "id": id,
            "payload": { "headers": [
                { "name": "Date", "value": "Mon, 1 Jan 2024 00:00:00 +0000" },
                { "name": "From", "value": "sender@example.com" },
                { "name": "Subject", "value": subject }
            ]}
        })))
        .mount(server)
        .await;
}

async fn mount_no_batch_modify(server: &MockServer) {
    Mock::given(method("POST"))
        .respond_with(ResponseTemplate::new(204))
        .expect(0)
        .mount(server)
        .await;
}

fn parse_mailbox(args: &[&str]) -> Result<MailboxCommand, clap::Error> {
    let cli = Cli::try_parse_from(["goog", "mail"].iter().chain(args))?;
    match cli.command {
        Command::Mail {
            command: MailCommand::Mailbox(command),
        } => Ok(command),
        other => panic!("unexpected command: {other:?}"),
    }
}

#[test]
fn cli_takes_a_query_in_place_of_an_id() {
    match parse_mailbox(&["trash", "--query", "from:news", "--max-messages", "120"]).unwrap() {
        MailboxCommand::Trash { target } => {
            assert_eq!(target.id, None);
            assert_eq!(target.query.as_deref(), Some("from:news"));
            assert_eq!(target.max_messages, Some(120));
        }
        other => panic!("unexpected command: {other:?}"),
    }
    assert!(parse_mailbox(&["trash"]).is_err());
    assert!(parse_mailbox(&["trash", "message-123", "--query", "from:news"]).is_err());
    assert!(parse_mailbox(&["trash", "--query", "from:news", "--thread"]).is_err());
    assert!(parse_mailbox(&["trash", "message-123", "--max-messages", "5"]).is_err());
    assert!(parse_mailbox(&["trash", "--query", "from:news", "--max-messages", "0"]).is_err());
}

#[tokio::test]
async fn query_change_pages_through_matches_and_batch_modifies_them() {
    let server = MockServer::start().await;
    mount_labels(&server).await;
    mount_search(
        &server,
        "from:news",
        &[
            (&["message-1", "message-2"], Some("page-2")),
            (&["message-3"], None),
        ],
    )
    .await;
    Mock::given(method("POST"))
        .and(path("/gmail/v1/users/me/messages/batchModify"))
        .and(body_json(json!({
            "ids": ["message-1", "message-2", "message-3"],
            "addLabelIds": ["Label_1"],
            "removeLabelIds": ["INBOX", "UNREAD"]
        })))
        .respond_with(ResponseTemplate::new(204))
        .expect(1)
        .mount(&server)
        .await;
    let store = MemoryStore::default();
    let client = test_client(&store);
    let mut out = Vec::new();

    run_change_to(
        &client,
        &query_args("from:news", None, false),
        &[
            MailboxAction::AddLabel("Projects/Alpha".into()),
            MailboxAction::Archive,
            MailboxAction::MarkRead,
        ],
        true,
        &mut out,
        Some(&user_url(&server)),
    )
    .await
    .unwrap();

    assert_eq!(
        String::from_utf8(out).unwrap(),
        "Modified 3 messages matching `from:news`: add Projects/Alpha; remove INBOX, UNREAD\n"
    );
}

#[tokio::test]
async fn query_change_refuses_more_matches_than_max_messages() {
    let server = MockServer::start().await;
    mount_labels(&server).await;
    mount_search(&server, "from:news", &[(&["message-1", "message-2"], None)]).await;
    mount_no_batch_modify(&server).await;
    let store = MemoryStore::default();
    let client = test_client(&store);

    let error = run_change_to(
        &client,
        &query_args("from:news", Some(1), false),
        &[MailboxAction::Trash],
        true,
        &mut Vec::new(),
        Some(&user_url(&server)),
    )
    .await
    .unwrap_err()
    .to_string();

    assert!(error.contains("matches 2 messages, more than --max-messages 1"));
    assert!(error.contains("--max-messages 2"));
}

#[tokio::test]
async fn query_change_dry_run_lists_matches_without_changing_them() {
    let server = MockServer::start().await;
    mount_labels(&server).await;
    mount_search(&server, "from:news", &[(&["message-1", "message-2"], None)]).await;
    mount_summary(&server, "message-1", "First").await;
    mount_summary(&server, "message-2", "Second").await;
    mount_no_batch_modify(&server).await;
    let store = MemoryStore::default();
    let client = test_client(&store);
    let mut out = Vec::new();

    run_change_to(
        &client,
        &query_args("from:news", Some(1), true),
        &[MailboxAction::Trash],
        true,
        &mut out,
        Some(&user_url(&server)),
    )
    .await
    .unwrap();

    assert_eq!(
        String::from_utf8(out).unwrap(),
        "Would move 2 messages matching `from:news` to Trash\n\
         A real run needs --max-messages 2 or more.\n\
         DATE\tFROM\tSUBJECT\tMESSAGE ID\n\
         Mon, 1 Jan 2024 00:00:00 +0000\tsender@example.com\tFirst\tmessage-1\n\
         Mon, 1 Jan 2024 00:00:00 +0000\tsender@example.com\tSecond\tmessage-2\n"
    );
}

#[tokio::test]
async fn query_untrash_searches_trash_and_reports_json() {
    let server = MockServer::start().await;
    mount_labels(&server).await;
    mount_search(&server, "in:trash (from:news)", &[(&["message-1"], None)]).await;
    Mock::given(method("POST"))
        .and(path("/gmail/v1/users/me/messages/batchModify"))
        .and(body_json(json!({
            "ids": ["message-1"],
            "addLabelIds": [],
            "removeLabelIds": ["TRASH"]
        })))
        .respond_with(ResponseTemplate::new(204))
        .expect(1)
        .mount(&server)
        .await;
    let store = MemoryStore::default();
    let client = test_client(&store);
    let mut out = Vec::new();
    let mut args = query_args("from:news", None, false);
    args.json = true;

    run_change_to(
        &client,
        &args,
        &[MailboxAction::Untrash],
        true,
        &mut out,
        Some(&user_url(&server)),
    )
    .await
    .unwrap();

    let result: Value = serde_json::from_slice(&out).unwrap();
    assert_eq!(
        result,
        json!({
            "dryRun": false,
            "query": "in:trash (from:news)",
            "addLabelIds": [],
            "removeLabelIds": ["TRASH"],
            "matched": 1,
            "changed": 1
        })
    );
}

#[tokio::test]
async fn query_change_with_no_matches_changes_nothing() {
    let server = MockServer::start().await;
    mount_labels(&server).await;
    mount_search(&server, "from:nobody", &[(&[], None)]).await;
    mount_no_batch_modify(&server).await;
    let store = MemoryStore::default();
    let client = test_client(&store);
    let mut out = Vec::new();

    run_change_to(
        &client,
        &query_args("from:nobody", None, false),
        &[MailboxAction::Archive],
        true,
        &mut out,
        Some(&user_url(&server)),
    )
    .await
    .unwrap();

    assert_eq!(
        String::from_utf8(out).unwrap(),
        "No matching messages found.\n"
    );
}
