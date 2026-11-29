use crate::commands::CommandContext;
use std::io::{Read, Write};
use std::path::Path;

use anyhow::{Context, Result};
use serde_json::{json, Value};

use crate::auth::account::AccountStore;
use crate::auth::client::AuthClient;
use crate::auth::config::Config;
use crate::auth::state::resource_key;
use crate::docs::change::{
    prepare_insert_markdown_change, prepare_replace_markdown_change, InsertMarkdownCommand,
    MarkdownDocsChange, PreparedDocsChange, ReplaceMarkdownCommand,
};
use crate::docs::markdown::{
    parse_markdown, MarkdownSource, MarkdownWarnings, MarkdownWrite, WriteTarget,
};
use crate::docs::tab::first_tab_id;
use crate::docs::{create_document, CreateDocumentOptions};
use crate::drive::{CreateFileOptions, CreatedFileKind};

use super::{
    apply_docs_change_requests_unified, apply_or_preview_docs_change_unified,
    batch_update_document_options, get_document_unified_with_account, get_tab_document_map_unified,
    run_with_docs_unified_access, DocsAccessAttempt,
};

const STDIN_PATH: &str = "-";
const NEW_DOCUMENT_BODY_START: i64 = 1;

pub(crate) fn read_markdown_source(path: &str) -> Result<MarkdownSource> {
    let markdown = if path == STDIN_PATH {
        let mut markdown = String::new();
        std::io::stdin()
            .read_to_string(&mut markdown)
            .context("failed to read Markdown from stdin")?;
        markdown
    } else {
        std::fs::read_to_string(path)
            .with_context(|| format!("failed to read Markdown file {path}"))?
    };
    parse_markdown(&markdown)
}

pub(crate) fn write_markdown_warnings(
    err: &mut impl Write,
    warnings: &MarkdownWarnings,
) -> Result<()> {
    for (warning, count) in warnings.iter() {
        writeln!(err, "warning: {} ({count})", warning.message())
            .context("failed to write Markdown warnings")?;
    }
    Ok(())
}

pub(crate) struct MarkdownTarget<'a, S: AccountStore> {
    pub config: &'a Config,
    pub store: &'a S,
    pub account_override: Option<&'a str>,
    pub documents_url: Option<&'a str>,
    pub state_path: Option<&'a Path>,
}

pub(crate) async fn run_insert_markdown_unified_to<S: AccountStore>(
    target: MarkdownTarget<'_, S>,
    command: InsertMarkdownCommand,
    out: &mut impl Write,
    err: &mut impl Write,
) -> Result<()> {
    let document_map = get_tab_document_map_unified(
        &CommandContext::new(
            target.config,
            target.store,
            target.account_override,
            target.state_path,
        ),
        command.document_id.clone(),
        command.tab_id.as_deref(),
        target.documents_url,
    )
    .await?;
    let change = prepare_insert_markdown_change(&document_map, &command)?;
    write_markdown_warnings(err, &command.markdown.warnings)?;
    apply_or_preview_docs_change_unified(
        &CommandContext::new(
            target.config,
            target.store,
            target.account_override,
            target.state_path,
        ),
        command.document_id,
        change,
        command.dry_run,
        command.json,
        out,
        target.documents_url,
    )
    .await
}

pub(crate) async fn run_replace_markdown_unified_to<S: AccountStore>(
    target: MarkdownTarget<'_, S>,
    command: ReplaceMarkdownCommand,
    out: &mut impl Write,
    err: &mut impl Write,
) -> Result<()> {
    let document_map = get_tab_document_map_unified(
        &CommandContext::new(
            target.config,
            target.store,
            target.account_override,
            target.state_path,
        ),
        command.document_id.clone(),
        command.tab_id.as_deref(),
        target.documents_url,
    )
    .await?;
    let change = prepare_replace_markdown_change(&document_map, &command)?;
    write_markdown_warnings(err, &command.markdown.warnings)?;
    apply_or_preview_docs_change_unified(
        &CommandContext::new(
            target.config,
            target.store,
            target.account_override,
            target.state_path,
        ),
        command.document_id,
        change,
        command.dry_run,
        command.json,
        out,
        target.documents_url,
    )
    .await
}

pub(crate) struct CreateMarkdownCommand {
    pub title: String,
    pub folder: Option<String>,
    pub markdown: MarkdownSource,
}

pub(crate) async fn run_create_markdown_unified_to<S: AccountStore>(
    target: MarkdownTarget<'_, S>,
    command: CreateMarkdownCommand,
    out: &mut impl Write,
    err: &mut impl Write,
) -> Result<()> {
    let document_id = create_blank_document(&target, &command).await?;
    write_markdown_warnings(err, &command.markdown.warnings)?;
    fill_new_document(&target, &document_id, &command.markdown)
        .await
        .with_context(|| {
            format!(
                "created Document {document_id} but failed to write the Markdown into it; move it to the trash with `goog drive trash {document_id}`"
            )
        })?;
    writeln!(
        out,
        "{document_id}\thttps://docs.google.com/document/d/{document_id}/edit"
    )
    .context("failed to write output")
}

async fn create_blank_document<S: AccountStore>(
    target: &MarkdownTarget<'_, S>,
    command: &CreateMarkdownCommand,
) -> Result<String> {
    if let Some(folder) = &command.folder {
        let options = CreateFileOptions::new(
            CreatedFileKind::Document,
            command.title.clone(),
            folder.clone(),
        );
        let file = crate::commands::drive::create_file_with_drive_unified_access(
            &CommandContext::new(
                target.config,
                target.store,
                target.account_override,
                target.state_path,
            ),
            &resource_key("drive", folder),
            &options,
        )
        .await
        .context("failed to create Google Docs Document")?;
        return Ok(file.id);
    }
    let client =
        AuthClient::from_config(target.config.clone(), target.store, target.account_override)?;
    let mut options = CreateDocumentOptions::new(command.title.clone());
    if let Some(documents_url) = target.documents_url {
        options = options.with_documents_url(documents_url);
    }
    let document = create_document(&client, &options)
        .await
        .context("failed to create Google Docs Document")?;
    document
        .get("documentId")
        .and_then(Value::as_str)
        .map(str::to_string)
        .context("Google Docs create response did not include a documentId")
}

async fn fill_new_document<S: AccountStore>(
    target: &MarkdownTarget<'_, S>,
    document_id: &str,
    markdown: &MarkdownSource,
) -> Result<()> {
    let tab_ids = if markdown.has_tab_markers() {
        create_tabs(target, document_id, &markdown.tab_paths()).await?
    } else {
        Vec::new()
    };
    let mut write = MarkdownWrite::default();
    for position in 0..markdown.tab_count() {
        let mut tab_write = markdown.write_requests(
            position,
            WriteTarget {
                index: NEW_DOCUMENT_BODY_START,
                trailing_newline: false,
                clear_bullets: false,
            },
        );
        if let Some(tab_id) = tab_ids.get(position) {
            tab_write.scope_to_tab(tab_id);
        }
        write.append(tab_write);
    }
    if write.requests.is_empty() {
        return Ok(());
    }
    let change =
        PreparedDocsChange::Markdown(MarkdownDocsChange::for_new_document(write, markdown));
    apply_docs_change_requests_unified(
        &CommandContext::new(
            target.config,
            target.store,
            target.account_override,
            target.state_path,
        ),
        document_id.to_string(),
        change,
        target.documents_url,
    )
    .await?;
    Ok(())
}

async fn create_tabs<S: AccountStore>(
    target: &MarkdownTarget<'_, S>,
    document_id: &str,
    paths: &[Vec<String>],
) -> Result<Vec<String>> {
    let (document, _) = get_document_unified_with_account(
        &CommandContext::new(
            target.config,
            target.store,
            target.account_override,
            target.state_path,
        ),
        document_id.to_string(),
        target.documents_url,
    )
    .await?;
    let first_tab = first_tab_id(&document).context("the new Document has no tab")?;
    let mut tab_ids: Vec<Option<String>> = vec![None; paths.len()];
    tab_ids[0] = Some(first_tab.clone());
    let deepest = paths.iter().map(Vec::len).max().unwrap_or_default();
    for depth in 1..=deepest {
        let mut requests = Vec::new();
        let mut created = Vec::new();
        if depth == 1 {
            requests.push(json!({
                "updateDocumentTabProperties": {
                    "tabProperties": { "tabId": first_tab, "title": paths[0][0] },
                    "fields": "title"
                }
            }));
        }
        for (position, path) in paths.iter().enumerate().skip(1) {
            if path.len() != depth {
                continue;
            }
            let mut properties = json!({ "title": path[depth - 1] });
            if depth > 1 {
                let parent = parent_tab_id(paths, &tab_ids, position)
                    .with_context(|| format!("no parent tab was created for {path:?}"))?;
                properties["parentTabId"] = json!(parent);
            }
            requests.push(json!({ "addDocumentTab": { "tabProperties": properties } }));
            created.push((position, requests.len() - 1));
        }
        if requests.is_empty() {
            continue;
        }
        let options = batch_update_document_options(
            document_id.to_string(),
            json!({ "requests": requests }),
            target.documents_url,
        );
        let response = run_with_docs_unified_access(
            &CommandContext::new(
                target.config,
                target.store,
                target.account_override,
                target.state_path,
            ),
            &resource_key("docs", document_id),
            DocsAccessAttempt::BatchUpdate(&options),
        )
        .await
        .context("failed to create the Document's tabs")?;
        for (position, reply_index) in created {
            let tab_id = response["replies"][reply_index]["addDocumentTab"]["tabProperties"]
                ["tabId"]
                .as_str()
                .context("Google Docs did not return the ID of a created tab")?;
            tab_ids[position] = Some(tab_id.to_string());
        }
    }
    tab_ids
        .into_iter()
        .map(|tab_id| tab_id.context("a tab from the Markdown was not created"))
        .collect()
}

fn parent_tab_id<'a>(
    paths: &[Vec<String>],
    tab_ids: &'a [Option<String>],
    position: usize,
) -> Option<&'a str> {
    let parent = &paths[position][..paths[position].len() - 1];
    (0..position)
        .rev()
        .find(|candidate| paths[*candidate].as_slice() == parent)
        .and_then(|candidate| tab_ids[candidate].as_deref())
}
