use std::io::Write;

use anyhow::{Context, Result};
use serde_json::{json, Value};

use super::mail::{address_message, composed_message, json_str, write_json_line, MessageSource};
use crate::auth::account::AccountStore;
use crate::auth::client::AuthClient;
use crate::auth::config::Config;
use crate::cli::MailSendArgs;
use crate::mail::{
    ensure_sending_allowed, parse_draft_reference, resolve_draft_reference, send_draft,
    send_message, DraftMessage, SendDraftOptions, SendMessageOptions, SEND_MAIL_ENV_VAR,
};

const SENT_TABLE_HEADER: &str = "MESSAGE ID\tTHREAD ID";

pub fn run<S: AccountStore>(
    args: MailSendArgs,
    config: &Config,
    store: &S,
    account_override: Option<&str>,
) -> Result<()> {
    let MailSendArgs {
        draft_id,
        compose,
        dry_run,
        json,
    } = args;
    if !dry_run {
        ensure_sending_allowed(
            config
                .settings
                .as_ref()
                .and_then(|settings| settings.send_mail),
            std::env::var(SEND_MAIL_ENV_VAR).ok().as_deref(),
        )?;
    }
    let runtime = tokio::runtime::Runtime::new().context("failed to start async runtime")?;
    let client = AuthClient::from_config(config.clone(), store, account_override)?;
    let mut out = std::io::stdout();
    match draft_id {
        Some(draft_id) => {
            runtime.block_on(run_send_draft_to(&client, draft_id, json, &mut out, None))
        }
        None => {
            let (message, source) = composed_message(compose)?;
            runtime.block_on(run_send_to(
                &client, message, source, dry_run, json, &mut out, None,
            ))
        }
    }
}

pub(super) async fn run_send_to<S: AccountStore>(
    client: &AuthClient<'_, S>,
    message: DraftMessage,
    source: MessageSource,
    dry_run: bool,
    json: bool,
    out: &mut impl Write,
    messages_url: Option<&str>,
) -> Result<()> {
    let message = address_message(client, message, source, messages_url).await?;
    if dry_run {
        return write_preview(&message, json, out);
    }
    let mut options = SendMessageOptions::new(message);
    if let Some(messages_url) = messages_url {
        options = options.with_messages_url(messages_url);
    }
    let sent = send_message(client, &options)
        .await
        .context("failed to send Gmail message")?;
    write_sent(&sent, json, out)
}

pub(super) async fn run_send_draft_to<S: AccountStore>(
    client: &AuthClient<'_, S>,
    draft_reference: String,
    json: bool,
    out: &mut impl Write,
    drafts_url: Option<&str>,
) -> Result<()> {
    let draft_id =
        resolve_draft_reference(client, &parse_draft_reference(&draft_reference), drafts_url)
            .await
            .context("failed to find Gmail draft")?;
    let mut options = SendDraftOptions::new(draft_id);
    if let Some(drafts_url) = drafts_url {
        options = options.with_drafts_url(drafts_url);
    }
    let sent = send_draft(client, &options)
        .await
        .context("failed to send Gmail draft")?;
    write_sent(&sent, json, out)
}

fn write_sent(sent: &Value, json: bool, out: &mut impl Write) -> Result<()> {
    if json {
        return write_json_line(out, sent, "failed to serialize sent Gmail message");
    }
    writeln!(out, "{SENT_TABLE_HEADER}").context("failed to write output")?;
    writeln!(
        out,
        "{}\t{}",
        json_str(sent, &["id"]),
        json_str(sent, &["threadId"])
    )
    .context("failed to write output")
}

fn write_preview(message: &DraftMessage, json: bool, out: &mut impl Write) -> Result<()> {
    let thread = message.thread.as_ref();
    let attachments: Vec<&str> = message
        .attachments
        .iter()
        .map(|attachment| attachment.filename.as_str())
        .collect();
    if json {
        let preview = json!({
            "dryRun": true,
            "to": message.to,
            "cc": message.cc,
            "bcc": message.bcc,
            "subject": message.subject,
            "threadId": thread.map(|thread| thread.thread_id.as_str()),
            "inReplyTo": thread.and_then(|thread| thread.in_reply_to.as_deref()),
            "attachments": attachments,
        });
        return write_json_line(out, &preview, "failed to serialize Gmail send preview");
    }
    let lines = [
        ("To", message.to.join(", ")),
        ("Cc", message.cc.join(", ")),
        ("Bcc", message.bcc.join(", ")),
        ("Subject", message.subject.clone()),
        (
            "Thread ID",
            thread
                .map(|thread| thread.thread_id.clone())
                .unwrap_or_default(),
        ),
        ("Attachments", attachments.join(", ")),
    ];
    for (label, value) in lines {
        if !value.is_empty() {
            writeln!(out, "{label}: {value}").context("failed to write output")?;
        }
    }
    Ok(())
}
