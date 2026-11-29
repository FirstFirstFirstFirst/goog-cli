use std::io::Write;
use std::time::Duration;

use anyhow::{bail, Context, Result};
use futures_util::stream::{self, StreamExt, TryStreamExt};
use indicatif::{ProgressBar, ProgressDrawTarget, ProgressStyle};
use serde::Serialize;

use super::mail_mailbox::{change_headline, write_json_line};
use crate::auth::account::AccountStore;
use crate::auth::client::AuthClient;
use crate::cli::MailboxTargetArgs;
use crate::mail::{
    change_messages, get_message_summary, list_all_message_ids, Label, LabelChange,
    ListMessagesOptions, MessageSummary, BATCH_MODIFY_LIMIT, MESSAGE_LIST_PAGE_LIMIT,
    QUERY_CHANGE_MAX_MESSAGES,
};

const SUMMARY_TABLE_HEADER: &str = "DATE\tFROM\tSUBJECT\tMESSAGE ID";
const NO_MATCHES: &str = "No matching messages found.";
const SUMMARY_READS_IN_FLIGHT: usize = 8;

pub(super) async fn run_query_change_to<S: AccountStore>(
    client: &AuthClient<'_, S>,
    target_args: &MailboxTargetArgs,
    change: &LabelChange,
    labels: &[Label],
    quiet: bool,
    out: &mut impl Write,
    user_url: &str,
) -> Result<()> {
    let progress = Progress { quiet };
    let messages_url = format!("{user_url}/messages");
    let query = target_args
        .query
        .as_deref()
        .context("a Gmail search query is required")?;
    let query = change.search_query(query);
    let message_ids = find_messages(client, &query, &messages_url, progress)
        .await
        .context("failed to search Gmail messages")?;
    let matched = message_ids.len();
    let max_messages = target_args
        .max_messages
        .unwrap_or(QUERY_CHANGE_MAX_MESSAGES) as usize;
    let mut result = QueryChangeResult {
        dry_run: target_args.dry_run,
        query: &query,
        change,
        matched,
        changed: None,
        messages: None,
    };

    if target_args.dry_run {
        let summaries = read_summaries(client, &messages_url, &message_ids, progress)
            .await
            .context("failed to read matching Gmail messages")?;
        if target_args.json {
            result.messages = Some(summaries);
            return write_json_line(out, &result);
        }
        return write_preview(out, &result, labels, &summaries, max_messages);
    }

    if matched > max_messages {
        bail!(
            "the query matches {matched} messages, more than --max-messages {max_messages}; \
             check them with --dry-run, then rerun with --max-messages {matched} to change them all"
        );
    }
    let changed = apply_change(client, user_url, &message_ids, change, progress).await?;
    result.changed = Some(changed);
    if target_args.json {
        return write_json_line(out, &result);
    }
    if matched == 0 {
        writeln!(out, "{NO_MATCHES}").context("failed to write output")?;
        return Ok(());
    }
    writeln!(out, "{}", headline(&result, labels)).context("failed to write output")?;
    Ok(())
}

async fn find_messages<S: AccountStore>(
    client: &AuthClient<'_, S>,
    query: &str,
    messages_url: &str,
    progress: Progress,
) -> Result<Vec<String>> {
    let options =
        ListMessagesOptions::search(query, MESSAGE_LIST_PAGE_LIMIT).with_messages_url(messages_url);
    let bar = progress.search();
    let message_ids =
        list_all_message_ids(client, &options, |count| bar.set_position(count as u64)).await;
    bar.finish_and_clear();
    Ok(message_ids?)
}

async fn read_summaries<S: AccountStore>(
    client: &AuthClient<'_, S>,
    messages_url: &str,
    message_ids: &[String],
    progress: Progress,
) -> Result<Vec<MessageSummary>> {
    let progress = progress.count(message_ids.len(), "read");
    let summaries = stream::iter(message_ids)
        .map(|message_id| get_message_summary(client, messages_url, message_id))
        .buffered(SUMMARY_READS_IN_FLIGHT)
        .inspect(|_| progress.inc(1))
        .try_collect()
        .await;
    progress.finish_and_clear();
    Ok(summaries?)
}

async fn apply_change<S: AccountStore>(
    client: &AuthClient<'_, S>,
    user_url: &str,
    message_ids: &[String],
    change: &LabelChange,
    progress: Progress,
) -> Result<usize> {
    let progress = progress.count(message_ids.len(), "changed");
    let mut changed = 0;
    for batch in message_ids.chunks(BATCH_MODIFY_LIMIT) {
        if let Err(error) = change_messages(client, user_url, batch, change).await {
            progress.abandon();
            return Err(error).with_context(|| {
                format!(
                    "failed to change Gmail messages after {changed} of {} were changed",
                    message_ids.len()
                )
            });
        }
        changed += batch.len();
        progress.inc(batch.len() as u64);
    }
    progress.finish_and_clear();
    Ok(changed)
}

fn write_preview(
    out: &mut impl Write,
    result: &QueryChangeResult<'_>,
    labels: &[Label],
    summaries: &[MessageSummary],
    max_messages: usize,
) -> Result<()> {
    if summaries.is_empty() {
        writeln!(out, "{NO_MATCHES}").context("failed to write output")?;
        return Ok(());
    }
    writeln!(out, "{}", headline(result, labels)).context("failed to write output")?;
    if result.matched > max_messages {
        writeln!(
            out,
            "A real run needs --max-messages {} or more.",
            result.matched
        )
        .context("failed to write output")?;
    }
    writeln!(out, "{SUMMARY_TABLE_HEADER}").context("failed to write output")?;
    for summary in summaries {
        writeln!(
            out,
            "{}\t{}\t{}\t{}",
            summary.date, summary.from, summary.subject, summary.id
        )
        .context("failed to write output")?;
    }
    Ok(())
}

fn headline(result: &QueryChangeResult<'_>, labels: &[Label]) -> String {
    let noun = if result.matched == 1 {
        "message"
    } else {
        "messages"
    };
    let subject = format!("{} {noun} matching `{}`", result.matched, result.query);
    change_headline(result.change, &subject, labels, result.dry_run)
}

#[derive(Clone, Copy)]
struct Progress {
    quiet: bool,
}

impl Progress {
    fn search(self) -> ProgressBar {
        let bar = self.bar(ProgressBar::new_spinner());
        bar.set_style(
            ProgressStyle::with_template("{spinner} {pos} matching messages found")
                .expect("search progress template is valid"),
        );
        bar.enable_steady_tick(Duration::from_millis(100));
        bar
    }

    fn count(self, total: usize, verb: &str) -> ProgressBar {
        let bar = self.bar(ProgressBar::new(total as u64));
        bar.set_style(
            ProgressStyle::with_template(&format!(
                "{{bar:40.cyan/blue}} {{pos}}/{{len}} messages {verb}"
            ))
            .expect("message progress template is valid"),
        );
        bar
    }

    fn bar(self, bar: ProgressBar) -> ProgressBar {
        if self.quiet {
            bar.set_draw_target(ProgressDrawTarget::hidden());
        }
        bar
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct QueryChangeResult<'a> {
    dry_run: bool,
    query: &'a str,
    #[serde(flatten)]
    change: &'a LabelChange,
    matched: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    changed: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    messages: Option<Vec<MessageSummary>>,
}
