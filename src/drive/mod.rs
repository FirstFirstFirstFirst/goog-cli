pub mod error;
mod folder_upload;
mod local_tree;
mod metadata;
mod shared_drives;

pub use error::DriveError;
pub use folder_upload::{
    upload_folder, FolderUploadEvent, FolderUploadItem, FolderUploadItemKind, FolderUploadOptions,
    FolderUploadStatus,
};
pub use local_tree::{scan_local_folder, LocalEntry, LocalFile, LocalFolder, UnreadableEntry};
pub use metadata::{get_file_metadata, DriveFileMetadata, FileMetadataOptions};
pub use shared_drives::{list_shared_drives, ListSharedDrivesOptions, SharedDrive};

use bytes::Bytes;
use futures_util::{stream, StreamExt};
use reqwest::header::{CONTENT_LENGTH, CONTENT_RANGE, CONTENT_TYPE, LOCATION};
use std::path::{Path, PathBuf};

use reqwest::{Body, Method, Response, StatusCode};
use serde::{Deserialize, Serialize};
use tokio::io::{AsyncReadExt, AsyncSeekExt, AsyncWriteExt, SeekFrom};
use tokio_util::io::ReaderStream;
use url::Url;

use crate::auth::account::AccountStore;
use crate::auth::client::AuthClient;

pub const DRIVE_SCOPE: &str = "https://www.googleapis.com/auth/drive";
pub const DRIVE_SCOPES: &[&str] = &[DRIVE_SCOPE];
const DRIVE_FILES_URL: &str = "https://www.googleapis.com/drive/v3/files";
const DRIVE_UPLOAD_URL: &str = "https://www.googleapis.com/upload/drive/v3/files";
pub(super) const DRIVE_FILES_FIELDS: &str =
    "nextPageToken,files(id,name,parents,mimeType,modifiedTime)";
pub(super) const DRIVE_COMMENTS_FIELDS: &str = concat!(
    "nextPageToken,comments(",
    "id,kind,createdTime,modifiedTime,resolved,anchor,",
    "quotedFileContent(mimeType,value),",
    "author(displayName,kind,me,permissionId,photoLink,emailAddress),",
    "content,htmlContent,deleted,mentionedEmailAddresses,assigneeEmailAddress,replies(",
    "id,kind,createdTime,modifiedTime,action,",
    "author(displayName,kind,me,permissionId,photoLink,emailAddress),",
    "content,htmlContent,deleted,mentionedEmailAddresses))"
);
pub(super) const DRIVE_COMMENT_REPLY_FIELDS: &str = concat!(
    "id,kind,createdTime,modifiedTime,action,",
    "author(displayName,kind,me,permissionId,photoLink,emailAddress),",
    "content,htmlContent,deleted"
);
pub(super) const DRIVE_COMMENT_MUTATION_FIELDS: &str = concat!(
    "id,kind,createdTime,modifiedTime,",
    "author(displayName,kind,me,permissionId,photoLink,emailAddress),",
    "content,htmlContent,deleted"
);
pub(crate) const DRIVE_FOLDER_MIME_TYPE: &str = "application/vnd.google-apps.folder";
pub(crate) const GOOGLE_DOC_MIME_TYPE: &str = "application/vnd.google-apps.document";
pub(crate) const GOOGLE_SHEET_MIME_TYPE: &str = "application/vnd.google-apps.spreadsheet";
pub(crate) const GOOGLE_SLIDES_MIME_TYPE: &str = "application/vnd.google-apps.presentation";
const UPLOAD_RESPONSE_FIELDS: &str = "id,webViewLink";
const UPDATED_FILE_FIELDS: &str =
    "id,name,mimeType,modifiedTime,version,md5Checksum,size,headRevisionId,webViewLink";
const REVISIONS_FIELDS: &str =
    "nextPageToken,revisions(id,modifiedTime,originalFilename,size,md5Checksum,keepForever)";
const REVISIONS_PAGE_SIZE: &str = "200";
const GOOGLE_APPS_MIME_TYPE_PREFIX: &str = "application/vnd.google-apps.";
const CREATE_FILE_RESPONSE_FIELDS: &str = "id,webViewLink";
const CONVERT_FILE_RESPONSE_FIELDS: &str = "id,webViewLink";
pub(super) const MULTIPART_UPLOAD_LIMIT_BYTES: u64 = 5 * 1024 * 1024;
pub(super) const RESUMABLE_CHUNK_SIZE_BYTES: usize = 5 * 1024 * 1024;
const DEFAULT_UPLOAD_MIME_TYPE: &str = "application/octet-stream";
const JSON_CONTENT_TYPE: &str = "application/json; charset=UTF-8";
const MULTIPART_UPLOAD_BOUNDARY: &str = "goog-drive-upload-boundary";
const UPLOAD_CONTENT_TYPE_HEADER: &str = "X-Upload-Content-Type";
const UPLOAD_CONTENT_LENGTH_HEADER: &str = "X-Upload-Content-Length";
const DEFAULT_MAX_EXPORT_BYTES: usize = 10 * 1024 * 1024;

#[derive(Debug, Clone, Copy)]
enum UploadType {
    Multipart,
    Resumable,
}

impl UploadType {
    fn as_query_value(self) -> &'static str {
        match self {
            Self::Multipart => "multipart",
            Self::Resumable => "resumable",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DriveFile {
    pub name: String,
    pub id: String,
    #[serde(default, rename(serialize = "parentIds", deserialize = "parents"))]
    pub parent_ids: Vec<String>,
    #[serde(rename = "mimeType")]
    pub mime_type: String,
    #[serde(rename = "modifiedTime")]
    pub modified_time: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct FilesPage {
    #[serde(default)]
    pub files: Vec<DriveFile>,
    #[serde(rename = "nextPageToken")]
    pub next_page_token: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DriveCommentAuthor {
    #[serde(rename = "displayName", skip_serializing_if = "Option::is_none")]
    pub display_name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub me: Option<bool>,
    #[serde(rename = "permissionId", skip_serializing_if = "Option::is_none")]
    pub permission_id: Option<String>,
    #[serde(rename = "photoLink", skip_serializing_if = "Option::is_none")]
    pub photo_link: Option<String>,
    #[serde(rename = "emailAddress", skip_serializing_if = "Option::is_none")]
    pub email_address: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DriveQuotedFileContent {
    #[serde(rename = "mimeType", skip_serializing_if = "Option::is_none")]
    pub mime_type: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub value: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DriveCommentReply {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub action: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub author: Option<DriveCommentAuthor>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub content: Option<String>,
    #[serde(rename = "createdTime", skip_serializing_if = "Option::is_none")]
    pub created_time: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub deleted: Option<bool>,
    #[serde(rename = "htmlContent", skip_serializing_if = "Option::is_none")]
    pub html_content: Option<String>,
    pub id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
    #[serde(
        rename = "mentionedEmailAddresses",
        skip_serializing_if = "Option::is_none"
    )]
    pub mentioned_email_addresses: Option<Vec<String>>,
    #[serde(rename = "modifiedTime", skip_serializing_if = "Option::is_none")]
    pub modified_time: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DriveComment {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub anchor: Option<String>,
    #[serde(
        rename = "assigneeEmailAddress",
        skip_serializing_if = "Option::is_none"
    )]
    pub assignee_email_address: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub author: Option<DriveCommentAuthor>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub content: Option<String>,
    #[serde(rename = "createdTime", skip_serializing_if = "Option::is_none")]
    pub created_time: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub deleted: Option<bool>,
    #[serde(rename = "htmlContent", skip_serializing_if = "Option::is_none")]
    pub html_content: Option<String>,
    pub id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
    #[serde(
        rename = "mentionedEmailAddresses",
        skip_serializing_if = "Option::is_none"
    )]
    pub mentioned_email_addresses: Option<Vec<String>>,
    #[serde(rename = "modifiedTime", skip_serializing_if = "Option::is_none")]
    pub modified_time: Option<String>,
    #[serde(rename = "quotedFileContent", skip_serializing_if = "Option::is_none")]
    pub quoted_file_content: Option<DriveQuotedFileContent>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub replies: Option<Vec<DriveCommentReply>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub resolved: Option<bool>,
}

#[derive(Debug, Deserialize)]
struct CommentsPage {
    #[serde(default)]
    comments: Vec<DriveComment>,
    #[serde(rename = "nextPageToken")]
    next_page_token: Option<String>,
}

#[derive(Debug, Serialize)]
struct CommentContentRequest<'a> {
    content: &'a str,
}

#[derive(Debug, Serialize)]
struct ResolveCommentRequest<'a> {
    action: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    content: Option<&'a str>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DownloadedFile {
    pub path: PathBuf,
    pub bytes: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GoogleFileExportFormat {
    Word,
    Excel,
    PowerPoint,
    Pdf,
}

impl GoogleFileExportFormat {
    fn mime_type(self) -> &'static str {
        match self {
            Self::Word => "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
            Self::Excel => "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
            Self::PowerPoint => {
                "application/vnd.openxmlformats-officedocument.presentationml.presentation"
            }
            Self::Pdf => "application/pdf",
        }
    }

    fn has_valid_signature(self, signature: &[u8]) -> bool {
        match self {
            Self::Word | Self::Excel | Self::PowerPoint => signature.starts_with(b"PK\x03\x04"),
            Self::Pdf => signature.starts_with(b"%PDF-"),
        }
    }

    fn display_name(self) -> &'static str {
        match self {
            Self::Word => "Word",
            Self::Excel => "Excel",
            Self::PowerPoint => "PowerPoint",
            Self::Pdf => "PDF",
        }
    }

    fn file_extension(self) -> &'static str {
        match self {
            Self::Word => "docx",
            Self::Excel => "xlsx",
            Self::PowerPoint => "pptx",
            Self::Pdf => "pdf",
        }
    }

    fn for_google_mime_type(mime_type: &str) -> Option<Self> {
        match mime_type {
            GOOGLE_DOC_MIME_TYPE => Some(Self::Word),
            GOOGLE_SHEET_MIME_TYPE => Some(Self::Excel),
            GOOGLE_SLIDES_MIME_TYPE => Some(Self::PowerPoint),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct UploadedFile {
    pub id: String,
    #[serde(rename = "webViewLink")]
    pub web_view_link: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdatedFile {
    pub id: String,
    pub name: String,
    pub mime_type: String,
    pub modified_time: String,
    pub version: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub md5_checksum: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub head_revision_id: Option<String>,
    pub web_view_link: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DriveRevision {
    pub id: String,
    pub modified_time: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub original_filename: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub md5_checksum: Option<String>,
    #[serde(default)]
    pub keep_forever: bool,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RevisionsPage {
    #[serde(default)]
    revisions: Vec<DriveRevision>,
    next_page_token: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct CreatedFile {
    pub id: String,
    #[serde(rename = "webViewLink")]
    pub web_view_link: String,
}

/// The kind of empty file `create_file` makes inside a Drive folder.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CreatedFileKind {
    Folder,
    Document,
    Spreadsheet,
    Presentation,
}

impl CreatedFileKind {
    fn mime_type(self) -> &'static str {
        match self {
            Self::Folder => DRIVE_FOLDER_MIME_TYPE,
            Self::Document => GOOGLE_DOC_MIME_TYPE,
            Self::Spreadsheet => GOOGLE_SHEET_MIME_TYPE,
            Self::Presentation => GOOGLE_SLIDES_MIME_TYPE,
        }
    }

    /// The noun used for this kind in messages.
    pub fn label(self) -> &'static str {
        match self {
            Self::Folder => "Google Drive folder",
            Self::Document => "Google Docs Document",
            Self::Spreadsheet => "Google Sheets Spreadsheet",
            Self::Presentation => "Google Slides presentation",
        }
    }

    /// The link to print for a created file. Native files use their editor's
    /// edit URL, the same link the create commands print without a folder.
    pub fn link(self, file: &CreatedFile) -> String {
        match self {
            Self::Folder => file.web_view_link.clone(),
            Self::Document => format!("https://docs.google.com/document/d/{}/edit", file.id),
            Self::Spreadsheet => format!("https://docs.google.com/spreadsheets/d/{}/edit", file.id),
            Self::Presentation => {
                format!("https://docs.google.com/presentation/d/{}/edit", file.id)
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct OfficeConversionResult {
    pub id: String,
    #[serde(rename = "webViewLink")]
    pub web_view_link: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OfficeConversionTarget {
    Document,
    Spreadsheet,
}

impl OfficeConversionTarget {
    fn mime_type(self) -> &'static str {
        match self {
            Self::Document => GOOGLE_DOC_MIME_TYPE,
            Self::Spreadsheet => GOOGLE_SHEET_MIME_TYPE,
        }
    }
}

#[derive(Debug, Clone)]
pub struct OfficeConversionOptions {
    pub file_id: String,
    pub target: OfficeConversionTarget,
    pub folder: Option<String>,
    files_url: String,
}

impl OfficeConversionOptions {
    pub fn new(file_id: impl Into<String>, target: OfficeConversionTarget) -> Self {
        Self {
            file_id: file_id.into(),
            target,
            folder: None,
            files_url: DRIVE_FILES_URL.to_string(),
        }
    }

    pub fn with_folder(mut self, folder: impl Into<String>) -> Self {
        self.folder = Some(folder.into());
        self
    }

    #[cfg(test)]
    pub(super) fn with_files_url(mut self, files_url: impl Into<String>) -> Self {
        self.files_url = files_url.into();
        self
    }

    fn request_url(&self) -> Result<Url, DriveError> {
        let mut url = Url::parse(&self.files_url)?;
        url.path_segments_mut()
            .map_err(|_| {
                DriveError::InvalidResponse("Google Drive API URL cannot be a base".into())
            })?
            .push(&self.file_id)
            .push("copy");
        url.query_pairs_mut()
            .append_pair("fields", CONVERT_FILE_RESPONSE_FIELDS)
            .append_pair("supportsAllDrives", "true");
        Ok(url)
    }
}

#[derive(Debug, Clone)]
pub struct CreateFileOptions {
    pub kind: CreatedFileKind,
    pub name: String,
    pub parent_folder: String,
    files_url: String,
}

impl CreateFileOptions {
    pub fn new(
        kind: CreatedFileKind,
        name: impl Into<String>,
        parent_folder: impl Into<String>,
    ) -> Self {
        Self {
            kind,
            name: name.into(),
            parent_folder: parent_folder.into(),
            files_url: DRIVE_FILES_URL.to_string(),
        }
    }

    pub(super) fn with_files_url(mut self, files_url: impl Into<String>) -> Self {
        self.files_url = files_url.into();
        self
    }

    fn request_url(&self) -> Result<Url, DriveError> {
        let mut url = Url::parse(&self.files_url)?;
        url.query_pairs_mut()
            .append_pair("fields", CREATE_FILE_RESPONSE_FIELDS)
            .append_pair("supportsAllDrives", "true");
        Ok(url)
    }
}

#[derive(Debug, Clone)]
pub struct UploadFileOptions {
    pub path: PathBuf,
    pub folder: Option<String>,
    mime_type: String,
    upload_url: String,
}

impl UploadFileOptions {
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self {
            path: path.into(),
            folder: None,
            mime_type: DEFAULT_UPLOAD_MIME_TYPE.to_string(),
            upload_url: DRIVE_UPLOAD_URL.to_string(),
        }
    }

    pub fn with_folder(mut self, folder: impl Into<String>) -> Self {
        self.folder = Some(folder.into());
        self
    }

    pub fn with_mime_type(mut self, mime_type: impl Into<String>) -> Self {
        self.mime_type = mime_type.into();
        self
    }

    pub(super) fn with_upload_url(mut self, upload_url: impl Into<String>) -> Self {
        self.upload_url = upload_url.into();
        self
    }

    fn request_url(&self) -> Result<Url, DriveError> {
        let mut url = Url::parse(&self.upload_url)?;
        url.query_pairs_mut()
            .append_pair("fields", UPLOAD_RESPONSE_FIELDS)
            .append_pair("supportsAllDrives", "true");
        Ok(url)
    }
}

#[derive(Debug, Clone)]
pub struct UpdateFileContentOptions {
    pub file_id: String,
    pub path: PathBuf,
    pub name: Option<String>,
    pub mime_type: Option<String>,
    pub expected_modified_time: Option<String>,
    pub expected_md5_checksum: Option<String>,
    files_url: String,
    upload_url: String,
}

impl UpdateFileContentOptions {
    pub fn new(file_id: impl Into<String>, path: impl Into<PathBuf>) -> Self {
        Self {
            file_id: file_id.into(),
            path: path.into(),
            name: None,
            mime_type: None,
            expected_modified_time: None,
            expected_md5_checksum: None,
            files_url: DRIVE_FILES_URL.to_string(),
            upload_url: DRIVE_UPLOAD_URL.to_string(),
        }
    }

    pub fn with_name(mut self, name: impl Into<String>) -> Self {
        self.name = Some(name.into());
        self
    }

    pub fn with_mime_type(mut self, mime_type: impl Into<String>) -> Self {
        self.mime_type = Some(mime_type.into());
        self
    }

    pub fn with_expected_modified_time(mut self, modified_time: impl Into<String>) -> Self {
        self.expected_modified_time = Some(modified_time.into());
        self
    }

    pub fn with_expected_md5_checksum(mut self, md5_checksum: impl Into<String>) -> Self {
        self.expected_md5_checksum = Some(md5_checksum.into());
        self
    }

    #[cfg(test)]
    pub(super) fn with_files_url(mut self, files_url: impl Into<String>) -> Self {
        self.files_url = files_url.into();
        self
    }

    #[cfg(test)]
    pub(super) fn with_upload_url(mut self, upload_url: impl Into<String>) -> Self {
        self.upload_url = upload_url.into();
        self
    }

    fn metadata_url(&self) -> Result<Url, DriveError> {
        file_resource_url(&self.files_url, &self.file_id)
    }

    fn request_url(&self) -> Result<Url, DriveError> {
        file_resource_url(&self.upload_url, &self.file_id)
    }
}

fn file_resource_url(base_url: &str, file_id: &str) -> Result<Url, DriveError> {
    let mut url = Url::parse(base_url)?;
    url.path_segments_mut()
        .map_err(|_| DriveError::InvalidResponse("Google Drive API URL cannot be a base".into()))?
        .push(file_id);
    url.query_pairs_mut()
        .append_pair("fields", UPDATED_FILE_FIELDS)
        .append_pair("supportsAllDrives", "true");
    Ok(url)
}

#[derive(Debug, Clone)]
pub struct DriveFileOperationOptions {
    pub file_id: String,
    files_url: String,
}

impl DriveFileOperationOptions {
    pub fn new(file_id: impl Into<String>) -> Self {
        Self {
            file_id: file_id.into(),
            files_url: DRIVE_FILES_URL.to_string(),
        }
    }

    pub(super) fn with_files_url(mut self, files_url: impl Into<String>) -> Self {
        self.files_url = files_url.into();
        self
    }

    fn file_url(&self) -> Result<Url, DriveError> {
        let mut url = Url::parse(&self.files_url)?;
        url.path_segments_mut()
            .map_err(|_| {
                DriveError::InvalidResponse("Google Drive API URL cannot be a base".into())
            })?
            .push(&self.file_id);
        url.query_pairs_mut()
            .append_pair("supportsAllDrives", "true");
        Ok(url)
    }

    fn revisions_url(&self, page_token: Option<&str>) -> Result<Url, DriveError> {
        let mut url = Url::parse(&self.files_url)?;
        url.path_segments_mut()
            .map_err(|_| {
                DriveError::InvalidResponse("Google Drive API URL cannot be a base".into())
            })?
            .push(&self.file_id)
            .push("revisions");
        {
            let mut query = url.query_pairs_mut();
            query
                .append_pair("fields", REVISIONS_FIELDS)
                .append_pair("pageSize", REVISIONS_PAGE_SIZE);
            if let Some(page_token) = page_token {
                query.append_pair("pageToken", page_token);
            }
        }
        Ok(url)
    }

    fn permissions_url(&self) -> Result<Url, DriveError> {
        let mut url = self.file_url()?;
        url.path_segments_mut()
            .map_err(|_| {
                DriveError::InvalidResponse("Google Drive API URL cannot be a base".into())
            })?
            .push("permissions");
        Ok(url)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct MovedFile {
    pub id: String,
    #[serde(default, rename = "parents")]
    pub parent_ids: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct MoveFileOptions {
    pub file_id: String,
    pub destination_folder_id: String,
    files_url: String,
}

impl MoveFileOptions {
    pub fn new(file_id: impl Into<String>, destination_folder_id: impl Into<String>) -> Self {
        Self {
            file_id: file_id.into(),
            destination_folder_id: destination_folder_id.into(),
            files_url: DRIVE_FILES_URL.to_string(),
        }
    }

    pub(super) fn with_files_url(mut self, files_url: impl Into<String>) -> Self {
        self.files_url = files_url.into();
        self
    }

    fn file_url(&self) -> Result<Url, DriveError> {
        let mut url = Url::parse(&self.files_url)?;
        url.path_segments_mut()
            .map_err(|_| {
                DriveError::InvalidResponse("Google Drive API URL cannot be a base".into())
            })?
            .push(&self.file_id);
        url.query_pairs_mut()
            .append_pair("supportsAllDrives", "true");
        Ok(url)
    }
}

#[derive(Debug, Clone)]
pub struct DownloadFileOptions {
    pub file_id: String,
    pub output: Option<PathBuf>,
    files_url: String,
}

impl DownloadFileOptions {
    pub fn new(file_id: impl Into<String>) -> Self {
        Self {
            file_id: file_id.into(),
            output: None,
            files_url: DRIVE_FILES_URL.to_string(),
        }
    }

    pub fn with_output(mut self, output: impl Into<PathBuf>) -> Self {
        self.output = Some(output.into());
        self
    }

    pub(super) fn with_files_url(mut self, files_url: impl Into<String>) -> Self {
        self.files_url = files_url.into();
        self
    }

    fn metadata_url(&self) -> Result<Url, DriveError> {
        let mut url = self.file_url()?;
        url.query_pairs_mut().append_pair("fields", "name,mimeType");
        Ok(url)
    }

    fn media_url(&self) -> Result<Url, DriveError> {
        let mut url = self.file_url()?;
        url.query_pairs_mut().append_pair("alt", "media");
        Ok(url)
    }

    fn file_url(&self) -> Result<Url, DriveError> {
        let mut url = Url::parse(&self.files_url)?;
        url.path_segments_mut()
            .map_err(|_| {
                DriveError::InvalidResponse("Google Drive API URL cannot be a base".into())
            })?
            .push(&self.file_id);
        url.query_pairs_mut()
            .append_pair("supportsAllDrives", "true");
        Ok(url)
    }
}

#[derive(Debug, Clone)]
pub struct ExportGoogleFileOptions {
    pub file_id: String,
    pub format: GoogleFileExportFormat,
    pub output: PathBuf,
    max_download_bytes: usize,
    files_url: String,
}

impl ExportGoogleFileOptions {
    pub fn new(
        file_id: impl Into<String>,
        format: GoogleFileExportFormat,
        output: impl Into<PathBuf>,
    ) -> Self {
        Self {
            file_id: file_id.into(),
            format,
            output: output.into(),
            max_download_bytes: DEFAULT_MAX_EXPORT_BYTES,
            files_url: DRIVE_FILES_URL.to_string(),
        }
    }

    pub fn with_max_download_bytes(mut self, max_download_bytes: usize) -> Self {
        self.max_download_bytes = max_download_bytes;
        self
    }

    pub(crate) fn with_files_url(mut self, files_url: impl Into<String>) -> Self {
        self.files_url = files_url.into();
        self
    }

    fn export_url(&self) -> Result<Url, DriveError> {
        let mut url = Url::parse(&self.files_url)?;
        url.path_segments_mut()
            .map_err(|_| {
                DriveError::InvalidResponse("Google Drive API URL cannot be a base".into())
            })?
            .push(&self.file_id)
            .push("export");
        url.query_pairs_mut()
            .append_pair("mimeType", self.format.mime_type());
        Ok(url)
    }
}

#[derive(Debug, Deserialize)]
struct FileMetadata {
    name: String,
    #[serde(rename = "mimeType")]
    mime_type: String,
}

#[derive(Debug, Deserialize)]
struct FileParents {
    #[serde(default)]
    parents: Vec<String>,
}

#[derive(Debug, Serialize)]
struct UploadMetadata {
    name: String,
    #[serde(rename = "mimeType")]
    mime_type: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    parents: Option<Vec<String>>,
}

#[derive(Debug, Serialize)]
struct UpdateFileContentMetadata<'a> {
    #[serde(skip_serializing_if = "Option::is_none")]
    name: Option<&'a str>,
    #[serde(rename = "mimeType")]
    mime_type: &'a str,
}

#[derive(Debug, Serialize)]
struct CreateFileMetadata<'a> {
    name: &'a str,
    #[serde(rename = "mimeType")]
    mime_type: &'static str,
    parents: [&'a str; 1],
}

#[derive(Debug, Serialize)]
struct ConvertFileMetadata<'a> {
    #[serde(rename = "mimeType")]
    mime_type: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    parents: Option<[&'a str; 1]>,
}

#[derive(Debug, Clone)]
pub struct ListFilesOptions {
    pub page_size: u32,
    pub page_token: Option<String>,
    pub folder: Option<String>,
    name_contains: Option<String>,
    show_all: bool,
    mode: ListFilesMode,
    files_url: String,
}

#[derive(Debug, Clone)]
pub struct ListCommentsOptions {
    pub file_id: String,
    open_only: bool,
    files_url: String,
}

impl ListCommentsOptions {
    pub fn new(file_id: impl Into<String>) -> Self {
        Self {
            file_id: file_id.into(),
            open_only: false,
            files_url: DRIVE_FILES_URL.to_string(),
        }
    }

    pub fn with_open_only(mut self) -> Self {
        self.open_only = true;
        self
    }

    #[cfg(test)]
    pub(super) fn with_files_url(mut self, files_url: impl Into<String>) -> Self {
        self.files_url = files_url.into();
        self
    }

    fn request_url(&self, page_token: Option<&str>) -> Result<Url, DriveError> {
        let mut url = Url::parse(&self.files_url)?;
        url.path_segments_mut()
            .map_err(|_| {
                DriveError::InvalidResponse("Google Drive API URL cannot be a base".into())
            })?
            .push(&self.file_id)
            .push("comments");
        {
            let mut query = url.query_pairs_mut();
            query
                .append_pair("pageSize", "100")
                .append_pair("includeDeleted", "false")
                .append_pair("fields", DRIVE_COMMENTS_FIELDS);
            if let Some(page_token) = page_token {
                query.append_pair("pageToken", page_token);
            }
        }
        Ok(url)
    }
}

#[derive(Debug, Clone)]
pub struct CreateCommentOptions {
    pub file_id: String,
    pub content: String,
    files_url: String,
}

impl CreateCommentOptions {
    pub fn new(file_id: impl Into<String>, content: impl Into<String>) -> Self {
        Self {
            file_id: file_id.into(),
            content: content.into(),
            files_url: DRIVE_FILES_URL.to_string(),
        }
    }

    #[cfg(test)]
    pub(super) fn with_files_url(mut self, files_url: impl Into<String>) -> Self {
        self.files_url = files_url.into();
        self
    }

    fn request_url(&self) -> Result<Url, DriveError> {
        let mut url = Url::parse(&self.files_url)?;
        url.path_segments_mut()
            .map_err(|_| {
                DriveError::InvalidResponse("Google Drive API URL cannot be a base".into())
            })?
            .push(&self.file_id)
            .push("comments");
        url.query_pairs_mut()
            .append_pair("fields", DRIVE_COMMENT_MUTATION_FIELDS);
        Ok(url)
    }
}

#[derive(Debug, Clone)]
pub struct CreateCommentReplyOptions {
    pub file_id: String,
    pub comment_id: String,
    pub text: String,
    files_url: String,
}

#[derive(Debug, Clone)]
pub struct UpdateCommentOptions {
    pub file_id: String,
    pub comment_id: String,
    pub content: String,
    files_url: String,
}

#[derive(Debug, Clone)]
pub struct DeleteCommentOptions {
    pub file_id: String,
    pub comment_id: String,
    files_url: String,
}

#[derive(Debug, Clone)]
pub struct ResolveCommentOptions {
    pub file_id: String,
    pub comment_id: String,
    pub content: Option<String>,
    files_url: String,
}

impl ResolveCommentOptions {
    pub fn new(file_id: impl Into<String>, comment_id: impl Into<String>) -> Self {
        Self {
            file_id: file_id.into(),
            comment_id: comment_id.into(),
            content: None,
            files_url: DRIVE_FILES_URL.to_string(),
        }
    }

    pub fn with_content(mut self, content: impl Into<String>) -> Self {
        self.content = Some(content.into());
        self
    }

    #[cfg(test)]
    pub(super) fn with_files_url(mut self, files_url: impl Into<String>) -> Self {
        self.files_url = files_url.into();
        self
    }

    fn request_url(&self) -> Result<Url, DriveError> {
        let mut url = Url::parse(&self.files_url)?;
        url.path_segments_mut()
            .map_err(|_| {
                DriveError::InvalidResponse("Google Drive API URL cannot be a base".into())
            })?
            .push(&self.file_id)
            .push("comments")
            .push(&self.comment_id)
            .push("replies");
        url.query_pairs_mut()
            .append_pair("fields", DRIVE_COMMENT_REPLY_FIELDS);
        Ok(url)
    }
}

impl DeleteCommentOptions {
    pub fn new(file_id: impl Into<String>, comment_id: impl Into<String>) -> Self {
        Self {
            file_id: file_id.into(),
            comment_id: comment_id.into(),
            files_url: DRIVE_FILES_URL.to_string(),
        }
    }

    #[cfg(test)]
    pub(super) fn with_files_url(mut self, files_url: impl Into<String>) -> Self {
        self.files_url = files_url.into();
        self
    }

    fn request_url(&self) -> Result<Url, DriveError> {
        let mut url = Url::parse(&self.files_url)?;
        url.path_segments_mut()
            .map_err(|_| {
                DriveError::InvalidResponse("Google Drive API URL cannot be a base".into())
            })?
            .push(&self.file_id)
            .push("comments")
            .push(&self.comment_id);
        Ok(url)
    }
}

impl UpdateCommentOptions {
    pub fn new(
        file_id: impl Into<String>,
        comment_id: impl Into<String>,
        content: impl Into<String>,
    ) -> Self {
        Self {
            file_id: file_id.into(),
            comment_id: comment_id.into(),
            content: content.into(),
            files_url: DRIVE_FILES_URL.to_string(),
        }
    }

    #[cfg(test)]
    pub(super) fn with_files_url(mut self, files_url: impl Into<String>) -> Self {
        self.files_url = files_url.into();
        self
    }

    fn request_url(&self) -> Result<Url, DriveError> {
        let mut url = Url::parse(&self.files_url)?;
        url.path_segments_mut()
            .map_err(|_| {
                DriveError::InvalidResponse("Google Drive API URL cannot be a base".into())
            })?
            .push(&self.file_id)
            .push("comments")
            .push(&self.comment_id);
        url.query_pairs_mut()
            .append_pair("fields", DRIVE_COMMENT_MUTATION_FIELDS);
        Ok(url)
    }
}

impl CreateCommentReplyOptions {
    pub fn new(
        file_id: impl Into<String>,
        comment_id: impl Into<String>,
        text: impl Into<String>,
    ) -> Self {
        Self {
            file_id: file_id.into(),
            comment_id: comment_id.into(),
            text: text.into(),
            files_url: DRIVE_FILES_URL.to_string(),
        }
    }

    #[cfg(test)]
    pub(super) fn with_files_url(mut self, files_url: impl Into<String>) -> Self {
        self.files_url = files_url.into();
        self
    }

    fn request_url(&self) -> Result<Url, DriveError> {
        let mut url = Url::parse(&self.files_url)?;
        url.path_segments_mut()
            .map_err(|_| {
                DriveError::InvalidResponse("Google Drive API URL cannot be a base".into())
            })?
            .push(&self.file_id)
            .push("comments")
            .push(&self.comment_id)
            .push("replies");
        url.query_pairs_mut()
            .append_pair("fields", DRIVE_COMMENT_REPLY_FIELDS);
        Ok(url)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ListFilesMode {
    Files,
    Folders,
    Browse,
    Docs,
    Sheets,
    Slides,
}

impl ListFilesOptions {
    pub fn new(page_size: u32) -> Self {
        Self {
            page_size,
            page_token: None,
            folder: None,
            name_contains: None,
            show_all: false,
            mode: ListFilesMode::Files,
            files_url: DRIVE_FILES_URL.to_string(),
        }
    }

    pub fn folders(page_size: u32) -> Self {
        Self {
            mode: ListFilesMode::Folders,
            ..Self::new(page_size)
        }
    }

    pub fn browse(page_size: u32) -> Self {
        Self {
            mode: ListFilesMode::Browse,
            ..Self::new(page_size)
        }
    }

    pub fn docs(page_size: u32) -> Self {
        Self {
            mode: ListFilesMode::Docs,
            ..Self::new(page_size)
        }
    }

    pub fn sheets(page_size: u32) -> Self {
        Self {
            mode: ListFilesMode::Sheets,
            ..Self::new(page_size)
        }
    }

    pub fn slides(page_size: u32) -> Self {
        Self {
            mode: ListFilesMode::Slides,
            ..Self::new(page_size)
        }
    }

    pub fn with_page_token(mut self, page_token: impl Into<String>) -> Self {
        self.page_token = Some(page_token.into());
        self
    }

    pub fn with_folder(mut self, folder: impl Into<String>) -> Self {
        self.folder = Some(folder.into());
        self
    }

    pub fn with_show_all(mut self) -> Self {
        self.show_all = true;
        self
    }

    /// Keeps only items whose name contains this text. Without a folder, the
    /// search covers My Drive, shared drives and items shared with the account.
    pub fn with_name_contains(mut self, name: impl Into<String>) -> Self {
        self.name_contains = Some(name.into());
        self
    }

    pub(super) fn with_files_url(mut self, files_url: impl Into<String>) -> Self {
        self.files_url = files_url.into();
        self
    }

    fn request_url(&self) -> Result<Url, DriveError> {
        let mut url = Url::parse(&self.files_url)?;
        {
            let mut query = url.query_pairs_mut();
            query
                .append_pair("pageSize", &self.page_size.to_string())
                .append_pair("orderBy", self.mode.order_by())
                .append_pair("fields", DRIVE_FILES_FIELDS)
                .append_pair("q", &self.query())
                .append_pair("supportsAllDrives", "true")
                .append_pair("includeItemsFromAllDrives", "true")
                .append_pair("corpora", "allDrives");
            if let Some(page_token) = &self.page_token {
                query.append_pair("pageToken", page_token);
            }
        }
        Ok(url)
    }

    fn query(&self) -> String {
        let mut filters = Vec::new();
        if let Some(parent_filter) = self.parent_filter() {
            filters.push(parent_filter);
        }
        if let Some(name) = &self.name_contains {
            filters.push(format!("name contains '{}'", escape_query_literal(name)));
        }
        if let Some(mime_type_filter) = self.mode.mime_type_filter() {
            filters.push(mime_type_filter);
        }
        if !self.show_all {
            filters.push("trashed = false".into());
        }
        filters.join(" and ")
    }

    fn parent_filter(&self) -> Option<String> {
        match (self.mode, self.folder.as_deref()) {
            (_, Some(folder)) => Some(parent_query_filter(folder)),
            (_, None) if self.name_contains.is_some() => None,
            (ListFilesMode::Folders, None) => Some(parent_query_filter("root")),
            (ListFilesMode::Browse, None) => Some(parent_query_filter("root")),
            (
                ListFilesMode::Files
                | ListFilesMode::Docs
                | ListFilesMode::Sheets
                | ListFilesMode::Slides,
                None,
            ) => None,
        }
    }
}

impl ListFilesMode {
    fn mime_type_filter(self) -> Option<String> {
        match self {
            Self::Files => Some(format!("mimeType != '{DRIVE_FOLDER_MIME_TYPE}'")),
            Self::Folders => Some(format!("mimeType = '{DRIVE_FOLDER_MIME_TYPE}'")),
            Self::Browse => None,
            Self::Docs => Some(format!("mimeType = '{GOOGLE_DOC_MIME_TYPE}'")),
            Self::Sheets => Some(format!("mimeType = '{GOOGLE_SHEET_MIME_TYPE}'")),
            Self::Slides => Some(format!("mimeType = '{GOOGLE_SLIDES_MIME_TYPE}'")),
        }
    }

    fn order_by(self) -> &'static str {
        match self {
            Self::Browse => "name",
            Self::Files | Self::Folders | Self::Docs | Self::Sheets | Self::Slides => {
                "modifiedTime desc"
            }
        }
    }
}

fn escape_query_literal(value: &str) -> String {
    value.replace('\\', "\\\\").replace('\'', "\\'")
}

fn parent_query_filter(parent_id: &str) -> String {
    format!("'{}' in parents", escape_query_literal(parent_id))
}

pub async fn list_files<S: AccountStore>(
    client: &AuthClient<'_, S>,
    options: &ListFilesOptions,
) -> Result<FilesPage, DriveError> {
    let url = options.request_url()?;
    let response = client
        .send_with_scopes(client.get(url), DRIVE_SCOPES)
        .await
        .map_err(DriveError::Auth)?;

    parse_files_response(response).await
}

pub async fn list_comments<S: AccountStore>(
    client: &AuthClient<'_, S>,
    options: &ListCommentsOptions,
) -> Result<Vec<DriveComment>, DriveError> {
    let mut comments = Vec::new();
    let mut page_token = None;

    loop {
        let response = client
            .send_with_scopes(
                client.get(options.request_url(page_token.as_deref())?),
                DRIVE_SCOPES,
            )
            .await
            .map_err(DriveError::Auth)?;
        let response = ensure_success_response(response).await?;
        let mut page = response
            .json::<CommentsPage>()
            .await
            .map_err(|error| DriveError::InvalidResponse(error.to_string()))?;
        if options.open_only {
            page.comments
                .retain(|comment| comment.resolved != Some(true));
        }
        comments.append(&mut page.comments);
        match page.next_page_token {
            Some(token) => page_token = Some(token),
            None => return Ok(comments),
        }
    }
}

pub async fn create_comment<S: AccountStore>(
    client: &AuthClient<'_, S>,
    options: &CreateCommentOptions,
) -> Result<DriveComment, DriveError> {
    let body = CommentContentRequest {
        content: &options.content,
    };
    let response = client
        .send_with_scopes(
            client.post(options.request_url()?).json(&body),
            DRIVE_SCOPES,
        )
        .await
        .map_err(DriveError::Auth)?;
    let response = ensure_success_response(response).await?;
    response
        .json::<DriveComment>()
        .await
        .map_err(|error| DriveError::InvalidResponse(error.to_string()))
}

pub async fn create_comment_reply<S: AccountStore>(
    client: &AuthClient<'_, S>,
    options: &CreateCommentReplyOptions,
) -> Result<DriveCommentReply, DriveError> {
    let body = CommentContentRequest {
        content: &options.text,
    };
    let response = client
        .send_with_scopes(
            client.post(options.request_url()?).json(&body),
            DRIVE_SCOPES,
        )
        .await
        .map_err(DriveError::Auth)?;
    let response = ensure_success_response(response).await?;
    response
        .json::<DriveCommentReply>()
        .await
        .map_err(|error| DriveError::InvalidResponse(error.to_string()))
}

pub async fn update_comment<S: AccountStore>(
    client: &AuthClient<'_, S>,
    options: &UpdateCommentOptions,
) -> Result<DriveComment, DriveError> {
    let body = CommentContentRequest {
        content: &options.content,
    };
    let response = client
        .send_with_scopes(
            client
                .request(Method::PATCH, options.request_url()?)
                .json(&body),
            DRIVE_SCOPES,
        )
        .await
        .map_err(DriveError::Auth)?;
    let response = ensure_success_response(response).await?;
    response
        .json::<DriveComment>()
        .await
        .map_err(|error| DriveError::InvalidResponse(error.to_string()))
}

pub async fn delete_comment<S: AccountStore>(
    client: &AuthClient<'_, S>,
    options: &DeleteCommentOptions,
) -> Result<(), DriveError> {
    let response = client
        .send_with_scopes(client.delete(options.request_url()?), DRIVE_SCOPES)
        .await
        .map_err(DriveError::Auth)?;
    ensure_success_response(response).await?;
    Ok(())
}

pub async fn resolve_comment<S: AccountStore>(
    client: &AuthClient<'_, S>,
    options: &ResolveCommentOptions,
) -> Result<DriveCommentReply, DriveError> {
    let body = ResolveCommentRequest {
        action: "resolve",
        content: options.content.as_deref(),
    };
    let response = client
        .send_with_scopes(
            client.post(options.request_url()?).json(&body),
            DRIVE_SCOPES,
        )
        .await
        .map_err(DriveError::Auth)?;
    let response = ensure_success_response(response).await?;
    response
        .json::<DriveCommentReply>()
        .await
        .map_err(|error| DriveError::InvalidResponse(error.to_string()))
}

/// Creates an empty folder, Document, Spreadsheet or presentation directly
/// inside a Drive folder.
pub async fn create_file<S: AccountStore>(
    client: &AuthClient<'_, S>,
    options: &CreateFileOptions,
) -> Result<CreatedFile, DriveError> {
    let metadata = CreateFileMetadata {
        name: &options.name,
        mime_type: options.kind.mime_type(),
        parents: [&options.parent_folder],
    };
    let response = client
        .send_with_scopes(
            client.post(options.request_url()?).json(&metadata),
            DRIVE_SCOPES,
        )
        .await
        .map_err(DriveError::Auth)?;
    let response = ensure_success_response(response).await?;
    response
        .json::<CreatedFile>()
        .await
        .map_err(|error| DriveError::InvalidResponse(error.to_string()))
}

pub async fn move_file<S: AccountStore>(
    client: &AuthClient<'_, S>,
    options: &MoveFileOptions,
) -> Result<MovedFile, DriveError> {
    let mut parents_url = options.file_url()?;
    parents_url
        .query_pairs_mut()
        .append_pair("fields", "parents");
    let response = client
        .send_with_scopes(client.get(parents_url), DRIVE_SCOPES)
        .await
        .map_err(DriveError::Auth)?;
    let parents = ensure_success_response(response)
        .await?
        .json::<FileParents>()
        .await
        .map_err(|error| DriveError::InvalidResponse(error.to_string()))?;
    let parents_to_remove = parents
        .parents
        .iter()
        .filter(|parent_id| *parent_id != &options.destination_folder_id)
        .cloned()
        .collect::<Vec<_>>();
    if parents_to_remove.is_empty() && parents.parents.contains(&options.destination_folder_id) {
        return Ok(MovedFile {
            id: options.file_id.clone(),
            parent_ids: parents.parents,
        });
    }

    let mut move_url = options.file_url()?;
    {
        let mut query = move_url.query_pairs_mut();
        query
            .append_pair("addParents", &options.destination_folder_id)
            .append_pair("fields", "id,parents");
        if !parents_to_remove.is_empty() {
            query.append_pair("removeParents", &parents_to_remove.join(","));
        }
    }
    let response = client
        .send_with_scopes(
            client
                .request(Method::PATCH, move_url)
                .json(&serde_json::json!({})),
            DRIVE_SCOPES,
        )
        .await
        .map_err(DriveError::Auth)?;
    ensure_success_response(response)
        .await?
        .json::<MovedFile>()
        .await
        .map_err(|error| DriveError::InvalidResponse(error.to_string()))
}

pub async fn download<S, F>(
    client: &AuthClient<'_, S>,
    options: &DownloadFileOptions,
    mut progress: F,
) -> Result<DownloadedFile, DriveError>
where
    S: AccountStore,
    F: FnMut(u64),
{
    let metadata = fetch_metadata(client, options).await?;
    let export_format = GoogleFileExportFormat::for_google_mime_type(&metadata.mime_type);
    let path = match &options.output {
        Some(output) => output.clone(),
        None => std::env::current_dir()
            .map_err(DriveError::Io)?
            .join(portable_file_name(default_download_name(
                &metadata.name,
                export_format,
            ))),
    };

    if let Some(format) = export_format {
        let export_options = ExportGoogleFileOptions::new(&options.file_id, format, path)
            .with_files_url(&options.files_url);
        return export_google_file(client, &export_options, progress).await;
    }

    let response = client
        .send_with_scopes(client.get(options.media_url()?), DRIVE_SCOPES)
        .await
        .map_err(DriveError::Auth)?;

    let mut response = ensure_success_response(response).await?;
    let mut file = tokio::fs::File::create(&path)
        .await
        .map_err(DriveError::Io)?;
    let mut bytes = 0_u64;

    while let Some(chunk) = response.chunk().await.map_err(DriveError::Network)? {
        file.write_all(&chunk).await.map_err(DriveError::Io)?;
        bytes += chunk.len() as u64;
        progress(bytes);
    }

    file.flush().await.map_err(DriveError::Io)?;
    Ok(DownloadedFile { path, bytes })
}

fn default_download_name(name: &str, export_format: Option<GoogleFileExportFormat>) -> String {
    let Some(export_format) = export_format else {
        return name.to_string();
    };
    let extension = export_format.file_extension();
    if Path::new(name)
        .extension()
        .is_some_and(|value| value.eq_ignore_ascii_case(extension))
    {
        name.to_string()
    } else {
        format!("{name}.{extension}")
    }
}

/// Drive names are not constrained by local filesystem rules, so a name that is
/// fine to store in Drive can be impossible to create on disk.
#[cfg(not(windows))]
pub(super) fn portable_file_name(name: String) -> String {
    name
}

#[cfg(windows)]
const WINDOWS_RESERVED_STEMS: [&str; 22] = [
    "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8",
    "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
];

/// Rewrites a Drive name into a name Windows can create.
///
/// Does not enforce the 255-character component limit or `MAX_PATH`; a name long
/// enough to hit either still fails at creation time.
#[cfg(windows)]
pub(super) fn portable_file_name(name: String) -> String {
    let replaced: String = name
        .chars()
        .map(|character| match character {
            '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*' | '\u{0}'..='\u{1f}' => '_',
            character => character,
        })
        .collect();
    // Win32 silently strips trailing dots and spaces, so strip them here and
    // return the name that actually lands on disk.
    let trimmed = replaced.trim_end_matches(['.', ' ']);
    if trimmed.is_empty() {
        return "download".to_string();
    }
    let stem = trimmed.split('.').next().unwrap_or(trimmed);
    if WINDOWS_RESERVED_STEMS
        .iter()
        .any(|reserved| stem.eq_ignore_ascii_case(reserved))
    {
        return format!("_{trimmed}");
    }
    trimmed.to_string()
}

pub async fn export_google_file<S, F>(
    client: &AuthClient<'_, S>,
    options: &ExportGoogleFileOptions,
    mut progress: F,
) -> Result<DownloadedFile, DriveError>
where
    S: AccountStore,
    F: FnMut(u64),
{
    let response = client
        .send_with_scopes(client.get(options.export_url()?), DRIVE_SCOPES)
        .await
        .map_err(DriveError::Auth)?;

    let mut response = ensure_success_response(response).await?;
    if response
        .content_length()
        .is_some_and(|length| length > options.max_download_bytes as u64)
    {
        return Err(export_size_error(options.max_download_bytes));
    }
    let output_parent = options
        .output
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let temporary_file = tempfile::NamedTempFile::new_in(output_parent).map_err(DriveError::Io)?;
    let (temporary_file, temporary_path) = temporary_file.into_parts();
    let mut file = tokio::fs::File::from_std(temporary_file);
    let mut bytes = 0_u64;
    let mut signature = Vec::with_capacity(5);

    while let Some(chunk) = response.chunk().await.map_err(DriveError::Network)? {
        let next_bytes = bytes
            .checked_add(chunk.len() as u64)
            .ok_or_else(|| DriveError::InvalidResponse("export size overflow".into()))?;
        if next_bytes > options.max_download_bytes as u64 {
            return Err(export_size_error(options.max_download_bytes));
        }
        file.write_all(&chunk).await.map_err(DriveError::Io)?;
        let remaining_signature_bytes = 5_usize.saturating_sub(signature.len());
        signature.extend_from_slice(&chunk[..chunk.len().min(remaining_signature_bytes)]);
        bytes = next_bytes;
        progress(bytes);
    }

    file.flush().await.map_err(DriveError::Io)?;
    if !options.format.has_valid_signature(&signature) {
        return Err(DriveError::InvalidResponse(format!(
            "Google Drive returned an invalid {} export",
            options.format.display_name()
        )));
    }
    file.sync_all().await.map_err(DriveError::Io)?;
    drop(file);
    temporary_path
        .persist(&options.output)
        .map_err(|error| DriveError::Io(error.error))?;

    Ok(DownloadedFile {
        path: options.output.clone(),
        bytes,
    })
}

fn export_size_error(max_download_bytes: usize) -> DriveError {
    DriveError::InvalidResponse(format!(
        "Google Drive export exceeds the {max_download_bytes}-byte download limit"
    ))
}

pub async fn upload<S, F>(
    client: &AuthClient<'_, S>,
    options: &UploadFileOptions,
    progress: F,
) -> Result<UploadedFile, DriveError>
where
    S: AccountStore,
    F: FnMut(u64),
{
    let metadata = upload_metadata(options)?;
    let request = MediaUploadRequest {
        method: Method::POST,
        url: options.request_url()?,
        metadata: &metadata,
        mime_type: &options.mime_type,
        path: &options.path,
    };
    let response = send_media_upload(client, &request, progress).await?;
    parse_uploaded_file_response(response).await
}

/// Uploads a local file as the new content of an existing Drive file.
///
/// The file keeps its ID, link, sharing and parents, and Drive keeps the
/// previous content in the file's version history. The expected modified time
/// and checksum guards are checked immediately before the upload; Drive has no
/// conditional update for file content, so a write that lands between the
/// check and the upload is not detected.
pub async fn update_file_content<S, F>(
    client: &AuthClient<'_, S>,
    options: &UpdateFileContentOptions,
    progress: F,
) -> Result<UpdatedFile, DriveError>
where
    S: AccountStore,
    F: FnMut(u64),
{
    let current = fetch_updated_file(client, options).await?;
    if current.mime_type.starts_with(GOOGLE_APPS_MIME_TYPE_PREFIX) {
        return Err(DriveError::NativeGoogleFile(current.mime_type));
    }
    ensure_expected_version(options, &current)?;

    let mime_type = options.mime_type.as_deref().unwrap_or(&current.mime_type);
    let metadata = UpdateFileContentMetadata {
        name: options.name.as_deref(),
        mime_type,
    };
    let request = MediaUploadRequest {
        method: Method::PATCH,
        url: options.request_url()?,
        metadata: &metadata,
        mime_type,
        path: &options.path,
    };
    let response = send_media_upload(client, &request, progress).await?;
    ensure_success_response(response).await?;

    fetch_updated_file(client, options).await
}

fn ensure_expected_version(
    options: &UpdateFileContentOptions,
    current: &UpdatedFile,
) -> Result<(), DriveError> {
    if let Some(expected) = &options.expected_modified_time {
        if !same_timestamp(expected, &current.modified_time) {
            return Err(DriveError::VersionMismatch(format!(
                "expected modified time {expected}, found {}",
                current.modified_time
            )));
        }
    }
    if let Some(expected) = &options.expected_md5_checksum {
        let found = current.md5_checksum.as_deref().unwrap_or("none");
        if !expected.eq_ignore_ascii_case(found) {
            return Err(DriveError::VersionMismatch(format!(
                "expected MD5 checksum {expected}, found {found}"
            )));
        }
    }
    Ok(())
}

fn same_timestamp(expected: &str, found: &str) -> bool {
    match (
        chrono::DateTime::parse_from_rfc3339(expected),
        chrono::DateTime::parse_from_rfc3339(found),
    ) {
        (Ok(expected), Ok(found)) => expected == found,
        _ => expected == found,
    }
}

async fn fetch_updated_file<S: AccountStore>(
    client: &AuthClient<'_, S>,
    options: &UpdateFileContentOptions,
) -> Result<UpdatedFile, DriveError> {
    let response = client
        .send_with_scopes(client.get(options.metadata_url()?), DRIVE_SCOPES)
        .await
        .map_err(DriveError::Auth)?;
    ensure_success_response(response)
        .await?
        .json::<UpdatedFile>()
        .await
        .map_err(|error| DriveError::InvalidResponse(error.to_string()))
}

pub async fn convert_office_file<S: AccountStore>(
    client: &AuthClient<'_, S>,
    options: &OfficeConversionOptions,
) -> Result<OfficeConversionResult, DriveError> {
    let response = client
        .send_with_scopes(
            client
                .post(options.request_url()?)
                .header(CONTENT_TYPE, JSON_CONTENT_TYPE)
                .json(&ConvertFileMetadata {
                    mime_type: options.target.mime_type(),
                    parents: options.folder.as_deref().map(|folder| [folder]),
                }),
            DRIVE_SCOPES,
        )
        .await
        .map_err(DriveError::Auth)?;

    parse_office_conversion_response(response).await
}

struct MediaUploadRequest<'a, M: Serialize> {
    method: Method,
    url: Url,
    metadata: &'a M,
    mime_type: &'a str,
    path: &'a Path,
}

impl<M: Serialize> MediaUploadRequest<'_, M> {
    fn url(&self, upload_type: UploadType) -> Url {
        let mut url = self.url.clone();
        url.query_pairs_mut()
            .append_pair("uploadType", upload_type.as_query_value());
        url
    }
}

/// Sends file content with its metadata, using a multipart upload for small
/// files and a chunked resumable upload for large ones, and returns the final
/// Drive response without checking its status.
async fn send_media_upload<S, M, F>(
    client: &AuthClient<'_, S>,
    request: &MediaUploadRequest<'_, M>,
    progress: F,
) -> Result<Response, DriveError>
where
    S: AccountStore,
    M: Serialize,
    F: FnMut(u64),
{
    let file_size = tokio::fs::metadata(request.path)
        .await
        .map_err(DriveError::Io)?
        .len();

    if file_size <= MULTIPART_UPLOAD_LIMIT_BYTES {
        send_multipart_upload(client, request, file_size, progress).await
    } else {
        send_resumable_upload(client, request, file_size, progress).await
    }
}

async fn send_multipart_upload<S, M, F>(
    client: &AuthClient<'_, S>,
    request: &MediaUploadRequest<'_, M>,
    file_size: u64,
    mut progress: F,
) -> Result<Response, DriveError>
where
    S: AccountStore,
    M: Serialize,
    F: FnMut(u64),
{
    let metadata_json = serde_json::to_string(request.metadata)
        .map_err(|e| DriveError::InvalidResponse(e.to_string()))?;
    let header = Bytes::from(format!(
        "--{MULTIPART_UPLOAD_BOUNDARY}\r\n\
         Content-Type: {JSON_CONTENT_TYPE}\r\n\r\n\
         {metadata_json}\r\n\
         --{MULTIPART_UPLOAD_BOUNDARY}\r\n\
         Content-Type: {}\r\n\r\n",
        request.mime_type
    ));
    let footer = Bytes::from(format!("\r\n--{MULTIPART_UPLOAD_BOUNDARY}--\r\n"));
    let content_length = header.len() as u64 + file_size + footer.len() as u64;
    let file = tokio::fs::File::open(request.path)
        .await
        .map_err(DriveError::Io)?;
    let body = multipart_body(header, file, footer);

    let response = client
        .send_with_scopes(
            client
                .request(request.method.clone(), request.url(UploadType::Multipart))
                .header(
                    CONTENT_TYPE,
                    format!("multipart/related; boundary={MULTIPART_UPLOAD_BOUNDARY}"),
                )
                .header(CONTENT_LENGTH, content_length.to_string())
                .body(body),
            DRIVE_SCOPES,
        )
        .await
        .map_err(DriveError::Auth)?;

    progress(file_size);
    Ok(response)
}

async fn send_resumable_upload<S, M, F>(
    client: &AuthClient<'_, S>,
    request: &MediaUploadRequest<'_, M>,
    file_size: u64,
    mut progress: F,
) -> Result<Response, DriveError>
where
    S: AccountStore,
    M: Serialize,
    F: FnMut(u64),
{
    let session_uri = initiate_resumable_upload(client, request, file_size).await?;
    let mut uploaded = 0_u64;

    while uploaded < file_size {
        let chunk_size = next_resumable_chunk_size(uploaded, file_size);
        let start = uploaded;
        let end = uploaded + chunk_size as u64 - 1;
        let body = resumable_chunk_body(request.path, start, chunk_size).await?;
        let response = client
            .send_with_scopes(
                client
                    .put(session_uri.as_str())
                    .header(CONTENT_LENGTH, chunk_size.to_string())
                    .header(CONTENT_RANGE, format!("bytes {start}-{end}/{file_size}"))
                    .body(body),
                DRIVE_SCOPES,
            )
            .await
            .map_err(DriveError::Auth)?;

        uploaded += chunk_size as u64;
        progress(uploaded);

        let upload_complete = uploaded == file_size;
        let server_expects_more_chunks = response.status() == StatusCode::PERMANENT_REDIRECT;
        if upload_complete || !server_expects_more_chunks {
            return Ok(response);
        }
    }

    Err(DriveError::InvalidResponse(
        "resumable upload completed without a final response".into(),
    ))
}

fn next_resumable_chunk_size(uploaded: u64, file_size: u64) -> usize {
    let remaining = file_size - uploaded;
    remaining.min(RESUMABLE_CHUNK_SIZE_BYTES as u64) as usize
}

async fn resumable_chunk_body(path: &Path, start: u64, length: usize) -> Result<Body, DriveError> {
    let mut file = tokio::fs::File::open(path).await.map_err(DriveError::Io)?;
    file.seek(SeekFrom::Start(start))
        .await
        .map_err(DriveError::Io)?;
    let reader = file.take(length as u64);

    Ok(Body::wrap_stream(ReaderStream::new(reader)))
}

async fn initiate_resumable_upload<S, M>(
    client: &AuthClient<'_, S>,
    request: &MediaUploadRequest<'_, M>,
    file_size: u64,
) -> Result<String, DriveError>
where
    S: AccountStore,
    M: Serialize,
{
    let response = client
        .send_with_scopes(
            client
                .request(request.method.clone(), request.url(UploadType::Resumable))
                .header(CONTENT_TYPE, JSON_CONTENT_TYPE)
                .header(UPLOAD_CONTENT_TYPE_HEADER, request.mime_type)
                .header(UPLOAD_CONTENT_LENGTH_HEADER, file_size.to_string())
                .json(request.metadata),
            DRIVE_SCOPES,
        )
        .await
        .map_err(DriveError::Auth)?;

    let response = ensure_success_response(response).await?;
    let location = response
        .headers()
        .get(LOCATION)
        .ok_or_else(|| DriveError::InvalidResponse("missing resumable upload location".into()))?
        .to_str()
        .map_err(|e| DriveError::InvalidResponse(e.to_string()))?;

    Ok(location.to_string())
}

fn upload_metadata(options: &UploadFileOptions) -> Result<UploadMetadata, DriveError> {
    let name = options
        .path
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or_else(|| DriveError::InvalidResponse("upload path has no file name".into()))?
        .to_string();

    Ok(UploadMetadata {
        name,
        mime_type: options.mime_type.clone(),
        parents: options.folder.as_ref().map(|folder| vec![folder.clone()]),
    })
}

pub async fn create_anyone_reader_permission<S: AccountStore>(
    client: &AuthClient<'_, S>,
    options: &DriveFileOperationOptions,
) -> Result<(), DriveError> {
    let response = client
        .send_with_scopes(
            client
                .post(options.permissions_url()?)
                .header(CONTENT_TYPE, JSON_CONTENT_TYPE)
                .json(&serde_json::json!({"type": "anyone", "role": "reader"})),
            DRIVE_SCOPES,
        )
        .await
        .map_err(DriveError::Auth)?;
    ensure_success_response(response).await?;
    Ok(())
}

pub async fn delete_file<S: AccountStore>(
    client: &AuthClient<'_, S>,
    options: &DriveFileOperationOptions,
) -> Result<(), DriveError> {
    let response = client
        .send_with_scopes(client.delete(options.file_url()?), DRIVE_SCOPES)
        .await
        .map_err(DriveError::Auth)?;
    ensure_success_response(response).await?;
    Ok(())
}

/// Lists the stored revisions of a Drive file, oldest first, as shown in
/// Drive's Manage versions view for uploaded files.
pub async fn list_revisions<S: AccountStore>(
    client: &AuthClient<'_, S>,
    options: &DriveFileOperationOptions,
) -> Result<Vec<DriveRevision>, DriveError> {
    let mut revisions = Vec::new();
    let mut page_token = None;
    loop {
        let response = client
            .send_with_scopes(
                client.get(options.revisions_url(page_token.as_deref())?),
                DRIVE_SCOPES,
            )
            .await
            .map_err(DriveError::Auth)?;
        let page = ensure_success_response(response)
            .await?
            .json::<RevisionsPage>()
            .await
            .map_err(|error| DriveError::InvalidResponse(error.to_string()))?;
        revisions.extend(page.revisions);
        match page.next_page_token {
            Some(next_page_token) => page_token = Some(next_page_token),
            None => return Ok(revisions),
        }
    }
}

pub async fn trash_file<S: AccountStore>(
    client: &AuthClient<'_, S>,
    options: &DriveFileOperationOptions,
) -> Result<(), DriveError> {
    let response = client
        .send_with_scopes(
            client
                .request(Method::PATCH, options.file_url()?)
                .header(CONTENT_TYPE, JSON_CONTENT_TYPE)
                .json(&serde_json::json!({ "trashed": true })),
            DRIVE_SCOPES,
        )
        .await
        .map_err(DriveError::Auth)?;
    ensure_success_response(response).await?;
    Ok(())
}

fn multipart_body(header: Bytes, file: tokio::fs::File, footer: Bytes) -> Body {
    let header = stream::once(async move { Ok::<Bytes, std::io::Error>(header) });
    let file = ReaderStream::new(file);
    let footer = stream::once(async move { Ok::<Bytes, std::io::Error>(footer) });
    Body::wrap_stream(header.chain(file).chain(footer))
}

async fn fetch_metadata<S: AccountStore>(
    client: &AuthClient<'_, S>,
    options: &DownloadFileOptions,
) -> Result<FileMetadata, DriveError> {
    let response = client
        .send_with_scopes(client.get(options.metadata_url()?), DRIVE_SCOPES)
        .await
        .map_err(DriveError::Auth)?;

    let response = ensure_success_response(response).await?;
    response
        .json::<FileMetadata>()
        .await
        .map_err(|e| DriveError::InvalidResponse(e.to_string()))
}

async fn parse_files_response(response: Response) -> Result<FilesPage, DriveError> {
    let response = ensure_success_response(response).await?;
    response
        .json::<FilesPage>()
        .await
        .map_err(|e| DriveError::InvalidResponse(e.to_string()))
}

async fn parse_uploaded_file_response(response: Response) -> Result<UploadedFile, DriveError> {
    let response = ensure_success_response(response).await?;
    response
        .json::<UploadedFile>()
        .await
        .map_err(|e| DriveError::InvalidResponse(e.to_string()))
}

async fn parse_office_conversion_response(
    response: Response,
) -> Result<OfficeConversionResult, DriveError> {
    let response = ensure_success_response(response).await?;
    response
        .json::<OfficeConversionResult>()
        .await
        .map_err(|e| DriveError::InvalidResponse(e.to_string()))
}

async fn ensure_success_response(response: Response) -> Result<Response, DriveError> {
    let status = response.status();
    if status.is_success() {
        return Ok(response);
    }

    match status {
        StatusCode::NOT_FOUND => Err(DriveError::NotFound),
        StatusCode::FORBIDDEN => Err(DriveError::PermissionDenied),
        status => {
            let body = response.text().await.unwrap_or_default();
            Err(DriveError::Api { status, body })
        }
    }
}
