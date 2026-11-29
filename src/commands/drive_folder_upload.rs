use std::io::Write;
use std::path::Path;

use anyhow::{Context, Result};
use indicatif::{HumanBytes, ProgressBar, ProgressStyle};
use serde::Serialize;

use super::drive::is_target_access_failure;
use crate::auth::account::AccountStore;
use crate::auth::client::AuthClient;
use crate::auth::config::Config;
use crate::auth::state::resource_key;
use crate::auth::unified_access::{AccessFuture, UnifiedAccess};
use crate::drive::{
    get_file_metadata, upload_folder, DriveError, FileMetadataOptions, FolderUploadEvent,
    FolderUploadItem, FolderUploadOptions, FolderUploadStatus, LocalFolder, DRIVE_FOLDER_MIME_TYPE,
};

const MY_DRIVE_ROOT: &str = "root";
const TABLE_HEADER: &str = "STATUS\tTYPE\tPATH\tDETAIL";

pub(super) struct FolderUploadRequest {
    pub(super) folder: LocalFolder,
    pub(super) destination: Option<String>,
    pub(super) dry_run: bool,
    pub(super) json: bool,
    pub(super) quiet: bool,
}

#[derive(Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
struct FolderUploadSummary {
    created: usize,
    would_create: usize,
    skipped: usize,
    failed: usize,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct FolderUploadOutput<'a> {
    destination: &'a str,
    dry_run: bool,
    #[serde(flatten)]
    summary: &'a FolderUploadSummary,
    items: &'a [FolderUploadItem],
}

#[allow(clippy::too_many_arguments)]
pub(super) async fn run_folder_upload_to<S: AccountStore>(
    config: &Config,
    store: &S,
    account_override: Option<&str>,
    request: FolderUploadRequest,
    out: &mut impl Write,
    err: &mut impl Write,
    files_url: Option<&str>,
    upload_url: Option<&str>,
    state_path: Option<&Path>,
) -> Result<()> {
    let (account, destination) = match request.destination {
        Some(folder_id) => {
            let account = resolve_destination_account(
                config,
                store,
                account_override,
                &folder_id,
                files_url,
                state_path,
            )
            .await?;
            (Some(account), folder_id)
        }
        None => (
            account_override.map(str::to_string),
            MY_DRIVE_ROOT.to_string(),
        ),
    };
    let client = AuthClient::from_config(config.clone(), store, account.as_deref())?;

    let mut options =
        FolderUploadOptions::new(request.folder, destination.clone()).with_dry_run(request.dry_run);
    if let Some(files_url) = files_url {
        options = options.with_files_url(files_url);
    }
    if let Some(upload_url) = upload_url {
        options = options.with_upload_url(upload_url);
    }

    let progress = (!request.quiet && !request.dry_run).then(|| new_progress(&options.folder));
    let total_bytes = HumanBytes(options.folder.total_bytes());
    let mut finished_bytes = 0_u64;
    let items = upload_folder(&client, &options, |event| {
        let Some(progress) = &progress else {
            return;
        };
        let sent_bytes = match event {
            FolderUploadEvent::FileBytes(bytes) => finished_bytes + bytes,
            FolderUploadEvent::Item(FolderUploadItem {
                size: Some(size), ..
            }) => {
                finished_bytes += size;
                progress.inc(1);
                finished_bytes
            }
            FolderUploadEvent::Item(_) => return,
        };
        progress.set_message(format!("{}/{total_bytes}", HumanBytes(sent_bytes)));
    })
    .await
    .context("failed to read the destination Google Drive folder")?;
    if let Some(progress) = progress {
        progress.finish_and_clear();
    }

    let summary = summarize(&items);
    if request.json {
        let output = FolderUploadOutput {
            destination: &destination,
            dry_run: request.dry_run,
            summary: &summary,
            items: &items,
        };
        serde_json::to_writer(&mut *out, &output)
            .context("failed to serialize the folder upload result")?;
        writeln!(out).context("failed to write output")?;
    } else {
        write_table(out, &items)?;
    }
    if !request.quiet {
        writeln!(err, "{}", summary_line(&summary, request.dry_run))
            .context("failed to write summary")?;
    }

    anyhow::ensure!(
        summary.failed == 0,
        "{} of {} items failed",
        summary.failed,
        items.len()
    );
    Ok(())
}

async fn resolve_destination_account<S: AccountStore>(
    config: &Config,
    store: &S,
    account_override: Option<&str>,
    folder_id: &str,
    files_url: Option<&str>,
    state_path: Option<&Path>,
) -> Result<String> {
    let mut options = FileMetadataOptions::new(folder_id);
    if let Some(files_url) = files_url {
        options = options.with_files_url(files_url);
    }
    let (account, metadata) = UnifiedAccess::run(
        config,
        account_override,
        &resource_key("drive", folder_id),
        state_path,
        |account| -> AccessFuture<'_, _, DriveError> {
            let options = &options;
            Box::pin(async move {
                let client = AuthClient::from_config(config.clone(), store, Some(&account))?;
                let metadata = get_file_metadata(&client, options).await?;
                Ok((account, metadata))
            })
        },
        is_target_access_failure,
    )
    .await
    .context("failed to read the destination Google Drive folder")?;
    anyhow::ensure!(
        metadata.mime_type == DRIVE_FOLDER_MIME_TYPE,
        "Google Drive item {folder_id} is not a folder ({})",
        metadata.mime_type
    );
    Ok(account)
}

fn new_progress(folder: &LocalFolder) -> ProgressBar {
    let progress = ProgressBar::new(folder.file_count() as u64);
    progress.set_style(
        ProgressStyle::with_template("{bar:40.cyan/blue} {pos}/{len} files ({msg})")
            .expect("folder upload progress template is valid"),
    );
    progress.set_message(format!("0 B/{}", HumanBytes(folder.total_bytes())));
    progress
}

fn summarize(items: &[FolderUploadItem]) -> FolderUploadSummary {
    let mut summary = FolderUploadSummary::default();
    for item in items {
        match item.status {
            FolderUploadStatus::Created => summary.created += 1,
            FolderUploadStatus::WouldCreate => summary.would_create += 1,
            FolderUploadStatus::Skipped => summary.skipped += 1,
            FolderUploadStatus::Failed => summary.failed += 1,
        }
    }
    summary
}

fn summary_line(summary: &FolderUploadSummary, dry_run: bool) -> String {
    let (verb, count) = if dry_run {
        ("Would create", summary.would_create)
    } else {
        ("Created", summary.created)
    };
    format!(
        "{verb} {count}, skipped {}, failed {}",
        summary.skipped, summary.failed
    )
}

fn write_table(out: &mut impl Write, items: &[FolderUploadItem]) -> Result<()> {
    writeln!(out, "{TABLE_HEADER}").context("failed to write output")?;
    for item in items {
        let detail = item
            .error
            .as_deref()
            .or(item.id.as_deref())
            .unwrap_or_default();
        writeln!(
            out,
            "{}\t{}\t{}\t{detail}",
            item.status.label(),
            item.kind.label(),
            item.path
        )
        .context("failed to write output")?;
    }
    Ok(())
}
