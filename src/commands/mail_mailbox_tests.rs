use chrono::{Duration, Utc};
use clap::Parser;
use serde_json::{json, Value};
use wiremock::matchers::{body_json, method, path, query_param};
use wiremock::{Mock, MockServer, ResponseTemplate};

use crate::auth::account::{AccountStore, Token};
use crate::auth::client::AuthClient;
use crate::auth::config::{Config, OAuthAppConfig, OAuthAppType, SettingsConfig};
use crate::auth::testing::MemoryStore;
use crate::cli::{Cli, Command, MailCommand, MailboxCommand, MailboxTargetArgs};
use crate::mail::{find_label, Label, LabelChange, LabelType, MailboxAction, GMAIL_SCOPE};

use super::mail_mailbox::*;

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

fn user_url(server: &MockServer) -> String {
    format!("{}/gmail/v1/users/me", server.uri())
}

fn label(id: &str, name: &str, label_type: LabelType) -> Label {
    Label {
        id: id.into(),
        name: name.into(),
        label_type,
    }
}

fn catalog() -> Vec<Label> {
    vec![
        label("INBOX", "INBOX", LabelType::System),
        label("UNREAD", "UNREAD", LabelType::System),
        label("TRASH", "TRASH", LabelType::System),
        label("Label_1", "Projects/Alpha", LabelType::User),
    ]
}

fn labels_response() -> Value {
    json!({ "labels": [
        { "id": "INBOX", "name": "INBOX", "type": "system" },
        { "id": "UNREAD", "name": "UNREAD", "type": "system" },
        { "id": "TRASH", "name": "TRASH", "type": "system" },
        { "id": "Label_1", "name": "Projects/Alpha", "type": "user" }
    ]})
}

async fn mount_labels(server: &MockServer) {
    Mock::given(method("GET"))
        .and(path("/gmail/v1/users/me/labels"))
        .respond_with(ResponseTemplate::new(200).set_body_json(labels_response()))
        .mount(server)
        .await;
}

fn target_args(id: &str, thread: bool, dry_run: bool) -> MailboxTargetArgs {
    MailboxTargetArgs {
        id: Some(id.into()),
        thread,
        query: None,
        max_messages: None,
        dry_run,
        json: false,
    }
}

fn parse_mailbox(args: &[&str]) -> MailboxCommand {
    let cli = Cli::try_parse_from(["goog", "mail"].iter().chain(args)).unwrap();
    match cli.command {
        Command::Mail {
            command: MailCommand::Mailbox(command),
        } => command,
        other => panic!("unexpected command: {other:?}"),
    }
}

#[test]
fn find_label_matches_id_then_name_then_name_ignoring_case() {
    let labels = catalog();
    assert_eq!(find_label(&labels, "Label_1").unwrap().id, "Label_1");
    assert_eq!(find_label(&labels, "Projects/Alpha").unwrap().id, "Label_1");
    assert_eq!(find_label(&labels, "projects/alpha").unwrap().id, "Label_1");
    assert_eq!(find_label(&labels, "inbox").unwrap().id, "INBOX");
    let error = find_label(&labels, "Missing").unwrap_err().to_string();
    assert!(error.contains("label `Missing` was not found"));
}

#[test]
fn label_change_maps_actions_to_label_ids() {
    let change = LabelChange::resolve(
        &[
            MailboxAction::AddLabel("projects/alpha".into()),
            MailboxAction::Archive,
            MailboxAction::MarkRead,
            MailboxAction::Archive,
        ],
        &catalog(),
    )
    .unwrap();
    assert_eq!(change.add_label_ids, ["Label_1"]);
    assert_eq!(change.remove_label_ids, ["INBOX", "UNREAD"]);
    assert_eq!(
        serde_json::to_value(&change).unwrap(),
        json!({ "addLabelIds": ["Label_1"], "removeLabelIds": ["INBOX", "UNREAD"] })
    );

    let trash = LabelChange::resolve(&[MailboxAction::Trash], &catalog()).unwrap();
    assert!(trash.is_trash());
    let untrash = LabelChange::resolve(&[MailboxAction::Untrash], &catalog()).unwrap();
    assert!(untrash.is_untrash());
    let unread = LabelChange::resolve(&[MailboxAction::MarkUnread], &catalog()).unwrap();
    assert_eq!(unread.add_label_ids, ["UNREAD"]);
}

#[test]
fn label_change_rejects_conflicts_and_empty_changes() {
    let conflict = LabelChange::resolve(
        &[
            MailboxAction::AddLabel("INBOX".into()),
            MailboxAction::Archive,
        ],
        &catalog(),
    )
    .unwrap_err()
    .to_string();
    assert!(conflict.contains("cannot be both added and removed"));
    assert!(LabelChange::resolve(&[], &catalog()).is_err());
}

#[test]
fn label_change_predicts_that_trash_drops_inbox() {
    let trash = LabelChange::resolve(&[MailboxAction::Trash], &catalog()).unwrap();
    let before = vec!["UNREAD".to_string(), "INBOX".to_string()];
    assert_eq!(trash.predict(&before), ["UNREAD", "TRASH"]);
}

#[test]
fn modify_actions_follow_flag_order() {
    let actions = modify_actions(
        vec!["Label_1".into()],
        vec!["Label_2".into()],
        true,
        false,
        true,
    );
    assert_eq!(
        actions,
        [
            MailboxAction::AddLabel("Label_1".into()),
            MailboxAction::RemoveLabel("Label_2".into()),
            MailboxAction::Archive,
            MailboxAction::MarkUnread,
        ]
    );
}

#[test]
fn cli_parses_mailbox_commands() {
    match parse_mailbox(&["modify", "message-123", "--archive", "--read", "--dry-run"]) {
        MailboxCommand::Modify {
            target,
            archive,
            read,
            ..
        } => {
            assert_eq!(target.id.as_deref(), Some("message-123"));
            assert!(archive && read && target.dry_run && !target.thread);
        }
        other => panic!("unexpected command: {other:?}"),
    }
    match parse_mailbox(&["trash", "thread-123", "--thread"]) {
        MailboxCommand::Trash { target } => assert!(target.thread),
        other => panic!("unexpected command: {other:?}"),
    }
    assert!(matches!(
        parse_mailbox(&["label-delete", "Projects/Alpha", "--dry-run"]),
        MailboxCommand::LabelDelete { dry_run: true, .. }
    ));
    let parse = |args: &[&str]| Cli::try_parse_from(["goog", "mail"].iter().chain(args));
    assert!(parse(&["modify", "message-123"]).is_err());
    assert!(parse(&["modify", "message-123", "--read", "--unread"]).is_err());
}

#[test]
fn change_headline_names_labels_and_trash() {
    let labels = catalog();
    let target = "thread thread-123";
    let change = LabelChange::resolve(
        &[
            MailboxAction::AddLabel("Label_1".into()),
            MailboxAction::Archive,
        ],
        &labels,
    )
    .unwrap();
    assert_eq!(
        change_headline(&change, target, &labels, true),
        "Would modify thread thread-123: add Projects/Alpha; remove INBOX"
    );
    let trash = LabelChange::resolve(&[MailboxAction::Trash], &labels).unwrap();
    assert_eq!(
        change_headline(&trash, target, &labels, false),
        "Moved thread thread-123 to Trash"
    );
}

#[tokio::test]
async fn run_labels_lists_system_labels_before_user_labels() {
    let server = MockServer::start().await;
    mount_labels(&server).await;
    let store = MemoryStore::default();
    let client = test_client(&store);
    let mut out = Vec::new();

    run_labels_to(&client, false, &mut out, Some(&user_url(&server)))
        .await
        .unwrap();

    assert_eq!(
        String::from_utf8(out).unwrap(),
        "NAME\tTYPE\tLABEL ID\nINBOX\tsystem\tINBOX\nTRASH\tsystem\tTRASH\nUNREAD\tsystem\tUNREAD\nProjects/Alpha\tuser\tLabel_1\n"
    );
}

#[tokio::test]
async fn run_label_create_posts_the_name() {
    let server = MockServer::start().await;
    mount_labels(&server).await;
    Mock::given(method("POST"))
        .and(path("/gmail/v1/users/me/labels"))
        .and(body_json(json!({ "name": "Projects/Beta" })))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_json(json!({ "id": "Label_2", "name": "Projects/Beta", "type": "user" })),
        )
        .expect(1)
        .mount(&server)
        .await;
    let store = MemoryStore::default();
    let client = test_client(&store);
    let mut out = Vec::new();

    run_label_create_to(
        &client,
        "Projects/Beta",
        false,
        false,
        &mut out,
        Some(&user_url(&server)),
    )
    .await
    .unwrap();

    assert_eq!(
        String::from_utf8(out).unwrap(),
        "Created label\tProjects/Beta\tLabel_2\n"
    );
}

#[tokio::test]
async fn run_label_create_dry_run_and_duplicates_do_not_post() {
    let server = MockServer::start().await;
    mount_labels(&server).await;
    Mock::given(method("POST"))
        .and(path("/gmail/v1/users/me/labels"))
        .respond_with(ResponseTemplate::new(200))
        .expect(0)
        .mount(&server)
        .await;
    let store = MemoryStore::default();
    let client = test_client(&store);
    let url = user_url(&server);

    let mut out = Vec::new();
    run_label_create_to(&client, "Projects/Beta", true, false, &mut out, Some(&url))
        .await
        .unwrap();
    assert_eq!(
        String::from_utf8(out).unwrap(),
        "Would create label\tProjects/Beta\n"
    );

    let mut out = Vec::new();
    let error = run_label_create_to(
        &client,
        "projects/alpha",
        false,
        false,
        &mut out,
        Some(&url),
    )
    .await
    .unwrap_err();
    assert!(error.to_string().contains("already exists"));
}

#[tokio::test]
async fn run_label_delete_refuses_system_labels() {
    let server = MockServer::start().await;
    mount_labels(&server).await;
    let store = MemoryStore::default();
    let client = test_client(&store);
    let mut out = Vec::new();

    let error = run_label_delete_to(
        &client,
        "inbox",
        false,
        false,
        &mut out,
        Some(&user_url(&server)),
    )
    .await
    .unwrap_err();

    assert!(error.to_string().contains("system label"));
}

#[tokio::test]
async fn run_label_delete_deletes_a_user_label_by_name() {
    let server = MockServer::start().await;
    mount_labels(&server).await;
    Mock::given(method("GET"))
        .and(path("/gmail/v1/users/me/labels/Label_1"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "id": "Label_1", "name": "Projects/Alpha", "type": "user", "messagesTotal": 3
        })))
        .mount(&server)
        .await;
    Mock::given(method("DELETE"))
        .and(path("/gmail/v1/users/me/labels/Label_1"))
        .respond_with(ResponseTemplate::new(204))
        .expect(1)
        .mount(&server)
        .await;
    let store = MemoryStore::default();
    let client = test_client(&store);
    let url = user_url(&server);

    let mut out = Vec::new();
    run_label_delete_to(&client, "Projects/Alpha", true, true, &mut out, Some(&url))
        .await
        .unwrap();
    assert_eq!(
        serde_json::from_slice::<Value>(&out).unwrap(),
        json!({ "dryRun": true, "id": "Label_1", "name": "Projects/Alpha", "messagesTotal": 3 })
    );

    let mut out = Vec::new();
    run_label_delete_to(
        &client,
        "Projects/Alpha",
        false,
        false,
        &mut out,
        Some(&url),
    )
    .await
    .unwrap();
    assert_eq!(
        String::from_utf8(out).unwrap(),
        "Deleted label\tProjects/Alpha\tLabel_1\ton 3 messages\n"
    );
}

#[tokio::test]
async fn run_change_modifies_one_message() {
    let server = MockServer::start().await;
    mount_labels(&server).await;
    Mock::given(method("GET"))
        .and(path("/gmail/v1/users/me/messages/message-123"))
        .and(query_param("format", "minimal"))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_json(json!({ "id": "message-123", "labelIds": ["UNREAD", "INBOX"] })),
        )
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path("/gmail/v1/users/me/messages/message-123/modify"))
        .and(body_json(json!({
            "addLabelIds": ["Label_1"],
            "removeLabelIds": ["INBOX", "UNREAD"]
        })))
        .respond_with(ResponseTemplate::new(200).set_body_json(
            json!({ "id": "message-123", "threadId": "thread-123", "labelIds": ["Label_1"] }),
        ))
        .expect(1)
        .mount(&server)
        .await;
    let store = MemoryStore::default();
    let client = test_client(&store);
    let mut out = Vec::new();
    let actions = modify_actions(vec!["Projects/Alpha".into()], vec![], true, true, false);

    run_change_to(
        &client,
        &target_args("message-123", false, false),
        &actions,
        true,
        &mut out,
        Some(&user_url(&server)),
    )
    .await
    .unwrap();

    assert_eq!(
        String::from_utf8(out).unwrap(),
        "Modified message message-123: add Projects/Alpha; remove INBOX, UNREAD\n\
         MESSAGE ID\tLABELS BEFORE\tLABELS AFTER\n\
         message-123\tUNREAD, INBOX\tProjects/Alpha\n"
    );
}

#[tokio::test]
async fn run_change_dry_run_previews_a_thread_without_changing_it() {
    let server = MockServer::start().await;
    mount_labels(&server).await;
    Mock::given(method("GET"))
        .and(path("/gmail/v1/users/me/threads/thread-123"))
        .respond_with(
            ResponseTemplate::new(200).set_body_json(json!({ "messages": [
                { "id": "message-1", "labelIds": ["UNREAD", "INBOX"] },
                { "id": "message-2", "labelIds": ["INBOX"] }
            ]})),
        )
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .respond_with(ResponseTemplate::new(200))
        .expect(0)
        .mount(&server)
        .await;
    let store = MemoryStore::default();
    let client = test_client(&store);
    let mut out = Vec::new();
    let mut args = target_args("thread-123", true, true);
    args.json = true;

    run_change_to(
        &client,
        &args,
        &[MailboxAction::Trash],
        true,
        &mut out,
        Some(&user_url(&server)),
    )
    .await
    .unwrap();

    assert_eq!(
        serde_json::from_slice::<Value>(&out).unwrap(),
        json!({
            "dryRun": true,
            "target": { "kind": "thread", "id": "thread-123" },
            "addLabelIds": ["TRASH"],
            "removeLabelIds": [],
            "messages": [
                { "id": "message-1", "labelIdsBefore": ["UNREAD", "INBOX"], "labelIds": ["UNREAD", "TRASH"] },
                { "id": "message-2", "labelIdsBefore": ["INBOX"], "labelIds": ["TRASH"] }
            ]
        })
    );
}

#[tokio::test]
async fn run_change_uses_the_trash_and_untrash_endpoints() {
    let server = MockServer::start().await;
    mount_labels(&server).await;
    Mock::given(method("GET"))
        .and(path("/gmail/v1/users/me/threads/thread-123"))
        .respond_with(
            ResponseTemplate::new(200).set_body_json(
                json!({ "messages": [{ "id": "message-1", "labelIds": ["INBOX"] }] }),
            ),
        )
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path("/gmail/v1/users/me/threads/thread-123/trash"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "id": "thread-123",
            "messages": [{ "id": "message-1", "labelIds": ["TRASH"] }]
        })))
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path("/gmail/v1/users/me/threads/thread-123/untrash"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "id": "thread-123",
            "messages": [{ "id": "message-1", "labelIds": [] }]
        })))
        .expect(1)
        .mount(&server)
        .await;
    let store = MemoryStore::default();
    let client = test_client(&store);
    let url = user_url(&server);
    let args = target_args("thread-123", true, false);

    let mut out = Vec::new();
    run_change_to(
        &client,
        &args,
        &[MailboxAction::Trash],
        true,
        &mut out,
        Some(&url),
    )
    .await
    .unwrap();
    assert!(String::from_utf8(out)
        .unwrap()
        .starts_with("Moved thread thread-123 to Trash\n"));

    let mut out = Vec::new();
    run_change_to(
        &client,
        &args,
        &[MailboxAction::Untrash],
        true,
        &mut out,
        Some(&url),
    )
    .await
    .unwrap();
    assert!(String::from_utf8(out)
        .unwrap()
        .ends_with("message-1\tINBOX\t(none)\n"));
}
