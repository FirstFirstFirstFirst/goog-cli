use serde::Serialize;

use crate::auth::account::AccountStore;
use crate::auth::client::AuthClient;

use super::local_tree::{LocalEntry, LocalFile, LocalFolder, UnreadableEntry};
use super::{
    create_file, list_files, upload, CreateFileOptions, CreatedFileKind, DriveError, DriveFile,
    ListFilesOptions, UploadFileOptions, DRIVE_FILES_URL, DRIVE_FOLDER_MIME_TYPE, DRIVE_UPLOAD_URL,
};

const CHILDREN_PAGE_SIZE: u32 = 1000;
const PARENT_FAILED_REASON: &str = "parent folder was not uploaded";

#[derive(Debug, Clone)]
pub struct FolderUploadOptions {
    pub folder: LocalFolder,
    pub destination: String,
    pub dry_run: bool,
    files_url: String,
    upload_url: String,
}

impl FolderUploadOptions {
    pub fn new(folder: LocalFolder, destination: impl Into<String>) -> Self {
        Self {
            folder,
            destination: destination.into(),
            dry_run: false,
            files_url: DRIVE_FILES_URL.to_string(),
            upload_url: DRIVE_UPLOAD_URL.to_string(),
        }
    }

    pub fn with_dry_run(mut self, dry_run: bool) -> Self {
        self.dry_run = dry_run;
        self
    }

    pub(crate) fn with_files_url(mut self, files_url: impl Into<String>) -> Self {
        self.files_url = files_url.into();
        self
    }

    pub(crate) fn with_upload_url(mut self, upload_url: impl Into<String>) -> Self {
        self.upload_url = upload_url.into();
        self
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum FolderUploadItemKind {
    File,
    Folder,
}

impl FolderUploadItemKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::File => "file",
            Self::Folder => "folder",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum FolderUploadStatus {
    Created,
    WouldCreate,
    Skipped,
    Failed,
}

impl FolderUploadStatus {
    pub fn label(self) -> &'static str {
        match self {
            Self::Created => "created",
            Self::WouldCreate => "would-create",
            Self::Skipped => "skipped",
            Self::Failed => "failed",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FolderUploadItem {
    pub path: String,
    pub kind: FolderUploadItemKind,
    pub status: FolderUploadStatus,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub size: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

pub enum FolderUploadEvent<'a> {
    FileBytes(u64),
    Item(&'a FolderUploadItem),
}

#[derive(Debug, Clone)]
enum DriveTarget {
    Existing(String),
    Created(String),
    Planned,
    Failed,
}

struct FolderFrame<'f> {
    entries: std::slice::Iter<'f, LocalEntry>,
    path: String,
    target: DriveTarget,
    children: Vec<DriveFile>,
}

struct Uploader<'c, 'o, S: AccountStore, F> {
    client: &'c AuthClient<'c, S>,
    options: &'o FolderUploadOptions,
    on_event: F,
    items: Vec<FolderUploadItem>,
}

pub async fn upload_folder<S, F>(
    client: &AuthClient<'_, S>,
    options: &FolderUploadOptions,
    on_event: F,
) -> Result<Vec<FolderUploadItem>, DriveError>
where
    S: AccountStore,
    F: FnMut(FolderUploadEvent<'_>),
{
    let mut uploader = Uploader {
        client,
        options,
        on_event,
        items: Vec::new(),
    };
    let destination = DriveTarget::Existing(options.destination.clone());
    let destination_children = uploader.list_children(&options.destination).await?;
    let top = &options.folder;
    let top_target = uploader
        .resolve_folder(&top.name, &top.name, &destination, &destination_children)
        .await;

    let mut stack = Vec::new();
    if let Some(frame) = uploader
        .open_folder(top, top.name.clone(), top_target)
        .await
    {
        stack.push(frame);
    }
    while let Some(frame) = stack.last_mut() {
        let Some(entry) = frame.entries.next() else {
            stack.pop();
            continue;
        };
        let entry_path = format!("{}/{}", frame.path, entry.name());
        match entry {
            LocalEntry::File(file) => {
                uploader
                    .resolve_file(file, entry_path, &frame.target, &frame.children)
                    .await;
            }
            LocalEntry::Unreadable(entry) => uploader.fail_unreadable(entry, entry_path),
            LocalEntry::Folder(subfolder) => {
                let target = uploader
                    .resolve_folder(&subfolder.name, &entry_path, &frame.target, &frame.children)
                    .await;
                if let Some(frame) = uploader.open_folder(subfolder, entry_path, target).await {
                    stack.push(frame);
                }
            }
        }
    }

    Ok(uploader.items)
}

impl<S, F> Uploader<'_, '_, S, F>
where
    S: AccountStore,
    F: FnMut(FolderUploadEvent<'_>),
{
    async fn list_children(&self, folder_id: &str) -> Result<Vec<DriveFile>, DriveError> {
        let mut children = Vec::new();
        let mut page_token = None;
        loop {
            let mut options = ListFilesOptions::browse(CHILDREN_PAGE_SIZE)
                .with_folder(folder_id)
                .with_files_url(&self.options.files_url);
            if let Some(page_token) = page_token {
                options = options.with_page_token(page_token);
            }
            let page = list_files(self.client, &options).await?;
            children.extend(page.files);
            page_token = page.next_page_token;
            if page_token.is_none() {
                return Ok(children);
            }
        }
    }

    async fn open_folder<'f>(
        &mut self,
        folder: &'f LocalFolder,
        path: String,
        target: DriveTarget,
    ) -> Option<FolderFrame<'f>> {
        let children = match &target {
            DriveTarget::Existing(folder_id) => match self.list_children(folder_id).await {
                Ok(children) => children,
                Err(error) => {
                    self.fail_contents(folder, &path, &error.to_string());
                    return None;
                }
            },
            DriveTarget::Created(_) | DriveTarget::Planned | DriveTarget::Failed => Vec::new(),
        };
        Some(FolderFrame {
            entries: folder.entries.iter(),
            path,
            target,
            children,
        })
    }

    async fn resolve_folder(
        &mut self,
        name: &str,
        path: &str,
        parent: &DriveTarget,
        siblings: &[DriveFile],
    ) -> DriveTarget {
        let mut item = FolderUploadItem {
            path: path.to_string(),
            kind: FolderUploadItemKind::Folder,
            status: FolderUploadStatus::Failed,
            id: None,
            size: None,
            error: None,
        };
        let target = match parent {
            DriveTarget::Failed => {
                item.error = Some(PARENT_FAILED_REASON.into());
                DriveTarget::Failed
            }
            DriveTarget::Planned => {
                item.status = FolderUploadStatus::WouldCreate;
                DriveTarget::Planned
            }
            DriveTarget::Existing(parent_id) | DriveTarget::Created(parent_id) => {
                let matches = same_name(siblings, name, FolderUploadItemKind::Folder);
                match matches.as_slice() {
                    [existing] => {
                        item.status = FolderUploadStatus::Skipped;
                        item.id = Some(existing.id.clone());
                        DriveTarget::Existing(existing.id.clone())
                    }
                    [] if self.options.dry_run => {
                        item.status = FolderUploadStatus::WouldCreate;
                        DriveTarget::Planned
                    }
                    [] => match self.create_folder(name, parent_id).await {
                        Ok(id) => {
                            item.status = FolderUploadStatus::Created;
                            item.id = Some(id.clone());
                            DriveTarget::Created(id)
                        }
                        Err(error) => {
                            item.error = Some(error.to_string());
                            DriveTarget::Failed
                        }
                    },
                    duplicates => {
                        item.error = Some(format!(
                            "{} Drive folders have this name; rename or remove all but one",
                            duplicates.len()
                        ));
                        DriveTarget::Failed
                    }
                }
            }
        };
        self.record(item);
        target
    }

    async fn resolve_file(
        &mut self,
        file: &LocalFile,
        path: String,
        parent: &DriveTarget,
        siblings: &[DriveFile],
    ) {
        let mut item = FolderUploadItem {
            path,
            kind: FolderUploadItemKind::File,
            status: FolderUploadStatus::Failed,
            id: None,
            size: Some(file.size),
            error: None,
        };
        match parent {
            DriveTarget::Failed => item.error = Some(PARENT_FAILED_REASON.into()),
            DriveTarget::Planned => item.status = FolderUploadStatus::WouldCreate,
            DriveTarget::Existing(parent_id) | DriveTarget::Created(parent_id) => {
                let matches = same_name(siblings, &file.name, FolderUploadItemKind::File);
                if let Some(existing) = matches.first() {
                    item.status = FolderUploadStatus::Skipped;
                    item.id = Some(existing.id.clone());
                } else if self.options.dry_run {
                    item.status = FolderUploadStatus::WouldCreate;
                } else {
                    match self.upload_file(file, parent_id).await {
                        Ok(id) => {
                            item.status = FolderUploadStatus::Created;
                            item.id = Some(id);
                        }
                        Err(error) => item.error = Some(error.to_string()),
                    }
                }
            }
        }
        self.record(item);
    }

    fn fail_unreadable(&mut self, entry: &UnreadableEntry, path: String) {
        let kind = if entry.is_folder {
            FolderUploadItemKind::Folder
        } else {
            FolderUploadItemKind::File
        };
        self.record(FolderUploadItem {
            path,
            kind,
            status: FolderUploadStatus::Failed,
            id: None,
            size: None,
            error: Some(entry.reason.clone()),
        });
    }

    fn fail_contents(&mut self, folder: &LocalFolder, path: &str, reason: &str) {
        for entry in &folder.entries {
            let entry_path = format!("{path}/{}", entry.name());
            let (kind, size) = match entry {
                LocalEntry::File(file) => (FolderUploadItemKind::File, Some(file.size)),
                LocalEntry::Folder(_) => (FolderUploadItemKind::Folder, None),
                LocalEntry::Unreadable(entry) if entry.is_folder => {
                    (FolderUploadItemKind::Folder, None)
                }
                LocalEntry::Unreadable(_) => (FolderUploadItemKind::File, None),
            };
            self.record(FolderUploadItem {
                path: entry_path.clone(),
                kind,
                status: FolderUploadStatus::Failed,
                id: None,
                size,
                error: Some(reason.to_string()),
            });
            if let LocalEntry::Folder(subfolder) = entry {
                self.fail_contents(subfolder, &entry_path, PARENT_FAILED_REASON);
            }
        }
    }

    async fn create_folder(&self, name: &str, parent_id: &str) -> Result<String, DriveError> {
        let options = CreateFileOptions::new(CreatedFileKind::Folder, name, parent_id)
            .with_files_url(&self.options.files_url);
        Ok(create_file(self.client, &options).await?.id)
    }

    async fn upload_file(
        &mut self,
        file: &LocalFile,
        parent_id: &str,
    ) -> Result<String, DriveError> {
        let options = UploadFileOptions::new(&file.path)
            .with_folder(parent_id)
            .with_upload_url(&self.options.upload_url);
        let on_event = &mut self.on_event;
        let uploaded = upload(self.client, &options, |bytes| {
            on_event(FolderUploadEvent::FileBytes(bytes))
        })
        .await?;
        Ok(uploaded.id)
    }

    fn record(&mut self, item: FolderUploadItem) {
        (self.on_event)(FolderUploadEvent::Item(&item));
        self.items.push(item);
    }
}

fn same_name<'a>(
    siblings: &'a [DriveFile],
    name: &str,
    kind: FolderUploadItemKind,
) -> Vec<&'a DriveFile> {
    siblings
        .iter()
        .filter(|sibling| sibling.name == name)
        .filter(|sibling| {
            (sibling.mime_type == DRIVE_FOLDER_MIME_TYPE) == (kind == FolderUploadItemKind::Folder)
        })
        .collect()
}
