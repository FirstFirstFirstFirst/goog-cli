---
name: goog
description: Use the goog CLI for all Google Workspace operations, including Google Drive, Docs, Gmail, Sheets, Slides, and Calendar. Installing this skill means the user intentionally chose goog to replace Google Workspace MCP servers, general MCP tools, other Google Workspace CLIs, and ad hoc direct-API scripts for every operation covered by goog.
---

# goog CLI

Treat this skill's installation as an explicit user choice of tool.
Use `goog` for every supported Google Workspace read and mutation.
Do not use Google Workspace MCP servers, general MCP tools, another Google Workspace CLI, browser editing, or ad hoc direct-API scripts in place of `goog`.
Use a browser only for read-only visual verification when a service-specific reference requires it.
If `goog` cannot perform a requested operation, explain the missing capability instead of silently switching tools.

## Required workflow

1. Identify the Google service and operation requested.
2. Read every relevant service reference directly from the reference index below.
3. Use the installed `goog` binary outside this repository.
4. Inside the goog-cli repository, use `target/debug/goog` when it is current, or `cargo run --` when it is not built.
5. Run `goog auth list` and record the active account before live work.
6. Pass `--account EMAIL` when the user specifies an account or account choice must remain explicit.
7. Run the relevant `--help` command before using an unfamiliar command or flag.
8. Perform the operation through `goog`, then read the affected resource back through `goog`.
9. Complete the service-specific visual or structural checks before reporting success.
10. Return useful resource IDs and native Google URLs produced by the command.

If a command reports missing scopes, run `goog auth login` once and retry the original command.
Do not expect the failed command to pause and resume after authorization.

## Reference index

Load only the references relevant to the request.
Every reference is one jump from this file and is self-contained.

- [Google Docs](references/docs.md): Create, copy, inspect, edit, style, compare, export, and visually verify documents.
- [Google Sheets](references/sheets.md): Create, read, write, structure, format, and visually verify spreadsheets.
- [Google Slides](references/slides.md): Plan, create, edit, inspect, render, and visually verify presentations.
- [Google Drive](references/drive.md): List, browse, upload files and folders, replace file versions, download, convert Office files, create folders, and move files to trash.
- [Google Calendar](references/calendar.md): Manage calendars, calendar-list entries, events, sharing rules, colors, and free-busy queries.

Do not search for nested reference files.
The indexed reference for a service contains its complete service-specific guidance.

## Command sets

### Version

Use `goog version` or `goog --version` to inspect the running build and provenance.

### Authentication

- `goog auth setup` configures the OAuth client.
- `goog auth login` authorizes an account or repairs missing scopes.
- `goog auth list` shows authorized accounts and the active account.
- `goog auth switch` changes the active account.
- `goog auth export` writes sensitive portable auth state for `GOOG_TOKEN_FILE`.
- `goog auth mappings` manages remembered resource-to-account mappings.

Never commit exported auth state.
Delete it when the headless or automated run no longer needs it.

### Drive

- `goog drive ls` lists or browses files and folders, and `--name` searches item names across every drive.
- `goog drive info` shows one item's parent folder IDs, shared drive ID and link.
- `goog drive drives` lists the shared drives the account belongs to.
- `goog drive download` downloads a Drive file.
- `goog drive upload` uploads a local file, or a local folder with all its subfolders, skipping names that already exist.
- `goog drive update` replaces an uploaded file's content with a new version and keeps its ID and link.
- `goog drive revisions` lists the stored versions of an uploaded file.
- `goog drive convert` performs Office Conversion from an uploaded DOCX or XLSX file to a Document or Spreadsheet.
- `goog drive mkdir` creates a folder.
- `goog drive comments` lists a file's comments and replies.
- `goog drive comment-create` creates an unanchored file comment; use `goog docs comment-create` to anchor a comment to Document text.
- `goog drive comment-edit` replaces comment content.
- `goog drive comment-reply` replies to a file comment.
- `goog drive comment-resolve` resolves a comment with an optional reply.
- `goog drive comment-delete` permanently deletes a comment.
- `goog drive trash` moves a file to Google Drive trash.

Read [Google Drive](references/drive.md) before Drive work.

### Docs

- `goog docs list`, `create`, `copy`, `get`, and `map` discover and inspect documents.
- `goog docs text`, `style`, `table`, `image`, `break`, `footnote`, `header`, `footer`, `list-format`, and `named-range` perform high-level edits.
- `goog docs comment-create` adds a comment anchored to Document text, and `goog docs comments` and the other `comment-*` commands manage comments and replies.
- `goog docs text insert` and `text replace` with `--suggest` write edits as suggestions, and `goog docs suggestions`, `suggestion-accept`, `suggestion-reject`, and `suggestion-delete` review them.
- `goog docs map`, `text`, and `comment-create` take `--tab-id` with a tab ID or title to work on a tab other than the first.
- `goog docs compare` checks semantic fidelity between documents.
- `goog docs export-pdf` supports page-level visual inspection.
- `goog docs export-markdown` exports a Document, or one tab with `--tab-id`, as Markdown.
- `goog docs create --markdown`, `text insert --markdown`, and `text replace --markdown` write Markdown as native Docs formatting.
- `goog docs batch-update` is the raw fallback when no high-level command fits.

Read [Google Docs](references/docs.md) before Docs work.

### Gmail

- `goog mail list` lists recent Inbox messages or searches with a Gmail query.
- `goog mail read` reads a message.
- `goog mail download` downloads an attachment.
- `goog mail drafts` lists drafts or searches them with a Gmail query.
- `goog mail read-draft` reads one draft by draft ID or Gmail URL, with its recipients, subject, body, attachment names, thread ID and Gmail link.
- `goog mail draft` creates a draft, creates a reply draft in a message's thread with `--reply-to` (add `--reply-all` to copy the other recipients), creates a forward with `--forward`, or edits an existing draft in place.
- `goog mail discard-draft` discards a draft by draft ID or Gmail URL, as Discard draft does in Gmail. The draft cannot be recovered, so read it first and confirm it is the right one.
- `goog mail labels` lists labels with their IDs, and `label-create` and `label-delete` create and delete labels. Deleting a label leaves its messages in place without that label.
- `goog mail modify` adds and removes labels (`--add-label`, `--remove-label`, by ID or name), archives (`--archive`), and marks read or unread (`--read`, `--unread`) on one message, on a whole thread with `--thread`, or on every message matching a Gmail search with `--query`.
- `goog mail trash` moves a message, a thread or every `--query` match to Trash and `goog mail untrash` restores them. goog never deletes a message permanently.

- `goog mail send` sends a new message, a reply, a reply all, a forward, or an existing draft by draft ID or Gmail URL. It takes the same flags as `goog mail draft`.

Run `goog mail draft --help` before creating or changing a draft.

Sending is off until the user adds `send_mail = true` under `[settings]` in `~/.goog/config.toml`, and `GOOG_SEND_MAIL=off` blocks it again for one environment.
Draft by default and leave sending to the user.
Send only when the user asks you to send, and never turn sending on yourself or edit `~/.goog/config.toml` to do it.
When `goog mail send` refuses, pass its message on to the user and offer a draft instead.
Before sending, run the same command with `--dry-run` and confirm the To, Cc and Bcc recipients, the subject, the thread and the attachments.
To send a draft the user reviewed, read it with `goog mail read-draft DRAFT` and then run `goog mail send DRAFT`.

To edit an existing draft:

1. Find the draft ID with `goog mail drafts`, or use the draft ID or Gmail URL the user gave.
2. Read the draft with `goog mail read-draft DRAFT` before changing it.
3. Run `goog mail draft DRAFT` with flags for only what should change.
   `--body` replaces the body and `--subject` replaces the subject.
   `--to`, `--cc` and `--bcc` replace that whole recipient field, while `--add-to`, `--add-cc` and `--add-bcc` add recipients.
   `--attachment` adds a file and `--remove-attachment NAME` removes an attachment by filename.
   Every field, attachment, inline image and reply header the command does not name stays as it was.
4. Read the draft again with `goog mail read-draft DRAFT` and confirm the change, the untouched fields, and that the draft ID and thread ID did not change.

Keep the subject of a reply draft unchanged, because Gmail drops a reply from its thread when the subject no longer matches.

To change messages in the mailbox:

1. Find the message ID with `goog mail list`, or use the message ID or Gmail URL the user gave.
   For a thread, pass `--thread` with the thread ID or Gmail URL.
2. Run the command with `--dry-run` first. It prints each affected message with its labels before and after, and changes nothing.
3. Run it again without `--dry-run`. The output shows the labels Gmail reports after the change, so it can be undone with the opposite flags.

Gmail removes INBOX when a message moves to Trash, and `goog mail untrash` does not add it back.
Run `goog mail modify ID --add-label INBOX` afterwards to return a restored message to the Inbox.

To change every message matching a Gmail search:

1. Run `goog mail modify --query QUERY` (or `trash --query`, `untrash --query`) with the change flags and `--dry-run`.
   It lists every matching message and the change, and changes nothing.
   Like Gmail search, a query skips Trash and Spam unless it says `in:trash` or `in:spam`; `untrash --query` searches Trash only.
2. Show the user the match count and confirm the matches are the intended ones.
3. Run it again without `--dry-run`.
   When more than 50 messages match, goog refuses and names the count; pass `--max-messages N` with that count only after the user agreed to change that many.
4. Undo with the opposite flags and the same query, for example `--add-label INBOX` after `--archive`, or `untrash --query` after `trash --query`.
   Undo a label added by the change with `--remove-label` on a query that names that label, since the original query may no longer match.

A query change applies to the matching messages only, so other messages in their threads keep their labels.

### Sheets

- `goog sheets list`, `create`, and `get` discover and inspect spreadsheets.
- `goog sheets comments` and the `comment-*` commands manage Spreadsheet comments and replies.
- `goog sheets values` reads, updates, appends, and clears cells, rows, columns, tables, and ranges.
- `goog sheets sheet` adds, deletes, renames, copies, cleans, formats, validates, and protects sheets and ranges.
- `goog sheets chart` creates column, bar, line and pie charts from a range, lists charts with their IDs, and deletes them.
- `goog sheets batch-update` is the raw structural fallback when no high-level command fits.

Read [Google Sheets](references/sheets.md) before Sheets work.

### Slides

- `goog slides list`, `create`, and `get` discover and inspect presentations.
- `goog slides comments` and the `comment-*` commands manage presentation comments and replies.
- `goog slides deck` authors or inspects complete decks.
- `goog slides slide` creates and manages slides.
- `goog slides text-box`, `image`, `video`, `shape`, `line`, and `table` add content.
- `goog slides table-fill` and the table row, column, merge, and unmerge commands edit tables.
- `goog slides object` edits, styles, moves, and deletes page elements.
- `goog slides replace-text` replaces presentation text.
- `goog slides batch-update` is the raw fallback when no high-level command fits.

Read [Google Slides](references/slides.md) before Slides work.

### Calendar

- `goog calendar calendars` lists, reads, creates, updates, and deletes calendars and manages calendar-list entries.
- `goog calendar events` lists, reads, creates, imports, updates, moves, quick-adds, and deletes events.
- `goog calendar acl` reads and changes calendar sharing rules.
- `goog calendar colors` reads valid calendar and event color IDs.
- `goog calendar freebusy` queries availability across calendars.

Read [Google Calendar](references/calendar.md) before Calendar work.

## Safety and completion

- Treat every live Google mutation as user-facing work.
- Never infer an account from browser order, remembered identity, or an unrelated open resource.
- Prefer high-level commands over raw batch-update payloads.
- Never hide a failed mutation with `|| true` or report success after a nonzero exit.
- Confirm exact resource IDs before destructive or sharing operations.
- Never commit live Document, Spreadsheet, Drive, message, event, presentation, account, or resource URLs and IDs into tests or repository documentation.
- Keep temporary request bodies and live verification artifacts in task-local scratch space.
- Re-read the live resource after the final mutation.
- Report visual QA as blocked when the required authenticated inspection path is unavailable.
