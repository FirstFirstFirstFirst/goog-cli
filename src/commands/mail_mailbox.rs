use std::io::Write;

use anyhow::{bail, Context, Result};
use serde::Serialize;

use super::mail_query_change::run_query_change_to;
use crate::auth::account::AccountStore;
use crate::auth::client::AuthClient;
use crate::auth::config::Config;
use crate::cli::{MailboxCommand, MailboxTargetArgs};
use crate::mail::{
    change_target, create_label, delete_label, find_label, get_label, get_target_messages,
    label_name, list_labels, parse_message_reference, resolve_message_reference, Label,
    LabelChange, LabelType, MailboxAction, MailboxTarget, MessageReference, TargetMessage,
    GMAIL_USER_URL,
};

const LABEL_TABLE_HEADER: &str = "NAME\tTYPE\tLABEL ID";
const CHANGE_TABLE_HEADER: &str = "MESSAGE ID\tLABELS BEFORE\tLABELS AFTER";
const NO_LABELS: &str = "(none)";

pub fn run<S: AccountStore>(
    command: MailboxCommand,
    config: &Config,
    store: &S,
    account_override: Option<&str>,
    quiet: bool,
) -> Result<()> {
    let runtime = tokio::runtime::Runtime::new().context("failed to start async runtime")?;
    let client = AuthClient::from_config(config.clone(), store, account_override)?;
    let out = &mut std::io::stdout();
    match command {
        MailboxCommand::Labels { json } => {
            runtime.block_on(run_labels_to(&client, json, out, None))
        }
        MailboxCommand::LabelCreate {
            name,
            dry_run,
            json,
        } => runtime.block_on(run_label_create_to(
            &client, &name, dry_run, json, out, None,
        )),
        MailboxCommand::LabelDelete {
            label,
            dry_run,
            json,
        } => runtime.block_on(run_label_delete_to(
            &client, &label, dry_run, json, out, None,
        )),
        MailboxCommand::Modify {
            target,
            add_label,
            remove_label,
            archive,
            read,
            unread,
        } => {
            let actions = modify_actions(add_label, remove_label, archive, read, unread);
            runtime.block_on(run_change_to(&client, &target, &actions, quiet, out, None))
        }
        MailboxCommand::Trash { target } => runtime.block_on(run_change_to(
            &client,
            &target,
            &[MailboxAction::Trash],
            quiet,
            out,
            None,
        )),
        MailboxCommand::Untrash { target } => runtime.block_on(run_change_to(
            &client,
            &target,
            &[MailboxAction::Untrash],
            quiet,
            out,
            None,
        )),
    }
}

pub(super) fn modify_actions(
    add_labels: Vec<String>,
    remove_labels: Vec<String>,
    archive: bool,
    read: bool,
    unread: bool,
) -> Vec<MailboxAction> {
    let mut actions: Vec<MailboxAction> = add_labels
        .into_iter()
        .map(MailboxAction::AddLabel)
        .collect();
    actions.extend(remove_labels.into_iter().map(MailboxAction::RemoveLabel));
    if archive {
        actions.push(MailboxAction::Archive);
    }
    if read {
        actions.push(MailboxAction::MarkRead);
    }
    if unread {
        actions.push(MailboxAction::MarkUnread);
    }
    actions
}

pub(super) async fn run_labels_to<S: AccountStore>(
    client: &AuthClient<'_, S>,
    json: bool,
    out: &mut impl Write,
    user_url: Option<&str>,
) -> Result<()> {
    let mut labels = list_labels(client, user_url.unwrap_or(GMAIL_USER_URL))
        .await
        .context("failed to list Gmail labels")?;
    labels.sort_by(|left, right| {
        (left.label_type == LabelType::User, left.name.to_lowercase()).cmp(&(
            right.label_type == LabelType::User,
            right.name.to_lowercase(),
        ))
    });
    if json {
        for label in &labels {
            write_json_line(out, label)?;
        }
        return Ok(());
    }
    writeln!(out, "{LABEL_TABLE_HEADER}").context("failed to write output")?;
    for label in &labels {
        writeln!(
            out,
            "{}\t{}\t{}",
            label.name,
            label_type_name(label.label_type),
            label.id
        )
        .context("failed to write output")?;
    }
    Ok(())
}

pub(super) async fn run_label_create_to<S: AccountStore>(
    client: &AuthClient<'_, S>,
    name: &str,
    dry_run: bool,
    json: bool,
    out: &mut impl Write,
    user_url: Option<&str>,
) -> Result<()> {
    let user_url = user_url.unwrap_or(GMAIL_USER_URL);
    let name = name.trim();
    if name.is_empty() {
        bail!("Gmail label name cannot be empty");
    }
    let labels = list_labels(client, user_url)
        .await
        .context("failed to list Gmail labels")?;
    if let Some(existing) = labels
        .iter()
        .find(|label| label.name.eq_ignore_ascii_case(name))
    {
        bail!(
            "Gmail label `{}` already exists ({})",
            existing.name,
            existing.id
        );
    }
    if dry_run {
        if json {
            return write_json_line(out, &LabelCreatePreview { dry_run, name });
        }
        writeln!(out, "Would create label\t{name}").context("failed to write output")?;
        return Ok(());
    }
    let label = create_label(client, user_url, name)
        .await
        .context("failed to create Gmail label")?;
    if json {
        return write_json_line(out, &label);
    }
    writeln!(out, "Created label\t{}\t{}", label.name, label.id)
        .context("failed to write output")?;
    Ok(())
}

pub(super) async fn run_label_delete_to<S: AccountStore>(
    client: &AuthClient<'_, S>,
    reference: &str,
    dry_run: bool,
    json: bool,
    out: &mut impl Write,
    user_url: Option<&str>,
) -> Result<()> {
    let user_url = user_url.unwrap_or(GMAIL_USER_URL);
    let labels = list_labels(client, user_url)
        .await
        .context("failed to list Gmail labels")?;
    let label = find_label(&labels, reference)?;
    if label.label_type == LabelType::System {
        bail!(
            "`{}` is a Gmail system label and cannot be deleted",
            label.name
        );
    }
    let details = get_label(client, user_url, &label.id)
        .await
        .context("failed to read Gmail label")?;
    if !dry_run {
        delete_label(client, user_url, &label.id)
            .await
            .context("failed to delete Gmail label")?;
    }
    if json {
        return write_json_line(
            out,
            &LabelDeleteResult {
                dry_run,
                id: &label.id,
                name: &label.name,
                messages_total: details.messages_total,
            },
        );
    }
    let verb = if dry_run {
        "Would delete label"
    } else {
        "Deleted label"
    };
    writeln!(
        out,
        "{verb}\t{}\t{}\ton {}",
        label.name,
        label.id,
        message_count(details.messages_total)
    )
    .context("failed to write output")?;
    Ok(())
}

pub(super) async fn run_change_to<S: AccountStore>(
    client: &AuthClient<'_, S>,
    target_args: &MailboxTargetArgs,
    actions: &[MailboxAction],
    quiet: bool,
    out: &mut impl Write,
    user_url: Option<&str>,
) -> Result<()> {
    let user_url = user_url.unwrap_or(GMAIL_USER_URL);
    let labels = list_labels(client, user_url)
        .await
        .context("failed to list Gmail labels")?;
    let change = LabelChange::resolve(actions, &labels)?;
    if target_args.query.is_some() {
        return run_query_change_to(client, target_args, &change, &labels, quiet, out, user_url)
            .await;
    }
    let target = resolve_target(client, user_url, target_args).await?;
    let before = get_target_messages(client, user_url, &target)
        .await
        .with_context(|| format!("failed to read Gmail {}", target.kind()))?;
    let after = if target_args.dry_run {
        before
            .iter()
            .map(|message| TargetMessage {
                id: message.id.clone(),
                label_ids: change.predict(&message.label_ids),
            })
            .collect()
    } else {
        change_target(client, user_url, &target, &change)
            .await
            .with_context(|| format!("failed to change Gmail {}", target.kind()))?
    };
    let messages: Vec<ChangedMessage> = after
        .into_iter()
        .map(|message| ChangedMessage {
            label_ids_before: before
                .iter()
                .find(|previous| previous.id == message.id)
                .map(|previous| previous.label_ids.clone())
                .unwrap_or_default(),
            id: message.id,
            label_ids: message.label_ids,
        })
        .collect();
    if target_args.json {
        return write_json_line(
            out,
            &ChangeResult {
                dry_run: target_args.dry_run,
                target: TargetSummary {
                    kind: target.kind(),
                    id: target.id(),
                },
                change: &change,
                messages: &messages,
            },
        );
    }
    let subject = format!("{} {}", target.kind(), target.id());
    writeln!(
        out,
        "{}",
        change_headline(&change, &subject, &labels, target_args.dry_run)
    )
    .context("failed to write output")?;
    writeln!(out, "{CHANGE_TABLE_HEADER}").context("failed to write output")?;
    for message in &messages {
        writeln!(
            out,
            "{}\t{}\t{}",
            message.id,
            label_names(&labels, &message.label_ids_before),
            label_names(&labels, &message.label_ids)
        )
        .context("failed to write output")?;
    }
    Ok(())
}

async fn resolve_target<S: AccountStore>(
    client: &AuthClient<'_, S>,
    user_url: &str,
    target_args: &MailboxTargetArgs,
) -> Result<MailboxTarget> {
    let id = target_args
        .id
        .as_deref()
        .context("a Gmail message ID, thread ID or --query is required")?;
    let reference = parse_message_reference(id);
    if target_args.thread {
        let thread_id = match reference {
            MessageReference::MessageId(id) => id,
            MessageReference::Thread { thread_id, .. } => thread_id,
        };
        return Ok(MailboxTarget::Thread(thread_id));
    }
    let messages_url = format!("{user_url}/messages");
    let message_id = resolve_message_reference(client, &reference, Some(&messages_url))
        .await
        .context("failed to resolve Gmail message reference")?;
    Ok(MailboxTarget::Message(message_id))
}

pub(super) fn change_headline(
    change: &LabelChange,
    subject: &str,
    labels: &[Label],
    dry_run: bool,
) -> String {
    let (verb, detail) = if change.is_trash() {
        (
            if dry_run { "Would move" } else { "Moved" },
            " to Trash".to_string(),
        )
    } else if change.is_untrash() {
        (
            if dry_run { "Would restore" } else { "Restored" },
            " from Trash".to_string(),
        )
    } else {
        let mut parts = Vec::new();
        if !change.add_label_ids.is_empty() {
            parts.push(format!(
                "add {}",
                label_names(labels, &change.add_label_ids)
            ));
        }
        if !change.remove_label_ids.is_empty() {
            parts.push(format!(
                "remove {}",
                label_names(labels, &change.remove_label_ids)
            ));
        }
        (
            if dry_run { "Would modify" } else { "Modified" },
            format!(": {}", parts.join("; ")),
        )
    };
    format!("{verb} {subject}{detail}")
}

fn label_names(labels: &[Label], label_ids: &[String]) -> String {
    if label_ids.is_empty() {
        return NO_LABELS.to_string();
    }
    label_ids
        .iter()
        .map(|label_id| label_name(labels, label_id))
        .collect::<Vec<_>>()
        .join(", ")
}

fn message_count(count: u64) -> String {
    if count == 1 {
        "1 message".to_string()
    } else {
        format!("{count} messages")
    }
}

fn label_type_name(label_type: LabelType) -> &'static str {
    match label_type {
        LabelType::System => "system",
        LabelType::User => "user",
    }
}

pub(super) fn write_json_line(out: &mut impl Write, value: &impl Serialize) -> Result<()> {
    serde_json::to_writer(&mut *out, value).context("failed to serialize Gmail output")?;
    writeln!(out).context("failed to write output")?;
    Ok(())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct LabelCreatePreview<'a> {
    dry_run: bool,
    name: &'a str,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct LabelDeleteResult<'a> {
    dry_run: bool,
    id: &'a str,
    name: &'a str,
    messages_total: u64,
}

#[derive(Serialize)]
struct TargetSummary<'a> {
    kind: &'static str,
    id: &'a str,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ChangedMessage {
    id: String,
    label_ids_before: Vec<String>,
    label_ids: Vec<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ChangeResult<'a> {
    dry_run: bool,
    target: TargetSummary<'a>,
    #[serde(flatten)]
    change: &'a LabelChange,
    messages: &'a [ChangedMessage],
}
