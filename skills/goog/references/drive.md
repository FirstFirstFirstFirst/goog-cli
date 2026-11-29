# Google Drive operations

Use `goog drive` for Drive browsing and file operations.
Use the installed `goog` binary outside this repository.
Inside the goog-cli repository, use `target/debug/goog` when it is current, or `cargo run --` when it is not built.

## Preflight

Run the auth and help checks before live work:

```bash
goog auth list
goog drive --help
```

Use the active account unless the user specifies another authorized account.
Pass `--account EMAIL` when account routing must remain explicit.
If a command reports missing scopes, run `goog auth login` once and retry it.

## List and browse

```bash
goog drive ls
goog drive ls --type files --limit 25
goog drive ls --type folders --all
goog drive ls --folder FOLDER_ID
goog drive ls --json
goog drive ls --name "Meeting Notes" --type folders
goog drive drives
goog drive info FILE_ID
```

Without `--all`, listing defaults to 50 items unless `--limit` is supplied.
Use `--folder FOLDER_ID` to browse one folder.
Use `--type items`, `files`, or `folders` to constrain the result.
Use `--show-all` only when soft-deleted items are intentionally relevant.
`docs list`, `sheets list` and `slides list` never return trashed items.
Use `--json` when structured output is needed for follow-up commands.

To find a folder whose ID you do not have, search by name first with `goog drive ls --name TEXT`.
Without `--folder` the search covers My Drive, shared drives and items shared with the account.
With `--folder` it only looks at that folder's direct children.
`goog drive drives` lists shared drives, and a shared drive ID works as a `--folder` ID to browse the drive's root.
`goog drive info FILE_ID` shows an item's parent folder IDs, shared drive ID and link.
Run it on each parent in turn to walk up from a known folder to its shared drive root.

## Download

```bash
goog drive download FILE_ID
goog drive download FILE_ID --output /absolute/path/to/file
```

Confirm the file ID and destination before downloading.
Native Google Docs download as editable `.docx` files, Google Sheets as `.xlsx`, and Google Slides as `.pptx`.
When `--output` is omitted, `goog` adds the matching Office extension to the Drive file name.
An explicit `--output` path is used exactly as provided.
Inspect the resulting local file before reporting success.

## Upload

```bash
goog drive upload /absolute/path/to/file
goog drive upload /absolute/path/to/file --folder FOLDER_ID
```

Confirm the local path exists and is the intended file.
Use `--folder` to place the upload in a specific Drive folder.
Read the returned resource information and verify the uploaded item with `goog drive ls`.

## Upload a folder

```bash
goog drive upload /absolute/path/to/folder --folder FOLDER_ID --dry-run
goog drive upload /absolute/path/to/folder --folder FOLDER_ID
goog drive upload /absolute/path/to/folder --folder FOLDER_ID --json
```

When the path is a folder, the command creates a Drive folder with the same name inside `--folder` (My Drive when omitted) and recreates every subfolder and file below it.
A Drive folder that already has the same name in the same parent is reused, and a Drive file that already has the same name is skipped and left unchanged.
Running the same command again therefore uploads only the files that are new since the last run.
Changed local files are not re-uploaded; replace one with `goog drive update FILE_ID PATH` using the ID from the skipped row.
Two or more Drive folders with the same name in one parent are ambiguous, so that folder and everything below it fail.
Symbolic links to folders are not followed, and unreadable local files and folders fail without stopping the rest.
Run with `--dry-run` first: it reads Drive and prints `would-create`, `skipped` and `failed` rows without writing anything.
The output is one tab-separated row per item with status (`created`, `would-create`, `skipped`, `failed`), type, path starting with the folder name, and the Drive ID or the error.
`--json` emits one object with the destination, `dryRun`, the counts and an `items` array.
A progress bar and a summary of created, skipped and failed items go to stderr.
The command exits non-zero when any item failed; read the `failed` rows, fix the cause, and rerun the same command to upload only what is missing.
`--dry-run` and `--json` apply only to folders.

## Replace a file with a new version

```bash
goog drive update FILE_ID /absolute/path/to/new-version.pptx
goog drive update FILE_ID /absolute/path/to/new-version.docx --expect-modified-time 2026-01-31T09:15:00.000Z
goog drive update FILE_ID /absolute/path/to/new-version.xlsx --expect-md5 MD5_CHECKSUM --json
goog drive revisions FILE_ID
```

Use `update` when a shared uploaded file, such as an Office file or PDF, needs new content and existing links to it must keep working.
The file keeps its ID, link, sharing, and parent folders, and Drive keeps the previous content under Manage versions.
Never use `upload` for this, because it creates a second file with a new ID.
The Drive name and MIME type stay unchanged unless `--name` or `--mime-type` is given.
Native Google Docs, Sheets, and Slides are refused; edit them with the matching service command instead.
Before replacing a file someone else may have edited, read its current modified time with `goog drive ls --json` or its checksum with `goog drive revisions`, then pass `--expect-modified-time` or `--expect-md5`.
The command refuses the update when the Drive file no longer matches.
The guard is checked immediately before the upload, so it cannot catch an edit that lands during the upload itself.
The command reads the file back and prints its ID, URL, new modified time, version, and MD5 checksum separated by tabs, or one JSON object with `--json`.
`revisions` lists the stored versions oldest first with their modified time, size, MD5 checksum, and keep-forever flag.
Drive purges older versions of uploaded files after 30 days or 100 versions unless they are marked keep forever in Manage versions.
Verify the update by downloading the file and comparing it with the local file, and by checking that `revisions` shows the previous version.

## Convert an Office file

```bash
goog drive convert DOCX_FILE_ID --to google-doc
goog drive convert XLSX_FILE_ID --to google-sheet
goog drive convert DOCX_FILE_ID --to google-doc --folder FOLDER_ID
```

The source must already be stored in Drive.
Office Conversion creates a new Document or Spreadsheet in the source file's parent Folder, or in the folder given with `--folder`, and leaves the Office source unchanged.
The command prints the new Document or Spreadsheet ID and URL separated by a tab.
Verify the result with `goog drive ls --folder PARENT_FOLDER_ID`, then read it with `goog docs get` or `goog sheets get`.

## Create a folder

```bash
goog drive mkdir "Project files" --folder PARENT_FOLDER_ID
```

The parent folder is required.
Verify the new folder under the expected parent after creation.

## Comments and replies

```bash
goog drive comments FILE_ID
goog drive comments FILE_ID --open
goog drive comment-create FILE_ID --text "Please review." --mention reviewer@example.com
goog drive comment-edit FILE_ID --comment-id COMMENT_ID --text "Updated comment."
goog drive comment-reply FILE_ID --comment-id COMMENT_ID --text "Updated as requested." --mention owner@example.com
goog drive comment-resolve FILE_ID --comment-id COMMENT_ID
goog drive comment-resolve FILE_ID --comment-id COMMENT_ID --text "Addressed."
goog drive comment-delete FILE_ID --comment-id COMMENT_ID
```

`comments` emits one JSON object containing every non-deleted comment and its nested replies.
It follows Drive pagination automatically.
Use `--open` to include only unresolved comments.
The command works with Google Docs, Sheets, Slides, and other Drive files that support comments.
`comment-create` creates an unanchored file comment.
On a Document, the Docs editor lists it under "Original content deleted" and highlights no text; use `goog docs comment-create` to anchor a comment to Document text.
Use the exact comment ID returned by `comments` when editing, replying, resolving, or deleting.
Repeat `--mention EMAIL` to prefix email mentions.
Include ordinary emoji directly in `--text` when desired.
`comment-resolve` marks the Comment resolved and can create a final Reply in the same request.
`comment-delete` permanently removes the target comment.
List the comments again after every mutation.
Use `comments --open` to verify that a resolved comment is absent.

## Move to trash

```bash
goog drive trash FILE_ID
```

This command moves the target to Google Drive trash so it can still be recovered.
Resolve the exact file ID with a read-only listing before running it.
Do not use a name match alone as trash authority.
The CLI does not expose permanent deletion.
After moving the file to trash, verify that it no longer appears in the intended location.

## Completion gate

- The command ran against the intended account.
- The exact file or folder ID was resolved before mutation.
- Uploads, conversions, and folders were listed back from the intended parent.
- A folder upload reported no `failed` rows, or every failed row was explained to the user.
- Replaced files kept their ID, the re-download matches the local file, and `revisions` shows the previous version.
- Downloads exist at the intended local destination and are readable.
- Comment reads include the expected comment and nested replies.
- Comment mutations were read back from the same file.
- Resolved comments are absent from `comments --open`.
- Deleted comments no longer appear in the default comment listing.
- Trashed files no longer appear in their former location.
- The final response includes the useful Drive ID or URL returned by the CLI.
