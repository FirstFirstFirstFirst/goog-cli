use clap::{ArgGroup, Args, Parser, Subcommand, ValueEnum};

use crate::auth::config::OAuthAppType;

const DOCS_CONTENT_SELECTOR_HELP: &str = "Selector rules:
  Provide exactly one content selector.
  Use --index N, --entry N, --page P --line L, or --heading TEXT.";

macro_rules! docs_insert_selector_help {
    () => {
        "Selector rules:
  Provide exactly one insert location selector with --at.
  Use --at index:N, --at entry:N, --at page:P,line:L, --at heading:TEXT, --at after-heading:TEXT, --at before-heading:TEXT, --at after-text:TEXT, or --at before-text:TEXT.

Write safety:
  Use --dry-run to preview without calling documents.batchUpdate.
  Use --required-revision-id REVISION_ID to reject writes against a changed document."
    };
}

macro_rules! docs_text_suggest_help {
    () => {
        "Suggestions:
  --suggest writes the edit as a suggestion, the way typing in Suggesting mode does in the Docs editor.
  Inserted text is shown in color, replaced text is struck through, and each change gets a suggestion card in the margin.
  Someone with edit access accepts or rejects each suggestion; until then, suggested insertions and deletions both keep their place in the Document's indexes.
  Accounts with comment access can suggest; editing directly needs edit access.
  Review suggestions with docs suggestions, suggestion-accept, suggestion-reject, and suggestion-delete."
    };
}

const DOCS_INSERT_SELECTOR_HELP: &str = docs_insert_selector_help!();

macro_rules! docs_markdown_write_help {
    () => {
        "Markdown:
  --markdown FILE writes a Markdown file (or - for stdin) as native Docs formatting, through the same location, preview, suggestion and revision rules.
  Headings # to ###### become Heading 1 to 6; **bold**, *italic*, ~~strikethrough~~ and [links](url) become text styles; `code` and fenced code blocks use Courier New.
  - and 1. lists become bullet and numbered lists nested by indentation; pipe tables become tables; ![alt](https://...) inserts an image from a public URL; [^1] footnotes become footnotes.
  A single plain paragraph is inserted inline; anything else is inserted as whole paragraphs.
  Horizontal rules, block quotes, raw HTML, image alt text and list start numbers have no Docs API form; each is reported on stderr.
  Footnote text is written in a second Batch Update once Google Docs returns the new footnote IDs.
  Tab Markers from docs export-markdown are refused here; docs create --markdown turns them into tabs."
    };
}

const DOCS_TEXT_INSERT_HELP: &str = concat!(
    docs_insert_selector_help!(),
    "\n\n",
    docs_text_suggest_help!(),
    "\n\n",
    docs_markdown_write_help!()
);

const DOCS_TEXT_REPLACE_HELP: &str = concat!(
    "Selector rules:
  Provide exactly one Document Range: --find TEXT with optional --match N or --all, --from-index START --to-index END, --entry N, or --page P --line L.
  A range that ends with a paragraph break keeps the break, so replacing an entry keeps the paragraph count around it.
  Provide exactly one replacement: --replace TEXT or --markdown FILE.

Write safety:
  Use --dry-run to preview without calling documents.batchUpdate.
  Use --required-revision-id REVISION_ID to reject writes against a changed document.

",
    docs_text_suggest_help!(),
    "\n\n",
    docs_markdown_write_help!()
);

const DOCS_SUGGESTIONS_HELP: &str = "Output shape:
  Prints one JSON object with a suggestions array of suggestion threads.
  Each thread has suggestionId, status (OPEN, ACCEPTED, or REJECTED), summaryText such as 'Add: \"text\"' or 'Replace: \"old\" with \"new\"', headPost with the author and createTime, and replies.
  Accepted and rejected threads stay listed; use --open to keep only the ones awaiting review.

Notes:
  Suggestions come from the Docs editor's Suggesting mode or from goog docs text insert/replace --suggest.
  Adjacent changes by the same author merge into one suggestion, as they do in the Docs editor.";

const DOCS_SUGGESTION_ACTION_HELP: &str = "Output shape:
  Prints the raw documents.batchUpdate response JSON.
  suggestionResponses lists the acceptedSuggestionIds, rejectedSuggestionIds, or deletedSuggestionIds for each request.

Selecting suggestions:
  Repeat --suggestion-id to act on several suggestions in one Batch Update.
  Find suggestion IDs with goog docs suggestions DOCUMENT_ID --open.

Permissions:
  Accepting needs edit access.
  Rejecting needs edit access, or being the suggestion's author.
  Deleting withdraws your own suggestion: it removes the suggestion and its thread, and only the author can do it.";

const DOCS_RANGE_SELECTOR_HELP: &str = "Selector rules:
  Provide exactly one range selector.
  Use --from-index START --to-index END, --entry N, --page P --line L, or --text TEXT with optional --match N.

Write safety:
  Use --dry-run to preview without calling documents.batchUpdate.
  Use --required-revision-id REVISION_ID to reject writes against a changed document.";

const DOCS_CREATE_NAMED_RANGE_HELP: &str = "Output shape:
  Prints the raw documents.batchUpdate response JSON, which includes the new namedRangeId under replies[0].createNamedRange.namedRangeId.

Selector rules:
  Provide exactly one range selector.
  Use --from-index START --to-index END, --entry N, --page P --line L, or --text TEXT with optional --match N.

Notes:
  Named ranges do not track edits after creation; a later insert/delete before the range can leave it pointing at the wrong text.
  Re-create the named range after content in or before it changes.";

const DOCS_COMMENT_CREATE_HELP: &str = "Output shape:
  Prints the raw documents.batchUpdate response JSON.
  The new thread is under replies[0].insertComment.commentThread, with commentId, anchorId, and plainTextQuote.
  With --dry-run, prints the resolved anchor range and the request body without adding the comment.

Selector rules:
  Provide exactly one anchor selector.
  Use --quote TEXT with optional --match N, --from-index START --to-index END, --entry N, or --page P --line L.
  --quote matches exact text through the Document Map and rejects ambiguous matches; add --match N to pick one.

What readers see:
  The comment is anchored like one added in the Docs editor.
  The anchored text is highlighted, the comment card sits next to it in the margin, and the comments panel shows the quoted text.
  Replacing or deleting all of the anchored text later detaches the comment: it leaves the margin and the comments panel shows it under 'Original content deleted'.
  Add comments after the final edit to the text they mark.

Marking deletions:
  Removed text has nothing left to anchor to, so anchor the comment on the neighbouring text that remains.
  --deleted TEXT starts the comment with 'Deleted: \"TEXT\"', followed by --text on the next line when given.

Notes:
  Comment content, including mentions and the --deleted label, is limited to 2048 UTF-8 bytes.
  docs comments, comment-edit, comment-reply, comment-resolve, and comment-delete work on these comments like the matching drive comment-* commands.
  drive comment-create creates an unanchored comment, which the Docs editor lists under 'Original content deleted' without highlighting any text.";

const MAIL_DRAFT_HELP: &str = "Editing:
  Pass a DRAFT_ID to change an existing draft in place. Only the fields you pass change.
  Recipients, subject, body, attachments, inline images and the reply thread you do not name stay as they are.
  The draft ID and its Gmail link stay the same.
  Find draft IDs with `goog mail drafts` and check a draft with `goog mail read-draft` before and after an edit.

Replies and forwards:
  --reply-to creates a draft in the replied message's thread.
  To defaults to the message's Reply-To or From address, and Subject defaults to \"Re: <subject>\".
  Replying to a message you sent goes to that message's recipients.
  --reply-all also copies the message's other To and Cc recipients, leaving out your own address.
  --forward quotes the message below your body, keeps its attachments, and defaults Subject to \"Fwd: <subject>\".
  Keep the subject of a reply draft unchanged so Gmail keeps it in the thread.";

const MAIL_SEND_HELP: &str = "Turning sending on:
  Sending is off until you add `send_mail = true` under [settings] in ~/.goog/config.toml.
  GOOG_SEND_MAIL=off blocks sending again for one environment, even when the setting is on.
  --dry-run previews the recipients, subject, thread and attachments without sending, even while sending is off.

Sending:
  Pass a DRAFT_ID or draft URL to send an existing draft as it stands; edit it first with `goog mail draft DRAFT_ID`.
  Without a DRAFT_ID, the flags compose a message the same way `goog mail draft` does and send it.
  --reply-to and --reply-all answer a message in its thread, and --forward quotes a message with its attachments.";

fn parse_mail_draft_id(value: &str) -> Result<String, String> {
    match value {
        "create" | "edit" => Err(format!(
            "`mail draft {value}` was removed; use `mail draft [DRAFT_ID]` instead"
        )),
        _ => Ok(value.to_owned()),
    }
}

fn parse_positive_finite_points(value: &str) -> Result<f64, String> {
    const MAX_IMAGE_DIMENSION_POINTS: f64 = 75_000.0;

    let points = value
        .parse::<f64>()
        .map_err(|_| format!("{value:?} is not a valid point dimension"))?;
    if !points.is_finite() || points <= 0.0 {
        return Err("point dimensions must be finite and greater than zero".into());
    }
    if points > MAX_IMAGE_DIMENSION_POINTS {
        return Err(format!(
            "point dimensions must not exceed {MAX_IMAGE_DIMENSION_POINTS}"
        ));
    }
    Ok(points)
}

fn parse_non_negative_finite_points(value: &str) -> Result<f64, String> {
    parse_positive_finite_points(value).or_else(|error| {
        if value.parse::<f64>().ok() == Some(0.0) {
            Ok(0.0)
        } else {
            Err(error)
        }
    })
}

#[derive(Debug, Parser)]
#[command(
    name = "goog",
    about = "A terminal-native Google APIs CLI for power users and AI agents",
    version = crate::version::DISPLAY_VERSION
)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Command,

    /// Override the active account for this invocation
    #[arg(long, global = true)]
    pub account: Option<String>,

    /// Suppress progress bars and informational output
    #[arg(long, global = true)]
    pub quiet: bool,
}

#[derive(Debug, Subcommand)]
pub enum Command {
    /// Show build version and source provenance
    Version {
        /// Emit machine-readable JSON
        #[arg(long)]
        json: bool,
    },
    /// Manage Google account authentication
    Auth {
        #[command(subcommand)]
        command: AuthCommand,
    },
    /// Interact with Google Drive
    Drive {
        #[command(subcommand)]
        command: DriveCommand,
    },
    /// Interact with Google Docs
    Docs {
        #[command(subcommand)]
        command: DocsCommand,
    },
    /// Interact with Gmail
    Mail {
        #[command(subcommand)]
        command: MailCommand,
    },
    /// Interact with Google Sheets
    #[command(after_help = "Common nested commands:
  goog sheets values get-cell SPREADSHEET_ID RANGE
  goog sheets values get-row SPREADSHEET_ID RANGE
  goog sheets values get-column SPREADSHEET_ID RANGE
  goog sheets values get-table SPREADSHEET_ID RANGE
  goog sheets values update-cell SPREADSHEET_ID RANGE VALUE
  goog sheets values update-row SPREADSHEET_ID RANGE --value VALUE
  goog sheets values update-column SPREADSHEET_ID RANGE --value VALUE
  goog sheets values update-table SPREADSHEET_ID RANGE --data rows.csv
  goog sheets values append-row SPREADSHEET_ID RANGE --value VALUE
  goog sheets values append-column SPREADSHEET_ID RANGE --value VALUE
  goog sheets values append-table SPREADSHEET_ID RANGE --data rows.csv
  goog sheets sheet add SPREADSHEET_ID TITLE
  goog sheets sheet delete SPREADSHEET_ID SHEET_ID
  goog sheets sheet rename SPREADSHEET_ID SHEET_ID TITLE
  goog sheets sheet copy-to SPREADSHEET_ID SHEET_ID DESTINATION_SPREADSHEET_ID
  goog sheets sheet sort-range SPREADSHEET_ID SHEET_ID --range A1:D20 --sort-column 0
  goog sheets sheet delete-duplicates SPREADSHEET_ID SHEET_ID --range A1:D20
  goog sheets sheet trim-whitespace SPREADSHEET_ID SHEET_ID --range A1:D20
  goog sheets sheet protect-range SPREADSHEET_ID SHEET_ID --range A1:D20
  goog sheets chart create SPREADSHEET_ID --type column --range 'Sheet1!A1:B6' --title TITLE
  goog sheets chart list SPREADSHEET_ID
  goog sheets chart delete SPREADSHEET_ID CHART_ID

More commands:
  goog sheets values --help
  goog sheets sheet --help
  goog sheets chart --help")]
    Sheets {
        #[command(subcommand)]
        command: SheetsCommand,
    },
    /// Interact with Google Slides
    Slides {
        #[command(subcommand)]
        command: SlidesCommand,
    },
    /// Interact with Google Calendar
    Calendar {
        #[command(subcommand)]
        command: CalendarCommand,
    },
}

#[derive(Debug, Subcommand)]
pub enum AuthCommand {
    /// Set up the OAuth App client ID and secret
    Setup {
        /// Import OAuth App values from a client_secret_*.json file
        #[arg(long)]
        client_secret_file: Option<String>,
        /// OAuth App type to store when the JSON shape is not specific enough
        #[arg(long, value_enum)]
        app_type: Option<OAuthAppType>,
    },
    /// Authorize a Google Account via a browser-based OAuth flow
    Login {
        /// Use device authorization grant instead of browser redirect
        #[arg(long)]
        no_browser: bool,
    },
    /// List all authorized accounts
    List {
        /// Emit machine-readable JSON
        #[arg(long)]
        json: bool,
    },
    /// Switch the active account
    Switch {
        /// Email address or partial email of the account to activate
        email: String,
    },
    /// Export full auth state to a file for use with GOOG_TOKEN_FILE in
    /// headless environments and automated runs. The output file grants
    /// access to every account it contains, within their authorized scopes --
    /// never commit it, and delete it once the headless environment no longer
    /// needs it.
    Export {
        /// Email address or partial email of one account to export. Omit to
        /// export every authorized account.
        email: Option<String>,
        /// Path to write the auth state JSON to. Overwrites any existing file.
        #[arg(long)]
        out: String,
    },
    /// Manage remembered Resource Account Mappings
    Mappings {
        #[command(subcommand)]
        command: AuthMappingsCommand,
    },
}

#[derive(Debug, Subcommand)]
pub enum AuthMappingsCommand {
    /// List remembered Resource Account Mappings and their Account
    List {
        /// Emit newline-delimited JSON
        #[arg(long)]
        json: bool,
    },
    /// Clear Resource Account Mappings from runtime state
    Clear {
        /// Google API surface to clear, such as docs. Use with --resource-id.
        #[arg(long)]
        surface: Option<String>,
        /// Resource ID to clear within the Google API surface. Use with --surface.
        #[arg(long)]
        resource_id: Option<String>,
    },
}

#[derive(Debug, Subcommand)]
pub enum DriveCommand {
    /// List files and folders in Google Drive
    Ls {
        /// Maximum number of items to return. Without --all, defaults to 50
        #[arg(long)]
        limit: Option<u32>,
        /// List all items across all pages. Caps at --limit when both are given
        #[arg(long)]
        all: bool,
        /// Type of Drive items to list
        #[arg(long = "type", value_enum, default_value_t = DriveListType::Items)]
        type_: DriveListType,
        /// Drive folder or shared drive ID to browse
        #[arg(long)]
        folder: Option<String>,
        /// Keep only items whose name contains this text. Without --folder, searches My Drive, shared drives and items shared with you
        #[arg(long)]
        name: Option<String>,
        /// Include soft-deleted items
        #[arg(long)]
        show_all: bool,
        /// Emit one JSON object per row. Items use browse row fields; files and folders use full Drive file JSON
        #[arg(long)]
        json: bool,
    },
    /// Show a Drive file or folder's name, type, parent folder IDs, shared drive ID and link
    Info {
        /// Drive file or folder ID
        file_id: String,
        /// Emit the metadata as JSON
        #[arg(long)]
        json: bool,
    },
    /// List the shared drives you are a member of. A shared drive ID works as a --folder ID
    Drives {
        /// Emit one JSON object per shared drive
        #[arg(long)]
        json: bool,
    },
    /// Download a Drive file, exporting native Workspace files to editable Office formats
    Download {
        /// Drive file ID to download
        file_id: String,
        /// Destination path (defaults to the Drive name with an Office extension when exported)
        #[arg(long, short)]
        output: Option<String>,
    },
    /// Upload a local file, or a local folder with all its subfolders, to Google Drive
    #[command(
        after_help = "A folder upload recreates the folder tree in Drive. A Drive folder with the same name is reused and a Drive file with the same name is skipped, so running it again uploads only new files. It prints one row per item, a summary on stderr, and exits non-zero when any item failed."
    )]
    Upload {
        /// Local file or folder path to upload
        path: String,
        /// Drive folder ID to upload into (defaults to My Drive)
        #[arg(long)]
        folder: Option<String>,
        /// For a folder, list what would be created and skipped without uploading
        #[arg(long)]
        dry_run: bool,
        /// For a folder, emit the result as one JSON object
        #[arg(long)]
        json: bool,
    },
    /// Replace a Drive file's content with a local file as a new version, keeping its ID and link
    Update {
        /// Drive file ID to replace
        file_id: String,
        /// Local file with the new content
        path: String,
        /// New Drive file name (defaults to the current name)
        #[arg(long)]
        name: Option<String>,
        /// MIME type for the new content (defaults to the current MIME type)
        #[arg(long)]
        mime_type: Option<String>,
        /// Refuse the update unless the Drive file's modified time still equals this RFC 3339 time
        #[arg(long, value_name = "TIME")]
        expect_modified_time: Option<String>,
        /// Refuse the update unless the Drive file's MD5 checksum still equals this value
        #[arg(long, value_name = "MD5")]
        expect_md5: Option<String>,
        /// Emit the updated file as JSON
        #[arg(long)]
        json: bool,
    },
    /// List the stored versions of an uploaded Drive file, oldest first
    Revisions {
        /// Drive file ID
        file_id: String,
        /// Emit one JSON object per revision
        #[arg(long)]
        json: bool,
    },
    /// Move a Drive file or folder into a folder
    Move {
        /// Drive file or folder ID to move
        file_id: String,
        /// Destination Drive folder ID
        #[arg(long)]
        to: String,
    },
    /// Convert an Office file in Drive to a Document or Spreadsheet
    Convert {
        /// Drive file ID for the uploaded Office file
        file_id: String,
        /// Document or Spreadsheet type to create
        #[arg(long, value_enum)]
        to: DriveOfficeConversionTarget,
        /// Drive folder ID to place the converted file in
        #[arg(long)]
        folder: Option<String>,
    },
    /// Create a folder in Google Drive
    Mkdir {
        /// Name for the new folder
        name: String,
        /// Parent Drive folder ID
        #[arg(long)]
        folder: String,
    },
    /// Create an unanchored comment on a Google Drive file; use docs comment-create to anchor to Document text
    CommentCreate {
        /// Drive file ID
        file_id: String,
        /// Comment text
        #[arg(long)]
        text: String,
        /// Email address to mention at the start of the comment
        #[arg(long = "mention")]
        mentions: Vec<String>,
    },
    /// Edit an existing Google Drive comment
    CommentEdit {
        /// Drive file ID
        file_id: String,
        /// Comment ID to edit
        #[arg(long)]
        comment_id: String,
        /// Replacement comment text
        #[arg(long)]
        text: String,
        /// Email address to mention at the start of the comment
        #[arg(long = "mention")]
        mentions: Vec<String>,
    },
    /// Delete an existing Google Drive comment
    CommentDelete {
        /// Drive file ID
        file_id: String,
        /// Comment ID to delete
        #[arg(long)]
        comment_id: String,
    },
    /// Resolve an existing Google Drive comment
    CommentResolve {
        /// Drive file ID
        file_id: String,
        /// Comment ID to resolve
        #[arg(long)]
        comment_id: String,
        /// Optional reply text to include with the resolution
        #[arg(long)]
        text: Option<String>,
        /// Email address to mention at the start of the reply
        #[arg(long = "mention")]
        mentions: Vec<String>,
    },
    /// List comments and replies for a Google Drive file as JSON
    Comments {
        /// Drive file ID
        file_id: String,
        /// Include only unresolved comments
        #[arg(long)]
        open: bool,
    },
    /// Reply to a comment on a Google Drive file
    CommentReply {
        /// Drive file ID
        file_id: String,
        /// Comment ID to reply to
        #[arg(long)]
        comment_id: String,
        /// Reply text
        #[arg(long)]
        text: String,
        /// Email address to mention at the start of the reply
        #[arg(long = "mention")]
        mentions: Vec<String>,
    },
    /// Move a file to Google Drive trash
    Trash {
        /// Drive file ID to move to trash
        file_id: String,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum DriveOfficeConversionTarget {
    GoogleDoc,
    GoogleSheet,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum DriveListType {
    /// Files and folders
    Items,
    /// Files only
    Files,
    /// Folders only
    Folders,
}

impl SlidesCommand {
    /// Resolves the `presentation_id` field of any variant to a bare
    /// Presentation ID, extracting it first if a Google Slides/Drive URL was
    /// passed instead.
    pub fn normalize_presentation_id(&mut self) {
        let presentation_id = match self {
            SlidesCommand::Create { .. } | SlidesCommand::List { .. } => return,
            SlidesCommand::Deck {
                command:
                    SlidesDeckCommand::Inspect {
                        presentation_id, ..
                    },
            }
            | SlidesCommand::Get {
                presentation_id, ..
            }
            | SlidesCommand::Comments {
                presentation_id, ..
            }
            | SlidesCommand::CommentCreate {
                presentation_id, ..
            }
            | SlidesCommand::CommentEdit {
                presentation_id, ..
            }
            | SlidesCommand::CommentReply {
                presentation_id, ..
            }
            | SlidesCommand::CommentResolve {
                presentation_id, ..
            }
            | SlidesCommand::CommentDelete {
                presentation_id, ..
            }
            | SlidesCommand::BatchUpdate {
                presentation_id, ..
            }
            | SlidesCommand::Slide {
                command:
                    SlidesSlideCommand::Create {
                        presentation_id, ..
                    }
                    | SlidesSlideCommand::Duplicate {
                        presentation_id, ..
                    }
                    | SlidesSlideCommand::Move {
                        presentation_id, ..
                    }
                    | SlidesSlideCommand::Background {
                        presentation_id, ..
                    }
                    | SlidesSlideCommand::Delete {
                        presentation_id, ..
                    },
            }
            | SlidesCommand::Object {
                command:
                    SlidesObjectCommand::Move {
                        presentation_id, ..
                    }
                    | SlidesObjectCommand::Order {
                        presentation_id, ..
                    }
                    | SlidesObjectCommand::Group {
                        presentation_id, ..
                    }
                    | SlidesObjectCommand::Ungroup {
                        presentation_id, ..
                    }
                    | SlidesObjectCommand::Style {
                        presentation_id, ..
                    }
                    | SlidesObjectCommand::LineStyle {
                        presentation_id, ..
                    }
                    | SlidesObjectCommand::TextStyle {
                        presentation_id, ..
                    }
                    | SlidesObjectCommand::InsertText {
                        presentation_id, ..
                    }
                    | SlidesObjectCommand::DeleteText {
                        presentation_id, ..
                    }
                    | SlidesObjectCommand::AltText {
                        presentation_id, ..
                    }
                    | SlidesObjectCommand::ReplaceImage {
                        presentation_id, ..
                    }
                    | SlidesObjectCommand::Delete {
                        presentation_id, ..
                    },
            }
            | SlidesCommand::TextBox {
                presentation_id, ..
            }
            | SlidesCommand::Image {
                presentation_id, ..
            }
            | SlidesCommand::Video {
                presentation_id, ..
            }
            | SlidesCommand::Table {
                presentation_id, ..
            }
            | SlidesCommand::TableFill {
                presentation_id, ..
            }
            | SlidesCommand::TableInsertRows {
                presentation_id, ..
            }
            | SlidesCommand::TableDeleteRow {
                presentation_id, ..
            }
            | SlidesCommand::TableInsertColumns {
                presentation_id, ..
            }
            | SlidesCommand::TableDeleteColumn {
                presentation_id, ..
            }
            | SlidesCommand::TableMergeCells {
                presentation_id, ..
            }
            | SlidesCommand::TableUnmergeCells {
                presentation_id, ..
            }
            | SlidesCommand::Shape {
                presentation_id, ..
            }
            | SlidesCommand::Line {
                presentation_id, ..
            }
            | SlidesCommand::ReplaceText {
                presentation_id, ..
            } => presentation_id,
        };
        *presentation_id = crate::slides::extract_presentation_id(presentation_id);
    }
}

#[derive(Debug, Subcommand)]
pub enum SlidesCommand {
    /// List native Google Slides presentations from Google Drive
    List {
        /// Maximum number of presentations to return (default: 50)
        #[arg(long)]
        limit: Option<u32>,
        /// Fetch all presentations across all pages
        #[arg(long)]
        all: bool,
        /// Drive folder ID to list presentations from
        #[arg(long)]
        folder: Option<String>,
        /// Emit newline-delimited JSON
        #[arg(long)]
        json: bool,
    },
    /// Create a new, blank Google Slides presentation
    #[command(after_long_help = "Output shape:
  Prints the created presentation ID and its Google Slides edit URL, tab-separated.

Notes:
  Without --folder, the presentation is created at the root of My Drive.
  With --folder, it is created directly inside that Drive folder, and the account is resolved from the folder.")]
    Create {
        /// Title for the new Google Slides presentation
        title: String,
        /// Drive folder ID to create the presentation in (defaults to the root of My Drive)
        #[arg(long)]
        folder: Option<String>,
    },
    /// List comments and replies for a presentation as JSON
    Comments {
        /// Presentation ID or URL
        presentation_id: String,
        /// Include only unresolved comments
        #[arg(long)]
        open: bool,
    },
    /// Create an unanchored comment on a presentation
    CommentCreate {
        /// Presentation ID or URL
        presentation_id: String,
        /// Comment text
        #[arg(long)]
        text: String,
        /// Email address to mention at the start of the comment
        #[arg(long = "mention")]
        mentions: Vec<String>,
    },
    /// Edit an existing presentation comment
    CommentEdit {
        /// Presentation ID or URL
        presentation_id: String,
        /// Comment ID to edit
        #[arg(long)]
        comment_id: String,
        /// Replacement comment text
        #[arg(long)]
        text: String,
        /// Email address to mention at the start of the comment
        #[arg(long = "mention")]
        mentions: Vec<String>,
    },
    /// Reply to a comment on a presentation
    CommentReply {
        /// Presentation ID or URL
        presentation_id: String,
        /// Comment ID to reply to
        #[arg(long)]
        comment_id: String,
        /// Reply text
        #[arg(long)]
        text: String,
        /// Email address to mention at the start of the reply
        #[arg(long = "mention")]
        mentions: Vec<String>,
    },
    /// Resolve an existing presentation comment
    CommentResolve {
        /// Presentation ID or URL
        presentation_id: String,
        /// Comment ID to resolve
        #[arg(long)]
        comment_id: String,
        /// Optional reply text to include with the resolution
        #[arg(long)]
        text: Option<String>,
        /// Email address to mention at the start of the reply
        #[arg(long = "mention")]
        mentions: Vec<String>,
    },
    /// Delete an existing presentation comment
    CommentDelete {
        /// Presentation ID or URL
        presentation_id: String,
        /// Comment ID to delete
        #[arg(long)]
        comment_id: String,
    },
    /// Author, inspect, and verify complete presentations
    Deck {
        #[command(subcommand)]
        command: SlidesDeckCommand,
    },
    /// Read a Google Slides presentation
    Get {
        /// Presentation ID or URL to read
        presentation_id: String,
        /// Google partial response field selector
        #[arg(long)]
        fields: Option<String>,
        /// Emit raw JSON
        #[arg(long)]
        json: bool,
    },
    /// Apply a raw Google Slides Batch Update request body
    BatchUpdate {
        /// Presentation ID or URL to update
        presentation_id: String,
        /// Path to a full presentations.batchUpdate JSON request body, or - for stdin
        #[arg(long)]
        requests: String,
    },
    /// Create or manage slides inside a presentation
    Slide {
        #[command(subcommand)]
        command: SlidesSlideCommand,
    },
    /// Manage objects inside slides
    Object {
        #[command(subcommand)]
        command: SlidesObjectCommand,
    },
    /// Add a text box to a slide without writing Batch Update JSON
    TextBox {
        /// Presentation ID or URL to update
        presentation_id: String,
        /// Slide page object ID to place the text box on
        #[arg(long)]
        page_id: String,
        /// Text to insert into the text box
        #[arg(long)]
        text: String,
        /// Stable object ID for the new text box. Generated when omitted.
        #[arg(long)]
        object_id: Option<String>,
        /// Left offset in points
        #[arg(long, default_value_t = 72.0)]
        x: f64,
        /// Top offset in points
        #[arg(long, default_value_t = 72.0)]
        y: f64,
        /// Text box width in points
        #[arg(long, default_value_t = 360.0)]
        width: f64,
        /// Text box height in points
        #[arg(long, default_value_t = 120.0)]
        height: f64,
    },
    /// Add an image to a slide without writing Batch Update JSON
    Image {
        /// Presentation ID or URL to update
        presentation_id: String,
        /// Slide page object ID to place the image on
        #[arg(long)]
        page_id: String,
        /// Publicly reachable image URL
        #[arg(long)]
        url: String,
        /// Stable object ID for the new image. Generated when omitted.
        #[arg(long)]
        object_id: Option<String>,
        /// Left offset in points
        #[arg(long, default_value_t = 72.0)]
        x: f64,
        /// Top offset in points
        #[arg(long, default_value_t = 72.0)]
        y: f64,
        /// Image width in points
        #[arg(long, default_value_t = 360.0)]
        width: f64,
        /// Image height in points
        #[arg(long, default_value_t = 240.0)]
        height: f64,
    },
    /// Add a YouTube video to a slide without writing Batch Update JSON
    Video {
        /// Presentation ID or URL to update
        presentation_id: String,
        /// Slide page object ID to place the video on
        #[arg(long)]
        page_id: String,
        /// YouTube video ID, such as dQw4w9WgXcQ
        #[arg(long)]
        video_id: String,
        /// Stable object ID for the new video. Generated when omitted.
        #[arg(long)]
        object_id: Option<String>,
        /// Left offset in points
        #[arg(long, default_value_t = 72.0)]
        x: f64,
        /// Top offset in points
        #[arg(long, default_value_t = 72.0)]
        y: f64,
        /// Video width in points
        #[arg(long, default_value_t = 360.0)]
        width: f64,
        /// Video height in points
        #[arg(long, default_value_t = 240.0)]
        height: f64,
    },
    /// Add a table to a slide without writing Batch Update JSON
    Table {
        /// Presentation ID or URL to update
        presentation_id: String,
        /// Slide page object ID to place the table on
        #[arg(long)]
        page_id: String,
        /// Number of table rows
        #[arg(long)]
        rows: u32,
        /// Number of table columns
        #[arg(long)]
        columns: u32,
        /// Stable object ID for the new table. Generated when omitted.
        #[arg(long)]
        object_id: Option<String>,
        /// Left offset in points
        #[arg(long, default_value_t = 72.0)]
        x: f64,
        /// Top offset in points
        #[arg(long, default_value_t = 72.0)]
        y: f64,
        /// Table width in points
        #[arg(long, default_value_t = 360.0)]
        width: f64,
        /// Table height in points
        #[arg(long, default_value_t = 180.0)]
        height: f64,
    },
    /// Fill an existing table with row values without writing Batch Update JSON
    TableFill {
        /// Presentation ID or URL to update
        presentation_id: String,
        /// Table object ID to fill
        table_id: String,
        /// Table row values separated by --delimiter. Repeat once per row.
        #[arg(long = "row", required = true)]
        rows: Vec<String>,
        /// Delimiter used to split each --row value into cells
        #[arg(long, default_value = "|")]
        delimiter: String,
        /// Zero-based row index for the first provided row
        #[arg(long, default_value_t = 0)]
        start_row: u32,
        /// Zero-based column index for the first provided cell
        #[arg(long, default_value_t = 0)]
        start_column: u32,
    },
    /// Insert rows into an existing table without writing Batch Update JSON
    TableInsertRows {
        /// Presentation ID or URL to update
        presentation_id: String,
        /// Table object ID to edit
        table_id: String,
        /// Zero-based row index of the reference cell
        #[arg(long)]
        reference_row: u32,
        /// Zero-based column index of the reference cell
        #[arg(long, default_value_t = 0)]
        reference_column: u32,
        /// Number of rows to insert, up to 20 per Slides API request
        #[arg(long, default_value_t = 1, value_parser = clap::value_parser!(u32).range(1..=20))]
        number: u32,
        /// Insert below the reference row instead of above it
        #[arg(long)]
        below: bool,
    },
    /// Delete a row from an existing table without writing Batch Update JSON
    TableDeleteRow {
        /// Presentation ID or URL to update
        presentation_id: String,
        /// Table object ID to edit
        table_id: String,
        /// Zero-based row index of the reference cell
        #[arg(long)]
        reference_row: u32,
        /// Zero-based column index of the reference cell
        #[arg(long, default_value_t = 0)]
        reference_column: u32,
    },
    /// Insert columns into an existing table without writing Batch Update JSON
    TableInsertColumns {
        /// Presentation ID or URL to update
        presentation_id: String,
        /// Table object ID to edit
        table_id: String,
        /// Zero-based row index of the reference cell
        #[arg(long, default_value_t = 0)]
        reference_row: u32,
        /// Zero-based column index of the reference cell
        #[arg(long)]
        reference_column: u32,
        /// Number of columns to insert, up to 20 per Slides API request
        #[arg(long, default_value_t = 1, value_parser = clap::value_parser!(u32).range(1..=20))]
        number: u32,
        /// Insert to the right of the reference column instead of to the left
        #[arg(long)]
        right: bool,
    },
    /// Delete a column from an existing table without writing Batch Update JSON
    TableDeleteColumn {
        /// Presentation ID or URL to update
        presentation_id: String,
        /// Table object ID to edit
        table_id: String,
        /// Zero-based row index of the reference cell
        #[arg(long, default_value_t = 0)]
        reference_row: u32,
        /// Zero-based column index of the reference cell
        #[arg(long)]
        reference_column: u32,
    },
    /// Merge a range of table cells without writing Batch Update JSON
    TableMergeCells {
        /// Presentation ID or URL to update
        presentation_id: String,
        /// Table object ID to edit
        table_id: String,
        /// Zero-based row index of the first cell in the range
        #[arg(long)]
        start_row: u32,
        /// Zero-based column index of the first cell in the range
        #[arg(long)]
        start_column: u32,
        /// Number of rows in the merge range
        #[arg(long, value_parser = clap::value_parser!(u32).range(1..))]
        row_span: u32,
        /// Number of columns in the merge range
        #[arg(long, value_parser = clap::value_parser!(u32).range(1..))]
        column_span: u32,
    },
    /// Unmerge a range of table cells without writing Batch Update JSON
    TableUnmergeCells {
        /// Presentation ID or URL to update
        presentation_id: String,
        /// Table object ID to edit
        table_id: String,
        /// Zero-based row index of the first cell in the range
        #[arg(long)]
        start_row: u32,
        /// Zero-based column index of the first cell in the range
        #[arg(long)]
        start_column: u32,
        /// Number of rows in the unmerge range
        #[arg(long, value_parser = clap::value_parser!(u32).range(1..))]
        row_span: u32,
        /// Number of columns in the unmerge range
        #[arg(long, value_parser = clap::value_parser!(u32).range(1..))]
        column_span: u32,
    },
    /// Add a shape to a slide without writing Batch Update JSON
    Shape {
        /// Presentation ID or URL to update
        presentation_id: String,
        /// Slide page object ID to place the shape on
        #[arg(long)]
        page_id: String,
        /// Shape type to create
        #[arg(long = "type", value_enum)]
        shape_type: SlidesShapeType,
        /// Stable object ID for the new shape. Generated when omitted.
        #[arg(long)]
        object_id: Option<String>,
        /// Left offset in points
        #[arg(long, default_value_t = 72.0)]
        x: f64,
        /// Top offset in points
        #[arg(long, default_value_t = 72.0)]
        y: f64,
        /// Shape width in points
        #[arg(long, default_value_t = 180.0)]
        width: f64,
        /// Shape height in points
        #[arg(long, default_value_t = 120.0)]
        height: f64,
    },
    /// Add a line or connector to a slide without writing Batch Update JSON
    Line {
        /// Presentation ID or URL to update
        presentation_id: String,
        /// Slide page object ID to place the line on
        #[arg(long)]
        page_id: String,
        /// Line category to create
        #[arg(long, value_enum, default_value_t = SlidesLineCategory::Straight)]
        category: SlidesLineCategory,
        /// Stable object ID for the new line. Generated when omitted.
        #[arg(long)]
        object_id: Option<String>,
        /// Left offset in points
        #[arg(long, default_value_t = 72.0)]
        x: f64,
        /// Top offset in points
        #[arg(long, default_value_t = 72.0)]
        y: f64,
        /// Line bounding-box width in points
        #[arg(long, default_value_t = 240.0)]
        width: f64,
        /// Line bounding-box height in points
        #[arg(long, default_value_t = 0.0)]
        height: f64,
    },
    /// Replace text across a presentation or selected slides without writing Batch Update JSON
    ReplaceText {
        /// Presentation ID or URL to update
        presentation_id: String,
        /// Text to find
        #[arg(long)]
        find: String,
        /// Replacement text
        #[arg(long = "replace")]
        replacement: String,
        /// Match case when searching for text
        #[arg(long)]
        match_case: bool,
        /// Slide page object ID to limit replacement to. Repeat for multiple slides.
        #[arg(long = "page-id")]
        page_ids: Vec<String>,
    },
}

#[derive(Debug, Subcommand)]
pub enum SlidesDeckCommand {
    /// Create a local QA bundle from a live Google Slides presentation
    Inspect {
        /// Presentation ID or URL to inspect
        presentation_id: String,
        /// Directory for the inspection report, thumbnails, and montage
        #[arg(long)]
        qa_dir: String,
        /// Export the live presentation as a PowerPoint file
        #[arg(long)]
        export_pptx: Option<String>,
        /// Export the live presentation as a PDF file
        #[arg(long)]
        export_pdf: Option<String>,
        /// Emit the inspection report as JSON
        #[arg(long)]
        json: bool,
    },
}

#[derive(Debug, Subcommand)]
pub enum SlidesSlideCommand {
    /// Create a slide without writing Batch Update JSON
    Create {
        /// Presentation ID or URL to update
        presentation_id: String,
        /// Stable object ID for the new slide. Google generates one when omitted.
        #[arg(long)]
        object_id: Option<String>,
        /// Zero-based insertion index. Appends when omitted.
        #[arg(long)]
        insertion_index: Option<u32>,
        /// Google Slides predefined layout to use
        #[arg(long, value_enum, default_value_t = SlidesPredefinedLayout::Blank)]
        layout: SlidesPredefinedLayout,
    },
    /// Duplicate a slide without writing Batch Update JSON
    Duplicate {
        /// Presentation ID or URL to update
        presentation_id: String,
        /// Slide page object ID to duplicate
        page_id: String,
        /// Stable object ID for the duplicated slide. Google generates one when omitted.
        #[arg(long)]
        object_id: Option<String>,
        /// Zero-based insertion index for the duplicated slide. Requires --object-id.
        #[arg(long, requires = "object_id")]
        insertion_index: Option<u32>,
    },
    /// Move one or more existing slides to a new position without writing Batch Update JSON
    Move {
        /// Presentation ID or URL to update
        presentation_id: String,
        /// Slide page object ID to move. Repeat to move multiple slides together.
        #[arg(long = "page-id", required = true)]
        page_ids: Vec<String>,
        /// Zero-based insertion index for the moved slide group
        #[arg(long)]
        insertion_index: u32,
    },
    /// Set a slide background color without writing Batch Update JSON
    Background {
        /// Presentation ID or URL to update
        presentation_id: String,
        /// Slide page object ID to update
        page_id: String,
        /// Background color as #RRGGBB or RRGGBB
        #[arg(long)]
        color: String,
    },
    /// Delete a slide without writing Batch Update JSON
    Delete {
        /// Presentation ID or URL to update
        presentation_id: String,
        /// Slide page object ID to delete
        page_id: String,
    },
}

#[derive(Debug, Subcommand)]
pub enum SlidesObjectCommand {
    /// Move or scale a shape, image, table, or other page object without writing Batch Update JSON
    Move {
        /// Presentation ID or URL to update
        presentation_id: String,
        /// Page object ID to move or scale
        object_id: String,
        /// Left offset in points
        #[arg(long)]
        x: f64,
        /// Top offset in points
        #[arg(long)]
        y: f64,
        /// Horizontal scale to apply
        #[arg(long, default_value_t = 1.0)]
        scale_x: f64,
        /// Vertical scale to apply
        #[arg(long, default_value_t = 1.0)]
        scale_y: f64,
    },
    /// Bring objects forward or send them backward without writing Batch Update JSON
    Order {
        /// Presentation ID or URL to update
        presentation_id: String,
        /// Page object ID to arrange. Repeat to move multiple objects together.
        #[arg(long = "object-id", required = true)]
        object_ids: Vec<String>,
        /// Z-order operation to apply
        #[arg(long, value_enum)]
        operation: SlidesZOrderOperation,
    },
    /// Group two or more page objects without writing Batch Update JSON
    Group {
        /// Presentation ID or URL to update
        presentation_id: String,
        /// Page object ID to group. Repeat for each child object.
        #[arg(long = "object-id", required = true)]
        object_ids: Vec<String>,
        /// Stable object ID for the new group. Google generates one when omitted.
        #[arg(long)]
        group_id: Option<String>,
    },
    /// Ungroup one or more grouped page objects without writing Batch Update JSON
    Ungroup {
        /// Presentation ID or URL to update
        presentation_id: String,
        /// Group object ID to ungroup. Repeat to ungroup multiple groups on the same slide.
        #[arg(long = "object-id", required = true)]
        object_ids: Vec<String>,
    },
    /// Style a shape or text box fill and outline without writing Batch Update JSON
    Style {
        /// Presentation ID or URL to update
        presentation_id: String,
        /// Shape or text box page object ID to style
        object_id: String,
        /// Fill color as #RRGGBB or RRGGBB
        #[arg(long)]
        fill_color: Option<String>,
        /// Outline color as #RRGGBB or RRGGBB
        #[arg(long)]
        outline_color: Option<String>,
        /// Outline weight in points
        #[arg(long)]
        outline_weight: Option<f64>,
    },
    /// Style a line color and weight without writing Batch Update JSON
    LineStyle {
        /// Presentation ID or URL to update
        presentation_id: String,
        /// Line page object ID to style
        object_id: String,
        /// Line color as #RRGGBB or RRGGBB
        #[arg(long)]
        color: Option<String>,
        /// Line weight in points
        #[arg(long)]
        weight: Option<f64>,
    },
    /// Style text inside a shape or text box without writing Batch Update JSON
    TextStyle {
        /// Presentation ID or URL to update
        presentation_id: String,
        /// Shape or text box page object ID whose text should be styled
        object_id: String,
        /// Text color as #RRGGBB or RRGGBB
        #[arg(long)]
        color: Option<String>,
        /// Font family, such as Arial or Georgia
        #[arg(long)]
        font_family: Option<String>,
        /// Font size in points
        #[arg(long)]
        font_size: Option<f64>,
        /// Set or clear bold. Omit the value to set true.
        #[arg(long, num_args = 0..=1, default_missing_value = "true")]
        bold: Option<bool>,
        /// Set or clear italic. Omit the value to set true.
        #[arg(long, num_args = 0..=1, default_missing_value = "true")]
        italic: Option<bool>,
        /// Set or clear underline. Omit the value to set true.
        #[arg(long, num_args = 0..=1, default_missing_value = "true")]
        underline: Option<bool>,
        /// Zero-based start index for a fixed text range
        #[arg(long)]
        start_index: Option<u32>,
        /// Zero-based end index for a fixed text range
        #[arg(long)]
        end_index: Option<u32>,
    },
    /// Insert text into an existing shape or text box without writing Batch Update JSON
    InsertText {
        /// Presentation ID or URL to update
        presentation_id: String,
        /// Shape or text box page object ID to receive the text
        object_id: String,
        /// Text to insert
        #[arg(long)]
        text: String,
        /// Zero-based text insertion index
        #[arg(long, default_value_t = 0)]
        index: u32,
    },
    /// Delete text from an existing shape or text box without writing Batch Update JSON
    DeleteText {
        /// Presentation ID or URL to update
        presentation_id: String,
        /// Shape or text box page object ID whose text should be deleted
        object_id: String,
        /// Delete all text from the object
        #[arg(long)]
        all: bool,
        /// Zero-based start index for a fixed text range
        #[arg(long)]
        start_index: Option<u32>,
        /// Zero-based end index for a fixed text range
        #[arg(long)]
        end_index: Option<u32>,
    },
    /// Set accessibility alt text on a page object without writing Batch Update JSON
    AltText {
        /// Presentation ID or URL to update
        presentation_id: String,
        /// Page object ID whose alt text should be updated
        object_id: String,
        /// Human-readable alt text title
        #[arg(long)]
        title: Option<String>,
        /// Human-readable alt text description
        #[arg(long)]
        description: Option<String>,
    },
    /// Replace an existing image while preserving its size and position
    ReplaceImage {
        /// Presentation ID or URL to update
        presentation_id: String,
        /// Image page object ID to replace
        image_id: String,
        /// Publicly reachable replacement image URL
        #[arg(long)]
        url: String,
        /// How the replacement image should fit the existing image bounds
        #[arg(long, value_enum, default_value_t = SlidesImageReplaceMethod::CenterInside)]
        method: SlidesImageReplaceMethod,
    },
    /// Delete a shape, image, table, or other page object without writing Batch Update JSON
    Delete {
        /// Presentation ID or URL to update
        presentation_id: String,
        /// Page object ID to delete
        object_id: String,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum SlidesImageReplaceMethod {
    CenterInside,
    CenterCrop,
}

impl SlidesImageReplaceMethod {
    pub fn as_api_value(self) -> &'static str {
        match self {
            SlidesImageReplaceMethod::CenterInside => "CENTER_INSIDE",
            SlidesImageReplaceMethod::CenterCrop => "CENTER_CROP",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum SlidesShapeType {
    Rectangle,
    RoundRectangle,
    Ellipse,
    Arc,
    RightTriangle,
    Triangle,
    Diamond,
    Parallelogram,
    Trapezoid,
    Pentagon,
    Hexagon,
    Cloud,
    #[value(name = "star-5", alias = "star5")]
    Star5,
    Heart,
    Chevron,
    HomePlate,
    RightArrow,
    LeftArrow,
    UpArrow,
    DownArrow,
    Plus,
}

impl SlidesShapeType {
    pub fn api_value(self) -> &'static str {
        match self {
            SlidesShapeType::Rectangle => "RECTANGLE",
            SlidesShapeType::RoundRectangle => "ROUND_RECTANGLE",
            SlidesShapeType::Ellipse => "ELLIPSE",
            SlidesShapeType::Arc => "ARC",
            SlidesShapeType::RightTriangle => "RIGHT_TRIANGLE",
            SlidesShapeType::Triangle => "TRIANGLE",
            SlidesShapeType::Diamond => "DIAMOND",
            SlidesShapeType::Parallelogram => "PARALLELOGRAM",
            SlidesShapeType::Trapezoid => "TRAPEZOID",
            SlidesShapeType::Pentagon => "PENTAGON",
            SlidesShapeType::Hexagon => "HEXAGON",
            SlidesShapeType::Cloud => "CLOUD",
            SlidesShapeType::Star5 => "STAR_5",
            SlidesShapeType::Heart => "HEART",
            SlidesShapeType::Chevron => "CHEVRON",
            SlidesShapeType::HomePlate => "HOME_PLATE",
            SlidesShapeType::RightArrow => "RIGHT_ARROW",
            SlidesShapeType::LeftArrow => "LEFT_ARROW",
            SlidesShapeType::UpArrow => "UP_ARROW",
            SlidesShapeType::DownArrow => "DOWN_ARROW",
            SlidesShapeType::Plus => "PLUS",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum SlidesLineCategory {
    Straight,
    Bent,
    Curved,
}

impl SlidesLineCategory {
    pub fn api_value(self) -> &'static str {
        match self {
            SlidesLineCategory::Straight => "STRAIGHT",
            SlidesLineCategory::Bent => "BENT",
            SlidesLineCategory::Curved => "CURVED",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum SlidesZOrderOperation {
    BringToFront,
    BringForward,
    SendBackward,
    SendToBack,
}

impl SlidesZOrderOperation {
    pub fn api_value(self) -> &'static str {
        match self {
            SlidesZOrderOperation::BringToFront => "BRING_TO_FRONT",
            SlidesZOrderOperation::BringForward => "BRING_FORWARD",
            SlidesZOrderOperation::SendBackward => "SEND_BACKWARD",
            SlidesZOrderOperation::SendToBack => "SEND_TO_BACK",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum SlidesPredefinedLayout {
    Blank,
    CaptionOnly,
    Title,
    TitleAndBody,
    TitleAndTwoColumns,
    TitleOnly,
    SectionHeader,
    SectionTitleAndDescription,
    OneColumnText,
    MainPoint,
    BigNumber,
}

impl SlidesPredefinedLayout {
    pub fn api_value(self) -> &'static str {
        match self {
            SlidesPredefinedLayout::Blank => "BLANK",
            SlidesPredefinedLayout::CaptionOnly => "CAPTION_ONLY",
            SlidesPredefinedLayout::Title => "TITLE",
            SlidesPredefinedLayout::TitleAndBody => "TITLE_AND_BODY",
            SlidesPredefinedLayout::TitleAndTwoColumns => "TITLE_AND_TWO_COLUMNS",
            SlidesPredefinedLayout::TitleOnly => "TITLE_ONLY",
            SlidesPredefinedLayout::SectionHeader => "SECTION_HEADER",
            SlidesPredefinedLayout::SectionTitleAndDescription => "SECTION_TITLE_AND_DESCRIPTION",
            SlidesPredefinedLayout::OneColumnText => "ONE_COLUMN_TEXT",
            SlidesPredefinedLayout::MainPoint => "MAIN_POINT",
            SlidesPredefinedLayout::BigNumber => "BIG_NUMBER",
        }
    }
}

#[derive(Debug, Subcommand)]
pub enum CalendarCommand {
    /// List calendars or inspect calendar metadata
    Calendars {
        #[command(subcommand)]
        command: CalendarCalendarsCommand,
    },
    /// Inspect calendar sharing and access rules
    Acl {
        #[command(subcommand)]
        command: CalendarAclCommand,
    },
    /// Inspect available calendar and event color IDs
    Colors {
        #[command(subcommand)]
        command: CalendarColorsCommand,
    },
    /// List, create, import, update, move, quick-add, or delete Google Calendar events
    Events {
        #[command(subcommand)]
        command: Box<CalendarEventsCommand>,
    },
    /// Query free/busy windows across calendars
    Freebusy {
        /// Query interval start as RFC3339, such as 2026-07-09T09:00:00Z
        #[arg(long)]
        time_min: String,
        /// Query interval end as RFC3339, such as 2026-07-09T17:00:00Z
        #[arg(long)]
        time_max: String,
        /// Calendar or group ID to query. Repeat for multiple calendars.
        #[arg(long = "calendar", required = true)]
        calendars: Vec<String>,
        /// Time zone used in the response, such as Asia/Bangkok.
        #[arg(long)]
        time_zone: Option<String>,
        /// Maximum members to expand for a group.
        #[arg(long)]
        group_expansion_max: Option<u32>,
        /// Maximum calendars to expand.
        #[arg(long)]
        calendar_expansion_max: Option<u32>,
        /// Emit raw JSON response
        #[arg(long)]
        json: bool,
    },
}

#[derive(Debug, Subcommand)]
pub enum CalendarColorsCommand {
    /// Read the available color palettes for calendars and events
    Get {
        /// Emit raw JSON response
        #[arg(long)]
        json: bool,
    },
}

#[derive(Debug, Subcommand)]
pub enum CalendarAclCommand {
    /// Add an access control rule to a calendar
    Add {
        /// Calendar ID to share. Use primary for the account's primary calendar.
        calendar_id: String,
        /// Scope type for the rule.
        #[arg(long)]
        scope: CalendarAclScope,
        /// Scope value, such as a user email, group email, or domain. Omit for default scope.
        #[arg(long)]
        value: Option<String>,
        /// Access role to grant.
        #[arg(long)]
        role: CalendarAclRole,
        /// Suppress Google Calendar sharing notification emails.
        #[arg(long)]
        no_send_notifications: bool,
        /// Emit raw JSON response
        #[arg(long)]
        json: bool,
    },
    /// List access control rules for a calendar
    List {
        /// Calendar ID to inspect. Use primary for the account's primary calendar.
        calendar_id: String,
        /// Maximum number of ACL rules to return (default: 50)
        #[arg(long)]
        limit: Option<u32>,
        /// Fetch all ACL rules across all pages
        #[arg(long)]
        all: bool,
        /// Emit newline-delimited JSON
        #[arg(long)]
        json: bool,
    },
    /// Read one access control rule by rule ID
    Get {
        /// Calendar ID to inspect. Use primary for the account's primary calendar.
        calendar_id: String,
        /// ACL rule ID, such as user:teammate@example.com or default.
        rule_id: String,
        /// Emit raw JSON response
        #[arg(long)]
        json: bool,
    },
    /// Delete one access control rule
    Delete {
        /// Calendar ID containing the rule. Use primary for the account's primary calendar.
        calendar_id: String,
        /// ACL rule ID, such as user:teammate@example.com or default.
        rule_id: String,
    },
    /// Partially update one access control rule
    Patch {
        /// Calendar ID containing the rule. Use primary for the account's primary calendar.
        calendar_id: String,
        /// ACL rule ID, such as user:teammate@example.com or default.
        rule_id: String,
        /// Access role to set.
        #[arg(long)]
        role: CalendarAclRole,
        /// Emit raw JSON response
        #[arg(long)]
        json: bool,
    },
    /// Replace one access control rule
    Update {
        /// Calendar ID containing the rule. Use primary for the account's primary calendar.
        calendar_id: String,
        /// ACL rule ID, such as user:teammate@example.com or default.
        rule_id: String,
        /// Scope type for the replacement rule.
        #[arg(long)]
        scope: CalendarAclScope,
        /// Scope value, such as a user email, group email, or domain. Omit for default scope.
        #[arg(long)]
        value: Option<String>,
        /// Access role to set.
        #[arg(long)]
        role: CalendarAclRole,
        /// Emit raw JSON response
        #[arg(long)]
        json: bool,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum CalendarAclScope {
    Default,
    User,
    Group,
    Domain,
}

impl CalendarAclScope {
    pub fn api_value(self) -> &'static str {
        match self {
            CalendarAclScope::Default => "default",
            CalendarAclScope::User => "user",
            CalendarAclScope::Group => "group",
            CalendarAclScope::Domain => "domain",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum CalendarAclRole {
    None,
    FreeBusyReader,
    Reader,
    Writer,
    Owner,
}

impl CalendarAclRole {
    pub fn api_value(self) -> &'static str {
        match self {
            CalendarAclRole::None => "none",
            CalendarAclRole::FreeBusyReader => "freeBusyReader",
            CalendarAclRole::Reader => "reader",
            CalendarAclRole::Writer => "writer",
            CalendarAclRole::Owner => "owner",
        }
    }
}

#[derive(Debug, Subcommand)]
pub enum CalendarCalendarsCommand {
    /// List calendars visible in the account's calendar list
    List {
        /// Maximum number of calendars to return (default: 50)
        #[arg(long)]
        limit: Option<u32>,
        /// Fetch all calendars across all pages
        #[arg(long)]
        all: bool,
        /// Emit newline-delimited JSON
        #[arg(long)]
        json: bool,
    },
    /// Read one calendar's metadata
    Get {
        /// Calendar ID to read. Use primary for the account's primary calendar.
        calendar_id: String,
    },
    /// Create a secondary calendar
    Create {
        /// Calendar title
        #[arg(long)]
        summary: String,
        /// Calendar description
        #[arg(long)]
        description: Option<String>,
        /// Calendar location
        #[arg(long)]
        location: Option<String>,
        /// Calendar time zone, such as Asia/Bangkok
        #[arg(long)]
        time_zone: Option<String>,
    },
    /// Replace one calendar's editable metadata
    Update {
        /// Calendar ID to update. Primary calendars can be updated.
        calendar_id: String,
        /// Calendar title
        #[arg(long)]
        summary: String,
        /// Calendar description
        #[arg(long)]
        description: Option<String>,
        /// Calendar location
        #[arg(long)]
        location: Option<String>,
        /// Calendar time zone, such as Asia/Bangkok
        #[arg(long)]
        time_zone: Option<String>,
    },
    /// Patch one calendar's editable metadata
    Patch {
        /// Calendar ID to patch. Primary calendars can be patched.
        calendar_id: String,
        /// Calendar title
        #[arg(long)]
        summary: Option<String>,
        /// Calendar description
        #[arg(long)]
        description: Option<String>,
        /// Calendar location
        #[arg(long)]
        location: Option<String>,
        /// Calendar time zone, such as Asia/Bangkok
        #[arg(long)]
        time_zone: Option<String>,
    },
    /// Delete a secondary calendar
    Delete {
        /// Calendar ID to delete. Primary calendars cannot be deleted.
        calendar_id: String,
    },
    /// Manage the authenticated user's calendar list entry settings
    ListEntry {
        #[command(subcommand)]
        command: CalendarListEntryCommand,
    },
}

#[derive(Debug, Subcommand)]
pub enum CalendarListEntryCommand {
    /// Add an existing calendar to the authenticated user's calendar list
    Add {
        /// Calendar ID to add to the authenticated user's calendar list.
        calendar_id: String,
        /// Display name override for this calendar in the authenticated user's list.
        #[arg(long)]
        summary_override: Option<String>,
        /// Calendar color ID from `goog calendar colors get`.
        #[arg(long)]
        color_id: Option<String>,
        /// Hide this calendar in the authenticated user's calendar list.
        #[arg(long)]
        hidden: Option<bool>,
        /// Show this calendar's events in the Google Calendar UI.
        #[arg(long)]
        selected: Option<bool>,
        /// Default reminder as METHOD:MINUTES, where METHOD is popup or email. Repeat for multiple reminders.
        #[arg(long)]
        default_reminder: Vec<String>,
        /// Emit raw JSON response
        #[arg(long)]
        json: bool,
    },
    /// Read per-user settings for one calendar list entry
    Get {
        /// Calendar ID to read. Use primary for the account's primary calendar.
        calendar_id: String,
        /// Emit raw JSON response
        #[arg(long)]
        json: bool,
    },
    /// Replace per-user settings for one calendar list entry
    Update {
        /// Calendar ID to replace. Use primary for the account's primary calendar.
        calendar_id: String,
        /// Display name override for this calendar in the authenticated user's list.
        #[arg(long)]
        summary_override: Option<String>,
        /// Calendar color ID from `goog calendar colors get`.
        #[arg(long)]
        color_id: Option<String>,
        /// Hide or unhide this calendar in the authenticated user's calendar list.
        #[arg(long)]
        hidden: Option<bool>,
        /// Show or hide this calendar's events in the Google Calendar UI.
        #[arg(long)]
        selected: Option<bool>,
        /// Default reminder as METHOD:MINUTES, where METHOD is popup or email. Repeat for multiple reminders.
        #[arg(long)]
        default_reminder: Vec<String>,
        /// Clear default reminders for this calendar list entry.
        #[arg(long, conflicts_with = "default_reminder")]
        clear_default_reminders: bool,
        /// Emit raw JSON response
        #[arg(long)]
        json: bool,
    },
    /// Remove one calendar from the authenticated user's calendar list
    Delete {
        /// Calendar ID to remove from the authenticated user's calendar list.
        calendar_id: String,
    },
    /// Patch per-user settings for one calendar list entry
    Patch {
        /// Calendar ID to patch. Use primary for the account's primary calendar.
        calendar_id: String,
        /// Display name override for this calendar in the authenticated user's list.
        #[arg(long)]
        summary_override: Option<String>,
        /// Calendar color ID from `goog calendar colors get`.
        #[arg(long)]
        color_id: Option<String>,
        /// Hide or unhide this calendar in the authenticated user's calendar list.
        #[arg(long)]
        hidden: Option<bool>,
        /// Show or hide this calendar's events in the Google Calendar UI.
        #[arg(long)]
        selected: Option<bool>,
        /// Default reminder as METHOD:MINUTES, where METHOD is popup or email. Repeat for multiple reminders.
        #[arg(long)]
        default_reminder: Vec<String>,
        /// Clear default reminders for this calendar list entry.
        #[arg(long, conflicts_with = "default_reminder")]
        clear_default_reminders: bool,
        /// Emit raw JSON response
        #[arg(long)]
        json: bool,
    },
}

#[derive(Debug, Subcommand)]
pub enum CalendarEventsCommand {
    /// List events on a calendar
    List {
        /// Calendar ID to read. Use primary for the account's primary calendar.
        calendar_id: String,
        /// Maximum number of events to return (default: 50)
        #[arg(long)]
        limit: Option<u32>,
        /// Fetch all events across all pages
        #[arg(long)]
        all: bool,
        /// Lower bound for event start time as RFC3339, such as 2026-07-09T09:00:00Z
        #[arg(long)]
        time_min: Option<String>,
        /// Upper bound for event start time as RFC3339, such as 2026-07-10T09:00:00Z
        #[arg(long)]
        time_max: Option<String>,
        /// Time zone used for returned event times, such as Asia/Bangkok
        #[arg(long)]
        time_zone: Option<String>,
        /// Free-text search query
        #[arg(long)]
        query: Option<String>,
        /// Lower bound for event last modification time as RFC3339
        #[arg(long)]
        updated_min: Option<String>,
        /// Incremental sync token from a previous full events list response
        #[arg(long)]
        sync_token: Option<String>,
        /// Filter events by iCalendar UID
        #[arg(long, alias = "ical-uid")]
        i_cal_uid: Option<String>,
        /// Filter by private extended property as NAME=VALUE. Repeat for multiple filters.
        #[arg(long)]
        private_extended_property: Vec<String>,
        /// Filter by shared extended property as NAME=VALUE. Repeat for multiple filters.
        #[arg(long)]
        shared_extended_property: Vec<String>,
        /// Filter by event type. Repeat for multiple types.
        #[arg(long, value_enum)]
        event_type: Vec<CalendarEventType>,
        /// Maximum attendees to include per event in the response
        #[arg(long)]
        max_attendees: Option<u32>,
        /// Expand recurring events into instances
        #[arg(long)]
        single_events: bool,
        /// Include deleted events with cancelled status
        #[arg(long)]
        show_deleted: bool,
        /// Include hidden invitations
        #[arg(long)]
        show_hidden_invitations: bool,
        /// Order events by start time or last update time
        #[arg(long, value_enum)]
        order_by: Option<CalendarEventsOrderBy>,
        /// Emit newline-delimited JSON
        #[arg(long)]
        json: bool,
    },
    /// Read one event from a calendar
    Get {
        /// Calendar ID to read. Use primary for the account's primary calendar.
        calendar_id: String,
        /// Event ID to read
        event_id: String,
        /// Emit raw JSON response
        #[arg(long)]
        json: bool,
    },
    /// List generated instances for a recurring event
    Instances {
        /// Calendar ID to read. Use primary for the account's primary calendar.
        calendar_id: String,
        /// Recurring event ID to expand
        event_id: String,
        /// Maximum number of instances to return (default: 50)
        #[arg(long)]
        limit: Option<u32>,
        /// Fetch all instances across all pages
        #[arg(long)]
        all: bool,
        /// Lower bound for instance start time as RFC3339, such as 2026-07-09T09:00:00Z
        #[arg(long)]
        time_min: Option<String>,
        /// Upper bound for instance start time as RFC3339, such as 2026-07-10T09:00:00Z
        #[arg(long)]
        time_max: Option<String>,
        /// Emit newline-delimited JSON
        #[arg(long)]
        json: bool,
    },
    /// Create an event from flags or an Events resource JSON body
    Create {
        /// Calendar ID to update. Use primary for the account's primary calendar.
        calendar_id: String,
        /// Path to an Event JSON request body, or - for stdin
        #[arg(long)]
        event: Option<String>,
        /// Event summary. Required unless --event is used.
        #[arg(long, required_unless_present = "event", conflicts_with = "event")]
        summary: Option<String>,
        /// Event start as RFC3339 date-time, or YYYY-MM-DD with --all-day.
        #[arg(long, required_unless_present = "event", conflicts_with = "event")]
        start: Option<String>,
        /// Event end as RFC3339 date-time, or YYYY-MM-DD with --all-day.
        #[arg(long, required_unless_present = "event", conflicts_with = "event")]
        end: Option<String>,
        /// IANA time zone for date-time events, such as Asia/Bangkok.
        #[arg(long, conflicts_with = "event")]
        time_zone: Option<String>,
        /// Treat --start and --end as all-day dates.
        #[arg(long, conflicts_with = "event")]
        all_day: bool,
        /// Event location.
        #[arg(long, conflicts_with = "event")]
        location: Option<String>,
        /// Event description.
        #[arg(long, conflicts_with = "event")]
        description: Option<String>,
        /// Event color ID from `goog calendar colors get`.
        #[arg(long, conflicts_with = "event")]
        color_id: Option<String>,
        /// Attendee email address. Repeat for multiple attendees.
        #[arg(long, conflicts_with = "event")]
        attendee: Vec<String>,
        /// Recurrence rule or date entry, such as RRULE:FREQ=WEEKLY;COUNT=4. Repeat for multiple entries.
        #[arg(long, conflicts_with = "event")]
        recurrence: Vec<String>,
        /// Reminder override as METHOD:MINUTES, where METHOD is popup or email. Repeat for multiple reminders.
        #[arg(long, conflicts_with = "event", conflicts_with = "no_reminders")]
        reminder: Vec<String>,
        /// Disable default reminders for this event.
        #[arg(long, conflicts_with = "event")]
        no_reminders: bool,
        /// Add a Google Meet conference link to the event.
        #[arg(long, conflicts_with = "event")]
        google_meet: bool,
        /// Stable conference create request ID. Generated when --google-meet is used without this flag.
        #[arg(long, conflicts_with = "event", requires = "google_meet")]
        meet_request_id: Option<String>,
        /// Guests who should receive creation notifications: all, external-only, or none.
        #[arg(long, value_enum)]
        send_updates: Option<CalendarSendUpdates>,
    },
    /// Import a private event copy from flags or an Events resource JSON body
    Import {
        /// Calendar ID to update. Use primary for the account's primary calendar.
        calendar_id: String,
        /// Path to an Event JSON request body, or - for stdin
        #[arg(long)]
        event: Option<String>,
        /// Event summary. Required unless --event is used.
        #[arg(long, required_unless_present = "event", conflicts_with = "event")]
        summary: Option<String>,
        /// Event start as RFC3339 date-time, or YYYY-MM-DD with --all-day.
        #[arg(long, required_unless_present = "event", conflicts_with = "event")]
        start: Option<String>,
        /// Event end as RFC3339 date-time, or YYYY-MM-DD with --all-day.
        #[arg(long, required_unless_present = "event", conflicts_with = "event")]
        end: Option<String>,
        /// IANA time zone for date-time events, such as Asia/Bangkok.
        #[arg(long, conflicts_with = "event")]
        time_zone: Option<String>,
        /// Treat --start and --end as all-day dates.
        #[arg(long, conflicts_with = "event")]
        all_day: bool,
        /// Event location.
        #[arg(long, conflicts_with = "event")]
        location: Option<String>,
        /// Event description.
        #[arg(long, conflicts_with = "event")]
        description: Option<String>,
        /// Event color ID from `goog calendar colors get`.
        #[arg(long, conflicts_with = "event")]
        color_id: Option<String>,
        /// Attendee email address. Repeat for multiple attendees.
        #[arg(long, conflicts_with = "event")]
        attendee: Vec<String>,
        /// Recurrence rule or date entry, such as RRULE:FREQ=WEEKLY;COUNT=4. Repeat for multiple entries.
        #[arg(long, conflicts_with = "event")]
        recurrence: Vec<String>,
        /// Reminder override as METHOD:MINUTES, where METHOD is popup or email. Repeat for multiple reminders.
        #[arg(long, conflicts_with = "event", conflicts_with = "no_reminders")]
        reminder: Vec<String>,
        /// Disable default reminders for this event.
        #[arg(long, conflicts_with = "event")]
        no_reminders: bool,
    },
    /// Replace an event from flags or an Events resource JSON body
    Update {
        /// Calendar ID to update. Use primary for the account's primary calendar.
        calendar_id: String,
        /// Event ID to update
        event_id: String,
        /// Path to an Event JSON request body, or - for stdin
        #[arg(long)]
        event: Option<String>,
        /// Event summary. Required unless --event is used.
        #[arg(long, required_unless_present = "event", conflicts_with = "event")]
        summary: Option<String>,
        /// Event start as RFC3339 date-time, or YYYY-MM-DD with --all-day.
        #[arg(long, required_unless_present = "event", conflicts_with = "event")]
        start: Option<String>,
        /// Event end as RFC3339 date-time, or YYYY-MM-DD with --all-day.
        #[arg(long, required_unless_present = "event", conflicts_with = "event")]
        end: Option<String>,
        /// IANA time zone for date-time events, such as Asia/Bangkok.
        #[arg(long, conflicts_with = "event")]
        time_zone: Option<String>,
        /// Treat --start and --end as all-day dates.
        #[arg(long, conflicts_with = "event")]
        all_day: bool,
        /// Event location.
        #[arg(long, conflicts_with = "event")]
        location: Option<String>,
        /// Event description.
        #[arg(long, conflicts_with = "event")]
        description: Option<String>,
        /// Event color ID from `goog calendar colors get`.
        #[arg(long, conflicts_with = "event")]
        color_id: Option<String>,
        /// Attendee email address. Repeat for multiple attendees.
        #[arg(long, conflicts_with = "event")]
        attendee: Vec<String>,
        /// Recurrence rule or date entry, such as RRULE:FREQ=WEEKLY;COUNT=4. Repeat for multiple entries.
        #[arg(long, conflicts_with = "event")]
        recurrence: Vec<String>,
        /// Reminder override as METHOD:MINUTES, where METHOD is popup or email. Repeat for multiple reminders.
        #[arg(long, conflicts_with = "event", conflicts_with = "no_reminders")]
        reminder: Vec<String>,
        /// Disable default reminders for this event.
        #[arg(long, conflicts_with = "event")]
        no_reminders: bool,
        /// Add a Google Meet conference link to the event.
        #[arg(long, conflicts_with = "event")]
        google_meet: bool,
        /// Stable conference create request ID. Generated when --google-meet is used without this flag.
        #[arg(long, conflicts_with = "event", requires = "google_meet")]
        meet_request_id: Option<String>,
        /// Guests who should receive update notifications: all, external-only, or none.
        #[arg(long, value_enum)]
        send_updates: Option<CalendarSendUpdates>,
    },
    /// Partially update an event from flags or an Events resource JSON body
    Patch {
        /// Calendar ID to update. Use primary for the account's primary calendar.
        calendar_id: String,
        /// Event ID to patch
        event_id: String,
        /// Path to an Event JSON request body, or - for stdin
        #[arg(long)]
        event: Option<String>,
        /// Event summary.
        #[arg(long, conflicts_with = "event")]
        summary: Option<String>,
        /// Event start as RFC3339 date-time, or YYYY-MM-DD with --all-day.
        #[arg(long, conflicts_with = "event")]
        start: Option<String>,
        /// Event end as RFC3339 date-time, or YYYY-MM-DD with --all-day.
        #[arg(long, conflicts_with = "event")]
        end: Option<String>,
        /// IANA time zone for patched date-time fields, such as Asia/Bangkok.
        #[arg(long, conflicts_with = "event")]
        time_zone: Option<String>,
        /// Treat patched --start and --end values as all-day dates.
        #[arg(long, conflicts_with = "event")]
        all_day: bool,
        /// Event location.
        #[arg(long, conflicts_with = "event")]
        location: Option<String>,
        /// Event description.
        #[arg(long, conflicts_with = "event")]
        description: Option<String>,
        /// Event color ID from `goog calendar colors get`.
        #[arg(long, conflicts_with = "event")]
        color_id: Option<String>,
        /// Attendee email address. Repeat for multiple attendees.
        #[arg(long, conflicts_with = "event")]
        attendee: Vec<String>,
        /// Recurrence rule or date entry, such as RRULE:FREQ=WEEKLY;COUNT=4. Repeat for multiple entries.
        #[arg(long, conflicts_with = "event")]
        recurrence: Vec<String>,
        /// Reminder override as METHOD:MINUTES, where METHOD is popup or email. Repeat for multiple reminders.
        #[arg(long, conflicts_with = "event", conflicts_with = "no_reminders")]
        reminder: Vec<String>,
        /// Disable default reminders for this event.
        #[arg(long, conflicts_with = "event")]
        no_reminders: bool,
        /// Add a Google Meet conference link to the event.
        #[arg(long, conflicts_with = "event")]
        google_meet: bool,
        /// Stable conference create request ID. Generated when --google-meet is used without this flag.
        #[arg(long, conflicts_with = "event", requires = "google_meet")]
        meet_request_id: Option<String>,
        /// Guests who should receive update notifications: all, external-only, or none.
        #[arg(long, value_enum)]
        send_updates: Option<CalendarSendUpdates>,
    },
    /// Move an event from one calendar to another
    Move {
        /// Source calendar ID. Use primary for the account's primary calendar.
        source_calendar_id: String,
        /// Event ID to move
        event_id: String,
        /// Destination calendar ID
        #[arg(long)]
        destination: String,
    },
    /// Create an event from natural language text
    QuickAdd {
        /// Calendar ID to update. Use primary for the account's primary calendar.
        calendar_id: String,
        /// Natural language event text, such as "Lunch with Sam tomorrow at noon"
        text: String,
        /// Guests who should receive creation notifications: all, external-only, or none.
        #[arg(long, value_enum)]
        send_updates: Option<CalendarSendUpdates>,
    },
    /// Delete an event from a calendar
    Delete {
        /// Calendar ID to update. Use primary for the account's primary calendar.
        calendar_id: String,
        /// Event ID to delete
        event_id: String,
        /// Guests who should receive deletion notifications: all, external-only, or none.
        #[arg(long, value_enum)]
        send_updates: Option<CalendarSendUpdates>,
    },
}

#[derive(Clone, Copy, Debug, clap::ValueEnum)]
pub enum CalendarSendUpdates {
    All,
    ExternalOnly,
    None,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, clap::ValueEnum)]
pub enum CalendarEventsOrderBy {
    StartTime,
    Updated,
}

impl CalendarEventsOrderBy {
    pub fn api_value(self) -> &'static str {
        match self {
            CalendarEventsOrderBy::StartTime => "startTime",
            CalendarEventsOrderBy::Updated => "updated",
        }
    }

    pub fn from_api_value(value: &str) -> Option<Self> {
        match value {
            "startTime" => Some(CalendarEventsOrderBy::StartTime),
            "updated" => Some(CalendarEventsOrderBy::Updated),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum)]
pub enum CalendarEventType {
    Birthday,
    Default,
    FocusTime,
    FromGmail,
    OutOfOffice,
    WorkingLocation,
}

impl CalendarEventType {
    pub fn api_value(self) -> &'static str {
        match self {
            CalendarEventType::Birthday => "birthday",
            CalendarEventType::Default => "default",
            CalendarEventType::FocusTime => "focusTime",
            CalendarEventType::FromGmail => "fromGmail",
            CalendarEventType::OutOfOffice => "outOfOffice",
            CalendarEventType::WorkingLocation => "workingLocation",
        }
    }
}

impl DocsCommand {
    /// Resolves the `document_id` field of any variant to a bare Document ID,
    /// extracting it first if a Google Docs/Drive URL was passed instead.
    pub fn normalize_document_id(&mut self) {
        let document_id = match self {
            DocsCommand::Create { .. } | DocsCommand::List { .. } => return,
            DocsCommand::ExportText { document_id } => document_id,
            DocsCommand::ExportMarkdown { document_id, .. } => document_id,
            DocsCommand::Copy {
                source_document_id, ..
            } => source_document_id,
            DocsCommand::Compare {
                source_document_id,
                target_document_id,
                ..
            } => {
                *source_document_id = crate::docs::extract_document_id(source_document_id);
                *target_document_id = crate::docs::extract_document_id(target_document_id);
                return;
            }
            DocsCommand::ExportPdf { document_id, .. }
            | DocsCommand::Map { document_id, .. }
            | DocsCommand::Comments { document_id, .. }
            | DocsCommand::CommentCreate { document_id, .. }
            | DocsCommand::CommentEdit { document_id, .. }
            | DocsCommand::CommentReply { document_id, .. }
            | DocsCommand::CommentResolve { document_id, .. }
            | DocsCommand::CommentDelete { document_id, .. }
            | DocsCommand::Suggestions { document_id, .. }
            | DocsCommand::SuggestionAccept { document_id, .. }
            | DocsCommand::SuggestionReject { document_id, .. }
            | DocsCommand::SuggestionDelete { document_id, .. }
            | DocsCommand::Get { document_id, .. }
            | DocsCommand::BatchUpdate { document_id, .. } => document_id,
            DocsCommand::ListFormat { command } => match command {
                DocsListCommand::Apply { document_id, .. } => document_id,
            },
            DocsCommand::Style { command } => match command.as_mut() {
                DocsStyleCommand::Apply { document_id, .. }
                | DocsStyleCommand::Named { document_id, .. }
                | DocsStyleCommand::Page { document_id, .. }
                | DocsStyleCommand::Template { document_id, .. } => document_id,
                DocsStyleCommand::CopyNamed {
                    source_document_id,
                    target_document_id,
                    ..
                }
                | DocsStyleCommand::CopyPage {
                    source_document_id,
                    target_document_id,
                    ..
                } => {
                    *source_document_id = crate::docs::extract_document_id(source_document_id);
                    *target_document_id = crate::docs::extract_document_id(target_document_id);
                    return;
                }
            },
            DocsCommand::Header { command } => match command {
                DocsHeaderCommand::Create { document_id, .. } => document_id,
            },
            DocsCommand::Footer { command } => match command {
                DocsFooterCommand::Create { document_id, .. } => document_id,
            },
            DocsCommand::Break { command } => match command {
                DocsBreakCommand::Page { document_id, .. }
                | DocsBreakCommand::Section { document_id, .. } => document_id,
            },
            DocsCommand::Footnote { command } => match command {
                DocsFootnoteCommand::Insert { document_id, .. } => document_id,
            },
            DocsCommand::Image { command } => match command {
                DocsImageCommand::Insert { document_id, .. } => document_id,
            },
            DocsCommand::Table { command } => match command {
                DocsTableCommand::Insert { document_id, .. }
                | DocsTableCommand::Edit { document_id, .. }
                | DocsTableCommand::Columns { document_id, .. }
                | DocsTableCommand::HeaderRows { document_id, .. }
                | DocsTableCommand::Style { document_id, .. } => document_id,
            },
            DocsCommand::NamedRange { command } => match command {
                DocsNamedRangeCommand::Create { document_id, .. }
                | DocsNamedRangeCommand::Delete { document_id, .. } => document_id,
            },
            DocsCommand::Text { command } => match command {
                DocsTextCommand::Search { document_id, .. }
                | DocsTextCommand::Insert { document_id, .. }
                | DocsTextCommand::Replace { document_id, .. } => document_id,
            },
        };
        *document_id = crate::docs::extract_document_id(document_id);
    }
}

#[derive(Debug, Subcommand)]
pub enum DocsCommand {
    /// List native Google Docs Documents from Google Drive
    List {
        /// Maximum number of Documents to return (default: 50)
        #[arg(long)]
        limit: Option<u32>,
        /// Fetch all Documents across all pages
        #[arg(long)]
        all: bool,
        /// Drive folder ID to list Documents from
        #[arg(long)]
        folder: Option<String>,
        /// Emit newline-delimited JSON
        #[arg(long)]
        json: bool,
    },
    /// Create a new, blank Google Docs Document
    #[command(after_long_help = "Output shape:
  Prints the created Document ID and its Google Docs edit URL, tab-separated.

Notes:
  Without --folder, the Document is created at the root of My Drive.
  With --folder, it is created directly inside that Drive folder, and the account is resolved from the folder.
  Follow up with `goog docs batch-update` or the other `goog docs` editing commands to add content.

Markdown:
  --markdown FILE (or - for stdin) fills the new Document with the Markdown as native Docs formatting, the reverse of docs export-markdown.
  Headings, bold, italic, strikethrough, links, code, lists, tables, images from public URLs and footnotes become their Docs forms.
  Tab Markers (<!-- goog:tab [\"Parent\",\"Child\"] --> lines from a multi-tab export) become tabs and child tabs with those titles.
  Anything the Docs API cannot write, such as horizontal rules or image alt text, is reported on stderr.
  If writing the content fails, the error names the created Document so it can be trashed.")]
    Create {
        /// Title for the new Google Docs Document
        title: String,
        /// Drive folder ID to create the Document in (defaults to the root of My Drive)
        #[arg(long)]
        folder: Option<String>,
        /// Markdown file to fill the Document with, or - for stdin
        #[arg(long, value_name = "FILE")]
        markdown: Option<String>,
    },
    /// Print a document's body content as plain text
    ExportText {
        /// Google Docs Document ID or URL to export
        document_id: String,
    },
    /// Export a Document, or one tab of it, as Markdown
    #[command(after_long_help = "Output shape:
  Without --output, prints the Markdown to stdout.
  With --output, writes the Markdown to that file and prints the path and byte count, tab-separated.
  Anything Markdown cannot express is listed on stderr as a warning with a count; stdout stays pure Markdown.

Mapping:
  Heading 1 to 6 become # to ######; Title becomes # and Subtitle a plain paragraph.
  Bold, italic and strikethrough become **, * and ~~; web links become [text](url).
  Text in a monospace font (such as Courier New or Roboto Mono) becomes `code`; paragraphs entirely in a monospace font become a fenced code block.
  Bullet and numbered lists keep their nesting, and numbered lists keep their numbers.
  Tables become pipe tables with the first row as the header.
  Images become ![alt](url) links to Google-hosted image URLs, which expire about 30 minutes after export.
  Footnotes become [^1] references with definitions after each tab.

Notes:
  Without --tab-id, every tab is exported in order, including child tabs; when the Document has more than one tab, each tab starts with a <!-- goog:tab [\"Parent\",\"Child\"] --> marker line.
  --tab-id accepts a tab ID or a tab title and exports only that tab's own body, without its child tabs.
  Underline, page breaks, equations, tables of contents, merged cells and links to headings or bookmarks have no Markdown form; each is reported on stderr.
  DOCUMENT_ID also accepts a full Google Docs or Drive URL.")]
    ExportMarkdown {
        /// Google Docs Document ID or URL to export
        document_id: String,
        /// Document tab ID or title to export; defaults to every tab
        #[arg(long, value_name = "TAB")]
        tab_id: Option<String>,
        /// Destination Markdown file; defaults to stdout
        #[arg(long, short)]
        output: Option<String>,
    },
    /// Copy an existing Google Doc as a reusable template
    #[command(after_long_help = "Output shape:
  Prints the accepted copied Document ID and its Google Docs edit URL, tab-separated.
  With --verify-fidelity, the tab-separated success output is withheld unless every semantic scope matches.
  With --json, emits newline-delimited JSON and withholds the typed copy acceptance record unless fidelity verification succeeds.
  Verified comparison replay commands pin the resolved account used for both documents.
  Verified acceptance records identify both document IDs, Google-confirmed titles, and edit URLs, the resolved account, goog CLI version, execution OS and architecture, running executable path and SHA-256, acceptance time, the exact source and copied revisions, the comparison report type and schema, the fingerprint algorithm, the replay command, and the four matched scope fingerprints.

Notes:
  Copying preserves document components that the Google Docs API cannot create directly, including native tables of contents, page-number auto text, positioned images, and first-page header content.
  Use --required-executable-sha256 to reject the copy if the running goog binary differs from the reviewed binary.
  Use --required-source-revision-id to reject the copy if the source changed after it was inspected.
  Use --verify-fidelity to capture and validate the source before copying, then compare the completed copy with that exact snapshot across every semantic scope.
  Workspace or source-file download, print, and copy restrictions can remain effective on the copied document.
  Use --folder to place the copy in a specific Drive folder; otherwise Google Drive decides where the copy goes.
  SOURCE_DOCUMENT_ID accepts either a bare Document ID or a full Google Docs or Drive URL.")]
    Copy {
        /// Existing Google Doc to copy, as a Document ID or URL
        source_document_id: String,
        /// Title for the copied Google Doc
        title: String,
        /// Drive folder ID to place the copy in
        #[arg(long)]
        folder: Option<String>,
        /// Reject the copy unless the running goog executable has this SHA-256
        #[arg(long)]
        required_executable_sha256: Option<String>,
        /// Reject the copy unless the source is at this revision
        #[arg(long)]
        required_source_revision_id: Option<String>,
        /// Compare the completed copy with the source and fail if they differ
        #[arg(long)]
        verify_fidelity: bool,
        /// Emit newline-delimited JSON comparison and acceptance records
        #[arg(long)]
        json: bool,
    },
    /// Compare the semantic fidelity of two Google Docs
    #[command(after_long_help = "Notes:
  Compares component inventory, named and page styles, formatting, and mapped content properties.
  Use --scope to compare only inventory, visual-system, formatting, or content properties.
  Mismatches include complete path-pattern counts, a representative example for every pattern, and JSON Pointer previews with source and target values.
  Use --max-differences to control how many paths are shown per scope, or set it to 0 to suppress raw path previews.
  Use --summary-only to suppress mismatch patterns and raw paths while retaining fingerprints, counts, and acceptance behavior.
  Use --difference-pattern to show concrete paths for one reported pattern while retaining complete counts and acceptance behavior.
  Human-readable reports summarize total, displayed, and limit-hidden differences; filtered reports also separate matching paths from differences outside the selected pattern.
  JSON reports expose report-level and per-scope totals for displayed paths, paths hidden by --max-differences, and paths hidden by --summary-only; filtered reports also distinguish matching paths from differences outside the selected pattern.
  Reports include a stable report type, schema version, revision-guarded replay command, the UTC comparison time, goog CLI version, execution OS and architecture, executable path and SHA-256, comparison settings, and identify both live documents by title, ID, edit URL, compared revision ID, and the account that accessed each document.
  Replay commands pin and verify the recorded goog executable path and SHA-256, plus the resolved account shared by both documents, or use --source-account and --target-account when the accounts differ.
  Use --required-executable-sha256 to reject a comparison before document access when the running goog binary differs from the recorded executable.
  Use --required-source-revision-id and --required-target-revision-id to reject evidence replay after either document changes.
  An unknown difference pattern is rejected with the closest reported patterns so a typo cannot produce an empty, misleading preview.
  Use --fail-on-difference to return a nonzero exit status when any scope differs.
  Google-assigned object, heading, segment, and list IDs are ignored.
  Visual-system comparison ignores equivalent defaults that Google materializes after style copying.
  A matching result still requires page-level visual inspection for final acceptance.
  Both document arguments accept a bare Document ID or a full Google Docs or Drive URL.")]
    Compare {
        /// Source Google Doc to use as the fidelity reference
        source_document_id: String,
        /// Target Google Doc to validate
        target_document_id: String,
        /// Account to use for the source document
        #[arg(long)]
        source_account: Option<String>,
        /// Account to use for the target document
        #[arg(long)]
        target_account: Option<String>,
        /// Emit structured JSON
        #[arg(long)]
        json: bool,
        /// Comparison scope to evaluate
        #[arg(long, value_enum, default_value_t = DocsCompareScope::All)]
        scope: DocsCompareScope,
        /// Return a nonzero exit status when any comparison scope differs
        #[arg(long)]
        fail_on_difference: bool,
        /// Maximum mismatch paths to show per comparison scope
        #[arg(long, default_value_t = 20)]
        max_differences: u32,
        /// Suppress mismatch patterns and paths while retaining summary counts
        #[arg(long)]
        summary_only: bool,
        /// Show mismatch path previews only for this reported pattern
        #[arg(long)]
        difference_pattern: Option<String>,
        /// Reject the comparison unless the running goog executable has this SHA-256
        #[arg(long)]
        required_executable_sha256: Option<String>,
        /// Reject the comparison unless the source is at this revision
        #[arg(long)]
        required_source_revision_id: Option<String>,
        /// Reject the comparison unless the target is at this revision
        #[arg(long)]
        required_target_revision_id: Option<String>,
    },
    /// Export a native Google Doc as a PDF file
    #[command(after_long_help = "Notes:
  Google Drive can deny export when the selected account cannot access the document or when file or Workspace policies disable downloading, printing, or copying.
  Use --account EMAIL when multiple accounts are authorized and the document belongs to a specific account.")]
    ExportPdf {
        /// Document ID or URL to export
        document_id: String,
        /// Destination PDF path
        #[arg(long, short)]
        output: String,
    },
    /// Print a high-level map of editable Google Docs content, or retrieve one selected block
    #[command(after_long_help = DOCS_CONTENT_SELECTOR_HELP)]
    Map {
        /// Document ID or URL to map
        document_id: String,
        /// Document tab ID or title; defaults to the first tab
        #[arg(long, value_name = "TAB")]
        tab_id: Option<String>,
        /// Type of map entries to show
        #[arg(long = "type", value_enum, default_value_t = DocsMapType::All)]
        type_: DocsMapType,
        /// Raw Google Docs UTF-16 index
        #[arg(long)]
        index: Option<i64>,
        /// Document Map Entry number
        #[arg(long)]
        entry: Option<usize>,
        /// Derived page label
        #[arg(long)]
        page: Option<usize>,
        /// Content line within the derived page
        #[arg(long)]
        line: Option<usize>,
        /// Heading text anchor
        #[arg(long)]
        heading: Option<String>,
        /// Emit structured JSON
        #[arg(long)]
        json: bool,
    },
    /// Search, insert, or replace document text
    Text {
        #[command(subcommand)]
        command: DocsTextCommand,
    },
    /// Insert document images
    Image {
        #[command(subcommand)]
        command: DocsImageCommand,
    },
    /// Insert document page or section breaks
    Break {
        #[command(subcommand)]
        command: DocsBreakCommand,
    },
    /// Insert document footnotes
    Footnote {
        #[command(subcommand)]
        command: DocsFootnoteCommand,
    },
    /// Create document headers
    Header {
        #[command(subcommand)]
        command: DocsHeaderCommand,
    },
    /// Create document footers
    Footer {
        #[command(subcommand)]
        command: DocsFooterCommand,
    },
    /// Insert or edit tables
    Table {
        #[command(subcommand)]
        command: DocsTableCommand,
    },
    /// Apply or inspect document styles
    Style {
        #[command(subcommand)]
        command: Box<DocsStyleCommand>,
    },
    /// Apply document list formatting
    ListFormat {
        #[command(subcommand)]
        command: DocsListCommand,
    },
    /// Create or delete named ranges
    NamedRange {
        #[command(subcommand)]
        command: DocsNamedRangeCommand,
    },
    /// List comments and replies for a Document as JSON
    Comments {
        /// Document ID or URL
        document_id: String,
        /// Include only unresolved comments
        #[arg(long)]
        open: bool,
    },
    /// Create a comment anchored to text in a Document
    #[command(after_long_help = DOCS_COMMENT_CREATE_HELP)]
    CommentCreate {
        /// Document ID or URL to comment on
        document_id: String,
        /// Document tab ID or title; defaults to the first tab
        #[arg(long, value_name = "TAB")]
        tab_id: Option<String>,
        /// Comment text
        #[arg(long, required_unless_present = "deleted")]
        text: Option<String>,
        /// Text removed from the Document, quoted at the start of the comment
        #[arg(long)]
        deleted: Option<String>,
        /// Email address to mention at the start of the comment
        #[arg(long = "mention")]
        mentions: Vec<String>,
        /// Exact Document text to anchor the comment to
        #[arg(long)]
        quote: Option<String>,
        /// Anchor to the Nth --quote match
        #[arg(long = "match")]
        match_number: Option<usize>,
        /// Raw Google Docs UTF-16 anchor start
        #[arg(long)]
        from_index: Option<i64>,
        /// Raw Google Docs UTF-16 anchor end
        #[arg(long)]
        to_index: Option<i64>,
        /// Document Map Entry number to anchor to
        #[arg(long)]
        entry: Option<usize>,
        /// Derived page label
        #[arg(long)]
        page: Option<usize>,
        /// Content line within the derived page
        #[arg(long)]
        line: Option<usize>,
        /// Preview the comment without calling documents.batchUpdate
        #[arg(long)]
        dry_run: bool,
        /// Emit structured JSON
        #[arg(long)]
        json: bool,
        /// Require the document to still be at this revision before adding the comment
        #[arg(long)]
        required_revision_id: Option<String>,
    },
    /// Edit an existing Document comment
    CommentEdit {
        /// Document ID or URL
        document_id: String,
        /// Comment ID to edit
        #[arg(long)]
        comment_id: String,
        /// Replacement comment text
        #[arg(long)]
        text: String,
        /// Email address to mention at the start of the comment
        #[arg(long = "mention")]
        mentions: Vec<String>,
    },
    /// Reply to a Document comment
    CommentReply {
        /// Document ID or URL
        document_id: String,
        /// Comment ID to reply to
        #[arg(long)]
        comment_id: String,
        /// Reply text
        #[arg(long)]
        text: String,
        /// Email address to mention at the start of the reply
        #[arg(long = "mention")]
        mentions: Vec<String>,
    },
    /// Resolve an existing Document comment
    CommentResolve {
        /// Document ID or URL
        document_id: String,
        /// Comment ID to resolve
        #[arg(long)]
        comment_id: String,
        /// Optional reply text to include with the resolution
        #[arg(long)]
        text: Option<String>,
        /// Email address to mention at the start of the reply
        #[arg(long = "mention")]
        mentions: Vec<String>,
    },
    /// Delete an existing Document comment
    CommentDelete {
        /// Document ID or URL
        document_id: String,
        /// Comment ID to delete
        #[arg(long)]
        comment_id: String,
    },
    /// List a Document's suggested edits as JSON
    #[command(after_long_help = DOCS_SUGGESTIONS_HELP)]
    Suggestions {
        /// Document ID or URL
        document_id: String,
        /// Include only suggestions awaiting review
        #[arg(long)]
        open: bool,
    },
    /// Accept suggested edits, applying them to the Document
    #[command(after_long_help = DOCS_SUGGESTION_ACTION_HELP)]
    SuggestionAccept {
        /// Document ID or URL
        document_id: String,
        /// Suggestion ID to accept; repeat for several
        #[arg(long = "suggestion-id", required_unless_present = "all")]
        suggestion_ids: Vec<String>,
        /// Accept every open suggestion
        #[arg(long, conflicts_with = "suggestion_ids")]
        all: bool,
    },
    /// Reject suggested edits, discarding them
    #[command(after_long_help = DOCS_SUGGESTION_ACTION_HELP)]
    SuggestionReject {
        /// Document ID or URL
        document_id: String,
        /// Suggestion ID to reject; repeat for several
        #[arg(long = "suggestion-id", required_unless_present = "all")]
        suggestion_ids: Vec<String>,
        /// Reject every open suggestion
        #[arg(long, conflicts_with = "suggestion_ids")]
        all: bool,
    },
    /// Withdraw your own suggested edits
    #[command(after_long_help = DOCS_SUGGESTION_ACTION_HELP)]
    SuggestionDelete {
        /// Document ID or URL
        document_id: String,
        /// Suggestion ID to withdraw; repeat for several
        #[arg(long = "suggestion-id", required = true)]
        suggestion_ids: Vec<String>,
    },
    /// Read a raw Google Docs Document
    #[command(after_long_help = "Output shape:
  Emits the Google Docs API Document JSON unchanged.
  Top-level metadata includes documentId, title, revisionId, and documentStyle.
  Body content is under body.content as ordered structural elements.
  Common structural elements include paragraph, table, sectionBreak, and tableOfContents.
  Paragraph text is split across paragraph.elements[].textRun.content; indexes are UTF-16 positions used by batch-update requests.
  Tab-aware documents can also return tabs[].documentTab.body.content when --include-tabs-content is set.
  DOCUMENT_ID also accepts a full Google Docs or Drive URL; the Document ID is extracted automatically.
  Word (.docx) files stored on Drive are read too: they are converted to a temporary native Google Doc, read, and the temporary copy is deleted, all transparently.

Tips:
  Use --fields to return only the paths you need, for example:
    goog docs get DOCUMENT_ID --fields 'title,body(content(paragraph(elements(textRun(content)))))'
  Use jq to inspect text runs:
    goog docs get DOCUMENT_ID | jq -r '.body.content[]?.paragraph?.elements[]?.textRun?.content // empty'")]
    Get {
        /// Document ID or URL to read
        document_id: String,
        /// Google partial response field selector
        #[arg(long)]
        fields: Option<String>,
        /// Include tab-aware content in the returned Document
        #[arg(long)]
        include_tabs_content: bool,
    },
    /// Apply a raw Google Docs Batch Update request body
    #[command(after_long_help = "Request shape:
  --requests reads the full Google Docs documents.batchUpdate JSON body, not only the requests array.
  The body usually contains requests: an ordered array of mutation objects.
  It may also contain writeControl when you need revision-aware writes.
  Locations and ranges use the UTF-16 indexes returned by docs get.

Common request types:
  Text: insertText, replaceAllText, deleteContentRange
  Text and paragraph style: updateTextStyle, updateParagraphStyle, createParagraphBullets, deleteParagraphBullets
  Tables and images: insertTable, insertTableRow, insertTableColumn, deleteTableRow, deleteTableColumn, insertInlineImage, replaceImage
  Document structure: insertPageBreak, insertSectionBreak, updateDocumentStyle, updateSectionStyle, createHeader, createFooter, createFootnote
  Tabs: addDocumentTab, deleteTab, updateDocumentTabProperties
  Comments: insertComment, addCommentReply, updateCommentPost, deleteComment, deleteCommentReply

Full request type reference:
  https://developers.google.com/workspace/docs/api/reference/rest/v1/documents/request

Example:
  goog docs batch-update DOCUMENT_ID --requests - <<'JSON'
  {
    \"requests\": [
      {
        \"insertText\": {
          \"location\": { \"index\": 1 },
          \"text\": \"Hello from goog-cli\\n\"
        }
      }
    ]
  }
  JSON")]
    BatchUpdate {
        /// Document ID or URL to update
        document_id: String,
        /// Path to a full documents.batchUpdate JSON request body, or - for stdin
        #[arg(long)]
        requests: String,
    },
}

#[derive(Debug, Subcommand)]
pub enum DocsStyleCommand {
    /// Apply common text styles through a high-level Document Range
    #[command(after_long_help = DOCS_RANGE_SELECTOR_HELP)]
    Apply {
        /// Document ID or URL to update
        document_id: String,
        /// Raw Google Docs UTF-16 range start
        #[arg(long)]
        from_index: Option<i64>,
        /// Raw Google Docs UTF-16 range end
        #[arg(long)]
        to_index: Option<i64>,
        /// Header or footer segment ID containing the explicit index range
        #[arg(long, requires_all = ["from_index", "to_index"])]
        segment_id: Option<Box<String>>,
        /// Document Map Entry number
        #[arg(long)]
        entry: Option<usize>,
        /// Derived page label
        #[arg(long)]
        page: Option<usize>,
        /// Content line within the derived page
        #[arg(long)]
        line: Option<usize>,
        /// Matched text span to style
        #[arg(long)]
        text: Option<String>,
        /// Style the Nth text match
        #[arg(long = "match")]
        match_number: Option<usize>,
        /// Apply bold text style
        #[arg(long)]
        bold: bool,
        /// Apply italic text style
        #[arg(long)]
        italic: bool,
        /// Apply underline text style
        #[arg(long)]
        underline: bool,
        /// Font size in points
        #[arg(long)]
        font_size: Option<f64>,
        /// Font family name such as Arial or Bai Jamjuree
        #[arg(long)]
        font_family: Option<String>,
        /// Foreground color as #RRGGBB
        #[arg(long)]
        foreground_color: Option<String>,
        /// Link the selected text to a Google Docs heading ID
        #[arg(long)]
        link_heading_id: Option<Box<String>>,
        /// Paragraph alignment
        #[arg(long, value_enum)]
        alignment: Option<DocsParagraphAlignment>,
        /// Paragraph text direction
        #[arg(long, value_enum)]
        direction: Option<DocsParagraphDirection>,
        /// Space before the paragraph in points
        #[arg(long)]
        space_above: Option<f64>,
        /// Space after the paragraph in points
        #[arg(long)]
        space_below: Option<f64>,
        /// Line spacing as a percentage of normal, where normal is 100
        #[arg(long)]
        line_spacing: Option<f64>,
        /// Paragraph spacing behavior, including whether list spacing collapses
        #[arg(long, value_enum)]
        spacing_mode: Option<DocsParagraphSpacingMode>,
        /// Paragraph start indent in points
        #[arg(long)]
        indent_start: Option<f64>,
        /// Paragraph end indent in points
        #[arg(long)]
        indent_end: Option<f64>,
        /// Paragraph first-line indent in points
        #[arg(long)]
        indent_first_line: Option<f64>,
        /// Keep each selected paragraph on the same page as the following paragraph
        #[arg(long)]
        keep_with_next: bool,
        /// Prevent page breaks within each selected paragraph
        #[arg(long)]
        keep_lines_together: bool,
        /// Prevent a single line from being stranded at the top or bottom of a page
        #[arg(long)]
        avoid_widow_and_orphan: bool,
        /// Start each selected paragraph on a new page
        #[arg(long)]
        page_break_before: bool,
        /// Named paragraph style such as HEADING_1
        #[arg(long = "paragraph-style", value_name = "PARAGRAPH_STYLE")]
        heading: Option<String>,
        /// Raw Google Docs style JSON with optional textStyle and paragraphStyle objects
        #[arg(long)]
        style_json: Option<Box<String>>,
        /// Preview the edit without calling documents.batchUpdate
        #[arg(long)]
        dry_run: bool,
        /// Emit structured JSON
        #[arg(long)]
        json: bool,
        /// Require the document to still be at this revision before applying the edit
        #[arg(long)]
        required_revision_id: Option<Box<String>>,
        /// Ignore the cached style template for this document
        #[arg(long)]
        no_cached_style: bool,
    },
    /// Update a native named style such as HEADING_1
    Named {
        /// Document ID or URL to update
        document_id: String,
        /// Native named style type such as NORMAL_TEXT, TITLE, or HEADING_1
        named_style: String,
        /// Google Docs style JSON with textStyle and/or paragraphStyle objects
        #[arg(long)]
        style_json: Box<String>,
        /// Document tab containing the named style; defaults to the first tab
        #[arg(long)]
        tab_id: Option<String>,
        /// Preview the edit without calling documents.batchUpdate
        #[arg(long)]
        dry_run: bool,
        /// Emit structured JSON
        #[arg(long)]
        json: bool,
        /// Require the document to still be at this revision before applying the edit
        #[arg(long)]
        required_revision_id: Option<String>,
    },
    /// Copy all native named styles from one Google Doc to another
    CopyNamed {
        /// Source Document ID or URL whose named styles should be copied
        source_document_id: String,
        /// Target Document ID or URL to update
        target_document_id: String,
        /// Source document tab containing the named styles; defaults to the first tab
        #[arg(long)]
        source_tab_id: Option<String>,
        /// Target document tab to update; defaults to the first tab
        #[arg(long)]
        target_tab_id: Option<String>,
        /// Preview the edit without calling documents.batchUpdate
        #[arg(long)]
        dry_run: bool,
        /// Emit structured JSON
        #[arg(long)]
        json: bool,
        /// Require the target document to still be at this revision before applying the edit
        #[arg(long)]
        required_revision_id: Option<String>,
    },
    /// Copy page mode, layout, and header/footer behavior from one Google Doc to another
    CopyPage {
        /// Source Document ID or URL whose page layout should be copied
        source_document_id: String,
        /// Target Document ID or URL to update
        target_document_id: String,
        /// Source document tab containing the page style; defaults to the first tab
        #[arg(long)]
        source_tab_id: Option<String>,
        /// Target document tab to update; defaults to the first tab
        #[arg(long)]
        target_tab_id: Option<String>,
        /// Preview the edit without calling documents.batchUpdate
        #[arg(long)]
        dry_run: bool,
        /// Emit structured JSON
        #[arg(long)]
        json: bool,
        /// Require the target document to still be at this revision before applying the edit
        #[arg(long)]
        required_revision_id: Option<String>,
    },
    /// Configure page size and document margins in points
    Page {
        /// Document ID or URL to update
        document_id: String,
        /// Page width in points; requires --page-height
        #[arg(long, requires = "page_height")]
        page_width: Option<f64>,
        /// Page height in points; requires --page-width
        #[arg(long, requires = "page_width")]
        page_height: Option<f64>,
        /// Top page margin in points
        #[arg(long)]
        margin_top: Option<f64>,
        /// Bottom page margin in points
        #[arg(long)]
        margin_bottom: Option<f64>,
        /// Left page margin in points
        #[arg(long)]
        margin_left: Option<f64>,
        /// Right page margin in points
        #[arg(long)]
        margin_right: Option<f64>,
        /// Header margin in points
        #[arg(long)]
        margin_header: Option<f64>,
        /// Footer margin in points
        #[arg(long)]
        margin_footer: Option<f64>,
        /// Preview the edit without calling documents.batchUpdate
        #[arg(long)]
        dry_run: bool,
        /// Emit structured JSON
        #[arg(long)]
        json: bool,
        /// Require the document to still be at this revision before applying the edit
        #[arg(long)]
        required_revision_id: Option<String>,
    },
    /// Read the locally cached style template for a Google Doc
    Template {
        /// Document ID whose cached style template to read
        document_id: String,
        /// Emit structured JSON
        #[arg(long)]
        json: bool,
    },
}

#[derive(Debug, Subcommand)]
pub enum DocsTextCommand {
    /// Search editable Google Docs content through the Document Map
    Search {
        /// Document ID or URL to search
        document_id: String,
        /// Text to find
        text: String,
        /// Document tab ID or title; defaults to the first tab
        #[arg(long, value_name = "TAB")]
        tab_id: Option<String>,
        /// Emit structured JSON
        #[arg(long)]
        json: bool,
    },
    /// Insert text through a high-level Document Map location selector
    #[command(after_long_help = DOCS_TEXT_INSERT_HELP)]
    Insert {
        /// Document ID or URL to update
        document_id: String,
        /// Text to insert
        #[arg(required_unless_present = "markdown", conflicts_with = "markdown")]
        text: Option<String>,
        /// Markdown file to insert as native Docs formatting, or - for stdin
        #[arg(long, value_name = "FILE")]
        markdown: Option<String>,
        /// Insert location selector
        #[arg(long, value_name = "SELECTOR")]
        at: String,
        /// Document tab ID or title; defaults to the first tab
        #[arg(long, value_name = "TAB")]
        tab_id: Option<String>,
        /// Write the insertion as a suggestion that editors accept or reject
        #[arg(long)]
        suggest: bool,
        /// Preview the edit without calling documents.batchUpdate
        #[arg(long)]
        dry_run: bool,
        /// Emit structured JSON
        #[arg(long)]
        json: bool,
        /// Require the document to still be at this revision before applying the edit
        #[arg(long)]
        required_revision_id: Option<String>,
    },
    /// Replace a Document Range with text or Markdown
    #[command(after_long_help = DOCS_TEXT_REPLACE_HELP)]
    Replace {
        /// Document ID or URL to update
        document_id: String,
        /// Existing text to replace
        #[arg(long = "find")]
        old_text: Option<String>,
        /// Replace the Nth text match
        #[arg(long = "match", requires = "old_text")]
        match_number: Option<usize>,
        /// Replace every text match
        #[arg(long, requires = "old_text")]
        all: bool,
        /// Raw Google Docs UTF-16 range start
        #[arg(long, requires = "to_index")]
        from_index: Option<i64>,
        /// Raw Google Docs UTF-16 range end
        #[arg(long, requires = "from_index")]
        to_index: Option<i64>,
        /// Document Map Entry number to replace
        #[arg(long)]
        entry: Option<usize>,
        /// Derived page label
        #[arg(long, requires = "line")]
        page: Option<usize>,
        /// Content line within the derived page
        #[arg(long, requires = "page")]
        line: Option<usize>,
        /// Replacement text
        #[arg(
            long = "replace",
            required_unless_present = "markdown",
            conflicts_with = "markdown"
        )]
        new_text: Option<String>,
        /// Markdown file to replace the range with, or - for stdin
        #[arg(long, value_name = "FILE")]
        markdown: Option<String>,
        /// Document tab ID or title; defaults to the first tab
        #[arg(long, value_name = "TAB")]
        tab_id: Option<String>,
        /// Write the replacement as a suggestion that editors accept or reject
        #[arg(long)]
        suggest: bool,
        /// Preview the edit without calling documents.batchUpdate
        #[arg(long)]
        dry_run: bool,
        /// Emit structured JSON
        #[arg(long)]
        json: bool,
        /// Require the document to still be at this revision before applying the edit
        #[arg(long)]
        required_revision_id: Option<String>,
    },
}

#[derive(Debug, Subcommand)]
pub enum DocsHeaderCommand {
    /// Create a default header, returning its headerId
    #[command(after_long_help = "Output shape:
  Prints the raw documents.batchUpdate response JSON, which includes the new headerId under replies[0].createHeader.headerId.

Notes:
  Omitting --section-break-index creates the DEFAULT header for the document's first section.
  Use a section break startIndex from docs get to create a header for a later section.
  Pass --text to populate the new header without a raw batch-update request.")]
    Create {
        /// Document ID or URL to update
        document_id: String,
        /// Text to insert into the new header
        #[arg(long)]
        text: Option<String>,
        /// Section break startIndex for the section that should own the header
        #[arg(long)]
        section_break_index: Option<usize>,
        /// Preview the edit without calling documents.batchUpdate
        #[arg(long)]
        dry_run: bool,
        /// Emit structured JSON
        #[arg(long)]
        json: bool,
        /// Require the document to still be at this revision before applying the edit
        #[arg(long)]
        required_revision_id: Option<String>,
    },
}

#[derive(Debug, Subcommand)]
pub enum DocsFooterCommand {
    /// Create a default footer, returning its footerId
    #[command(after_long_help = "Output shape:
  Prints the raw documents.batchUpdate response JSON, which includes the new footerId under replies[0].createFooter.footerId.

Notes:
  Omitting --section-break-index creates the DEFAULT footer for the document's first section.
  Use a section break startIndex from docs get to create a footer for a later section.
  Pass --text to populate the new footer without a raw batch-update request.")]
    Create {
        /// Document ID or URL to update
        document_id: String,
        /// Text to insert into the new footer
        #[arg(long)]
        text: Option<String>,
        /// Section break startIndex for the section that should own the footer
        #[arg(long)]
        section_break_index: Option<usize>,
        /// Preview the edit without calling documents.batchUpdate
        #[arg(long)]
        dry_run: bool,
        /// Emit structured JSON
        #[arg(long)]
        json: bool,
        /// Require the document to still be at this revision before applying the edit
        #[arg(long)]
        required_revision_id: Option<String>,
    },
}

#[derive(Debug, Subcommand)]
pub enum DocsBreakCommand {
    /// Insert a page break through a high-level Document Map location selector
    #[command(after_long_help = DOCS_INSERT_SELECTOR_HELP)]
    Page {
        /// Document ID or URL to update
        document_id: String,
        /// Insert location selector
        #[arg(long, value_name = "SELECTOR")]
        at: String,
        /// Preview the edit without calling documents.batchUpdate
        #[arg(long)]
        dry_run: bool,
        /// Emit structured JSON
        #[arg(long)]
        json: bool,
        /// Require the document to still be at this revision before applying the edit
        #[arg(long)]
        required_revision_id: Option<String>,
    },
    /// Insert a section break through a high-level Document Map location selector
    #[command(after_long_help = DOCS_INSERT_SELECTOR_HELP)]
    Section {
        /// Document ID or URL to update
        document_id: String,
        /// Section break type
        #[arg(long, value_enum, default_value_t = DocsSectionBreakType::NextPage)]
        section_type: DocsSectionBreakType,
        /// Insert location selector
        #[arg(long, value_name = "SELECTOR")]
        at: String,
        /// Preview the edit without calling documents.batchUpdate
        #[arg(long)]
        dry_run: bool,
        /// Emit structured JSON
        #[arg(long)]
        json: bool,
        /// Require the document to still be at this revision before applying the edit
        #[arg(long)]
        required_revision_id: Option<String>,
    },
}

#[derive(Debug, Subcommand)]
pub enum DocsImageCommand {
    /// Insert an Inline Image through a body selector or at the end of a header/footer segment
    #[command(
        group(ArgGroup::new("image_location").required(true).multiple(false).args(["at", "segment_id"])),
        group(ArgGroup::new("image_source").required(true).args(["image_uri", "file"])),
        after_long_help = "Location rules:
  Provide exactly one of --at or --segment-id.
  For a body location, use --at index:N, --at entry:N, --at page:P,line:L, --at heading:TEXT, --at after-heading:TEXT, --at before-heading:TEXT, --at after-text:TEXT, or --at before-text:TEXT.
  Use --segment-id with a headerId or footerId returned by `docs header create`, `docs footer create`, or `docs get`; the image is inserted at the end of that segment.

Write safety:
  Use --dry-run to preview without calling documents.batchUpdate.
  Use --required-revision-id REVISION_ID to reject writes against a changed document."
    )]
    Insert {
        /// Document ID or URL to update
        document_id: String,
        /// Publicly reachable image URI for Google Docs insertInlineImage
        image_uri: Option<String>,
        /// Local image file to validate and stage for Google Docs insertion
        #[arg(long, value_name = "PATH", allow_hyphen_values = true)]
        file: Option<std::path::PathBuf>,
        /// Backend used to make a local image temporarily reachable by Google Docs
        #[arg(long, value_enum, default_value_t)]
        staging: DocsImageStaging,
        /// Executable adapter used by automatic local-image staging
        #[arg(long, value_name = "PATH", requires = "file")]
        staging_command: Option<std::path::PathBuf>,
        /// Keep the staged resource instead of requesting cleanup
        #[arg(long, requires = "file")]
        keep_staged: bool,
        /// Insert location selector
        #[arg(long, value_name = "SELECTOR")]
        at: Option<String>,
        /// Header or footer segment ID; inserts the image at the end of that segment
        #[arg(long)]
        segment_id: Option<String>,
        /// Image width in points; requires --height
        #[arg(long, requires = "height", value_parser = parse_positive_finite_points)]
        width: Option<f64>,
        /// Image height in points; requires --width
        #[arg(long, requires = "width", value_parser = parse_positive_finite_points)]
        height: Option<f64>,
        /// Permit exact width and height to distort the source image
        #[arg(long, requires_all = ["width", "height"])]
        allow_distortion: bool,
        /// Maximum image width in points while preserving the source aspect ratio
        #[arg(long, conflicts_with_all = ["width", "height"], value_parser = parse_positive_finite_points)]
        max_width: Option<f64>,
        /// Maximum image height in points while preserving the source aspect ratio
        #[arg(long, conflicts_with_all = ["width", "height"], value_parser = parse_positive_finite_points)]
        max_height: Option<f64>,
        /// Preserve the source aspect ratio when fitting to maximum dimensions
        #[arg(long)]
        preserve_aspect_ratio: bool,
        /// Derive maximum dimensions from the active body section's page size and margins
        #[arg(long, conflicts_with_all = ["width", "height", "max_width", "max_height"])]
        fit_page: bool,
        /// Reserve vertical page space for adjacent content
        #[arg(long, requires = "fit_page", value_parser = parse_non_negative_finite_points)]
        reserve_height: Option<f64>,
        /// Permit fitting to enlarge images beyond native dimensions
        #[arg(long)]
        allow_upscale: bool,
        /// Preview the edit without calling documents.batchUpdate
        #[arg(long)]
        dry_run: bool,
        /// Emit structured JSON
        #[arg(long)]
        json: bool,
        /// Require the document to still be at this revision before applying the edit
        #[arg(long)]
        required_revision_id: Option<String>,
    },
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, ValueEnum)]
pub enum DocsImageStaging {
    #[default]
    Auto,
    DrivePublic,
}

#[derive(Debug, Subcommand)]
pub enum DocsFootnoteCommand {
    /// Insert a footnote at a high-level Document Map location, returning its footnoteId
    #[command(after_long_help = "Output shape:
  Prints the raw documents.batchUpdate response JSON, which includes the new footnoteId under replies[0].createFootnote.footnoteId.

Notes:
  Provide exactly one insert location selector with --at.
  Use --at index:N, --at entry:N, --at page:P,line:L, --at heading:TEXT, --at after-heading:TEXT, --at before-heading:TEXT, --at after-text:TEXT, or --at before-text:TEXT.
  The footnote reference is inserted at the resolved location; the footnote's own body starts empty.
  Edit the footnote's own content with `goog docs text insert`/`goog docs batch-update`, targeting a location inside the returned footnoteId segment.")]
    Insert {
        /// Document ID or URL to update
        document_id: String,
        /// Insert location selector
        #[arg(long, value_name = "SELECTOR")]
        at: String,
        /// Preview the edit without calling documents.batchUpdate
        #[arg(long)]
        dry_run: bool,
        /// Emit structured JSON
        #[arg(long)]
        json: bool,
        /// Require the document to still be at this revision before applying the edit
        #[arg(long)]
        required_revision_id: Option<String>,
    },
}

#[derive(Debug, Subcommand)]
pub enum DocsTableCommand {
    /// Insert a table through a high-level Document Map location selector
    #[command(after_long_help = DOCS_INSERT_SELECTOR_HELP)]
    Insert {
        /// Document ID or URL to update
        document_id: String,
        /// CSV or TSV data file to populate the inserted table
        #[arg(long)]
        data: Option<String>,
        /// Number of table rows
        #[arg(long)]
        rows: Option<usize>,
        /// Number of table columns
        #[arg(long)]
        columns: Option<usize>,
        /// Insert location selector
        #[arg(long, value_name = "SELECTOR")]
        at: String,
        /// Preview the edit without calling documents.batchUpdate
        #[arg(long)]
        dry_run: bool,
        /// Emit structured JSON
        #[arg(long)]
        json: bool,
        /// Require the document to still be at this revision before applying the edit
        #[arg(long)]
        required_revision_id: Option<String>,
        /// Skip applying the cached style template's header styling to the new table
        #[arg(long)]
        no_auto_style: bool,
    },
    /// Replace table cell text from CSV or TSV data
    Edit {
        /// Document ID or URL to update
        document_id: String,
        /// Table handle from `docs map --type tables`, such as table-3
        #[arg(long)]
        table_id: String,
        /// CSV or TSV data file with replacement cell text
        #[arg(long)]
        data: String,
        /// Allow future structural table resizing
        #[arg(long)]
        resize: bool,
        /// Preview the edit without calling documents.batchUpdate
        #[arg(long)]
        dry_run: bool,
        /// Emit structured JSON
        #[arg(long)]
        json: bool,
        /// Require the document to still be at this revision before applying the edit
        #[arg(long)]
        required_revision_id: Option<String>,
    },
    /// Set fixed widths for every column in a table
    Columns {
        /// Document ID or URL to update
        document_id: String,
        /// Table handle from `docs map --type tables`, such as table-3
        #[arg(long)]
        table_id: String,
        /// Column widths in points, in left-to-right order
        #[arg(long, required = true, value_delimiter = ',', num_args = 1..)]
        widths: Vec<f64>,
        /// Preview the edit without calling documents.batchUpdate
        #[arg(long)]
        dry_run: bool,
        /// Emit structured JSON
        #[arg(long)]
        json: bool,
        /// Require the document to still be at this revision before applying the edit
        #[arg(long)]
        required_revision_id: Option<String>,
    },
    /// Pin leading table rows so they repeat as headers across pages
    HeaderRows {
        /// Document ID or URL to update
        document_id: String,
        /// Table handle from `docs map --type tables`, such as table-3
        #[arg(long)]
        table_id: String,
        /// Number of leading rows to repeat; use 0 to unpin all header rows
        #[arg(long)]
        rows: usize,
        /// Preview the edit without calling documents.batchUpdate
        #[arg(long)]
        dry_run: bool,
        /// Emit structured JSON
        #[arg(long)]
        json: bool,
        /// Require the document to still be at this revision before applying the edit
        #[arg(long)]
        required_revision_id: Option<String>,
    },
    /// Apply visual styling to one table row or cell
    Style {
        /// Document ID or URL to update
        document_id: String,
        /// Table handle from `docs map --type tables`, such as table-3
        #[arg(long)]
        table_id: String,
        /// One-based table row number to style
        #[arg(long)]
        row: usize,
        /// Optional one-based column number to target a single cell
        #[arg(long)]
        column: Option<usize>,
        /// Cell background color as #RRGGBB
        #[arg(long)]
        background_color: Option<String>,
        /// Vertical alignment for cell content
        #[arg(long)]
        content_alignment: Option<DocsTableCellAlignment>,
        /// Color for all four cell borders as #RRGGBB; requires --border-width
        #[arg(long, requires = "border_width")]
        border_color: Option<String>,
        /// Width for all four cell borders in points; requires --border-color
        #[arg(long, requires = "border_color")]
        border_width: Option<f64>,
        /// Preview the edit without calling documents.batchUpdate
        #[arg(long)]
        dry_run: bool,
        /// Emit structured JSON
        #[arg(long)]
        json: bool,
        /// Require the document to still be at this revision before applying the edit
        #[arg(long)]
        required_revision_id: Option<String>,
    },
}

#[derive(Debug, Subcommand)]
pub enum DocsNamedRangeCommand {
    /// Create a named range over a high-level Document Range, returning its namedRangeId
    #[command(after_long_help = DOCS_CREATE_NAMED_RANGE_HELP)]
    Create {
        /// Document ID or URL to update
        document_id: String,
        /// Name for the new named range (need not be unique)
        name: String,
        /// Raw Google Docs UTF-16 range start
        #[arg(long)]
        from_index: Option<i64>,
        /// Raw Google Docs UTF-16 range end
        #[arg(long)]
        to_index: Option<i64>,
        /// Document Map Entry number
        #[arg(long)]
        entry: Option<usize>,
        /// Derived page label
        #[arg(long)]
        page: Option<usize>,
        /// Content line within the derived page
        #[arg(long)]
        line: Option<usize>,
        /// Matched text span to cover
        #[arg(long)]
        text: Option<String>,
        /// Cover the Nth text match
        #[arg(long = "match")]
        match_number: Option<usize>,
        /// Preview the edit without calling documents.batchUpdate
        #[arg(long)]
        dry_run: bool,
        /// Emit structured JSON
        #[arg(long)]
        json: bool,
        /// Require the document to still be at this revision before applying the edit
        #[arg(long)]
        required_revision_id: Option<String>,
    },
    /// Delete a named range by ID or name
    #[command(after_long_help = "Output shape:
  Prints the raw documents.batchUpdate response JSON (an empty replies array on success).

Notes:
  Provide exactly one of --named-range-id or --name; --name deletes every named range sharing that name.")]
    Delete {
        /// Document ID or URL to update
        document_id: String,
        /// Exact namedRangeId returned by named-range create
        #[arg(long)]
        named_range_id: Option<String>,
        /// Name shared by the named range(s) to delete
        #[arg(long)]
        name: Option<String>,
        /// Preview the edit without calling documents.batchUpdate
        #[arg(long)]
        dry_run: bool,
        /// Emit structured JSON
        #[arg(long)]
        json: bool,
        /// Require the document to still be at this revision before applying the edit
        #[arg(long)]
        required_revision_id: Option<String>,
    },
}

#[derive(Debug, Subcommand)]
pub enum DocsListCommand {
    /// Apply a common list preset through a high-level Document Range
    #[command(after_long_help = DOCS_RANGE_SELECTOR_HELP)]
    Apply {
        /// Document ID or URL to update
        document_id: String,
        /// Raw Google Docs UTF-16 range start
        #[arg(long)]
        from_index: Option<i64>,
        /// Raw Google Docs UTF-16 range end
        #[arg(long)]
        to_index: Option<i64>,
        /// Document Map Entry number
        #[arg(long)]
        entry: Option<usize>,
        /// Derived page label
        #[arg(long)]
        page: Option<usize>,
        /// Content line within the derived page
        #[arg(long)]
        line: Option<usize>,
        /// Matched text span to list
        #[arg(long)]
        text: Option<String>,
        /// List the Nth text match
        #[arg(long = "match")]
        match_number: Option<usize>,
        /// List type shorthand
        #[arg(long = "type", value_enum)]
        list_type: Option<DocsListType>,
        /// Raw Google Docs bullet preset
        #[arg(long)]
        preset: Option<String>,
        /// Preview the edit without calling documents.batchUpdate
        #[arg(long)]
        dry_run: bool,
        /// Emit structured JSON
        #[arg(long)]
        json: bool,
        /// Require the document to still be at this revision before applying the edit
        #[arg(long)]
        required_revision_id: Option<String>,
        /// Ignore the cached style template for this document
        #[arg(long)]
        no_cached_style: bool,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum DocsSectionBreakType {
    Continuous,
    NextPage,
}

impl DocsSectionBreakType {
    pub fn api_value(self) -> &'static str {
        match self {
            DocsSectionBreakType::Continuous => "CONTINUOUS",
            DocsSectionBreakType::NextPage => "NEXT_PAGE",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum DocsListType {
    Bullet,
    Numbered,
    Dash,
    Checkbox,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum DocsParagraphAlignment {
    Start,
    Center,
    End,
    Justified,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum DocsParagraphDirection {
    LeftToRight,
    RightToLeft,
}

impl DocsParagraphDirection {
    pub fn api_value(self) -> &'static str {
        match self {
            DocsParagraphDirection::LeftToRight => "LEFT_TO_RIGHT",
            DocsParagraphDirection::RightToLeft => "RIGHT_TO_LEFT",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum DocsParagraphSpacingMode {
    CollapseLists,
    NeverCollapse,
}

impl DocsParagraphSpacingMode {
    pub fn api_value(self) -> &'static str {
        match self {
            DocsParagraphSpacingMode::CollapseLists => "COLLAPSE_LISTS",
            DocsParagraphSpacingMode::NeverCollapse => "NEVER_COLLAPSE",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum DocsTableCellAlignment {
    Top,
    Middle,
    Bottom,
}

impl DocsTableCellAlignment {
    pub fn api_value(self) -> &'static str {
        match self {
            DocsTableCellAlignment::Top => "TOP",
            DocsTableCellAlignment::Middle => "MIDDLE",
            DocsTableCellAlignment::Bottom => "BOTTOM",
        }
    }
}

impl DocsParagraphAlignment {
    pub fn api_value(self) -> &'static str {
        match self {
            DocsParagraphAlignment::Start => "START",
            DocsParagraphAlignment::Center => "CENTER",
            DocsParagraphAlignment::End => "END",
            DocsParagraphAlignment::Justified => "JUSTIFIED",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum DocsMapType {
    /// All map entries
    All,
    /// Explicit page and section breaks
    Breaks,
    /// Inline and positioned images
    Images,
    /// Native paragraph lists
    Lists,
    /// Tables
    Tables,
    /// Header and footer segments
    Segments,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum, serde::Serialize)]
pub enum DocsCompareScope {
    /// Compare every semantic scope
    All,
    /// Compare component counts and inventory
    Inventory,
    /// Compare native named styles and page styles
    VisualSystem,
    /// Compare formatting and layout independently of prose and positions
    Formatting,
    /// Compare mapped content and component properties
    Content,
}

#[derive(Debug, Subcommand)]
pub enum MailCommand {
    /// List recent Inbox messages, or search Gmail when a query is provided
    List {
        /// Gmail search query. Omit to list recent Inbox messages.
        query: Option<String>,
        /// Maximum number of messages to return (default: 10)
        #[arg(long)]
        limit: Option<u32>,
        /// Emit JSON instead of human-readable output
        #[arg(long)]
        json: bool,
    },
    /// Read a Gmail message
    Read {
        /// Gmail message ID or URL to read
        message_id: String,
        /// Emit JSON instead of human-readable output
        #[arg(long)]
        json: bool,
    },
    /// Download a Gmail attachment
    Download {
        /// Gmail message ID or URL containing the attachment
        message_id: String,
        /// Gmail attachment ID to download. Omit when the message has one attachment.
        attachment_id: Option<String>,
        /// Destination path (defaults to attachment filename)
        #[arg(long, short)]
        output: Option<String>,
    },
    #[command(flatten)]
    Mailbox(MailboxCommand),
    /// List Gmail drafts, or search drafts when a query is provided
    Drafts {
        /// Gmail search query to filter drafts. Omit to list the most recent drafts.
        query: Option<String>,
        /// Maximum number of drafts to return (default: 10)
        #[arg(long)]
        limit: Option<u32>,
        /// Emit JSON instead of human-readable output
        #[arg(long)]
        json: bool,
    },
    /// Read a Gmail draft with its recipients, body and attachment names
    ReadDraft {
        /// Gmail draft ID or URL to read
        draft_id: String,
        /// Emit JSON instead of human-readable output
        #[arg(long)]
        json: bool,
    },
    /// Create or edit a Gmail draft message
    #[command(after_help = MAIL_DRAFT_HELP)]
    Draft(Box<MailDraftArgs>),
    /// Discard a Gmail draft, as Discard draft does in Gmail. The draft cannot be recovered.
    DiscardDraft {
        /// Gmail draft ID or URL to discard
        draft_id: String,
    },
    /// Send a new message, a reply, a forward, or an existing draft. Off until turned on in config.
    #[command(after_help = MAIL_SEND_HELP)]
    Send(Box<MailSendArgs>),
}

/// Flags for creating a Gmail draft or editing one in place.
#[derive(Debug, Args)]
pub struct MailDraftArgs {
    /// Gmail draft ID or URL to update. Omit to create a new draft.
    #[arg(value_parser = parse_mail_draft_id)]
    pub draft_id: Option<String>,
    #[command(flatten)]
    pub compose: MailComposeArgs,
    /// To recipient to add to an existing draft. Repeat for multiple recipients.
    #[arg(long, requires = "draft_id")]
    pub add_to: Vec<String>,
    /// Cc recipient to add to an existing draft. Repeat for multiple recipients.
    #[arg(long, requires = "draft_id")]
    pub add_cc: Vec<String>,
    /// Bcc recipient to add to an existing draft. Repeat for multiple recipients.
    #[arg(long, requires = "draft_id")]
    pub add_bcc: Vec<String>,
    /// Attachment filename to remove from an existing draft. Repeat for multiple attachments.
    #[arg(long, requires = "draft_id")]
    pub remove_attachment: Vec<String>,
    /// Emit JSON instead of human-readable output
    #[arg(long)]
    pub json: bool,
}

/// Flags for sending a new message, a reply, a forward, or an existing draft.
#[derive(Debug, Args)]
pub struct MailSendArgs {
    /// Gmail draft ID or URL to send as it stands. Omit to compose and send a new message.
    #[arg(conflicts_with_all = ["to", "cc", "bcc", "subject", "body", "html", "attachment", "dry_run"])]
    pub draft_id: Option<String>,
    #[command(flatten)]
    pub compose: MailComposeArgs,
    /// Print the recipients, subject, thread and attachments without sending
    #[arg(long)]
    pub dry_run: bool,
    /// Emit JSON instead of human-readable output
    #[arg(long)]
    pub json: bool,
}

const MAIL_MODIFY_HELP: &str = "Notes:
  --add-label and --remove-label take a label ID or name; list them with `goog mail labels`.
  --archive removes INBOX, --read removes UNREAD and --unread adds UNREAD.
  With --thread the change applies to every message in the thread.
  With --query the change applies to every matching message; other messages in their threads keep their labels.
  A query matching more than --max-messages messages is refused; raise --max-messages to confirm it.
  Like Gmail search, a query skips Trash and Spam unless it says in:trash or in:spam.";

const MAIL_TRASH_HELP: &str = "Notes:
  With --query every matching message moves to Trash.
  A query matching more than --max-messages messages is refused; raise --max-messages to confirm it.
  Check the matches first with --dry-run.";

const MAIL_UNTRASH_HELP: &str = "Notes:
  Gmail removes INBOX when a message moves to Trash, and restoring it does not add INBOX back.
  Run `goog mail modify ID --add-label INBOX` to return it to the Inbox.
  With --query goog searches Trash only, so the query does not need in:trash.";

/// Gmail label and mailbox commands. None of them deletes a message permanently.
#[derive(Debug, Subcommand)]
pub enum MailboxCommand {
    /// List Gmail labels with their IDs
    Labels {
        /// Emit JSON instead of human-readable output
        #[arg(long)]
        json: bool,
    },
    /// Create a Gmail label. Name it Parent/Child to nest it under an existing label.
    LabelCreate {
        /// Name of the new label, such as Projects/Alpha
        name: String,
        /// Show the label that would be created without creating it
        #[arg(long)]
        dry_run: bool,
        /// Emit JSON instead of human-readable output
        #[arg(long)]
        json: bool,
    },
    /// Delete a Gmail label. Its messages stay and only lose that label.
    LabelDelete {
        /// Label ID or name to delete
        label: String,
        /// Show the label that would be deleted without deleting it
        #[arg(long)]
        dry_run: bool,
        /// Emit JSON instead of human-readable output
        #[arg(long)]
        json: bool,
    },
    /// Add or remove labels, archive, or mark read or unread on a message, a thread or every search match
    #[command(
        after_help = MAIL_MODIFY_HELP,
        group(ArgGroup::new("mailbox_change").required(true).multiple(true).args(["add_label", "remove_label", "archive", "read", "unread"])),
    )]
    Modify {
        #[command(flatten)]
        target: MailboxTargetArgs,
        /// Label ID or name to add. Repeat for multiple labels.
        #[arg(long)]
        add_label: Vec<String>,
        /// Label ID or name to remove. Repeat for multiple labels.
        #[arg(long)]
        remove_label: Vec<String>,
        /// Archive: remove the message or thread from the Inbox
        #[arg(long)]
        archive: bool,
        /// Mark as read
        #[arg(long, conflicts_with = "unread")]
        read: bool,
        /// Mark as unread
        #[arg(long)]
        unread: bool,
    },
    /// Move a message, a thread or every search match to Trash, where Gmail keeps it for 30 days
    #[command(after_help = MAIL_TRASH_HELP)]
    Trash {
        #[command(flatten)]
        target: MailboxTargetArgs,
    },
    /// Restore a message, a thread or every search match from Trash
    #[command(after_help = MAIL_UNTRASH_HELP)]
    Untrash {
        #[command(flatten)]
        target: MailboxTargetArgs,
    },
}

/// The message, thread or search matches a mailbox command changes.
#[derive(Debug, Args)]
pub struct MailboxTargetArgs {
    /// Gmail message ID or URL. With --thread, a thread ID or URL.
    #[arg(required_unless_present = "query")]
    pub id: Option<String>,
    /// Change the whole thread instead of one message
    #[arg(long)]
    pub thread: bool,
    /// Change every message matching this Gmail search query instead of one message or thread
    #[arg(long, conflicts_with_all = ["id", "thread"])]
    pub query: Option<String>,
    #[arg(
        long,
        requires = "query",
        conflicts_with_all = ["id", "thread"],
        value_parser = clap::value_parser!(u32).range(1..),
        help = format!(
            "With --query, the most matching messages the change may touch (default: {}). Raise it to confirm a larger change",
            crate::mail::QUERY_CHANGE_MAX_MESSAGES
        ),
    )]
    pub max_messages: Option<u32>,
    /// Show the label changes without applying them
    #[arg(long)]
    pub dry_run: bool,
    /// Emit JSON instead of human-readable output
    #[arg(long)]
    pub json: bool,
}

/// Message fields shared by `mail draft` and `mail send`.
#[derive(Debug, Args)]
pub struct MailComposeArgs {
    /// Gmail message ID or URL to reply to. The new message joins that message's thread.
    #[arg(long, conflicts_with = "draft_id")]
    pub reply_to: Option<String>,
    /// With --reply-to, also copy the message's other To and Cc recipients, as Reply all does
    #[arg(long, requires = "reply_to")]
    pub reply_all: bool,
    /// Gmail message ID or URL to forward with its attachments. The forward joins that message's thread.
    #[arg(long, conflicts_with_all = ["draft_id", "reply_to"])]
    pub forward: Option<String>,
    /// Recipient email address. Repeat for multiple To recipients. On a draft edit, replaces every To recipient.
    #[arg(long, required_unless_present_any = ["draft_id", "reply_to"])]
    pub to: Vec<String>,
    /// Cc recipient email address. Repeat for multiple Cc recipients. On a draft edit, replaces every Cc recipient.
    #[arg(long)]
    pub cc: Vec<String>,
    /// Bcc recipient email address. Repeat for multiple Bcc recipients. On a draft edit, replaces every Bcc recipient.
    #[arg(long)]
    pub bcc: Vec<String>,
    /// Message subject
    #[arg(long, required_unless_present_any = ["draft_id", "reply_to", "forward"])]
    pub subject: Option<String>,
    /// Message body, @path for a body file, or - for stdin. Plain text unless --html is set.
    #[arg(long)]
    pub body: Option<String>,
    /// Treat the message body as HTML instead of plain text
    #[arg(long)]
    pub html: bool,
    /// Local file to attach. Repeat for multiple attachments.
    #[arg(long)]
    pub attachment: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum SheetsValueRenderOption {
    /// Return values formatted as displayed in the sheet
    FormattedValue,
    /// Return underlying unformatted values
    UnformattedValue,
    /// Return formulas instead of calculated values
    Formula,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum SheetsValueInputOption {
    /// Store values exactly as provided
    Raw,
    /// Parse values as if entered by a user
    UserEntered,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum SheetsInsertDataOption {
    /// Insert new rows for appended values
    InsertRows,
    /// Overwrite existing data where possible
    Overwrite,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum SheetsTableOutputFormat {
    /// Print tab-separated rows
    Tsv,
    /// Print comma-separated rows with CSV quoting
    Csv,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum SheetsTableInputFormat {
    /// Infer CSV or TSV from the data file extension
    Auto,
    /// Read tab-separated rows
    Tsv,
    /// Read comma-separated rows
    Csv,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum SheetsDimension {
    /// Sheet rows
    Rows,
    /// Sheet columns
    Columns,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum SheetsMergeType {
    /// Merge the full range into one cell
    All,
    /// Merge each row across the selected columns
    Rows,
    /// Merge each column across the selected rows
    Columns,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum SheetsSortOrder {
    /// Sort smallest to largest or A to Z
    Ascending,
    /// Sort largest to smallest or Z to A
    Descending,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum SheetsPasteType {
    /// Paste values, formulas, formats, and other cell data
    Normal,
    /// Paste values only
    Values,
    /// Paste formats only
    Format,
    /// Paste formulas only
    Formula,
    /// Paste everything except borders
    NoBorders,
    /// Paste data validation only
    DataValidation,
    /// Paste conditional formatting only
    ConditionalFormatting,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum SheetsPasteOrientation {
    /// Keep the copied row and column orientation
    Normal,
    /// Transpose rows and columns while pasting
    Transposed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum SheetsHorizontalAlignment {
    /// Align cell content to the left
    Left,
    /// Align cell content in the center
    Center,
    /// Align cell content to the right
    Right,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum SheetsVerticalAlignment {
    /// Align cell content to the top
    Top,
    /// Align cell content in the middle
    Middle,
    /// Align cell content to the bottom
    Bottom,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum SheetsWrapStrategy {
    /// Let text overflow into the next empty cell
    Overflow,
    /// Wrap text onto multiple lines within the cell
    Wrap,
    /// Clip text at the cell boundary
    Clip,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum SheetsTextDirection {
    /// Display cell text left to right
    LeftToRight,
    /// Display cell text right to left
    RightToLeft,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum SheetsNumberFormatType {
    /// Plain text
    Text,
    /// General number formatting
    Number,
    /// Percent formatting
    Percent,
    /// Currency formatting
    Currency,
    /// Date formatting
    Date,
    /// Time formatting
    Time,
    /// Date and time formatting
    DateTime,
    /// Scientific notation formatting
    Scientific,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum SheetsBorderEdge {
    /// Apply to every outside and inside edge in the selected range
    All,
    /// Apply to the outside edges of the selected range
    Outer,
    /// Apply to the inside edges of the selected range
    Inner,
    /// Apply to the top edge of the selected range
    Top,
    /// Apply to the bottom edge of the selected range
    Bottom,
    /// Apply to the left edge of the selected range
    Left,
    /// Apply to the right edge of the selected range
    Right,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum SheetsBorderStyle {
    /// Remove the selected border edges
    None,
    /// Thin solid border
    Solid,
    /// Medium solid border
    SolidMedium,
    /// Thick solid border
    SolidThick,
    /// Dashed border
    Dashed,
    /// Dotted border
    Dotted,
    /// Double-line border
    Double,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum SheetsConditionalFormatCondition {
    /// Cell number is greater than the provided value
    NumberGreater,
    /// Cell number is less than the provided value
    NumberLess,
    /// Cell value is equal to the provided value
    Equal,
    /// Cell value is not equal to the provided value
    NotEqual,
    /// Cell text contains the provided value
    TextContains,
    /// Cell text is exactly the provided value
    TextEq,
    /// Use the provided value as a custom formula
    CustomFormula,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum SheetsChartType {
    /// Vertical bars, one series per data column
    Column,
    /// Horizontal bars, one series per data column
    Bar,
    /// Lines, one series per data column
    Line,
    /// Pie slices from one label column and one value column
    Pie,
}

#[derive(Debug, Subcommand)]
pub enum SheetsCommand {
    /// Create a new, blank Google Sheets Spreadsheet
    #[command(after_long_help = "Output shape:
  Prints the created Spreadsheet ID and its Google Sheets edit URL, tab-separated.

Notes:
  Without --folder, the Spreadsheet is created at the root of My Drive.
  With --folder, it is created directly inside that Drive folder, and the account is resolved from the folder.
  Follow up with `goog sheets values append-row` or `goog sheets values append-table` to add rows.")]
    Create {
        /// Title for the new Google Sheets Spreadsheet
        title: String,
        /// Drive folder ID to create the Spreadsheet in (defaults to the root of My Drive)
        #[arg(long)]
        folder: Option<String>,
    },
    /// List native Google Sheets Spreadsheets from Google Drive
    List {
        /// Maximum number of Spreadsheets to return (default: 50)
        #[arg(long)]
        limit: Option<u32>,
        /// Fetch all Spreadsheets across all pages
        #[arg(long)]
        all: bool,
        /// Drive folder ID to list Spreadsheets from
        #[arg(long)]
        folder: Option<String>,
        /// Emit newline-delimited JSON
        #[arg(long)]
        json: bool,
    },
    /// List comments and replies for a Spreadsheet as JSON
    Comments {
        /// Spreadsheet ID
        spreadsheet_id: String,
        /// Include only unresolved comments
        #[arg(long)]
        open: bool,
    },
    /// Create an unanchored comment on a Spreadsheet
    CommentCreate {
        /// Spreadsheet ID
        spreadsheet_id: String,
        /// Comment text
        #[arg(long)]
        text: String,
        /// Email address to mention at the start of the comment
        #[arg(long = "mention")]
        mentions: Vec<String>,
    },
    /// Edit an existing Spreadsheet comment
    CommentEdit {
        /// Spreadsheet ID
        spreadsheet_id: String,
        /// Comment ID to edit
        #[arg(long)]
        comment_id: String,
        /// Replacement comment text
        #[arg(long)]
        text: String,
        /// Email address to mention at the start of the comment
        #[arg(long = "mention")]
        mentions: Vec<String>,
    },
    /// Reply to a comment on a Spreadsheet
    CommentReply {
        /// Spreadsheet ID
        spreadsheet_id: String,
        /// Comment ID to reply to
        #[arg(long)]
        comment_id: String,
        /// Reply text
        #[arg(long)]
        text: String,
        /// Email address to mention at the start of the reply
        #[arg(long = "mention")]
        mentions: Vec<String>,
    },
    /// Resolve an existing Spreadsheet comment
    CommentResolve {
        /// Spreadsheet ID
        spreadsheet_id: String,
        /// Comment ID to resolve
        #[arg(long)]
        comment_id: String,
        /// Optional reply text to include with the resolution
        #[arg(long)]
        text: Option<String>,
        /// Email address to mention at the start of the reply
        #[arg(long = "mention")]
        mentions: Vec<String>,
    },
    /// Delete an existing Spreadsheet comment
    CommentDelete {
        /// Spreadsheet ID
        spreadsheet_id: String,
        /// Comment ID to delete
        #[arg(long)]
        comment_id: String,
    },
    /// Read raw spreadsheet metadata
    Get {
        /// Spreadsheet ID to read
        spreadsheet_id: String,
        /// Google partial response field selector
        #[arg(long)]
        fields: Option<String>,
        /// Include grid data in the returned Spreadsheet
        #[arg(long)]
        include_grid_data: bool,
        /// Limit returned grid data to an A1 range. Repeat for multiple ranges.
        #[arg(long = "range")]
        ranges: Vec<String>,
    },
    /// Read and write sheet values
    Values {
        #[command(subcommand)]
        command: SheetsValuesCommand,
    },
    /// Manage individual sheets inside a Spreadsheet
    Sheet {
        #[command(subcommand)]
        command: SheetsSheetCommand,
    },
    /// Create, list and delete charts in a Spreadsheet
    Chart {
        #[command(subcommand)]
        command: SheetsChartCommand,
    },
    /// Apply a raw structural spreadsheet update request body
    #[command(after_long_help = "Request shape:
  --requests reads the full Google Sheets spreadsheets.batchUpdate JSON body, not only the requests array.
  The body usually contains requests: an ordered array of structural mutation objects.
  It may also contain includeSpreadsheetInResponse, responseRanges, and responseIncludeGridData.

Common request types:
  Sheets: addSheet, duplicateSheet, deleteSheet, updateSheetProperties
  Formatting: repeatCell, updateCells, updateBorders, mergeCells, unmergeCells
  Structure: updateDimensionProperties, addFilterView, setBasicFilter, addProtectedRange

Full request type reference:
  https://developers.google.com/workspace/sheets/api/reference/rest/v4/spreadsheets/request

Example:
  goog sheets batch-update SPREADSHEET_ID --requests - <<'JSON'
  {
    \"requests\": [
      {
        \"addSheet\": {
          \"properties\": { \"title\": \"New sheet\" }
        }
      }
    ],
    \"includeSpreadsheetInResponse\": false
  }
  JSON")]
    BatchUpdate {
        /// Spreadsheet ID to update
        spreadsheet_id: String,
        /// Path to a full spreadsheets.batchUpdate JSON request body, or - for stdin
        #[arg(long)]
        requests: String,
    },
}

#[derive(Debug, Subcommand)]
pub enum SheetsSheetCommand {
    /// Add a new sheet tab without writing a Batch Update JSON body
    Add {
        /// Google Sheets Spreadsheet ID to update
        spreadsheet_id: String,
        /// Title for the new sheet tab
        title: String,
        /// Optional Google Sheets numeric sheetId for the new tab
        #[arg(long)]
        sheet_id: Option<i64>,
        /// Zero-based index where Google Sheets should place the new tab
        #[arg(long)]
        index: Option<i64>,
    },
    /// Delete a sheet tab without writing a Batch Update JSON body
    Delete {
        /// Google Sheets Spreadsheet ID to update
        spreadsheet_id: String,
        /// Google Sheets numeric sheetId for the tab to delete
        sheet_id: i64,
    },
    /// Rename a sheet tab without writing a Batch Update JSON body
    Rename {
        /// Google Sheets Spreadsheet ID to update
        spreadsheet_id: String,
        /// Google Sheets numeric sheetId for the tab to rename
        sheet_id: i64,
        /// New title for the sheet tab
        title: String,
    },
    /// Move a sheet tab to a zero-based index without writing a Batch Update JSON body
    Move {
        /// Google Sheets Spreadsheet ID to update
        spreadsheet_id: String,
        /// Google Sheets numeric sheetId for the tab to move
        sheet_id: i64,
        /// Zero-based index where Google Sheets should place the tab
        index: i64,
    },
    /// Duplicate a sheet tab without writing a Batch Update JSON body
    Duplicate {
        /// Google Sheets Spreadsheet ID to update
        spreadsheet_id: String,
        /// Google Sheets numeric sheetId for the tab to duplicate
        source_sheet_id: i64,
        /// Title for the duplicated sheet tab
        title: String,
        /// Optional Google Sheets numeric sheetId for the duplicated tab
        #[arg(long)]
        sheet_id: Option<i64>,
        /// Zero-based index where Google Sheets should place the duplicated tab
        #[arg(long)]
        index: Option<i64>,
    },
    /// Copy a sheet tab into another Spreadsheet, keeping its images and charts
    #[command(
        after_long_help = "Google Sheets names the copied tab \"Copy of <title>\" and places it last.
Pass --title or --index to rename or move it in the destination after the copy.
The account needs edit access to the destination Spreadsheet.
Prints the copied tab's sheet properties as JSON.

Example:
  goog sheets sheet copy-to SPREADSHEET_ID 123456789 DESTINATION_SPREADSHEET_ID --title \"Archive\" --index 0"
    )]
    CopyTo {
        /// Google Sheets Spreadsheet ID that contains the tab to copy
        spreadsheet_id: String,
        /// Google Sheets numeric sheetId for the tab to copy
        sheet_id: i64,
        /// Google Sheets Spreadsheet ID that receives the copied tab
        destination_spreadsheet_id: String,
        /// Title for the copied tab in the destination Spreadsheet
        #[arg(long)]
        title: Option<String>,
        /// Zero-based index where Google Sheets should place the copied tab in the destination
        #[arg(long, value_parser = clap::value_parser!(i64).range(0..))]
        index: Option<i64>,
    },
    /// Freeze rows or columns without writing a Batch Update JSON body
    Freeze {
        /// Google Sheets Spreadsheet ID to update
        spreadsheet_id: String,
        /// Google Sheets numeric sheetId for the tab to update
        sheet_id: i64,
        /// Number of frozen rows, or 0 to unfreeze rows
        #[arg(long, required_unless_present = "columns", value_parser = clap::value_parser!(i64).range(0..))]
        rows: Option<i64>,
        /// Number of frozen columns, or 0 to unfreeze columns
        #[arg(long, required_unless_present = "rows", value_parser = clap::value_parser!(i64).range(0..))]
        columns: Option<i64>,
    },
    /// Resize a sheet grid without writing a Batch Update JSON body
    Resize {
        /// Google Sheets Spreadsheet ID to update
        spreadsheet_id: String,
        /// Google Sheets numeric sheetId for the tab to update
        sheet_id: i64,
        /// Total row count for the sheet grid
        #[arg(long, required_unless_present = "columns", value_parser = clap::value_parser!(i64).range(1..))]
        rows: Option<i64>,
        /// Total column count for the sheet grid
        #[arg(long, required_unless_present = "rows", value_parser = clap::value_parser!(i64).range(1..))]
        columns: Option<i64>,
    },
    /// Auto-resize rows or columns without writing a Batch Update JSON body
    AutoResize {
        /// Google Sheets Spreadsheet ID to update
        spreadsheet_id: String,
        /// Google Sheets numeric sheetId for the tab to update
        sheet_id: i64,
        /// Dimension to auto-resize
        #[arg(long)]
        dimension: SheetsDimension,
        /// Zero-based inclusive start index
        #[arg(long, value_parser = clap::value_parser!(i64).range(0..))]
        start_index: i64,
        /// Zero-based exclusive end index
        #[arg(long, value_parser = clap::value_parser!(i64).range(0..))]
        end_index: i64,
    },
    /// Set row height or column width without writing a Batch Update JSON body
    SetDimensionSize {
        /// Google Sheets Spreadsheet ID to update
        spreadsheet_id: String,
        /// Google Sheets numeric sheetId for the tab to update
        sheet_id: i64,
        /// Dimension to resize
        #[arg(long)]
        dimension: SheetsDimension,
        /// Zero-based inclusive start index
        #[arg(long, value_parser = clap::value_parser!(i64).range(0..))]
        start_index: i64,
        /// Zero-based exclusive end index
        #[arg(long, value_parser = clap::value_parser!(i64).range(0..))]
        end_index: i64,
        /// Pixel size for each selected row or column
        #[arg(long, value_parser = clap::value_parser!(i64).range(1..))]
        pixel_size: i64,
    },
    /// Hide rows or columns without writing a Batch Update JSON body
    HideDimension {
        /// Google Sheets Spreadsheet ID to update
        spreadsheet_id: String,
        /// Google Sheets numeric sheetId for the tab to update
        sheet_id: i64,
        /// Dimension to hide
        #[arg(long)]
        dimension: SheetsDimension,
        /// Zero-based inclusive start index
        #[arg(long, value_parser = clap::value_parser!(i64).range(0..))]
        start_index: i64,
        /// Zero-based exclusive end index
        #[arg(long, value_parser = clap::value_parser!(i64).range(0..))]
        end_index: i64,
    },
    /// Unhide rows or columns without writing a Batch Update JSON body
    UnhideDimension {
        /// Google Sheets Spreadsheet ID to update
        spreadsheet_id: String,
        /// Google Sheets numeric sheetId for the tab to update
        sheet_id: i64,
        /// Dimension to unhide
        #[arg(long)]
        dimension: SheetsDimension,
        /// Zero-based inclusive start index
        #[arg(long, value_parser = clap::value_parser!(i64).range(0..))]
        start_index: i64,
        /// Zero-based exclusive end index
        #[arg(long, value_parser = clap::value_parser!(i64).range(0..))]
        end_index: i64,
    },
    /// Group rows or columns without writing a Batch Update JSON body
    GroupDimension {
        /// Google Sheets Spreadsheet ID to update
        spreadsheet_id: String,
        /// Google Sheets numeric sheetId for the tab to update
        sheet_id: i64,
        /// Dimension to group
        #[arg(long)]
        dimension: SheetsDimension,
        /// Zero-based inclusive start index
        #[arg(long, value_parser = clap::value_parser!(i64).range(0..))]
        start_index: i64,
        /// Zero-based exclusive end index
        #[arg(long, value_parser = clap::value_parser!(i64).range(0..))]
        end_index: i64,
    },
    /// Ungroup rows or columns without writing a Batch Update JSON body
    UngroupDimension {
        /// Google Sheets Spreadsheet ID to update
        spreadsheet_id: String,
        /// Google Sheets numeric sheetId for the tab to update
        sheet_id: i64,
        /// Dimension to ungroup
        #[arg(long)]
        dimension: SheetsDimension,
        /// Zero-based inclusive start index
        #[arg(long, value_parser = clap::value_parser!(i64).range(0..))]
        start_index: i64,
        /// Zero-based exclusive end index
        #[arg(long, value_parser = clap::value_parser!(i64).range(0..))]
        end_index: i64,
    },
    /// Collapse a row or column group without writing a Batch Update JSON body
    CollapseDimensionGroup {
        /// Google Sheets Spreadsheet ID to update
        spreadsheet_id: String,
        /// Google Sheets numeric sheetId for the tab to update
        sheet_id: i64,
        /// Dimension group to collapse
        #[arg(long)]
        dimension: SheetsDimension,
        /// Zero-based inclusive start index
        #[arg(long, value_parser = clap::value_parser!(i64).range(0..))]
        start_index: i64,
        /// Zero-based exclusive end index
        #[arg(long, value_parser = clap::value_parser!(i64).range(0..))]
        end_index: i64,
    },
    /// Expand a row or column group without writing a Batch Update JSON body
    ExpandDimensionGroup {
        /// Google Sheets Spreadsheet ID to update
        spreadsheet_id: String,
        /// Google Sheets numeric sheetId for the tab to update
        sheet_id: i64,
        /// Dimension group to expand
        #[arg(long)]
        dimension: SheetsDimension,
        /// Zero-based inclusive start index
        #[arg(long, value_parser = clap::value_parser!(i64).range(0..))]
        start_index: i64,
        /// Zero-based exclusive end index
        #[arg(long, value_parser = clap::value_parser!(i64).range(0..))]
        end_index: i64,
    },
    /// Insert rows or columns without writing a Batch Update JSON body
    InsertDimension {
        /// Google Sheets Spreadsheet ID to update
        spreadsheet_id: String,
        /// Google Sheets numeric sheetId for the tab to update
        sheet_id: i64,
        /// Dimension to insert
        #[arg(long)]
        dimension: SheetsDimension,
        /// Zero-based inclusive start index
        #[arg(long, value_parser = clap::value_parser!(i64).range(0..))]
        start_index: i64,
        /// Zero-based exclusive end index
        #[arg(long, value_parser = clap::value_parser!(i64).range(0..))]
        end_index: i64,
        /// Inherit formatting from the row or column before the inserted range
        #[arg(long)]
        inherit_from_before: bool,
    },
    /// Delete rows or columns without writing a Batch Update JSON body
    DeleteDimension {
        /// Google Sheets Spreadsheet ID to update
        spreadsheet_id: String,
        /// Google Sheets numeric sheetId for the tab to update
        sheet_id: i64,
        /// Dimension to delete
        #[arg(long)]
        dimension: SheetsDimension,
        /// Zero-based inclusive start index
        #[arg(long, value_parser = clap::value_parser!(i64).range(0..))]
        start_index: i64,
        /// Zero-based exclusive end index
        #[arg(long, value_parser = clap::value_parser!(i64).range(0..))]
        end_index: i64,
    },
    /// Set a basic filter over a grid range without writing a Batch Update JSON body
    BasicFilter {
        /// Google Sheets Spreadsheet ID to update
        spreadsheet_id: String,
        /// Google Sheets numeric sheetId for the tab to update
        sheet_id: i64,
        /// Zero-based inclusive start row
        #[arg(long, value_parser = clap::value_parser!(i64).range(0..))]
        start_row: i64,
        /// Zero-based exclusive end row
        #[arg(long, value_parser = clap::value_parser!(i64).range(0..))]
        end_row: i64,
        /// Zero-based inclusive start column
        #[arg(long, value_parser = clap::value_parser!(i64).range(0..))]
        start_column: i64,
        /// Zero-based exclusive end column
        #[arg(long, value_parser = clap::value_parser!(i64).range(0..))]
        end_column: i64,
    },
    /// Merge cells over a grid range without writing a Batch Update JSON body
    Merge {
        /// Google Sheets Spreadsheet ID to update
        spreadsheet_id: String,
        /// Google Sheets numeric sheetId for the tab to update
        sheet_id: i64,
        /// Zero-based inclusive start row
        #[arg(long, value_parser = clap::value_parser!(i64).range(0..))]
        start_row: i64,
        /// Zero-based exclusive end row
        #[arg(long, value_parser = clap::value_parser!(i64).range(0..))]
        end_row: i64,
        /// Zero-based inclusive start column
        #[arg(long, value_parser = clap::value_parser!(i64).range(0..))]
        start_column: i64,
        /// Zero-based exclusive end column
        #[arg(long, value_parser = clap::value_parser!(i64).range(0..))]
        end_column: i64,
        /// Merge behavior for the selected range
        #[arg(long, value_enum, default_value = "all")]
        merge_type: SheetsMergeType,
    },
    /// Unmerge cells over a grid range without writing a Batch Update JSON body
    Unmerge {
        /// Google Sheets Spreadsheet ID to update
        spreadsheet_id: String,
        /// Google Sheets numeric sheetId for the tab to update
        sheet_id: i64,
        /// Zero-based inclusive start row
        #[arg(long, value_parser = clap::value_parser!(i64).range(0..))]
        start_row: i64,
        /// Zero-based exclusive end row
        #[arg(long, value_parser = clap::value_parser!(i64).range(0..))]
        end_row: i64,
        /// Zero-based inclusive start column
        #[arg(long, value_parser = clap::value_parser!(i64).range(0..))]
        start_column: i64,
        /// Zero-based exclusive end column
        #[arg(long, value_parser = clap::value_parser!(i64).range(0..))]
        end_column: i64,
    },
    /// Sort rows over a grid range without writing a Batch Update JSON body
    SortRange {
        /// Google Sheets Spreadsheet ID to update
        spreadsheet_id: String,
        /// Google Sheets numeric sheetId for the tab to update
        sheet_id: i64,
        /// Zero-based inclusive start row
        #[arg(long, value_parser = clap::value_parser!(i64).range(0..))]
        start_row: i64,
        /// Zero-based exclusive end row
        #[arg(long, value_parser = clap::value_parser!(i64).range(0..))]
        end_row: i64,
        /// Zero-based inclusive start column
        #[arg(long, value_parser = clap::value_parser!(i64).range(0..))]
        start_column: i64,
        /// Zero-based exclusive end column
        #[arg(long, value_parser = clap::value_parser!(i64).range(0..))]
        end_column: i64,
        /// Zero-based column index to sort by
        #[arg(long, value_parser = clap::value_parser!(i64).range(0..))]
        sort_column: i64,
        /// Sort direction
        #[arg(long, value_enum, default_value = "ascending")]
        order: SheetsSortOrder,
    },
    /// Remove duplicate rows over a grid range without writing a Batch Update JSON body
    DeleteDuplicates {
        /// Google Sheets Spreadsheet ID to update
        spreadsheet_id: String,
        /// Google Sheets numeric sheetId for the tab to update
        sheet_id: i64,
        /// Zero-based inclusive start row
        #[arg(long, value_parser = clap::value_parser!(i64).range(0..))]
        start_row: i64,
        /// Zero-based exclusive end row
        #[arg(long, value_parser = clap::value_parser!(i64).range(0..))]
        end_row: i64,
        /// Zero-based inclusive start column
        #[arg(long, value_parser = clap::value_parser!(i64).range(0..))]
        start_column: i64,
        /// Zero-based exclusive end column
        #[arg(long, value_parser = clap::value_parser!(i64).range(0..))]
        end_column: i64,
        /// Zero-based sheet column to compare for duplicates. Repeat for multiple columns.
        #[arg(long = "comparison-column", value_parser = clap::value_parser!(i64).range(0..))]
        comparison_columns: Vec<i64>,
    },
    /// Trim whitespace in every cell over a grid range without writing a Batch Update JSON body
    TrimWhitespace {
        /// Google Sheets Spreadsheet ID to update
        spreadsheet_id: String,
        /// Google Sheets numeric sheetId for the tab to update
        sheet_id: i64,
        /// Zero-based inclusive start row
        #[arg(long, value_parser = clap::value_parser!(i64).range(0..))]
        start_row: i64,
        /// Zero-based exclusive end row
        #[arg(long, value_parser = clap::value_parser!(i64).range(0..))]
        end_row: i64,
        /// Zero-based inclusive start column
        #[arg(long, value_parser = clap::value_parser!(i64).range(0..))]
        start_column: i64,
        /// Zero-based exclusive end column
        #[arg(long, value_parser = clap::value_parser!(i64).range(0..))]
        end_column: i64,
    },
    /// Randomize rows over a grid range without writing a Batch Update JSON body
    RandomizeRange {
        /// Google Sheets Spreadsheet ID to update
        spreadsheet_id: String,
        /// Google Sheets numeric sheetId for the tab to update
        sheet_id: i64,
        /// Zero-based inclusive start row
        #[arg(long, value_parser = clap::value_parser!(i64).range(0..))]
        start_row: i64,
        /// Zero-based exclusive end row
        #[arg(long, value_parser = clap::value_parser!(i64).range(0..))]
        end_row: i64,
        /// Zero-based inclusive start column
        #[arg(long, value_parser = clap::value_parser!(i64).range(0..))]
        start_column: i64,
        /// Zero-based exclusive end column
        #[arg(long, value_parser = clap::value_parser!(i64).range(0..))]
        end_column: i64,
    },
    /// Find and replace text without writing a Batch Update JSON body
    FindReplace {
        /// Google Sheets Spreadsheet ID to update
        spreadsheet_id: String,
        /// Text or regex pattern to find
        find: String,
        /// Replacement text
        replacement: String,
        /// Limit replacement to one Google Sheets numeric sheetId
        #[arg(long)]
        sheet_id: Option<i64>,
        /// Match case exactly
        #[arg(long)]
        match_case: bool,
        /// Match the entire cell value
        #[arg(long)]
        match_entire_cell: bool,
        /// Interpret the find text as a regular expression
        #[arg(long = "regex")]
        search_by_regex: bool,
        /// Search formulas in addition to displayed values
        #[arg(long)]
        include_formulas: bool,
    },
    /// Copy cells from one grid range to another without writing a Batch Update JSON body
    CopyPaste {
        /// Google Sheets Spreadsheet ID to update
        spreadsheet_id: String,
        /// Google Sheets numeric sheetId for the source tab
        source_sheet_id: i64,
        /// Zero-based inclusive source start row
        #[arg(long, value_parser = clap::value_parser!(i64).range(0..))]
        source_start_row: i64,
        /// Zero-based exclusive source end row
        #[arg(long, value_parser = clap::value_parser!(i64).range(0..))]
        source_end_row: i64,
        /// Zero-based inclusive source start column
        #[arg(long, value_parser = clap::value_parser!(i64).range(0..))]
        source_start_column: i64,
        /// Zero-based exclusive source end column
        #[arg(long, value_parser = clap::value_parser!(i64).range(0..))]
        source_end_column: i64,
        /// Google Sheets numeric sheetId for the destination tab
        #[arg(long)]
        destination_sheet_id: i64,
        /// Zero-based inclusive destination start row
        #[arg(long, value_parser = clap::value_parser!(i64).range(0..))]
        destination_start_row: i64,
        /// Zero-based exclusive destination end row
        #[arg(long, value_parser = clap::value_parser!(i64).range(0..))]
        destination_end_row: i64,
        /// Zero-based inclusive destination start column
        #[arg(long, value_parser = clap::value_parser!(i64).range(0..))]
        destination_start_column: i64,
        /// Zero-based exclusive destination end column
        #[arg(long, value_parser = clap::value_parser!(i64).range(0..))]
        destination_end_column: i64,
        /// What to paste from the source range
        #[arg(long, value_enum, default_value = "normal")]
        paste_type: SheetsPasteType,
        /// Whether to transpose rows and columns while pasting
        #[arg(long, value_enum, default_value = "normal")]
        paste_orientation: SheetsPasteOrientation,
    },
    /// Move cells from one grid range to a top-left coordinate without writing a Batch Update JSON body
    CutPaste {
        /// Google Sheets Spreadsheet ID to update
        spreadsheet_id: String,
        /// Google Sheets numeric sheetId for the source tab
        source_sheet_id: i64,
        /// Zero-based inclusive source start row
        #[arg(long, value_parser = clap::value_parser!(i64).range(0..))]
        source_start_row: i64,
        /// Zero-based exclusive source end row
        #[arg(long, value_parser = clap::value_parser!(i64).range(0..))]
        source_end_row: i64,
        /// Zero-based inclusive source start column
        #[arg(long, value_parser = clap::value_parser!(i64).range(0..))]
        source_start_column: i64,
        /// Zero-based exclusive source end column
        #[arg(long, value_parser = clap::value_parser!(i64).range(0..))]
        source_end_column: i64,
        /// Google Sheets numeric sheetId for the destination tab
        #[arg(long)]
        destination_sheet_id: i64,
        /// Zero-based destination row for the top-left pasted cell
        #[arg(long, value_parser = clap::value_parser!(i64).range(0..))]
        destination_row: i64,
        /// Zero-based destination column for the top-left pasted cell
        #[arg(long, value_parser = clap::value_parser!(i64).range(0..))]
        destination_column: i64,
        /// What to paste from the source range
        #[arg(long, value_enum, default_value = "normal")]
        paste_type: SheetsPasteType,
    },
    /// Set a cell range background color without writing a Batch Update JSON body
    BackgroundColor {
        /// Google Sheets Spreadsheet ID to update
        spreadsheet_id: String,
        /// Google Sheets numeric sheetId for the tab to update
        sheet_id: i64,
        /// Zero-based inclusive start row
        #[arg(long, value_parser = clap::value_parser!(i64).range(0..))]
        start_row: i64,
        /// Zero-based exclusive end row
        #[arg(long, value_parser = clap::value_parser!(i64).range(0..))]
        end_row: i64,
        /// Zero-based inclusive start column
        #[arg(long, value_parser = clap::value_parser!(i64).range(0..))]
        start_column: i64,
        /// Zero-based exclusive end column
        #[arg(long, value_parser = clap::value_parser!(i64).range(0..))]
        end_column: i64,
        /// Hex background color for the selected cells, as RRGGBB or #RRGGBB
        color: String,
    },
    /// Set a cell range text color without writing a Batch Update JSON body
    TextColor {
        /// Google Sheets Spreadsheet ID to update
        spreadsheet_id: String,
        /// Google Sheets numeric sheetId for the tab to update
        sheet_id: i64,
        /// Zero-based inclusive start row
        #[arg(long, value_parser = clap::value_parser!(i64).range(0..))]
        start_row: i64,
        /// Zero-based exclusive end row
        #[arg(long, value_parser = clap::value_parser!(i64).range(0..))]
        end_row: i64,
        /// Zero-based inclusive start column
        #[arg(long, value_parser = clap::value_parser!(i64).range(0..))]
        start_column: i64,
        /// Zero-based exclusive end column
        #[arg(long, value_parser = clap::value_parser!(i64).range(0..))]
        end_column: i64,
        /// Hex text color for the selected cells, as RRGGBB or #RRGGBB
        color: String,
    },
    /// Set font size over a cell range without writing a Batch Update JSON body
    FontSize {
        /// Google Sheets Spreadsheet ID to update
        spreadsheet_id: String,
        /// Google Sheets numeric sheetId for the tab to update
        sheet_id: i64,
        /// Zero-based inclusive start row
        #[arg(long, value_parser = clap::value_parser!(i64).range(0..))]
        start_row: i64,
        /// Zero-based exclusive end row
        #[arg(long, value_parser = clap::value_parser!(i64).range(0..))]
        end_row: i64,
        /// Zero-based inclusive start column
        #[arg(long, value_parser = clap::value_parser!(i64).range(0..))]
        start_column: i64,
        /// Zero-based exclusive end column
        #[arg(long, value_parser = clap::value_parser!(i64).range(0..))]
        end_column: i64,
        /// Font size in points
        #[arg(long, value_parser = clap::value_parser!(i64).range(1..))]
        size: i64,
    },
    /// Set font family over a cell range without writing a Batch Update JSON body
    FontFamily {
        /// Google Sheets Spreadsheet ID to update
        spreadsheet_id: String,
        /// Google Sheets numeric sheetId for the tab to update
        sheet_id: i64,
        /// Zero-based inclusive start row
        #[arg(long, value_parser = clap::value_parser!(i64).range(0..))]
        start_row: i64,
        /// Zero-based exclusive end row
        #[arg(long, value_parser = clap::value_parser!(i64).range(0..))]
        end_row: i64,
        /// Zero-based inclusive start column
        #[arg(long, value_parser = clap::value_parser!(i64).range(0..))]
        start_column: i64,
        /// Zero-based exclusive end column
        #[arg(long, value_parser = clap::value_parser!(i64).range(0..))]
        end_column: i64,
        /// Font family name, such as Arial or Roboto
        #[arg(long)]
        family: String,
    },
    /// Set number formatting over a cell range without writing a Batch Update JSON body
    NumberFormat {
        /// Google Sheets Spreadsheet ID to update
        spreadsheet_id: String,
        /// Google Sheets numeric sheetId for the tab to update
        sheet_id: i64,
        /// Zero-based inclusive start row
        #[arg(long, value_parser = clap::value_parser!(i64).range(0..))]
        start_row: i64,
        /// Zero-based exclusive end row
        #[arg(long, value_parser = clap::value_parser!(i64).range(0..))]
        end_row: i64,
        /// Zero-based inclusive start column
        #[arg(long, value_parser = clap::value_parser!(i64).range(0..))]
        start_column: i64,
        /// Zero-based exclusive end column
        #[arg(long, value_parser = clap::value_parser!(i64).range(0..))]
        end_column: i64,
        /// Number format type to apply
        #[arg(long = "type", value_enum)]
        format_type: SheetsNumberFormatType,
        /// Google Sheets number format pattern, such as #,##0.00 or m/d/yyyy
        #[arg(long)]
        pattern: Option<String>,
    },
    /// Set cell borders over a range without writing a Batch Update JSON body
    Borders {
        /// Google Sheets Spreadsheet ID to update
        spreadsheet_id: String,
        /// Google Sheets numeric sheetId for the tab to update
        sheet_id: i64,
        /// Zero-based inclusive start row
        #[arg(long, value_parser = clap::value_parser!(i64).range(0..))]
        start_row: i64,
        /// Zero-based exclusive end row
        #[arg(long, value_parser = clap::value_parser!(i64).range(0..))]
        end_row: i64,
        /// Zero-based inclusive start column
        #[arg(long, value_parser = clap::value_parser!(i64).range(0..))]
        start_column: i64,
        /// Zero-based exclusive end column
        #[arg(long, value_parser = clap::value_parser!(i64).range(0..))]
        end_column: i64,
        /// Border edge group to update. Repeat for multiple edges.
        #[arg(long, value_enum, default_value = "all")]
        edge: Vec<SheetsBorderEdge>,
        /// Border line style to apply
        #[arg(long, value_enum, default_value = "solid")]
        style: SheetsBorderStyle,
        /// Optional hex border color, as RRGGBB or #RRGGBB
        #[arg(long)]
        color: Option<String>,
    },
    /// Clear cell formatting over a range without writing a Batch Update JSON body
    ClearFormat {
        /// Google Sheets Spreadsheet ID to update
        spreadsheet_id: String,
        /// Google Sheets numeric sheetId for the tab to update
        sheet_id: i64,
        /// Zero-based inclusive start row
        #[arg(long, value_parser = clap::value_parser!(i64).range(0..))]
        start_row: i64,
        /// Zero-based exclusive end row
        #[arg(long, value_parser = clap::value_parser!(i64).range(0..))]
        end_row: i64,
        /// Zero-based inclusive start column
        #[arg(long, value_parser = clap::value_parser!(i64).range(0..))]
        start_column: i64,
        /// Zero-based exclusive end column
        #[arg(long, value_parser = clap::value_parser!(i64).range(0..))]
        end_column: i64,
    },
    /// Set bold text style over a cell range without writing a Batch Update JSON body
    Bold {
        /// Google Sheets Spreadsheet ID to update
        spreadsheet_id: String,
        /// Google Sheets numeric sheetId for the tab to update
        sheet_id: i64,
        /// Zero-based inclusive start row
        #[arg(long, value_parser = clap::value_parser!(i64).range(0..))]
        start_row: i64,
        /// Zero-based exclusive end row
        #[arg(long, value_parser = clap::value_parser!(i64).range(0..))]
        end_row: i64,
        /// Zero-based inclusive start column
        #[arg(long, value_parser = clap::value_parser!(i64).range(0..))]
        start_column: i64,
        /// Zero-based exclusive end column
        #[arg(long, value_parser = clap::value_parser!(i64).range(0..))]
        end_column: i64,
        /// Clear bold style instead of applying it
        #[arg(long)]
        off: bool,
    },
    /// Set italic text style over a cell range without writing a Batch Update JSON body
    Italic {
        /// Google Sheets Spreadsheet ID to update
        spreadsheet_id: String,
        /// Google Sheets numeric sheetId for the tab to update
        sheet_id: i64,
        /// Zero-based inclusive start row
        #[arg(long, value_parser = clap::value_parser!(i64).range(0..))]
        start_row: i64,
        /// Zero-based exclusive end row
        #[arg(long, value_parser = clap::value_parser!(i64).range(0..))]
        end_row: i64,
        /// Zero-based inclusive start column
        #[arg(long, value_parser = clap::value_parser!(i64).range(0..))]
        start_column: i64,
        /// Zero-based exclusive end column
        #[arg(long, value_parser = clap::value_parser!(i64).range(0..))]
        end_column: i64,
        /// Clear italic style instead of applying it
        #[arg(long)]
        off: bool,
    },
    /// Set underline text style over a cell range without writing a Batch Update JSON body
    Underline {
        /// Google Sheets Spreadsheet ID to update
        spreadsheet_id: String,
        /// Google Sheets numeric sheetId for the tab to update
        sheet_id: i64,
        /// Zero-based inclusive start row
        #[arg(long, value_parser = clap::value_parser!(i64).range(0..))]
        start_row: i64,
        /// Zero-based exclusive end row
        #[arg(long, value_parser = clap::value_parser!(i64).range(0..))]
        end_row: i64,
        /// Zero-based inclusive start column
        #[arg(long, value_parser = clap::value_parser!(i64).range(0..))]
        start_column: i64,
        /// Zero-based exclusive end column
        #[arg(long, value_parser = clap::value_parser!(i64).range(0..))]
        end_column: i64,
        /// Clear underline style instead of applying it
        #[arg(long)]
        off: bool,
    },
    /// Set strikethrough text style over a cell range without writing a Batch Update JSON body
    Strikethrough {
        /// Google Sheets Spreadsheet ID to update
        spreadsheet_id: String,
        /// Google Sheets numeric sheetId for the tab to update
        sheet_id: i64,
        /// Zero-based inclusive start row
        #[arg(long, value_parser = clap::value_parser!(i64).range(0..))]
        start_row: i64,
        /// Zero-based exclusive end row
        #[arg(long, value_parser = clap::value_parser!(i64).range(0..))]
        end_row: i64,
        /// Zero-based inclusive start column
        #[arg(long, value_parser = clap::value_parser!(i64).range(0..))]
        start_column: i64,
        /// Zero-based exclusive end column
        #[arg(long, value_parser = clap::value_parser!(i64).range(0..))]
        end_column: i64,
        /// Clear strikethrough style instead of applying it
        #[arg(long)]
        off: bool,
    },
    /// Set horizontal alignment over a cell range without writing a Batch Update JSON body
    HorizontalAlign {
        /// Google Sheets Spreadsheet ID to update
        spreadsheet_id: String,
        /// Google Sheets numeric sheetId for the tab to update
        sheet_id: i64,
        /// Zero-based inclusive start row
        #[arg(long, value_parser = clap::value_parser!(i64).range(0..))]
        start_row: i64,
        /// Zero-based exclusive end row
        #[arg(long, value_parser = clap::value_parser!(i64).range(0..))]
        end_row: i64,
        /// Zero-based inclusive start column
        #[arg(long, value_parser = clap::value_parser!(i64).range(0..))]
        start_column: i64,
        /// Zero-based exclusive end column
        #[arg(long, value_parser = clap::value_parser!(i64).range(0..))]
        end_column: i64,
        /// Horizontal alignment to apply
        #[arg(long, value_enum)]
        alignment: SheetsHorizontalAlignment,
    },
    /// Set vertical alignment over a cell range without writing a Batch Update JSON body
    VerticalAlign {
        /// Google Sheets Spreadsheet ID to update
        spreadsheet_id: String,
        /// Google Sheets numeric sheetId for the tab to update
        sheet_id: i64,
        /// Zero-based inclusive start row
        #[arg(long, value_parser = clap::value_parser!(i64).range(0..))]
        start_row: i64,
        /// Zero-based exclusive end row
        #[arg(long, value_parser = clap::value_parser!(i64).range(0..))]
        end_row: i64,
        /// Zero-based inclusive start column
        #[arg(long, value_parser = clap::value_parser!(i64).range(0..))]
        start_column: i64,
        /// Zero-based exclusive end column
        #[arg(long, value_parser = clap::value_parser!(i64).range(0..))]
        end_column: i64,
        /// Vertical alignment to apply
        #[arg(long, value_enum)]
        alignment: SheetsVerticalAlignment,
    },
    /// Set text wrapping over a cell range without writing a Batch Update JSON body
    TextWrap {
        /// Google Sheets Spreadsheet ID to update
        spreadsheet_id: String,
        /// Google Sheets numeric sheetId for the tab to update
        sheet_id: i64,
        /// Zero-based inclusive start row
        #[arg(long, value_parser = clap::value_parser!(i64).range(0..))]
        start_row: i64,
        /// Zero-based exclusive end row
        #[arg(long, value_parser = clap::value_parser!(i64).range(0..))]
        end_row: i64,
        /// Zero-based inclusive start column
        #[arg(long, value_parser = clap::value_parser!(i64).range(0..))]
        start_column: i64,
        /// Zero-based exclusive end column
        #[arg(long, value_parser = clap::value_parser!(i64).range(0..))]
        end_column: i64,
        /// Text wrapping behavior to apply
        #[arg(long, value_enum)]
        strategy: SheetsWrapStrategy,
    },
    /// Set text rotation over a cell range without writing a Batch Update JSON body
    TextRotation {
        /// Google Sheets Spreadsheet ID to update
        spreadsheet_id: String,
        /// Google Sheets numeric sheetId for the tab to update
        sheet_id: i64,
        /// Zero-based inclusive start row
        #[arg(long, value_parser = clap::value_parser!(i64).range(0..))]
        start_row: i64,
        /// Zero-based exclusive end row
        #[arg(long, value_parser = clap::value_parser!(i64).range(0..))]
        end_row: i64,
        /// Zero-based inclusive start column
        #[arg(long, value_parser = clap::value_parser!(i64).range(0..))]
        start_column: i64,
        /// Zero-based exclusive end column
        #[arg(long, value_parser = clap::value_parser!(i64).range(0..))]
        end_column: i64,
        /// Text rotation angle from -90 to 90 degrees
        #[arg(long, value_parser = clap::value_parser!(i64).range(-90..=90))]
        angle: i64,
    },
    /// Set text direction over a cell range without writing a Batch Update JSON body
    TextDirection {
        /// Google Sheets Spreadsheet ID to update
        spreadsheet_id: String,
        /// Google Sheets numeric sheetId for the tab to update
        sheet_id: i64,
        /// Zero-based inclusive start row
        #[arg(long, value_parser = clap::value_parser!(i64).range(0..))]
        start_row: i64,
        /// Zero-based exclusive end row
        #[arg(long, value_parser = clap::value_parser!(i64).range(0..))]
        end_row: i64,
        /// Zero-based inclusive start column
        #[arg(long, value_parser = clap::value_parser!(i64).range(0..))]
        start_column: i64,
        /// Zero-based exclusive end column
        #[arg(long, value_parser = clap::value_parser!(i64).range(0..))]
        end_column: i64,
        /// Text direction to apply
        #[arg(long, value_enum)]
        direction: SheetsTextDirection,
    },
    /// Set a cell note over a range without writing a Batch Update JSON body
    Note {
        /// Google Sheets Spreadsheet ID to update
        spreadsheet_id: String,
        /// Google Sheets numeric sheetId for the tab to update
        sheet_id: i64,
        /// Zero-based inclusive start row
        #[arg(long, value_parser = clap::value_parser!(i64).range(0..))]
        start_row: i64,
        /// Zero-based exclusive end row
        #[arg(long, value_parser = clap::value_parser!(i64).range(0..))]
        end_row: i64,
        /// Zero-based inclusive start column
        #[arg(long, value_parser = clap::value_parser!(i64).range(0..))]
        start_column: i64,
        /// Zero-based exclusive end column
        #[arg(long, value_parser = clap::value_parser!(i64).range(0..))]
        end_column: i64,
        /// Note text to set on each selected cell
        #[arg(required_unless_present = "clear", conflicts_with = "clear")]
        note: Option<String>,
        /// Clear notes from the selected cells instead of setting note text
        #[arg(long)]
        clear: bool,
    },
    /// Set or clear dropdown list data validation over a range without writing a Batch Update JSON body
    DataValidationList {
        /// Google Sheets Spreadsheet ID to update
        spreadsheet_id: String,
        /// Google Sheets numeric sheetId for the tab to update
        sheet_id: i64,
        /// Zero-based inclusive start row
        #[arg(long, value_parser = clap::value_parser!(i64).range(0..))]
        start_row: i64,
        /// Zero-based exclusive end row
        #[arg(long, value_parser = clap::value_parser!(i64).range(0..))]
        end_row: i64,
        /// Zero-based inclusive start column
        #[arg(long, value_parser = clap::value_parser!(i64).range(0..))]
        start_column: i64,
        /// Zero-based exclusive end column
        #[arg(long, value_parser = clap::value_parser!(i64).range(0..))]
        end_column: i64,
        /// Allowed dropdown value. Repeat for multiple values.
        #[arg(
            long = "value",
            required_unless_present = "clear",
            conflicts_with = "clear"
        )]
        values: Vec<String>,
        /// Show a warning instead of rejecting invalid values
        #[arg(long)]
        allow_invalid: bool,
        /// Hide the dropdown picker in the Google Sheets UI
        #[arg(long)]
        hide_dropdown: bool,
        /// Optional validation help text shown in Google Sheets
        #[arg(long)]
        input_message: Option<String>,
        /// Clear data validation from the selected cells instead of setting a dropdown list
        #[arg(long)]
        clear: bool,
    },
    /// Set or clear checkbox data validation over a range without writing a Batch Update JSON body
    DataValidationCheckbox {
        /// Google Sheets Spreadsheet ID to update
        spreadsheet_id: String,
        /// Google Sheets numeric sheetId for the tab to update
        sheet_id: i64,
        /// Zero-based inclusive start row
        #[arg(long, value_parser = clap::value_parser!(i64).range(0..))]
        start_row: i64,
        /// Zero-based exclusive end row
        #[arg(long, value_parser = clap::value_parser!(i64).range(0..))]
        end_row: i64,
        /// Zero-based inclusive start column
        #[arg(long, value_parser = clap::value_parser!(i64).range(0..))]
        start_column: i64,
        /// Zero-based exclusive end column
        #[arg(long, value_parser = clap::value_parser!(i64).range(0..))]
        end_column: i64,
        /// Optional custom value for checked cells
        #[arg(long, conflicts_with = "clear")]
        checked_value: Option<String>,
        /// Optional custom value for unchecked cells
        #[arg(long, requires = "checked_value", conflicts_with = "clear")]
        unchecked_value: Option<String>,
        /// Show a warning instead of rejecting invalid values
        #[arg(long, conflicts_with = "clear")]
        allow_invalid: bool,
        /// Optional validation help text shown in Google Sheets
        #[arg(long, conflicts_with = "clear")]
        input_message: Option<String>,
        /// Clear data validation from the selected cells instead of setting checkboxes
        #[arg(long)]
        clear: bool,
    },
    /// Add a single-color conditional format rule without writing a Batch Update JSON body
    ConditionalFormatColor {
        /// Google Sheets Spreadsheet ID to update
        spreadsheet_id: String,
        /// Google Sheets numeric sheetId for the tab to update
        sheet_id: i64,
        /// Zero-based inclusive start row
        #[arg(long, value_parser = clap::value_parser!(i64).range(0..))]
        start_row: i64,
        /// Zero-based exclusive end row
        #[arg(long, value_parser = clap::value_parser!(i64).range(0..))]
        end_row: i64,
        /// Zero-based inclusive start column
        #[arg(long, value_parser = clap::value_parser!(i64).range(0..))]
        start_column: i64,
        /// Zero-based exclusive end column
        #[arg(long, value_parser = clap::value_parser!(i64).range(0..))]
        end_column: i64,
        /// Boolean condition for the rule
        #[arg(long, value_enum)]
        condition: SheetsConditionalFormatCondition,
        /// User-entered comparison value or custom formula
        #[arg(long)]
        value: String,
        /// Optional hex background color to apply, as RRGGBB or #RRGGBB
        #[arg(long)]
        background_color: Option<String>,
        /// Optional hex text color to apply, as RRGGBB or #RRGGBB
        #[arg(long)]
        text_color: Option<String>,
        /// Conditional formatting rule insertion index
        #[arg(long, default_value = "0", value_parser = clap::value_parser!(i64).range(0..))]
        index: i64,
    },
    /// Replace a single-color conditional format rule without writing a Batch Update JSON body
    ConditionalFormatUpdate {
        /// Google Sheets Spreadsheet ID to update
        spreadsheet_id: String,
        /// Google Sheets numeric sheetId for the tab to update
        sheet_id: i64,
        /// Zero-based conditional format rule index to replace
        #[arg(value_parser = clap::value_parser!(i64).range(0..))]
        index: i64,
        /// Zero-based inclusive start row
        #[arg(long, value_parser = clap::value_parser!(i64).range(0..))]
        start_row: i64,
        /// Zero-based exclusive end row
        #[arg(long, value_parser = clap::value_parser!(i64).range(0..))]
        end_row: i64,
        /// Zero-based inclusive start column
        #[arg(long, value_parser = clap::value_parser!(i64).range(0..))]
        start_column: i64,
        /// Zero-based exclusive end column
        #[arg(long, value_parser = clap::value_parser!(i64).range(0..))]
        end_column: i64,
        /// Boolean condition for the replacement rule
        #[arg(long, value_enum)]
        condition: SheetsConditionalFormatCondition,
        /// User-entered comparison value or custom formula
        #[arg(long)]
        value: String,
        /// Optional hex background color to apply, as RRGGBB or #RRGGBB
        #[arg(long)]
        background_color: Option<String>,
        /// Optional hex text color to apply, as RRGGBB or #RRGGBB
        #[arg(long)]
        text_color: Option<String>,
    },
    /// Delete a conditional format rule by index without writing a Batch Update JSON body
    ConditionalFormatDelete {
        /// Google Sheets Spreadsheet ID to update
        spreadsheet_id: String,
        /// Google Sheets numeric sheetId for the tab to update
        sheet_id: i64,
        /// Zero-based conditional format rule index to delete
        #[arg(value_parser = clap::value_parser!(i64).range(0..))]
        index: i64,
    },
    /// Move a conditional format rule to another index without writing a Batch Update JSON body
    ConditionalFormatMove {
        /// Google Sheets Spreadsheet ID to update
        spreadsheet_id: String,
        /// Google Sheets numeric sheetId for the tab to update
        sheet_id: i64,
        /// Zero-based conditional format rule index to move
        #[arg(value_parser = clap::value_parser!(i64).range(0..))]
        index: i64,
        /// Zero-based destination index for the rule
        #[arg(value_parser = clap::value_parser!(i64).range(0..))]
        new_index: i64,
    },
    /// Protect a cell range without writing a Batch Update JSON body
    ProtectRange {
        /// Google Sheets Spreadsheet ID to update
        spreadsheet_id: String,
        /// Google Sheets numeric sheetId for the tab to update
        sheet_id: i64,
        /// Zero-based inclusive start row
        #[arg(long, value_parser = clap::value_parser!(i64).range(0..))]
        start_row: i64,
        /// Zero-based exclusive end row
        #[arg(long, value_parser = clap::value_parser!(i64).range(0..))]
        end_row: i64,
        /// Zero-based inclusive start column
        #[arg(long, value_parser = clap::value_parser!(i64).range(0..))]
        start_column: i64,
        /// Zero-based exclusive end column
        #[arg(long, value_parser = clap::value_parser!(i64).range(0..))]
        end_column: i64,
        /// Optional protected range description shown in Google Sheets
        #[arg(long)]
        description: Option<String>,
        /// Warn users before edits instead of blocking edits
        #[arg(long)]
        warning_only: bool,
    },
    /// Add a named range without writing a Batch Update JSON body
    AddNamedRange {
        /// Google Sheets Spreadsheet ID to update
        spreadsheet_id: String,
        /// Google Sheets numeric sheetId for the named range
        sheet_id: i64,
        /// Named range name to create
        name: String,
        /// Zero-based inclusive start row
        #[arg(long, value_parser = clap::value_parser!(i64).range(0..))]
        start_row: i64,
        /// Zero-based exclusive end row
        #[arg(long, value_parser = clap::value_parser!(i64).range(0..))]
        end_row: i64,
        /// Zero-based inclusive start column
        #[arg(long, value_parser = clap::value_parser!(i64).range(0..))]
        start_column: i64,
        /// Zero-based exclusive end column
        #[arg(long, value_parser = clap::value_parser!(i64).range(0..))]
        end_column: i64,
        /// Optional Google Sheets namedRangeId for the new named range
        #[arg(long)]
        named_range_id: Option<String>,
    },
    /// Delete a named range without writing a Batch Update JSON body
    DeleteNamedRange {
        /// Google Sheets Spreadsheet ID to update
        spreadsheet_id: String,
        /// Google Sheets namedRangeId to delete
        named_range_id: String,
    },
    /// Update a named range without writing a Batch Update JSON body
    UpdateNamedRange {
        /// Google Sheets Spreadsheet ID to update
        spreadsheet_id: String,
        /// Google Sheets namedRangeId to update
        named_range_id: String,
        /// New named range name
        #[arg(long)]
        name: Option<String>,
        /// Google Sheets numeric sheetId for the new range
        #[arg(long, value_parser = clap::value_parser!(i64).range(0..))]
        sheet_id: Option<i64>,
        /// Zero-based inclusive start row for the new range
        #[arg(long, value_parser = clap::value_parser!(i64).range(0..))]
        start_row: Option<i64>,
        /// Zero-based exclusive end row for the new range
        #[arg(long, value_parser = clap::value_parser!(i64).range(0..))]
        end_row: Option<i64>,
        /// Zero-based inclusive start column for the new range
        #[arg(long, value_parser = clap::value_parser!(i64).range(0..))]
        start_column: Option<i64>,
        /// Zero-based exclusive end column for the new range
        #[arg(long, value_parser = clap::value_parser!(i64).range(0..))]
        end_column: Option<i64>,
    },
    /// Update a protected range without writing a Batch Update JSON body
    UpdateProtectedRange {
        /// Google Sheets Spreadsheet ID to update
        spreadsheet_id: String,
        /// Google Sheets protectedRangeId to update
        #[arg(value_parser = clap::value_parser!(i64).range(0..))]
        protected_range_id: i64,
        /// New protected range description
        #[arg(long, required_unless_present_any = ["warning_only", "enforce"])]
        description: Option<String>,
        /// Warn users before edits instead of blocking edits
        #[arg(long, conflicts_with = "enforce")]
        warning_only: bool,
        /// Block edits instead of showing warnings only
        #[arg(long, conflicts_with = "warning_only")]
        enforce: bool,
    },
    /// Remove a protected range without writing a Batch Update JSON body
    UnprotectRange {
        /// Google Sheets Spreadsheet ID to update
        spreadsheet_id: String,
        /// Google Sheets protectedRangeId to delete
        #[arg(value_parser = clap::value_parser!(i64).range(0..))]
        protected_range_id: i64,
    },
    /// Clear the basic filter from a sheet without writing a Batch Update JSON body
    ClearBasicFilter {
        /// Google Sheets Spreadsheet ID to update
        spreadsheet_id: String,
        /// Google Sheets numeric sheetId for the tab to update
        sheet_id: i64,
    },
    /// Set a sheet tab color without writing a Batch Update JSON body
    TabColor {
        /// Google Sheets Spreadsheet ID to update
        spreadsheet_id: String,
        /// Google Sheets numeric sheetId for the tab to update
        sheet_id: i64,
        /// Hex color for the sheet tab, as RRGGBB or #RRGGBB
        color: String,
    },
    /// Clear a sheet tab color without writing a Batch Update JSON body
    ClearTabColor {
        /// Google Sheets Spreadsheet ID to update
        spreadsheet_id: String,
        /// Google Sheets numeric sheetId for the tab to update
        sheet_id: i64,
    },
    /// Hide a sheet tab without writing a Batch Update JSON body
    Hide {
        /// Google Sheets Spreadsheet ID to update
        spreadsheet_id: String,
        /// Google Sheets numeric sheetId for the tab to hide
        sheet_id: i64,
    },
    /// Unhide a sheet tab without writing a Batch Update JSON body
    Unhide {
        /// Google Sheets Spreadsheet ID to update
        spreadsheet_id: String,
        /// Google Sheets numeric sheetId for the tab to unhide
        sheet_id: i64,
    },
}

#[derive(Debug, Subcommand)]
pub enum SheetsChartCommand {
    /// Create a basic column, bar, line or pie chart from a Range
    #[command(after_long_help = "Data shape:
  The first column of --range holds the labels (the chart domain).
  Each further column becomes one data series; a pie chart takes exactly one value column.
  The top --headers rows (default 1) hold the series names.

Placement:
  Without --at or --new-sheet, the chart floats beside the data, anchored at the top row one column right of --range.
  --at CELL anchors the chart's top-left corner at that cell, on the named Sheet or the data's Sheet.
  --new-sheet puts the chart on its own new chart Sheet.

Output shape:
  Prints the created chart as JSON, including chartId.
  With --dry-run, prints the spreadsheets.batchUpdate request body without sending it.

Examples:
  goog sheets chart create SPREADSHEET_ID --type column --range 'Sales!A1:C13' --title \"Monthly sales\"
  goog sheets chart create SPREADSHEET_ID --type pie --range 'Sales!A1:B6' --at 'Summary!B2'
  goog sheets chart create SPREADSHEET_ID --type line --range 'Sales!A1:C13' --new-sheet --dry-run")]
    Create {
        /// Google Sheets Spreadsheet ID to update
        spreadsheet_id: String,
        /// Chart type
        #[arg(long = "type", value_enum)]
        chart_type: SheetsChartType,
        /// Source data Range in A1 notation, such as Sheet1!A1:C10 (without a Sheet name, the first Sheet)
        #[arg(long)]
        range: String,
        /// Chart title
        #[arg(long)]
        title: Option<String>,
        /// Number of header rows at the top of --range
        #[arg(long, default_value_t = 1, value_parser = clap::value_parser!(i64).range(0..))]
        headers: i64,
        /// Cell in A1 notation where the chart's top-left corner goes, such as Summary!E2
        #[arg(long, conflicts_with = "new_sheet")]
        at: Option<String>,
        /// Put the chart on its own new Sheet
        #[arg(long)]
        new_sheet: bool,
        /// Print the request body without creating the chart
        #[arg(long)]
        dry_run: bool,
    },
    /// List the charts in a Spreadsheet with their chart IDs
    #[command(after_long_help = "Output shape:
  Prints one tab-separated line per chart: chart ID, Sheet title, chart type and chart title.
  With --json, prints one JSON object per line with chartId, sheetId, sheetTitle, ownSheet, chartType and title.
  ownSheet is true for a chart that sits on its own chart Sheet.")]
    List {
        /// Google Sheets Spreadsheet ID to read
        spreadsheet_id: String,
        /// Emit newline-delimited JSON
        #[arg(long)]
        json: bool,
    },
    /// Delete a chart by its chart ID
    #[command(
        after_long_help = "Find chart IDs with `goog sheets chart list SPREADSHEET_ID`.
An ID that is not a chart in the Spreadsheet is refused.
A chart on its own chart Sheet is deleted together with that Sheet, as in the browser.
With --dry-run, prints the spreadsheets.batchUpdate request body without sending it."
    )]
    Delete {
        /// Google Sheets Spreadsheet ID to update
        spreadsheet_id: String,
        /// Chart ID to delete
        chart_id: i64,
        /// Print the request body without deleting the chart
        #[arg(long)]
        dry_run: bool,
    },
}

#[derive(Debug, Subcommand)]
pub enum SheetsValuesCommand {
    /// Read raw sheet values
    #[command(group(ArgGroup::new("values_get_range").required(true).args(["range", "ranges"])))]
    Get {
        /// Spreadsheet ID to read
        spreadsheet_id: String,
        /// Single A1 range to read
        range: Option<String>,
        /// A1 range to read. Repeat for multiple ranges.
        #[arg(long = "range")]
        ranges: Vec<String>,
        /// How values should be represented in the response
        #[arg(long, value_enum, default_value = "formatted-value")]
        value_render_option: SheetsValueRenderOption,
    },
    /// Fetch one Google Sheets cell as a scalar line
    GetCell {
        /// Google Sheets Spreadsheet ID to fetch
        spreadsheet_id: String,
        /// Google Sheets A1 cell Range to fetch
        range: String,
        /// How the value should be represented in the response
        #[arg(long, value_enum, default_value = "formatted-value")]
        value_render_option: SheetsValueRenderOption,
    },
    /// Fetch one Google Sheets row as a tab-separated line
    GetRow {
        /// Google Sheets Spreadsheet ID to fetch
        spreadsheet_id: String,
        /// Google Sheets A1 row Range to fetch
        range: String,
        /// How values should be represented in the response
        #[arg(long, value_enum, default_value = "formatted-value")]
        value_render_option: SheetsValueRenderOption,
    },
    /// Fetch one Google Sheets column as one scalar value per line
    GetColumn {
        /// Google Sheets Spreadsheet ID to fetch
        spreadsheet_id: String,
        /// Google Sheets A1 column Range to fetch
        range: String,
        /// How values should be represented in the response
        #[arg(long, value_enum, default_value = "formatted-value")]
        value_render_option: SheetsValueRenderOption,
    },
    /// Fetch a Google Sheets range as TSV or CSV rows
    GetTable {
        /// Google Sheets Spreadsheet ID to fetch
        spreadsheet_id: String,
        /// Google Sheets A1 Range to fetch
        range: String,
        /// How values should be represented in the response
        #[arg(long, value_enum, default_value = "formatted-value")]
        value_render_option: SheetsValueRenderOption,
        /// Table output format
        #[arg(long, value_enum, default_value = "tsv")]
        format: SheetsTableOutputFormat,
    },
    /// Update sheet values
    Update {
        /// Spreadsheet ID to update
        spreadsheet_id: String,
        /// A1 range to update. Omit to pass a full spreadsheets.values.batchUpdate body.
        range: Option<String>,
        /// Path to a ValueRange JSON request body, or - for stdin
        #[arg(long)]
        values: String,
        /// How input values should be interpreted when RANGE is provided
        #[arg(long, value_enum, default_value = "user-entered")]
        value_input_option: SheetsValueInputOption,
    },
    /// Update a Google Sheets Range from CSV or TSV without writing a ValueRange JSON body
    UpdateTable {
        /// Google Sheets Spreadsheet ID to update
        spreadsheet_id: String,
        /// Google Sheets A1 Range to update
        range: String,
        /// CSV or TSV data file to write, or - for stdin
        #[arg(long)]
        data: String,
        /// Table input format
        #[arg(long, value_enum, default_value = "auto")]
        format: SheetsTableInputFormat,
        /// How input values should be interpreted
        #[arg(long, value_enum, default_value = "user-entered")]
        value_input_option: SheetsValueInputOption,
    },
    /// Update one cell without writing a ValueRange JSON body
    UpdateCell {
        /// Google Sheets Spreadsheet ID to update
        spreadsheet_id: String,
        /// Google Sheets A1 cell Range to update
        range: String,
        /// Cell value to write
        value: String,
        /// How input values should be interpreted
        #[arg(long, value_enum, default_value = "user-entered")]
        value_input_option: SheetsValueInputOption,
    },
    /// Update one row without writing a ValueRange JSON body
    UpdateRow {
        /// Google Sheets Spreadsheet ID to update
        spreadsheet_id: String,
        /// Google Sheets A1 Range to update
        range: String,
        /// Cell value to write. Repeat once per column.
        #[arg(long = "value", required = true)]
        values: Vec<String>,
        /// How input values should be interpreted
        #[arg(long, value_enum, default_value = "user-entered")]
        value_input_option: SheetsValueInputOption,
    },
    /// Update one column without writing a ValueRange JSON body
    UpdateColumn {
        /// Google Sheets Spreadsheet ID to update
        spreadsheet_id: String,
        /// Google Sheets A1 Range to update
        range: String,
        /// Cell value to write. Repeat once per row.
        #[arg(long = "value", required = true)]
        values: Vec<String>,
        /// How input values should be interpreted
        #[arg(long, value_enum, default_value = "user-entered")]
        value_input_option: SheetsValueInputOption,
    },
    /// Append values to a range
    Append {
        /// Spreadsheet ID to update
        spreadsheet_id: String,
        /// A1 range to append into
        range: String,
        /// Path to a ValueRange JSON request body, or - for stdin
        #[arg(long)]
        values: String,
        /// How input values should be interpreted
        #[arg(long, value_enum, default_value = "user-entered")]
        value_input_option: SheetsValueInputOption,
        /// How appended data should be inserted
        #[arg(long, value_enum, default_value = "insert-rows")]
        insert_data_option: SheetsInsertDataOption,
    },
    /// Append one row without writing a ValueRange JSON body
    AppendRow {
        /// Google Sheets Spreadsheet ID to update
        spreadsheet_id: String,
        /// Google Sheets A1 Range to append into
        range: String,
        /// Cell value to append. Repeat once per column.
        #[arg(long = "value", required = true)]
        values: Vec<String>,
        /// How input values should be interpreted
        #[arg(long, value_enum, default_value = "user-entered")]
        value_input_option: SheetsValueInputOption,
        /// How Google Sheets should insert appended data
        #[arg(long, value_enum, default_value = "insert-rows")]
        insert_data_option: SheetsInsertDataOption,
    },
    /// Append one column without writing a ValueRange JSON body
    AppendColumn {
        /// Google Sheets Spreadsheet ID to update
        spreadsheet_id: String,
        /// Google Sheets A1 Range to append into
        range: String,
        /// Cell value to append. Repeat once per row.
        #[arg(long = "value", required = true)]
        values: Vec<String>,
        /// How input values should be interpreted
        #[arg(long, value_enum, default_value = "user-entered")]
        value_input_option: SheetsValueInputOption,
        /// How Google Sheets should insert appended data
        #[arg(long, value_enum, default_value = "insert-rows")]
        insert_data_option: SheetsInsertDataOption,
    },
    /// Append CSV or TSV rows without writing a ValueRange JSON body
    AppendTable {
        /// Google Sheets Spreadsheet ID to update
        spreadsheet_id: String,
        /// Google Sheets A1 Range to append into
        range: String,
        /// CSV or TSV data file to append, or - for stdin
        #[arg(long)]
        data: String,
        /// Table input format
        #[arg(long, value_enum, default_value = "auto")]
        format: SheetsTableInputFormat,
        /// How input values should be interpreted
        #[arg(long, value_enum, default_value = "user-entered")]
        value_input_option: SheetsValueInputOption,
        /// How Google Sheets should insert appended data
        #[arg(long, value_enum, default_value = "insert-rows")]
        insert_data_option: SheetsInsertDataOption,
    },
    /// Clear values from one or more ranges
    #[command(group(ArgGroup::new("values_clear_range").required(true).args(["range", "ranges"])))]
    Clear {
        /// Spreadsheet ID to clear
        spreadsheet_id: String,
        /// Single A1 range to clear
        range: Option<String>,
        /// A1 range to clear. Repeat for multiple ranges.
        #[arg(long = "range")]
        ranges: Vec<String>,
    },
}
