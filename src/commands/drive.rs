use std::cell::{Cell, RefCell};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use anyhow::{Context, Result};
use indicatif::{ProgressBar, ProgressStyle};
use serde::Serialize;

use super::drive_folder_upload::{run_folder_upload_to, FolderUploadRequest};
use crate::auth::account::AccountStore;
use crate::auth::client::AuthClient;
use crate::auth::config::Config;
use crate::auth::state::resource_key;
use crate::auth::unified_access::{AccessFuture, UnifiedAccess};
use crate::cli::{DriveCommand, DriveListType, DriveOfficeConversionTarget};
use crate::drive::{
    convert_office_file, create_comment, create_comment_reply, create_file, delete_comment,
    download, list_comments, list_files, list_revisions, move_file, resolve_comment,
    scan_local_folder, trash_file, update_comment, update_file_content, upload,
    CreateCommentOptions, CreateCommentReplyOptions, CreateFileOptions, CreatedFile,
    CreatedFileKind, DeleteCommentOptions, DownloadFileOptions, DownloadedFile, DriveComment,
    DriveCommentReply, DriveError, DriveFile, DriveFileOperationOptions, DriveRevision,
    ListCommentsOptions, ListFilesOptions, MoveFileOptions, MovedFile, OfficeConversionOptions,
    OfficeConversionResult, OfficeConversionTarget, ResolveCommentOptions, UpdateCommentOptions,
    UpdateFileContentOptions, UpdatedFile, UploadFileOptions, UploadedFile, DRIVE_FOLDER_MIME_TYPE,
};

const DEFAULT_LIST_LIMIT: u32 = 50;
const ALL_PAGE_SIZE: u32 = 1000;
const TABLE_HEADER: &str = "NAME\tFILE ID\tPARENT FOLDER IDS\tMIME TYPE\tMODIFIED";
const FOLDER_TABLE_HEADER: &str = "NAME\tFOLDER ID\tPARENT FOLDER IDS\tMODIFIED";
const BROWSE_TABLE_HEADER: &str = "TYPE\tNAME\tID\tMIME TYPE\tMODIFIED";
const DOCS_TABLE_HEADER: &str = "NAME\tDOCUMENT ID\tPARENT FOLDER IDS\tMODIFIED";
const SHEETS_TABLE_HEADER: &str = "NAME\tSPREADSHEET ID\tPARENT FOLDER IDS\tMODIFIED";
const SLIDES_TABLE_HEADER: &str = "NAME\tPRESENTATION ID\tPARENT FOLDER IDS\tMODIFIED";
const REVISIONS_TABLE_HEADER: &str = "REVISION ID\tMODIFIED\tSIZE\tMD5\tKEEP FOREVER\tFILE NAME";

type DriveResult<T> = std::result::Result<T, DriveError>;

/// Which Drive items a list command asks for: the folder to look in, an
/// optional name search, and whether trashed items are included.
#[derive(Debug, Clone, Default)]
pub(super) struct ListQuery {
    pub(super) parent: Option<String>,
    pub(super) name: Option<String>,
    pub(super) show_all: bool,
}

pub(super) fn compose_comment_content(text: &str, mentions: &[String]) -> String {
    let mention_parts = mentions.iter().filter_map(|email| {
        let email = email.trim().trim_start_matches('@');
        (!email.is_empty()).then(|| format!("@{email}"))
    });
    let text = text.trim();

    mention_parts
        .chain((!text.is_empty()).then_some(text.to_string()))
        .collect::<Vec<_>>()
        .join(" ")
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum DriveListKind {
    Files,
    Folders,
    Browse,
    Docs,
    Sheets,
    Slides,
}

impl DriveListKind {
    fn item_name(self) -> &'static str {
        match self {
            Self::Files => "files",
            Self::Folders => "folders",
            Self::Browse => "items",
            Self::Docs => "documents",
            Self::Sheets => "spreadsheets",
            Self::Slides => "presentations",
        }
    }
}

pub fn run<S: AccountStore>(
    cmd: DriveCommand,
    config: &Config,
    store: &S,
    account_override: Option<&str>,
    output_json_by_default: bool,
    quiet: bool,
) -> Result<()> {
    match cmd {
        DriveCommand::Ls {
            limit,
            all,
            type_,
            folder,
            name,
            show_all,
            json,
        } => {
            let json = should_emit_json(json, output_json_by_default);
            let runtime =
                tokio::runtime::Runtime::new().context("failed to start async runtime")?;
            runtime.block_on(run_ls_command_to(
                config,
                store,
                account_override,
                type_.into(),
                limit,
                all,
                ListQuery {
                    parent: folder,
                    name,
                    show_all,
                },
                json,
                quiet,
                &mut std::io::stdout(),
                &mut std::io::stderr(),
                None,
            ))
        }
        DriveCommand::Info { file_id, json } => {
            let runtime =
                tokio::runtime::Runtime::new().context("failed to start async runtime")?;
            runtime.block_on(super::drive_location::run_info_unified_to(
                config,
                store,
                account_override,
                file_id,
                should_emit_json(json, output_json_by_default),
                &mut std::io::stdout(),
                None,
                None,
            ))
        }
        DriveCommand::Drives { json } => {
            let runtime =
                tokio::runtime::Runtime::new().context("failed to start async runtime")?;
            let client = AuthClient::from_config(config.clone(), store, account_override)?;
            runtime.block_on(super::drive_location::run_drives_to(
                &client,
                should_emit_json(json, output_json_by_default),
                &mut std::io::stdout(),
                None,
            ))
        }
        DriveCommand::Download { file_id, output } => {
            let runtime =
                tokio::runtime::Runtime::new().context("failed to start async runtime")?;
            runtime.block_on(run_download_unified_to(
                config,
                store,
                account_override,
                file_id,
                output.map(PathBuf::from),
                quiet,
                None,
                None,
            ))
        }
        DriveCommand::Upload {
            path,
            folder,
            dry_run,
            json,
        } => {
            let runtime =
                tokio::runtime::Runtime::new().context("failed to start async runtime")?;
            let path = PathBuf::from(path);
            if path.is_dir() {
                let request = FolderUploadRequest {
                    folder: scan_local_folder(&path).with_context(|| {
                        format!("failed to read local folder: {}", path.display())
                    })?,
                    destination: folder,
                    dry_run,
                    json: should_emit_json(json, output_json_by_default),
                    quiet,
                };
                return runtime.block_on(run_folder_upload_to(
                    config,
                    store,
                    account_override,
                    request,
                    &mut std::io::stdout(),
                    &mut std::io::stderr(),
                    None,
                    None,
                    None,
                ));
            }
            anyhow::ensure!(
                !dry_run && !json,
                "--dry-run and --json apply only when uploading a folder"
            );
            if folder.is_some() {
                runtime.block_on(run_upload_unified_to(
                    config,
                    store,
                    account_override,
                    path,
                    folder,
                    quiet,
                    &mut std::io::stdout(),
                    None,
                    None,
                ))
            } else {
                let client = AuthClient::from_config(config.clone(), store, account_override)?;
                runtime.block_on(run_upload_to(
                    &client,
                    path,
                    None,
                    quiet,
                    &mut std::io::stdout(),
                    None,
                ))
            }
        }
        DriveCommand::Update {
            file_id,
            path,
            name,
            mime_type,
            expect_modified_time,
            expect_md5,
            json,
        } => {
            let runtime =
                tokio::runtime::Runtime::new().context("failed to start async runtime")?;
            let mut options = UpdateFileContentOptions::new(file_id, path);
            if let Some(name) = name {
                options = options.with_name(name);
            }
            if let Some(mime_type) = mime_type {
                options = options.with_mime_type(mime_type);
            }
            if let Some(modified_time) = expect_modified_time {
                options = options.with_expected_modified_time(modified_time);
            }
            if let Some(md5_checksum) = expect_md5 {
                options = options.with_expected_md5_checksum(md5_checksum);
            }
            runtime.block_on(run_update_unified_to(
                config,
                store,
                account_override,
                options,
                should_emit_json(json, output_json_by_default),
                quiet,
                &mut std::io::stdout(),
                None,
            ))
        }
        DriveCommand::Revisions { file_id, json } => {
            let runtime =
                tokio::runtime::Runtime::new().context("failed to start async runtime")?;
            runtime.block_on(run_revisions_unified_to(
                config,
                store,
                account_override,
                file_id,
                should_emit_json(json, output_json_by_default),
                &mut std::io::stdout(),
                None,
                None,
            ))
        }
        DriveCommand::Move { file_id, to } => {
            let runtime =
                tokio::runtime::Runtime::new().context("failed to start async runtime")?;
            runtime.block_on(run_move_unified_to(
                config,
                store,
                account_override,
                file_id,
                to,
                &mut std::io::stdout(),
                None,
                None,
            ))
        }
        DriveCommand::Convert {
            file_id,
            to,
            folder,
        } => {
            let runtime =
                tokio::runtime::Runtime::new().context("failed to start async runtime")?;
            let mut options = OfficeConversionOptions::new(file_id, to.into());
            if let Some(folder) = folder {
                options = options.with_folder(folder);
            }
            runtime.block_on(run_convert_unified_to(
                config,
                store,
                account_override,
                options,
                &mut std::io::stdout(),
                None,
            ))
        }
        DriveCommand::Mkdir { name, folder } => {
            let runtime =
                tokio::runtime::Runtime::new().context("failed to start async runtime")?;
            let options = CreateFileOptions::new(CreatedFileKind::Folder, name, folder);
            runtime.block_on(run_create_file_unified_to(
                config,
                store,
                account_override,
                options,
                &mut std::io::stdout(),
                None,
            ))
        }
        DriveCommand::CommentCreate {
            file_id,
            text,
            mentions,
        } => {
            let runtime =
                tokio::runtime::Runtime::new().context("failed to start async runtime")?;
            let content = compose_comment_content(&text, &mentions);
            anyhow::ensure!(!content.is_empty(), "comment content cannot be empty");
            let options = CreateCommentOptions::new(file_id, content);
            runtime.block_on(run_comment_create_unified_to(
                config,
                store,
                account_override,
                options,
                &mut std::io::stdout(),
                None,
            ))
        }
        DriveCommand::CommentEdit {
            file_id,
            comment_id,
            text,
            mentions,
        } => {
            let runtime =
                tokio::runtime::Runtime::new().context("failed to start async runtime")?;
            let content = compose_comment_content(&text, &mentions);
            anyhow::ensure!(!content.is_empty(), "comment content cannot be empty");
            let options = UpdateCommentOptions::new(file_id, comment_id, content);
            runtime.block_on(run_comment_edit_unified_to(
                config,
                store,
                account_override,
                options,
                &mut std::io::stdout(),
                None,
            ))
        }
        DriveCommand::CommentDelete {
            file_id,
            comment_id,
        } => {
            let runtime =
                tokio::runtime::Runtime::new().context("failed to start async runtime")?;
            let options = DeleteCommentOptions::new(file_id, comment_id);
            runtime.block_on(run_comment_delete_unified_to(
                config,
                store,
                account_override,
                options,
                &mut std::io::stdout(),
                None,
            ))
        }
        DriveCommand::CommentResolve {
            file_id,
            comment_id,
            text,
            mentions,
        } => {
            let runtime =
                tokio::runtime::Runtime::new().context("failed to start async runtime")?;
            let content = compose_comment_content(text.as_deref().unwrap_or_default(), &mentions);
            let mut options = ResolveCommentOptions::new(file_id, comment_id);
            if !content.is_empty() {
                options = options.with_content(content);
            }
            runtime.block_on(run_comment_resolve_unified_to(
                config,
                store,
                account_override,
                options,
                &mut std::io::stdout(),
                None,
            ))
        }
        DriveCommand::Comments { file_id, open } => {
            let runtime =
                tokio::runtime::Runtime::new().context("failed to start async runtime")?;
            let mut options = ListCommentsOptions::new(file_id);
            if open {
                options = options.with_open_only();
            }
            runtime.block_on(run_comments_unified_to(
                config,
                store,
                account_override,
                options,
                &mut std::io::stdout(),
                None,
            ))
        }
        DriveCommand::CommentReply {
            file_id,
            comment_id,
            text,
            mentions,
        } => {
            let runtime =
                tokio::runtime::Runtime::new().context("failed to start async runtime")?;
            let content = compose_comment_content(&text, &mentions);
            anyhow::ensure!(!content.is_empty(), "reply content cannot be empty");
            let options = CreateCommentReplyOptions::new(file_id, comment_id, content);
            runtime.block_on(run_comment_reply_unified_to(
                config,
                store,
                account_override,
                options,
                &mut std::io::stdout(),
                None,
            ))
        }
        DriveCommand::Trash { file_id } => {
            let runtime =
                tokio::runtime::Runtime::new().context("failed to start async runtime")?;
            runtime.block_on(run_trash_unified_to(
                config,
                store,
                account_override,
                file_id,
                &mut std::io::stdout(),
                None,
                None,
            ))
        }
    }
}

impl From<DriveOfficeConversionTarget> for OfficeConversionTarget {
    fn from(value: DriveOfficeConversionTarget) -> Self {
        match value {
            DriveOfficeConversionTarget::GoogleDoc => Self::Document,
            DriveOfficeConversionTarget::GoogleSheet => Self::Spreadsheet,
        }
    }
}

impl From<DriveListType> for DriveListKind {
    fn from(value: DriveListType) -> Self {
        match value {
            DriveListType::Items => Self::Browse,
            DriveListType::Files => Self::Files,
            DriveListType::Folders => Self::Folders,
        }
    }
}

pub(super) async fn run_docs_list_command_to<S: AccountStore>(
    config: &Config,
    store: &S,
    account_override: Option<&str>,
    limit: Option<u32>,
    all: bool,
    folder: Option<String>,
    json: bool,
    quiet: bool,
    out: &mut impl Write,
    err: &mut impl Write,
    files_url: Option<&str>,
) -> Result<()> {
    run_resource_list_command_to(
        config,
        store,
        account_override,
        DriveListKind::Docs,
        limit,
        all,
        folder,
        json,
        quiet,
        out,
        err,
        files_url,
    )
    .await
}

pub(super) async fn run_sheets_list_command_to<S: AccountStore>(
    config: &Config,
    store: &S,
    account_override: Option<&str>,
    limit: Option<u32>,
    all: bool,
    folder: Option<String>,
    json: bool,
    quiet: bool,
    out: &mut impl Write,
    err: &mut impl Write,
    files_url: Option<&str>,
) -> Result<()> {
    run_resource_list_command_to(
        config,
        store,
        account_override,
        DriveListKind::Sheets,
        limit,
        all,
        folder,
        json,
        quiet,
        out,
        err,
        files_url,
    )
    .await
}

pub(super) async fn run_slides_list_command_to<S: AccountStore>(
    config: &Config,
    store: &S,
    account_override: Option<&str>,
    limit: Option<u32>,
    all: bool,
    folder: Option<String>,
    json: bool,
    quiet: bool,
    out: &mut impl Write,
    err: &mut impl Write,
    files_url: Option<&str>,
) -> Result<()> {
    run_resource_list_command_to(
        config,
        store,
        account_override,
        DriveListKind::Slides,
        limit,
        all,
        folder,
        json,
        quiet,
        out,
        err,
        files_url,
    )
    .await
}

#[allow(clippy::too_many_arguments)]
async fn run_resource_list_command_to<S: AccountStore>(
    config: &Config,
    store: &S,
    account_override: Option<&str>,
    kind: DriveListKind,
    limit: Option<u32>,
    all: bool,
    folder: Option<String>,
    json: bool,
    quiet: bool,
    out: &mut impl Write,
    err: &mut impl Write,
    files_url: Option<&str>,
) -> Result<()> {
    let query = ListQuery {
        parent: folder,
        name: None,
        show_all: true,
    };
    run_list_unified_to(
        config,
        store,
        account_override,
        kind,
        limit,
        all,
        query,
        json,
        quiet,
        out,
        err,
        files_url,
        None,
    )
    .await
}

pub(super) async fn run_ls_command_to<S: AccountStore>(
    config: &Config,
    store: &S,
    account_override: Option<&str>,
    kind: DriveListKind,
    limit: Option<u32>,
    all: bool,
    mut query: ListQuery,
    json: bool,
    quiet: bool,
    out: &mut impl Write,
    err: &mut impl Write,
    files_url: Option<&str>,
) -> Result<()> {
    if query.parent.is_none() && query.name.is_none() {
        query.parent = Some("root".into());
        let client = AuthClient::from_config(config.clone(), store, account_override)?;
        return run_list_items_to(
            &client, kind, limit, all, &query, json, quiet, out, err, files_url,
        )
        .await;
    }
    run_list_unified_to(
        config,
        store,
        account_override,
        kind,
        limit,
        all,
        query,
        json,
        quiet,
        out,
        err,
        files_url,
        None,
    )
    .await
}

pub(super) async fn run_upload_to<S: AccountStore>(
    client: &AuthClient<'_, S>,
    path: PathBuf,
    folder: Option<String>,
    quiet: bool,
    out: &mut impl Write,
    upload_url: Option<&str>,
) -> Result<()> {
    let file_size = tokio::fs::metadata(&path)
        .await
        .with_context(|| format!("failed to read upload file metadata: {}", path.display()))?
        .len();
    let options = upload_options(path, folder, upload_url);
    let progress = (!quiet).then(|| new_upload_progress(file_size));
    let uploaded = upload(client, &options, |bytes| {
        if let Some(progress) = &progress {
            progress.set_position(bytes);
        }
    })
    .await
    .context("failed to upload Google Drive file")?;

    if let Some(progress) = progress {
        progress.finish_and_clear();
    }

    writeln!(out, "{}\t{}", uploaded.id, uploaded.web_view_link)
        .context("failed to write output")?;
    Ok(())
}

pub(super) async fn run_comments_unified_to<S: AccountStore>(
    config: &Config,
    store: &S,
    account_override: Option<&str>,
    options: ListCommentsOptions,
    out: &mut impl Write,
    state_path: Option<&Path>,
) -> Result<()> {
    let target_resource_key = resource_key("drive", &options.file_id);
    let comments = list_comments_with_drive_unified_access(
        config,
        store,
        account_override,
        &target_resource_key,
        &options,
        state_path,
    )
    .await
    .context("failed to list Google Drive comments")?;

    serde_json::to_writer(&mut *out, &serde_json::json!({"comments": comments}))
        .context("failed to serialize Google Drive comments")?;
    writeln!(out).context("failed to write output")?;
    Ok(())
}

pub(super) async fn run_comment_create_unified_to<S: AccountStore>(
    config: &Config,
    store: &S,
    account_override: Option<&str>,
    options: CreateCommentOptions,
    out: &mut impl Write,
    state_path: Option<&Path>,
) -> Result<()> {
    let target_resource_key = resource_key("drive", &options.file_id);
    let comment = create_comment_with_drive_unified_access(
        config,
        store,
        account_override,
        &target_resource_key,
        &options,
        state_path,
    )
    .await
    .context("failed to create Google Drive comment")?;

    serde_json::to_writer(&mut *out, &comment)
        .context("failed to serialize Google Drive comment")?;
    writeln!(out).context("failed to write output")?;
    Ok(())
}

pub(super) async fn run_comment_edit_unified_to<S: AccountStore>(
    config: &Config,
    store: &S,
    account_override: Option<&str>,
    options: UpdateCommentOptions,
    out: &mut impl Write,
    state_path: Option<&Path>,
) -> Result<()> {
    let target_resource_key = resource_key("drive", &options.file_id);
    let comment = update_comment_with_drive_unified_access(
        config,
        store,
        account_override,
        &target_resource_key,
        &options,
        state_path,
    )
    .await
    .context("failed to edit Google Drive comment")?;

    serde_json::to_writer(&mut *out, &comment)
        .context("failed to serialize Google Drive comment")?;
    writeln!(out).context("failed to write output")?;
    Ok(())
}

pub(super) async fn run_comment_delete_unified_to<S: AccountStore>(
    config: &Config,
    store: &S,
    account_override: Option<&str>,
    options: DeleteCommentOptions,
    out: &mut impl Write,
    state_path: Option<&Path>,
) -> Result<()> {
    let target_resource_key = resource_key("drive", &options.file_id);
    delete_comment_with_drive_unified_access(
        config,
        store,
        account_override,
        &target_resource_key,
        &options,
        state_path,
    )
    .await
    .context("failed to delete Google Drive comment")?;

    serde_json::to_writer(
        &mut *out,
        &serde_json::json!({"commentId": options.comment_id, "deleted": true}),
    )
    .context("failed to serialize Google Drive comment deletion")?;
    writeln!(out).context("failed to write output")?;
    Ok(())
}

pub(super) async fn run_comment_resolve_unified_to<S: AccountStore>(
    config: &Config,
    store: &S,
    account_override: Option<&str>,
    options: ResolveCommentOptions,
    out: &mut impl Write,
    state_path: Option<&Path>,
) -> Result<()> {
    let target_resource_key = resource_key("drive", &options.file_id);
    let reply = resolve_comment_with_drive_unified_access(
        config,
        store,
        account_override,
        &target_resource_key,
        &options,
        state_path,
    )
    .await
    .context("failed to resolve Google Drive comment")?;

    serde_json::to_writer(&mut *out, &reply)
        .context("failed to serialize Google Drive resolution reply")?;
    writeln!(out).context("failed to write output")?;
    Ok(())
}

pub(super) async fn run_comment_reply_unified_to<S: AccountStore>(
    config: &Config,
    store: &S,
    account_override: Option<&str>,
    options: CreateCommentReplyOptions,
    out: &mut impl Write,
    state_path: Option<&Path>,
) -> Result<()> {
    let target_resource_key = resource_key("drive", &options.file_id);
    let reply = create_comment_reply_with_drive_unified_access(
        config,
        store,
        account_override,
        &target_resource_key,
        &options,
        state_path,
    )
    .await
    .context("failed to reply to Google Drive comment")?;

    serde_json::to_writer(&mut *out, &reply)
        .context("failed to serialize Google Drive comment reply")?;
    writeln!(out).context("failed to write output")?;
    Ok(())
}

/// Creates a folder, Document, Spreadsheet or presentation inside a Drive
/// folder, using the account that can reach that folder, and prints its ID and
/// link.
pub(super) async fn run_create_file_unified_to<S: AccountStore>(
    config: &Config,
    store: &S,
    account_override: Option<&str>,
    options: CreateFileOptions,
    out: &mut impl Write,
    state_path: Option<&Path>,
) -> Result<()> {
    let target_resource_key = resource_key("drive", &options.parent_folder);
    let file = create_file_with_drive_unified_access(
        config,
        store,
        account_override,
        &target_resource_key,
        &options,
        state_path,
    )
    .await
    .with_context(|| format!("failed to create {}", options.kind.label()))?;

    writeln!(out, "{}\t{}", file.id, options.kind.link(&file)).context("failed to write output")?;
    Ok(())
}

pub(super) async fn run_convert_unified_to<S: AccountStore>(
    config: &Config,
    store: &S,
    account_override: Option<&str>,
    options: OfficeConversionOptions,
    out: &mut impl Write,
    state_path: Option<&Path>,
) -> Result<()> {
    let target_resource_key = resource_key("drive", &options.file_id);
    let converted = convert_office_file_with_drive_unified_access(
        config,
        store,
        account_override,
        &target_resource_key,
        &options,
        state_path,
    )
    .await
    .context("failed to convert Google Drive file")?;

    writeln!(out, "{}\t{}", converted.id, converted.web_view_link)
        .context("failed to write output")?;
    Ok(())
}

#[cfg(test)]
pub(super) async fn run_move_to<S: AccountStore>(
    client: &AuthClient<'_, S>,
    file_id: String,
    destination_folder_id: String,
    out: &mut impl Write,
    files_url: Option<&str>,
) -> Result<()> {
    let options = move_options(file_id, destination_folder_id, files_url);
    let moved = move_file(client, &options)
        .await
        .context("failed to move Google Drive file")?;
    write_moved_file(out, &moved)
}

#[allow(clippy::too_many_arguments)]
pub(super) async fn run_move_unified_to<S: AccountStore>(
    config: &Config,
    store: &S,
    account_override: Option<&str>,
    file_id: String,
    destination_folder_id: String,
    out: &mut impl Write,
    files_url: Option<&str>,
    state_path: Option<&Path>,
) -> Result<()> {
    let options = move_options(file_id.clone(), destination_folder_id, files_url);
    let target_resource_key = resource_key("drive", &file_id);
    let moved = move_file_with_drive_unified_access(
        config,
        store,
        account_override,
        &target_resource_key,
        &options,
        state_path,
    )
    .await
    .context("failed to move Google Drive file")?;
    write_moved_file(out, &moved)
}

fn move_options(
    file_id: String,
    destination_folder_id: String,
    files_url: Option<&str>,
) -> MoveFileOptions {
    let mut options = MoveFileOptions::new(file_id, destination_folder_id);
    if let Some(files_url) = files_url {
        options = options.with_files_url(files_url);
    }
    options
}

fn write_moved_file(out: &mut impl Write, moved: &MovedFile) -> Result<()> {
    writeln!(out, "{}\t{}", moved.id, moved.parent_ids.join(",")).context("failed to write output")
}

pub(super) async fn run_trash_unified_to<S: AccountStore>(
    config: &Config,
    store: &S,
    account_override: Option<&str>,
    file_id: String,
    out: &mut impl Write,
    files_url: Option<&str>,
    state_path: Option<&Path>,
) -> Result<()> {
    let mut options = DriveFileOperationOptions::new(file_id.clone());
    if let Some(files_url) = files_url {
        options = options.with_files_url(files_url);
    }
    let target_resource_key = resource_key("drive", &file_id);
    trash_file_with_drive_unified_access(
        config,
        store,
        account_override,
        &target_resource_key,
        &options,
        state_path,
    )
    .await
    .context("failed to move Google Drive file to trash")?;

    writeln!(out, "Trashed\t{file_id}").context("failed to write output")?;
    Ok(())
}

pub(super) async fn run_upload_unified_to<S: AccountStore>(
    config: &Config,
    store: &S,
    account_override: Option<&str>,
    path: PathBuf,
    folder: Option<String>,
    quiet: bool,
    out: &mut impl Write,
    upload_url: Option<&str>,
    state_path: Option<&Path>,
) -> Result<()> {
    let Some(folder_id) = folder.clone() else {
        let client = AuthClient::from_config(config.clone(), store, account_override)?;
        return run_upload_to(&client, path, None, quiet, out, upload_url).await;
    };

    let file_size = tokio::fs::metadata(&path)
        .await
        .with_context(|| format!("failed to read upload file metadata: {}", path.display()))?
        .len();
    let options = upload_options(path, Some(folder_id.clone()), upload_url);
    let resource_key = resource_key("drive", &folder_id);
    let progress = (!quiet).then(|| new_upload_progress(file_size));
    let uploaded = upload_with_drive_unified_access(
        config,
        store,
        account_override,
        &resource_key,
        &options,
        &progress,
        state_path,
    )
    .await
    .context("failed to upload Google Drive file")?;

    if let Some(progress) = progress {
        progress.finish_and_clear();
    }

    writeln!(out, "{}\t{}", uploaded.id, uploaded.web_view_link)
        .context("failed to write output")?;
    Ok(())
}

#[allow(clippy::too_many_arguments)]
pub(super) async fn run_update_unified_to<S: AccountStore>(
    config: &Config,
    store: &S,
    account_override: Option<&str>,
    options: UpdateFileContentOptions,
    json: bool,
    quiet: bool,
    out: &mut impl Write,
    state_path: Option<&Path>,
) -> Result<()> {
    let file_size = tokio::fs::metadata(&options.path)
        .await
        .with_context(|| {
            format!(
                "failed to read update file metadata: {}",
                options.path.display()
            )
        })?
        .len();
    let target_resource_key = resource_key("drive", &options.file_id);
    let progress = (!quiet).then(|| new_upload_progress(file_size));
    let updated = update_file_content_with_drive_unified_access(
        config,
        store,
        account_override,
        &target_resource_key,
        &options,
        &progress,
        state_path,
    )
    .await
    .context("failed to update Google Drive file content")?;

    if let Some(progress) = progress {
        progress.finish_and_clear();
    }

    write_updated_file(out, &updated, json)
}

fn write_updated_file(out: &mut impl Write, updated: &UpdatedFile, json: bool) -> Result<()> {
    if json {
        serde_json::to_writer(&mut *out, updated)
            .context("failed to serialize updated Google Drive file")?;
        return writeln!(out).context("failed to write output");
    }
    writeln!(
        out,
        "{}\t{}\t{}\t{}\t{}",
        updated.id,
        updated.web_view_link,
        updated.modified_time,
        updated.version,
        updated.md5_checksum.as_deref().unwrap_or("-")
    )
    .context("failed to write output")
}

#[allow(clippy::too_many_arguments)]
pub(super) async fn run_revisions_unified_to<S: AccountStore>(
    config: &Config,
    store: &S,
    account_override: Option<&str>,
    file_id: String,
    json: bool,
    out: &mut impl Write,
    files_url: Option<&str>,
    state_path: Option<&Path>,
) -> Result<()> {
    let mut options = DriveFileOperationOptions::new(file_id.clone());
    if let Some(files_url) = files_url {
        options = options.with_files_url(files_url);
    }
    let target_resource_key = resource_key("drive", &file_id);
    let revisions = list_revisions_with_drive_unified_access(
        config,
        store,
        account_override,
        &target_resource_key,
        &options,
        state_path,
    )
    .await
    .context("failed to list Google Drive file revisions")?;

    write_revisions(out, &revisions, json)
}

fn write_revisions(out: &mut impl Write, revisions: &[DriveRevision], json: bool) -> Result<()> {
    if json {
        for revision in revisions {
            serde_json::to_writer(&mut *out, revision)
                .context("failed to serialize Google Drive revision")?;
            writeln!(out).context("failed to write output")?;
        }
        return Ok(());
    }
    writeln!(out, "{REVISIONS_TABLE_HEADER}").context("failed to write output")?;
    for revision in revisions {
        writeln!(
            out,
            "{}\t{}\t{}\t{}\t{}\t{}",
            revision.id,
            revision.modified_time,
            revision.size.as_deref().unwrap_or("-"),
            revision.md5_checksum.as_deref().unwrap_or("-"),
            revision.keep_forever,
            revision.original_filename.as_deref().unwrap_or("-")
        )
        .context("failed to write output")?;
    }
    Ok(())
}

pub(super) fn upload_options(
    path: PathBuf,
    folder: Option<String>,
    upload_url: Option<&str>,
) -> UploadFileOptions {
    let mut options = UploadFileOptions::new(path);
    if let Some(folder) = folder {
        options = options.with_folder(folder);
    }
    if let Some(upload_url) = upload_url {
        options = options.with_upload_url(upload_url);
    }
    options
}

pub(super) async fn run_download_unified_to<S: AccountStore>(
    config: &Config,
    store: &S,
    account_override: Option<&str>,
    file_id: String,
    output: Option<PathBuf>,
    quiet: bool,
    files_url: Option<&str>,
    state_path: Option<&Path>,
) -> Result<()> {
    let options = download_options(file_id.clone(), output, files_url);
    let resource_key = resource_key("drive", &file_id);
    let progress = (!quiet).then(new_download_progress);
    let result = download_with_drive_unified_access(
        config,
        store,
        account_override,
        &resource_key,
        &options,
        &progress,
        state_path,
    )
    .await
    .context("failed to download Google Drive file")?;

    if let Some(progress) = progress {
        progress.finish_and_clear();
    }

    if !quiet {
        eprintln!(
            "Downloaded {} bytes to {}",
            result.bytes,
            result.path.display()
        );
    }

    Ok(())
}

pub(super) fn download_options(
    file_id: String,
    output: Option<PathBuf>,
    files_url: Option<&str>,
) -> DownloadFileOptions {
    let mut options = DownloadFileOptions::new(file_id);
    if let Some(output) = output {
        options = options.with_output(output);
    }
    if let Some(files_url) = files_url {
        options = options.with_files_url(files_url);
    }
    options
}

fn new_download_progress() -> ProgressBar {
    let progress = ProgressBar::new_spinner();
    progress.set_style(
        ProgressStyle::with_template("{spinner} {bytes} downloaded ({bytes_per_sec})")
            .expect("download progress template is valid"),
    );
    progress.enable_steady_tick(std::time::Duration::from_millis(100));
    progress
}

fn new_upload_progress(total_bytes: u64) -> ProgressBar {
    let progress = ProgressBar::new(total_bytes);
    progress.set_style(
        ProgressStyle::with_template(
            "{bar:40.cyan/blue} {bytes}/{total_bytes} uploaded ({bytes_per_sec})",
        )
        .expect("upload progress template is valid"),
    );
    progress
}

pub(super) fn should_emit_json(json_flag: bool, output_json_by_default: bool) -> bool {
    json_flag || output_json_by_default
}

#[cfg(test)]
pub(super) async fn run_list_to<S: AccountStore>(
    client: &AuthClient<'_, S>,
    limit: Option<u32>,
    all: bool,
    folder: Option<String>,
    json: bool,
    quiet: bool,
    out: &mut impl Write,
    err: &mut impl Write,
    files_url: Option<&str>,
) -> Result<()> {
    run_list_items_to(
        client,
        DriveListKind::Files,
        limit,
        all,
        &ListQuery {
            parent: folder,
            ..ListQuery::default()
        },
        json,
        quiet,
        out,
        err,
        files_url,
    )
    .await
}

#[allow(clippy::too_many_arguments)]
pub(super) async fn run_list_unified_to<S: AccountStore>(
    config: &Config,
    store: &S,
    account_override: Option<&str>,
    kind: DriveListKind,
    limit: Option<u32>,
    all: bool,
    query: ListQuery,
    json: bool,
    quiet: bool,
    out: &mut impl Write,
    err: &mut impl Write,
    files_url: Option<&str>,
    state_path: Option<&Path>,
) -> Result<()> {
    let Some(parent_id) = query.parent.as_deref() else {
        let client = AuthClient::from_config(config.clone(), store, account_override)?;
        return run_list_items_to(
            &client, kind, limit, all, &query, json, quiet, out, err, files_url,
        )
        .await;
    };

    let resource_key = resource_key("drive", parent_id);
    let mut files = collect_list_items_with_drive_unified_access(
        config,
        store,
        account_override,
        &resource_key,
        kind,
        limit,
        all,
        &query,
        quiet,
        err,
        files_url,
        state_path,
    )
    .await
    .context("failed to list Google Drive files")?;

    prepare_list_items(kind, &mut files);

    if json {
        match kind {
            DriveListKind::Browse => write_browse_ndjson(&files, out)?,
            DriveListKind::Files
            | DriveListKind::Folders
            | DriveListKind::Docs
            | DriveListKind::Sheets
            | DriveListKind::Slides => write_ndjson(&files, out)?,
        }
    } else {
        let mut wrote_table_header = false;
        match kind {
            DriveListKind::Files => write_table(&files, out, &mut wrote_table_header)?,
            DriveListKind::Folders => write_folder_table(&files, out, &mut wrote_table_header)?,
            DriveListKind::Browse => write_browse_table(&files, out, &mut wrote_table_header)?,
            DriveListKind::Docs => write_docs_table(&files, out, &mut wrote_table_header)?,
            DriveListKind::Sheets => write_sheets_table(&files, out, &mut wrote_table_header)?,
            DriveListKind::Slides => write_slides_table(&files, out, &mut wrote_table_header)?,
        }
    }

    Ok(())
}

#[cfg(test)]
pub(super) async fn run_folder_list_to<S: AccountStore>(
    client: &AuthClient<'_, S>,
    limit: Option<u32>,
    all: bool,
    parent: Option<String>,
    json: bool,
    quiet: bool,
    out: &mut impl Write,
    err: &mut impl Write,
    files_url: Option<&str>,
) -> Result<()> {
    run_list_items_to(
        client,
        DriveListKind::Folders,
        limit,
        all,
        &ListQuery {
            parent,
            ..ListQuery::default()
        },
        json,
        quiet,
        out,
        err,
        files_url,
    )
    .await
}

#[cfg(test)]
pub(super) async fn run_ls_to<S: AccountStore>(
    client: &AuthClient<'_, S>,
    limit: Option<u32>,
    all: bool,
    folder: Option<String>,
    json: bool,
    quiet: bool,
    out: &mut impl Write,
    err: &mut impl Write,
    files_url: Option<&str>,
) -> Result<()> {
    run_list_items_to(
        client,
        DriveListKind::Browse,
        limit,
        all,
        &ListQuery {
            parent: folder,
            ..ListQuery::default()
        },
        json,
        quiet,
        out,
        err,
        files_url,
    )
    .await
}

async fn run_list_items_to<S: AccountStore>(
    client: &AuthClient<'_, S>,
    kind: DriveListKind,
    limit: Option<u32>,
    all: bool,
    query: &ListQuery,
    json: bool,
    quiet: bool,
    out: &mut impl Write,
    err: &mut impl Write,
    files_url: Option<&str>,
) -> Result<()> {
    let mut wrote_table_header = false;
    let mut files =
        collect_list_items(client, kind, limit, all, query, quiet, err, files_url).await?;
    prepare_list_items(kind, &mut files);

    if json {
        match kind {
            DriveListKind::Browse => write_browse_ndjson(&files, out)?,
            DriveListKind::Files
            | DriveListKind::Folders
            | DriveListKind::Docs
            | DriveListKind::Sheets
            | DriveListKind::Slides => write_ndjson(&files, out)?,
        }
    } else {
        match kind {
            DriveListKind::Files => write_table(&files, out, &mut wrote_table_header)?,
            DriveListKind::Folders => write_folder_table(&files, out, &mut wrote_table_header)?,
            DriveListKind::Browse => write_browse_table(&files, out, &mut wrote_table_header)?,
            DriveListKind::Docs => write_docs_table(&files, out, &mut wrote_table_header)?,
            DriveListKind::Sheets => write_sheets_table(&files, out, &mut wrote_table_header)?,
            DriveListKind::Slides => write_slides_table(&files, out, &mut wrote_table_header)?,
        }
    }

    Ok(())
}

async fn upload_with_drive_unified_access<S: AccountStore>(
    config: &Config,
    store: &S,
    account_override: Option<&str>,
    target_resource_key: &str,
    options: &UploadFileOptions,
    progress: &Option<ProgressBar>,
    state_path: Option<&Path>,
) -> DriveResult<UploadedFile> {
    UnifiedAccess::run(
        config,
        account_override,
        target_resource_key,
        state_path,
        |account| -> AccessFuture<'_, UploadedFile, DriveError> {
            Box::pin(upload_as_account(config, store, options, progress, account))
        },
        is_target_access_failure,
    )
    .await
}

async fn update_file_content_with_drive_unified_access<S: AccountStore>(
    config: &Config,
    store: &S,
    account_override: Option<&str>,
    target_resource_key: &str,
    options: &UpdateFileContentOptions,
    progress: &Option<ProgressBar>,
    state_path: Option<&Path>,
) -> DriveResult<UpdatedFile> {
    UnifiedAccess::run(
        config,
        account_override,
        target_resource_key,
        state_path,
        |account| -> AccessFuture<'_, UpdatedFile, DriveError> {
            Box::pin(update_file_content_as_account(
                config, store, options, progress, account,
            ))
        },
        is_target_access_failure,
    )
    .await
}

async fn update_file_content_as_account<S: AccountStore>(
    config: &Config,
    store: &S,
    options: &UpdateFileContentOptions,
    progress: &Option<ProgressBar>,
    account: String,
) -> DriveResult<UpdatedFile> {
    let client = AuthClient::from_config(config.clone(), store, Some(&account))?;
    update_file_content(&client, options, |bytes| {
        if let Some(progress) = progress {
            progress.set_position(bytes);
        }
    })
    .await
}

async fn list_revisions_with_drive_unified_access<S: AccountStore>(
    config: &Config,
    store: &S,
    account_override: Option<&str>,
    target_resource_key: &str,
    options: &DriveFileOperationOptions,
    state_path: Option<&Path>,
) -> DriveResult<Vec<DriveRevision>> {
    UnifiedAccess::run(
        config,
        account_override,
        target_resource_key,
        state_path,
        |account| -> AccessFuture<'_, Vec<DriveRevision>, DriveError> {
            Box::pin(list_revisions_as_account(config, store, options, account))
        },
        is_target_access_failure,
    )
    .await
}

async fn list_revisions_as_account<S: AccountStore>(
    config: &Config,
    store: &S,
    options: &DriveFileOperationOptions,
    account: String,
) -> DriveResult<Vec<DriveRevision>> {
    let client = AuthClient::from_config(config.clone(), store, Some(&account))?;
    list_revisions(&client, options).await
}

async fn list_comments_with_drive_unified_access<S: AccountStore>(
    config: &Config,
    store: &S,
    account_override: Option<&str>,
    target_resource_key: &str,
    options: &ListCommentsOptions,
    state_path: Option<&Path>,
) -> DriveResult<Vec<DriveComment>> {
    UnifiedAccess::run(
        config,
        account_override,
        target_resource_key,
        state_path,
        |account| -> AccessFuture<'_, Vec<DriveComment>, DriveError> {
            Box::pin(list_comments_as_account(config, store, options, account))
        },
        is_target_access_failure,
    )
    .await
}

async fn create_comment_with_drive_unified_access<S: AccountStore>(
    config: &Config,
    store: &S,
    account_override: Option<&str>,
    target_resource_key: &str,
    options: &CreateCommentOptions,
    state_path: Option<&Path>,
) -> DriveResult<DriveComment> {
    UnifiedAccess::run(
        config,
        account_override,
        target_resource_key,
        state_path,
        |account| -> AccessFuture<'_, DriveComment, DriveError> {
            Box::pin(create_comment_as_account(config, store, options, account))
        },
        is_target_access_failure,
    )
    .await
}

async fn create_comment_as_account<S: AccountStore>(
    config: &Config,
    store: &S,
    options: &CreateCommentOptions,
    account: String,
) -> DriveResult<DriveComment> {
    let client = AuthClient::from_config(config.clone(), store, Some(&account))?;
    create_comment(&client, options).await
}

async fn update_comment_with_drive_unified_access<S: AccountStore>(
    config: &Config,
    store: &S,
    account_override: Option<&str>,
    target_resource_key: &str,
    options: &UpdateCommentOptions,
    state_path: Option<&Path>,
) -> DriveResult<DriveComment> {
    UnifiedAccess::run(
        config,
        account_override,
        target_resource_key,
        state_path,
        |account| -> AccessFuture<'_, DriveComment, DriveError> {
            Box::pin(update_comment_as_account(config, store, options, account))
        },
        is_target_access_failure,
    )
    .await
}

async fn update_comment_as_account<S: AccountStore>(
    config: &Config,
    store: &S,
    options: &UpdateCommentOptions,
    account: String,
) -> DriveResult<DriveComment> {
    let client = AuthClient::from_config(config.clone(), store, Some(&account))?;
    update_comment(&client, options).await
}

async fn delete_comment_with_drive_unified_access<S: AccountStore>(
    config: &Config,
    store: &S,
    account_override: Option<&str>,
    target_resource_key: &str,
    options: &DeleteCommentOptions,
    state_path: Option<&Path>,
) -> DriveResult<()> {
    UnifiedAccess::run(
        config,
        account_override,
        target_resource_key,
        state_path,
        |account| -> AccessFuture<'_, (), DriveError> {
            Box::pin(delete_comment_as_account(config, store, options, account))
        },
        is_target_access_failure,
    )
    .await
}

async fn delete_comment_as_account<S: AccountStore>(
    config: &Config,
    store: &S,
    options: &DeleteCommentOptions,
    account: String,
) -> DriveResult<()> {
    let client = AuthClient::from_config(config.clone(), store, Some(&account))?;
    delete_comment(&client, options).await
}

async fn resolve_comment_with_drive_unified_access<S: AccountStore>(
    config: &Config,
    store: &S,
    account_override: Option<&str>,
    target_resource_key: &str,
    options: &ResolveCommentOptions,
    state_path: Option<&Path>,
) -> DriveResult<DriveCommentReply> {
    UnifiedAccess::run(
        config,
        account_override,
        target_resource_key,
        state_path,
        |account| -> AccessFuture<'_, DriveCommentReply, DriveError> {
            Box::pin(resolve_comment_as_account(config, store, options, account))
        },
        is_target_access_failure,
    )
    .await
}

async fn resolve_comment_as_account<S: AccountStore>(
    config: &Config,
    store: &S,
    options: &ResolveCommentOptions,
    account: String,
) -> DriveResult<DriveCommentReply> {
    let client = AuthClient::from_config(config.clone(), store, Some(&account))?;
    resolve_comment(&client, options).await
}

async fn list_comments_as_account<S: AccountStore>(
    config: &Config,
    store: &S,
    options: &ListCommentsOptions,
    account: String,
) -> DriveResult<Vec<DriveComment>> {
    let client = AuthClient::from_config(config.clone(), store, Some(&account))?;
    list_comments(&client, options).await
}

async fn create_comment_reply_with_drive_unified_access<S: AccountStore>(
    config: &Config,
    store: &S,
    account_override: Option<&str>,
    target_resource_key: &str,
    options: &CreateCommentReplyOptions,
    state_path: Option<&Path>,
) -> DriveResult<DriveCommentReply> {
    UnifiedAccess::run(
        config,
        account_override,
        target_resource_key,
        state_path,
        |account| -> AccessFuture<'_, DriveCommentReply, DriveError> {
            Box::pin(create_comment_reply_as_account(
                config, store, options, account,
            ))
        },
        is_target_access_failure,
    )
    .await
}

async fn create_comment_reply_as_account<S: AccountStore>(
    config: &Config,
    store: &S,
    options: &CreateCommentReplyOptions,
    account: String,
) -> DriveResult<DriveCommentReply> {
    let client = AuthClient::from_config(config.clone(), store, Some(&account))?;
    create_comment_reply(&client, options).await
}

pub(crate) async fn create_file_with_drive_unified_access<S: AccountStore>(
    config: &Config,
    store: &S,
    account_override: Option<&str>,
    target_resource_key: &str,
    options: &CreateFileOptions,
    state_path: Option<&Path>,
) -> DriveResult<CreatedFile> {
    UnifiedAccess::run(
        config,
        account_override,
        target_resource_key,
        state_path,
        |account| -> AccessFuture<'_, CreatedFile, DriveError> {
            Box::pin(create_file_as_account(config, store, options, account))
        },
        is_target_access_failure,
    )
    .await
}

async fn convert_office_file_with_drive_unified_access<S: AccountStore>(
    config: &Config,
    store: &S,
    account_override: Option<&str>,
    target_resource_key: &str,
    options: &OfficeConversionOptions,
    state_path: Option<&Path>,
) -> DriveResult<OfficeConversionResult> {
    UnifiedAccess::run(
        config,
        account_override,
        target_resource_key,
        state_path,
        |account| -> AccessFuture<'_, OfficeConversionResult, DriveError> {
            Box::pin(convert_office_file_as_account(
                config, store, options, account,
            ))
        },
        is_target_access_failure,
    )
    .await
}

async fn move_file_with_drive_unified_access<S: AccountStore>(
    config: &Config,
    store: &S,
    account_override: Option<&str>,
    target_resource_key: &str,
    options: &MoveFileOptions,
    state_path: Option<&Path>,
) -> DriveResult<MovedFile> {
    UnifiedAccess::run(
        config,
        account_override,
        target_resource_key,
        state_path,
        |account| -> AccessFuture<'_, MovedFile, DriveError> {
            Box::pin(move_file_as_account(config, store, options, account))
        },
        is_target_access_failure,
    )
    .await
}

async fn move_file_as_account<S: AccountStore>(
    config: &Config,
    store: &S,
    options: &MoveFileOptions,
    account: String,
) -> DriveResult<MovedFile> {
    let client = AuthClient::from_config(config.clone(), store, Some(&account))?;
    move_file(&client, options).await
}

async fn trash_file_with_drive_unified_access<S: AccountStore>(
    config: &Config,
    store: &S,
    account_override: Option<&str>,
    target_resource_key: &str,
    options: &DriveFileOperationOptions,
    state_path: Option<&Path>,
) -> DriveResult<()> {
    UnifiedAccess::run(
        config,
        account_override,
        target_resource_key,
        state_path,
        |account| -> AccessFuture<'_, (), DriveError> {
            Box::pin(trash_file_as_account(config, store, options, account))
        },
        is_target_access_failure,
    )
    .await
}

async fn trash_file_as_account<S: AccountStore>(
    config: &Config,
    store: &S,
    options: &DriveFileOperationOptions,
    account: String,
) -> DriveResult<()> {
    let client = AuthClient::from_config(config.clone(), store, Some(&account))?;
    trash_file(&client, options).await
}

async fn convert_office_file_as_account<S: AccountStore>(
    config: &Config,
    store: &S,
    options: &OfficeConversionOptions,
    account: String,
) -> DriveResult<OfficeConversionResult> {
    let client = AuthClient::from_config(config.clone(), store, Some(&account))?;
    convert_office_file(&client, options).await
}

async fn create_file_as_account<S: AccountStore>(
    config: &Config,
    store: &S,
    options: &CreateFileOptions,
    account: String,
) -> DriveResult<CreatedFile> {
    let client = AuthClient::from_config(config.clone(), store, Some(&account))?;
    create_file(&client, options).await
}

async fn upload_as_account<S: AccountStore>(
    config: &Config,
    store: &S,
    options: &UploadFileOptions,
    progress: &Option<ProgressBar>,
    account: String,
) -> DriveResult<UploadedFile> {
    let client = AuthClient::from_config(config.clone(), store, Some(&account))?;
    let uploaded = upload(&client, options, |bytes| {
        if let Some(progress) = progress {
            progress.set_position(bytes);
        }
    })
    .await?;
    Ok(uploaded)
}

async fn download_with_drive_unified_access<S: AccountStore>(
    config: &Config,
    store: &S,
    account_override: Option<&str>,
    target_resource_key: &str,
    options: &DownloadFileOptions,
    progress: &Option<ProgressBar>,
    state_path: Option<&Path>,
) -> DriveResult<DownloadedFile> {
    UnifiedAccess::run(
        config,
        account_override,
        target_resource_key,
        state_path,
        |account| -> AccessFuture<'_, DownloadedFile, DriveError> {
            Box::pin(download_as_account(
                config, store, options, progress, account,
            ))
        },
        is_target_access_failure,
    )
    .await
}

async fn download_as_account<S: AccountStore>(
    config: &Config,
    store: &S,
    options: &DownloadFileOptions,
    progress: &Option<ProgressBar>,
    account: String,
) -> DriveResult<DownloadedFile> {
    let client = AuthClient::from_config(config.clone(), store, Some(&account))?;
    let downloaded = download(&client, options, |bytes| {
        if let Some(progress) = progress {
            progress.set_position(bytes);
        }
    })
    .await?;
    Ok(downloaded)
}

#[allow(clippy::too_many_arguments)]
async fn collect_list_items_with_drive_unified_access<S: AccountStore, W: Write>(
    config: &Config,
    store: &S,
    account_override: Option<&str>,
    target_resource_key: &str,
    kind: DriveListKind,
    limit: Option<u32>,
    all: bool,
    query: &ListQuery,
    quiet: bool,
    err: &mut W,
    files_url: Option<&str>,
    state_path: Option<&Path>,
) -> DriveResult<Vec<DriveFile>> {
    let progress = UnifiedDriveListProgress::new(err);
    UnifiedAccess::run(
        config,
        account_override,
        target_resource_key,
        state_path,
        |account| -> AccessFuture<'_, Vec<DriveFile>, DriveError> {
            let progress = progress.clone();
            Box::pin(collect_list_items_as_account(
                config, store, kind, limit, all, query, quiet, progress, files_url, account,
            ))
        },
        is_target_access_failure,
    )
    .await
}

struct UnifiedDriveListProgress<'a, W> {
    err: Rc<RefCell<&'a mut W>>,
    highest_reported_total: Rc<Cell<u32>>,
}

impl<W> Clone for UnifiedDriveListProgress<'_, W> {
    fn clone(&self) -> Self {
        Self {
            err: Rc::clone(&self.err),
            highest_reported_total: Rc::clone(&self.highest_reported_total),
        }
    }
}

impl<'a, W: Write> UnifiedDriveListProgress<'a, W> {
    fn new(err: &'a mut W) -> Self {
        Self {
            err: Rc::new(RefCell::new(err)),
            highest_reported_total: Rc::new(Cell::new(0)),
        }
    }

    fn write_progress(&self, total: u32, kind: DriveListKind) -> std::io::Result<()> {
        if total <= self.highest_reported_total.get() {
            return Ok(());
        }

        writeln!(
            self.err.borrow_mut(),
            "Listed {total} {}...",
            kind.item_name()
        )?;
        self.highest_reported_total.set(total);
        Ok(())
    }
}

#[allow(clippy::too_many_arguments)]
async fn collect_list_items_as_account<S: AccountStore, W: Write>(
    config: &Config,
    store: &S,
    kind: DriveListKind,
    limit: Option<u32>,
    all: bool,
    query: &ListQuery,
    quiet: bool,
    progress: UnifiedDriveListProgress<'_, W>,
    files_url: Option<&str>,
    account: String,
) -> DriveResult<Vec<DriveFile>> {
    let client = AuthClient::from_config(config.clone(), store, Some(&account))?;
    let files = collect_list_items_drive_error(
        &client, kind, limit, all, query, quiet, progress, files_url,
    )
    .await?;
    Ok(files)
}

fn prepare_list_items(kind: DriveListKind, files: &mut [DriveFile]) {
    if kind == DriveListKind::Browse {
        sort_browse_items(files);
    }
}

async fn collect_list_items<S: AccountStore>(
    client: &AuthClient<'_, S>,
    kind: DriveListKind,
    limit: Option<u32>,
    all: bool,
    query: &ListQuery,
    quiet: bool,
    err: &mut impl Write,
    files_url: Option<&str>,
) -> Result<Vec<DriveFile>> {
    let mut remaining = requested_result_count(limit, all);
    let mut page_token = None;
    let mut total = 0_u32;
    let mut files = Vec::new();

    while let Some(page_size) = next_page_size(remaining) {
        let options = list_options(page_size, page_token.take(), query, files_url, kind);

        let page = list_files(client, &options)
            .await
            .context("failed to list Google Drive files")?;

        let page_count = page.files.len() as u32;
        total += page_count;
        if let Some(left) = remaining.as_mut() {
            *left = left.saturating_sub(page_count);
        }

        if all && !quiet {
            writeln!(err, "Listed {total} {}...", kind.item_name())
                .context("failed to write progress")?;
        }

        files.extend(page.files);

        match page.next_page_token {
            Some(token) if should_fetch_next_page(remaining, all) => {
                page_token = Some(token);
            }
            _ => break,
        }
    }

    Ok(files)
}

async fn collect_list_items_drive_error<S: AccountStore, W: Write>(
    client: &AuthClient<'_, S>,
    kind: DriveListKind,
    limit: Option<u32>,
    all: bool,
    query: &ListQuery,
    quiet: bool,
    progress: UnifiedDriveListProgress<'_, W>,
    files_url: Option<&str>,
) -> DriveResult<Vec<DriveFile>> {
    let mut remaining = requested_result_count(limit, all);
    let mut page_token = None;
    let mut total = 0_u32;
    let mut files = Vec::new();

    while let Some(page_size) = next_page_size(remaining) {
        let options = list_options(page_size, page_token.take(), query, files_url, kind);

        let page = list_files(client, &options).await?;

        let page_count = page.files.len() as u32;
        total += page_count;
        if let Some(left) = remaining.as_mut() {
            *left = left.saturating_sub(page_count);
        }

        if all && !quiet {
            progress
                .write_progress(total, kind)
                .map_err(DriveError::Io)?;
        }

        files.extend(page.files);

        match page.next_page_token {
            Some(token) if should_fetch_next_page(remaining, all) => {
                page_token = Some(token);
            }
            _ => break,
        }
    }

    Ok(files)
}

pub(super) fn is_target_access_failure(err: &DriveError) -> bool {
    matches!(err, DriveError::NotFound | DriveError::PermissionDenied)
}

pub(super) fn requested_result_count(limit: Option<u32>, all: bool) -> Option<u32> {
    if all {
        limit
    } else {
        Some(limit.unwrap_or(DEFAULT_LIST_LIMIT))
    }
}

pub(super) fn next_page_size(remaining: Option<u32>) -> Option<u32> {
    let page_size = remaining.unwrap_or(ALL_PAGE_SIZE).min(ALL_PAGE_SIZE);
    (page_size > 0).then_some(page_size)
}

pub(super) fn should_fetch_next_page(remaining: Option<u32>, all: bool) -> bool {
    remaining.map_or(all, |left| left > 0)
}

pub(super) fn list_options(
    page_size: u32,
    page_token: Option<String>,
    query: &ListQuery,
    files_url: Option<&str>,
    kind: DriveListKind,
) -> ListFilesOptions {
    let mut options = match kind {
        DriveListKind::Files => ListFilesOptions::new(page_size),
        DriveListKind::Folders => ListFilesOptions::folders(page_size),
        DriveListKind::Browse => ListFilesOptions::browse(page_size),
        DriveListKind::Docs => ListFilesOptions::docs(page_size),
        DriveListKind::Sheets => ListFilesOptions::sheets(page_size),
        DriveListKind::Slides => ListFilesOptions::slides(page_size),
    };
    if let Some(page_token) = page_token {
        options = options.with_page_token(page_token);
    }
    if query.show_all {
        options = options.with_show_all();
    }
    if let Some(parent) = &query.parent {
        options = options.with_folder(parent);
    }
    if let Some(name) = &query.name {
        options = options.with_name_contains(name);
    }
    if let Some(files_url) = files_url {
        options = options.with_files_url(files_url);
    }
    options
}

pub(super) fn sort_browse_items(files: &mut [DriveFile]) {
    files.sort_by(|left, right| {
        browse_type_rank(left)
            .cmp(&browse_type_rank(right))
            .then_with(|| left.name.to_lowercase().cmp(&right.name.to_lowercase()))
            .then_with(|| left.name.cmp(&right.name))
            .then_with(|| left.id.cmp(&right.id))
    });
}

fn browse_type_rank(file: &DriveFile) -> u8 {
    if is_folder(file) {
        0
    } else {
        1
    }
}

fn is_folder(file: &DriveFile) -> bool {
    file.mime_type == DRIVE_FOLDER_MIME_TYPE
}

fn browse_type(file: &DriveFile) -> &'static str {
    if is_folder(file) {
        "folder"
    } else {
        "file"
    }
}

pub(super) fn write_ndjson(files: &[DriveFile], out: &mut impl Write) -> Result<()> {
    for file in files {
        serde_json::to_writer(&mut *out, file).context("failed to serialize Drive file")?;
        writeln!(out).context("failed to write output")?;
    }
    Ok(())
}

#[derive(Serialize)]
struct BrowseFileJson<'a> {
    name: &'a str,
    id: &'a str,
    parents: &'a [String],
    #[serde(rename = "mimeType")]
    mime_type: &'a str,
    #[serde(rename = "modifiedTime")]
    modified_time: &'a str,
}

pub(super) fn write_browse_ndjson(files: &[DriveFile], out: &mut impl Write) -> Result<()> {
    for file in files {
        let row = BrowseFileJson {
            name: &file.name,
            id: &file.id,
            parents: &file.parent_ids,
            mime_type: &file.mime_type,
            modified_time: &file.modified_time,
        };
        serde_json::to_writer(&mut *out, &row).context("failed to serialize Drive browse item")?;
        writeln!(out).context("failed to write output")?;
    }
    Ok(())
}

pub(super) fn write_browse_table(
    files: &[DriveFile],
    out: &mut impl Write,
    wrote_header: &mut bool,
) -> Result<()> {
    if !*wrote_header {
        writeln!(out, "{BROWSE_TABLE_HEADER}").context("failed to write output")?;
        *wrote_header = true;
    }

    for file in files {
        let mime_type = if is_folder(file) {
            ""
        } else {
            file.mime_type.as_str()
        };
        writeln!(
            out,
            "{}\t{}\t{}\t{}\t{}",
            browse_type(file),
            file.name,
            file.id,
            mime_type,
            file.modified_time
        )
        .context("failed to write output")?;
    }

    Ok(())
}

pub(super) fn write_table(
    files: &[DriveFile],
    out: &mut impl Write,
    wrote_header: &mut bool,
) -> Result<()> {
    if !*wrote_header {
        writeln!(out, "{TABLE_HEADER}").context("failed to write output")?;
        *wrote_header = true;
    }

    for file in files {
        writeln!(
            out,
            "{}\t{}\t{}\t{}\t{}",
            file.name,
            file.id,
            file.parent_ids.join(","),
            file.mime_type,
            file.modified_time
        )
        .context("failed to write output")?;
    }

    Ok(())
}

pub(super) fn write_folder_table(
    files: &[DriveFile],
    out: &mut impl Write,
    wrote_header: &mut bool,
) -> Result<()> {
    if !*wrote_header {
        writeln!(out, "{FOLDER_TABLE_HEADER}").context("failed to write output")?;
        *wrote_header = true;
    }

    for file in files {
        writeln!(
            out,
            "{}\t{}\t{}\t{}",
            file.name,
            file.id,
            file.parent_ids.join(","),
            file.modified_time
        )
        .context("failed to write output")?;
    }

    Ok(())
}

pub(super) fn write_docs_table(
    files: &[DriveFile],
    out: &mut impl Write,
    wrote_header: &mut bool,
) -> Result<()> {
    write_resource_table(files, out, wrote_header, DOCS_TABLE_HEADER)
}

pub(super) fn write_sheets_table(
    files: &[DriveFile],
    out: &mut impl Write,
    wrote_header: &mut bool,
) -> Result<()> {
    write_resource_table(files, out, wrote_header, SHEETS_TABLE_HEADER)
}

pub(super) fn write_slides_table(
    files: &[DriveFile],
    out: &mut impl Write,
    wrote_header: &mut bool,
) -> Result<()> {
    write_resource_table(files, out, wrote_header, SLIDES_TABLE_HEADER)
}

fn write_resource_table(
    files: &[DriveFile],
    out: &mut impl Write,
    wrote_header: &mut bool,
    header: &str,
) -> Result<()> {
    if !*wrote_header {
        writeln!(out, "{header}").context("failed to write output")?;
        *wrote_header = true;
    }

    for file in files {
        writeln!(
            out,
            "{}\t{}\t{}\t{}",
            file.name,
            file.id,
            file.parent_ids.join(","),
            file.modified_time
        )
        .context("failed to write output")?;
    }

    Ok(())
}
