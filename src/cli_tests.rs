use clap::Parser;

use crate::auth::config::OAuthAppType;
use crate::cli::{
    AuthCommand, AuthMappingsCommand, CalendarAclCommand, CalendarAclRole, CalendarAclScope,
    CalendarCalendarsCommand, CalendarColorsCommand, CalendarCommand, CalendarEventType,
    CalendarEventsCommand, CalendarEventsOrderBy, CalendarListEntryCommand, CalendarSendUpdates,
    Cli, Command, DocsBreakCommand, DocsCommand, DocsCompareScope, DocsFooterCommand,
    DocsFootnoteCommand, DocsHeaderCommand, DocsImageCommand, DocsListCommand, DocsListType,
    DocsMapType, DocsNamedRangeCommand, DocsParagraphAlignment, DocsStyleCommand, DocsTableCommand,
    DocsTextCommand, DriveCommand, DriveListType, DriveOfficeConversionTarget, MailCommand,
    MailComposeArgs, MailDraftArgs, SheetsBorderEdge, SheetsBorderStyle, SheetsCommand,
    SheetsConditionalFormatCondition, SheetsDimension, SheetsHorizontalAlignment,
    SheetsInsertDataOption, SheetsMergeType, SheetsNumberFormatType, SheetsPasteOrientation,
    SheetsPasteType, SheetsSheetCommand, SheetsSortOrder, SheetsTableInputFormat,
    SheetsTableOutputFormat, SheetsTextDirection, SheetsValueInputOption, SheetsValueRenderOption,
    SheetsValuesCommand, SheetsVerticalAlignment, SheetsWrapStrategy, SlidesCommand,
    SlidesDeckCommand, SlidesImageReplaceMethod, SlidesLineCategory, SlidesObjectCommand,
    SlidesPredefinedLayout, SlidesShapeType, SlidesSlideCommand, SlidesZOrderOperation,
};

fn parse(args: &[&str]) -> Result<Cli, clap::Error> {
    Cli::try_parse_from(std::iter::once("goog").chain(args.iter().copied()))
}

fn help(args: &[&str]) -> String {
    let err = parse(args).unwrap_err();
    err.to_string()
}

#[test]
fn auth_setup_no_flags() {
    let cli = parse(&["auth", "setup"]).unwrap();
    assert!(matches!(
        cli.command,
        Command::Auth {
            command: AuthCommand::Setup {
                client_secret_file: None,
                app_type: None
            }
        }
    ));
}

#[test]
fn auth_setup_with_client_secret_file_flag() {
    let cli = parse(&[
        "auth",
        "setup",
        "--client-secret-file",
        "/tmp/client_secret.json",
    ])
    .unwrap();
    let Command::Auth { command } = cli.command else {
        panic!("unexpected parse result");
    };
    let AuthCommand::Setup {
        client_secret_file: Some(path),
        app_type: None,
    } = command
    else {
        panic!("unexpected parse result");
    };

    assert_eq!(path, "/tmp/client_secret.json");
}

#[test]
fn auth_setup_with_app_type_flag() {
    let cli = parse(&[
        "auth",
        "setup",
        "--client-secret-file",
        "/tmp/client_secret.json",
        "--app-type",
        "device",
    ])
    .unwrap();
    let Command::Auth { command } = cli.command else {
        panic!("unexpected parse result");
    };
    let AuthCommand::Setup {
        client_secret_file: Some(path),
        app_type: Some(OAuthAppType::Device),
    } = command
    else {
        panic!("unexpected parse result");
    };

    assert_eq!(path, "/tmp/client_secret.json");
}

#[test]
fn auth_login_default() {
    let cli = parse(&["auth", "login"]).unwrap();
    assert!(matches!(
        cli.command,
        Command::Auth {
            command: AuthCommand::Login { no_browser: false }
        }
    ));
}

#[test]
fn auth_login_no_browser() {
    let cli = parse(&["auth", "login", "--no-browser"]).unwrap();
    assert!(matches!(
        cli.command,
        Command::Auth {
            command: AuthCommand::Login { no_browser: true }
        }
    ));
}

#[test]
fn auth_list_default() {
    let cli = parse(&["auth", "list"]).unwrap();
    assert!(matches!(
        cli.command,
        Command::Auth {
            command: AuthCommand::List { json: false }
        }
    ));
}

#[test]
fn auth_list_json() {
    let cli = parse(&["auth", "list", "--json"]).unwrap();
    assert!(matches!(
        cli.command,
        Command::Auth {
            command: AuthCommand::List { json: true }
        }
    ));
}

#[test]
fn auth_switch_with_email() {
    let cli = parse(&["auth", "switch", "user@example.com"]).unwrap();
    match cli.command {
        Command::Auth {
            command: AuthCommand::Switch { email },
        } => assert_eq!(email, "user@example.com"),
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn auth_switch_requires_email() {
    assert!(parse(&["auth", "switch"]).is_err());
}

#[test]
fn auth_mappings_list_json() {
    let cli = parse(&["auth", "mappings", "list", "--json"]).unwrap();
    assert!(matches!(
        cli.command,
        Command::Auth {
            command: AuthCommand::Mappings {
                command: AuthMappingsCommand::List { json: true }
            }
        }
    ));
}

#[test]
fn auth_mappings_clear_with_surface_and_resource_id() {
    let cli = parse(&[
        "auth",
        "mappings",
        "clear",
        "--surface",
        "docs",
        "--resource-id",
        "document-123",
    ])
    .unwrap();

    match cli.command {
        Command::Auth {
            command:
                AuthCommand::Mappings {
                    command:
                        AuthMappingsCommand::Clear {
                            surface,
                            resource_id,
                        },
                },
        } => {
            assert_eq!(surface.as_deref(), Some("docs"));
            assert_eq!(resource_id.as_deref(), Some("document-123"));
        }
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn auth_mappings_help_uses_glossary_terms() {
    let text = help(&["auth", "mappings"]);

    assert!(text.contains("Resource Account Mappings"));
    assert!(text.contains("Account"));
}

#[test]
fn docs_list_with_flags() {
    let cli = parse(&[
        "docs",
        "list",
        "--limit",
        "25",
        "--all",
        "--folder",
        "folder123",
        "--json",
    ])
    .unwrap();
    match cli.command {
        Command::Docs {
            command:
                DocsCommand::List {
                    limit,
                    all,
                    folder,
                    json,
                },
        } => {
            assert_eq!(limit, Some(25));
            assert!(all);
            assert_eq!(folder.as_deref(), Some("folder123"));
            assert!(json);
        }
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn sheets_list_with_flags() {
    let cli = parse(&[
        "sheets",
        "list",
        "--limit",
        "25",
        "--all",
        "--folder",
        "folder123",
        "--json",
    ])
    .unwrap();
    match cli.command {
        Command::Sheets {
            command:
                SheetsCommand::List {
                    limit,
                    all,
                    folder,
                    json,
                },
        } => {
            assert_eq!(limit, Some(25));
            assert!(all);
            assert_eq!(folder.as_deref(), Some("folder123"));
            assert!(json);
        }
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn slides_list_with_flags() {
    let cli = parse(&[
        "slides",
        "list",
        "--limit",
        "25",
        "--all",
        "--folder",
        "folder123",
        "--json",
    ])
    .unwrap();
    match cli.command {
        Command::Slides {
            command:
                SlidesCommand::List {
                    limit,
                    all,
                    folder,
                    json,
                },
        } => {
            assert_eq!(limit, Some(25));
            assert!(all);
            assert_eq!(folder.as_deref(), Some("folder123"));
            assert!(json);
        }
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn calendar_events_list_with_flags() {
    let cli = parse(&[
        "calendar",
        "events",
        "list",
        "primary",
        "--limit",
        "25",
        "--all",
        "--time-min",
        "2026-07-09T09:00:00Z",
        "--time-max",
        "2026-07-10T09:00:00Z",
        "--time-zone",
        "Asia/Bangkok",
        "--query",
        "planning",
        "--updated-min",
        "2026-07-08T00:00:00Z",
        "--sync-token",
        "sync-token-123",
        "--i-cal-uid",
        "abc123@example.com",
        "--private-extended-property",
        "owner=agent",
        "--private-extended-property",
        "workflow=demo",
        "--shared-extended-property",
        "project=alpha",
        "--event-type",
        "out-of-office",
        "--event-type",
        "working-location",
        "--max-attendees",
        "3",
        "--single-events",
        "--show-deleted",
        "--show-hidden-invitations",
        "--order-by",
        "start-time",
        "--json",
    ])
    .unwrap();
    match cli.command {
        Command::Calendar {
            command:
                CalendarCommand::Events {
                    command:
                        CalendarEventsCommand::List {
                            calendar_id,
                            limit,
                            all,
                            time_min,
                            time_max,
                            time_zone,
                            query,
                            updated_min,
                            sync_token,
                            i_cal_uid,
                            private_extended_property,
                            shared_extended_property,
                            event_type,
                            max_attendees,
                            single_events,
                            show_deleted,
                            show_hidden_invitations,
                            order_by,
                            json,
                        },
                },
        } => {
            assert_eq!(calendar_id, "primary");
            assert_eq!(limit, Some(25));
            assert!(all);
            assert_eq!(time_min.as_deref(), Some("2026-07-09T09:00:00Z"));
            assert_eq!(time_max.as_deref(), Some("2026-07-10T09:00:00Z"));
            assert_eq!(time_zone.as_deref(), Some("Asia/Bangkok"));
            assert_eq!(query.as_deref(), Some("planning"));
            assert_eq!(updated_min.as_deref(), Some("2026-07-08T00:00:00Z"));
            assert_eq!(sync_token.as_deref(), Some("sync-token-123"));
            assert_eq!(i_cal_uid.as_deref(), Some("abc123@example.com"));
            assert_eq!(
                private_extended_property,
                vec!["owner=agent".to_string(), "workflow=demo".to_string()]
            );
            assert_eq!(shared_extended_property, vec!["project=alpha".to_string()]);
            assert_eq!(
                event_type,
                vec![
                    CalendarEventType::OutOfOffice,
                    CalendarEventType::WorkingLocation
                ]
            );
            assert_eq!(max_attendees, Some(3));
            assert!(single_events);
            assert!(show_deleted);
            assert!(show_hidden_invitations);
            assert_eq!(order_by, Some(CalendarEventsOrderBy::StartTime));
            assert!(json);
        }
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn calendar_event_instances_with_flags() {
    let cli = parse(&[
        "calendar",
        "events",
        "instances",
        "primary",
        "recurring-event-123",
        "--limit",
        "25",
        "--all",
        "--time-min",
        "2026-07-09T09:00:00Z",
        "--time-max",
        "2026-07-30T09:00:00Z",
        "--json",
    ])
    .unwrap();
    match cli.command {
        Command::Calendar {
            command:
                CalendarCommand::Events {
                    command:
                        CalendarEventsCommand::Instances {
                            calendar_id,
                            event_id,
                            limit,
                            all,
                            time_min,
                            time_max,
                            json,
                        },
                },
        } => {
            assert_eq!(calendar_id, "primary");
            assert_eq!(event_id, "recurring-event-123");
            assert_eq!(limit, Some(25));
            assert!(all);
            assert_eq!(time_min.as_deref(), Some("2026-07-09T09:00:00Z"));
            assert_eq!(time_max.as_deref(), Some("2026-07-30T09:00:00Z"));
            assert!(json);
        }
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn drive_ls_with_flags() {
    let cli = parse(&[
        "drive",
        "ls",
        "--limit",
        "100",
        "--all",
        "--type",
        "files",
        "--folder",
        "folder123",
        "--name",
        "Meeting Notes",
        "--json",
    ])
    .unwrap();
    match cli.command {
        Command::Drive {
            command:
                DriveCommand::Ls {
                    limit,
                    all,
                    type_,
                    folder,
                    name,
                    show_all,
                    json,
                },
        } => {
            assert_eq!(limit, Some(100));
            assert!(all);
            assert_eq!(type_, DriveListType::Files);
            assert_eq!(folder.as_deref(), Some("folder123"));
            assert_eq!(name.as_deref(), Some("Meeting Notes"));
            assert!(!show_all);
            assert!(json);
        }
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn drive_ls_defaults_to_items() {
    let cli = parse(&["drive", "ls"]).unwrap();
    assert!(matches!(
        cli.command,
        Command::Drive {
            command: DriveCommand::Ls {
                limit: None,
                all: false,
                type_: DriveListType::Items,
                folder: None,
                name: None,
                show_all: false,
                json: false
            }
        }
    ));
}

#[test]
fn drive_info_parses_file_id_and_json() {
    let cli = parse(&["drive", "info", "folder-123", "--json"]).unwrap();
    assert!(matches!(
        cli.command,
        Command::Drive {
            command: DriveCommand::Info { file_id, json: true }
        } if file_id == "folder-123"
    ));
}

#[test]
fn drive_drives_parses_json_flag() {
    let cli = parse(&["drive", "drives", "--json"]).unwrap();
    assert!(matches!(
        cli.command,
        Command::Drive {
            command: DriveCommand::Drives { json: true }
        }
    ));
}

#[test]
fn drive_ls_help_describes_limit_cap_and_type() {
    let text = help(&["drive", "ls", "--help"]);

    assert!(text.contains("Without --all, defaults to 50"));
    assert!(text.contains("List all items across all pages"));
    assert!(text.contains("Caps at --limit when both are given"));
    assert!(text.contains("--type <TYPE>"));
    assert!(text.contains("[default: items]"));
    assert!(text.contains("Items use browse row fields"));
    assert!(!text.contains("Fetch all items across all pages"));
}

#[test]
fn drive_rejects_removed_listing_commands() {
    assert!(parse(&["drive", "list"]).is_err());
    assert!(parse(&["drive", "folder", "list"]).is_err());
}

#[test]
fn drive_download_file_id_only() {
    let cli = parse(&["drive", "download", "file123"]).unwrap();
    match cli.command {
        Command::Drive {
            command: DriveCommand::Download { file_id, output },
        } => {
            assert_eq!(file_id, "file123");
            assert!(output.is_none());
        }
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn drive_download_with_output() {
    let cli = parse(&["drive", "download", "file123", "--output", "/tmp/out.pdf"]).unwrap();
    match cli.command {
        Command::Drive {
            command: DriveCommand::Download { output, .. },
        } => assert_eq!(output.as_deref(), Some("/tmp/out.pdf")),
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn drive_download_requires_file_id() {
    assert!(parse(&["drive", "download"]).is_err());
}

#[test]
fn drive_upload_path_only() {
    let cli = parse(&["drive", "upload", "/tmp/file.pdf"]).unwrap();
    match cli.command {
        Command::Drive {
            command:
                DriveCommand::Upload {
                    path,
                    folder,
                    dry_run,
                    json,
                },
        } => {
            assert_eq!(path, "/tmp/file.pdf");
            assert!(folder.is_none());
            assert!(!dry_run);
            assert!(!json);
        }
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn drive_upload_folder_with_dry_run_and_json() {
    let cli = parse(&["drive", "upload", "/tmp/project", "--dry-run", "--json"]).unwrap();
    match cli.command {
        Command::Drive {
            command: DriveCommand::Upload { dry_run, json, .. },
        } => assert!(dry_run && json),
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn drive_upload_with_folder() {
    let cli = parse(&["drive", "upload", "/tmp/file.pdf", "--folder", "folder123"]).unwrap();
    match cli.command {
        Command::Drive {
            command: DriveCommand::Upload { folder, .. },
        } => assert_eq!(folder.as_deref(), Some("folder123")),
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn drive_convert_requires_a_file_id_and_document_or_spreadsheet_target() {
    let doc = parse(&[
        "drive",
        "convert",
        "office-document-123",
        "--to",
        "google-doc",
    ])
    .unwrap();
    match doc.command {
        Command::Drive {
            command:
                DriveCommand::Convert {
                    file_id,
                    to,
                    folder,
                },
        } => {
            assert_eq!(file_id, "office-document-123");
            assert_eq!(to, DriveOfficeConversionTarget::GoogleDoc);
            assert_eq!(folder, None);
        }
        _ => panic!("unexpected parse result"),
    }

    let sheet = parse(&[
        "drive",
        "convert",
        "office-spreadsheet-456",
        "--to",
        "google-sheet",
    ])
    .unwrap();
    assert!(matches!(
        sheet.command,
        Command::Drive {
            command: DriveCommand::Convert {
                to: DriveOfficeConversionTarget::GoogleSheet,
                ..
            }
        }
    ));

    assert!(parse(&["drive", "convert", "office-document-123"]).is_err());
    assert!(parse(&["drive", "convert", "--to", "google-doc"]).is_err());
    assert!(parse(&[
        "drive",
        "convert",
        "office-document-123",
        "--to",
        "google-slide"
    ])
    .is_err());
}

#[test]
fn drive_trash_requires_a_file_id() {
    let cli = parse(&["drive", "trash", "office-document-123"]).unwrap();

    match cli.command {
        Command::Drive {
            command: DriveCommand::Trash { file_id },
        } => assert_eq!(file_id, "office-document-123"),
        _ => panic!("unexpected parse result"),
    }

    assert!(parse(&["drive", "trash"]).is_err());
}

#[test]
fn drive_permanent_delete_is_not_available() {
    assert!(parse(&["drive", "delete", "office-document-123"]).is_err());
}

#[test]
fn drive_mkdir_requires_a_name_and_parent_folder() {
    let cli = parse(&[
        "drive",
        "mkdir",
        "Candidate CVs",
        "--folder",
        "parent-folder-123",
    ])
    .unwrap();

    match cli.command {
        Command::Drive {
            command: DriveCommand::Mkdir { name, folder },
        } => {
            assert_eq!(name, "Candidate CVs");
            assert_eq!(folder, "parent-folder-123");
        }
        _ => panic!("unexpected parse result"),
    }

    assert!(parse(&["drive", "mkdir", "Candidate CVs"]).is_err());
}

#[test]
fn drive_comments_accepts_file_id_and_open_filter() {
    let cli = parse(&["drive", "comments", "document-123", "--open"]).unwrap();

    match cli.command {
        Command::Drive {
            command: DriveCommand::Comments { file_id, open },
        } => {
            assert_eq!(file_id, "document-123");
            assert!(open);
        }
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn drive_comment_commands_reject_emoji_option() {
    assert!(parse(&[
        "drive",
        "comment-create",
        "document-123",
        "--text",
        "Please review.",
        "--emoji",
        "👀",
    ])
    .is_err());
}

#[test]
fn drive_comment_reply_requires_comment_id_and_text() {
    let cli = parse(&[
        "drive",
        "comment-reply",
        "document-123",
        "--comment-id",
        "comment-456",
        "--text",
        "Updated as requested.",
        "--mention",
        "reviewer@example.com",
    ])
    .unwrap();

    match cli.command {
        Command::Drive {
            command:
                DriveCommand::CommentReply {
                    file_id,
                    comment_id,
                    text,
                    mentions,
                },
        } => {
            assert_eq!(file_id, "document-123");
            assert_eq!(comment_id, "comment-456");
            assert_eq!(text, "Updated as requested.");
            assert_eq!(mentions, vec!["reviewer@example.com"]);
        }
        _ => panic!("unexpected parse result"),
    }

    assert!(parse(&[
        "drive",
        "comment-reply",
        "document-123",
        "--comment-id",
        "comment-456"
    ])
    .is_err());
}

#[test]
fn drive_comment_create_accepts_mentions() {
    let cli = parse(&[
        "drive",
        "comment-create",
        "document-123",
        "--text",
        "Please review this.",
        "--mention",
        "reviewer@example.com",
        "--mention",
        "owner@example.com",
    ])
    .unwrap();

    match cli.command {
        Command::Drive {
            command:
                DriveCommand::CommentCreate {
                    file_id,
                    text,
                    mentions,
                },
        } => {
            assert_eq!(file_id, "document-123");
            assert_eq!(text, "Please review this.");
            assert_eq!(mentions, vec!["reviewer@example.com", "owner@example.com"]);
        }
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn drive_comment_edit_requires_comment_id_and_accepts_content_options() {
    let cli = parse(&[
        "drive",
        "comment-edit",
        "document-123",
        "--comment-id",
        "comment-456",
        "--text",
        "Updated comment.",
        "--mention",
        "reviewer@example.com",
    ])
    .unwrap();

    match cli.command {
        Command::Drive {
            command:
                DriveCommand::CommentEdit {
                    file_id,
                    comment_id,
                    text,
                    mentions,
                },
        } => {
            assert_eq!(file_id, "document-123");
            assert_eq!(comment_id, "comment-456");
            assert_eq!(text, "Updated comment.");
            assert_eq!(mentions, vec!["reviewer@example.com"]);
        }
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn drive_comment_delete_requires_comment_id() {
    let cli = parse(&[
        "drive",
        "comment-delete",
        "document-123",
        "--comment-id",
        "comment-456",
    ])
    .unwrap();

    match cli.command {
        Command::Drive {
            command:
                DriveCommand::CommentDelete {
                    file_id,
                    comment_id,
                },
        } => {
            assert_eq!(file_id, "document-123");
            assert_eq!(comment_id, "comment-456");
        }
        _ => panic!("unexpected parse result"),
    }

    assert!(parse(&["drive", "comment-delete", "document-123"]).is_err());
}

#[test]
fn drive_comment_resolve_accepts_optional_reply_content() {
    let cli = parse(&[
        "drive",
        "comment-resolve",
        "document-123",
        "--comment-id",
        "comment-456",
        "--text",
        "Addressed.",
        "--mention",
        "reviewer@example.com",
    ])
    .unwrap();

    match cli.command {
        Command::Drive {
            command:
                DriveCommand::CommentResolve {
                    file_id,
                    comment_id,
                    text,
                    mentions,
                },
        } => {
            assert_eq!(file_id, "document-123");
            assert_eq!(comment_id, "comment-456");
            assert_eq!(text.as_deref(), Some("Addressed."));
            assert_eq!(mentions, vec!["reviewer@example.com"]);
        }
        _ => panic!("unexpected parse result"),
    }

    assert!(parse(&[
        "drive",
        "comment-resolve",
        "document-123",
        "--comment-id",
        "comment-456",
    ])
    .is_ok());
}

#[test]
fn drive_move_requires_file_id_and_destination_folder() {
    let cli = parse(&["drive", "move", "file-123", "--to", "folder-456"]).unwrap();
    assert!(matches!(
        cli.command,
        Command::Drive {
            command: DriveCommand::Move { file_id, to }
        } if file_id == "file-123" && to == "folder-456"
    ));
    assert!(parse(&["drive", "move", "file-123"]).is_err());
}

#[test]
fn docs_export_text_accepts_document_id() {
    let cli = parse(&["docs", "export-text", "document-123"]).unwrap();
    assert!(matches!(
        cli.command,
        Command::Docs {
            command: DocsCommand::ExportText { document_id }
        } if document_id == "document-123"
    ));
}

#[test]
fn docs_get_with_document_id() {
    let cli = parse(&["docs", "get", "document-123"]).unwrap();
    match cli.command {
        Command::Docs {
            command:
                DocsCommand::Get {
                    document_id,
                    fields,
                    include_tabs_content,
                },
        } => {
            assert_eq!(document_id, "document-123");
            assert!(fields.is_none());
            assert!(!include_tabs_content);
        }
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn docs_get_with_google_query_flags() {
    let cli = parse(&[
        "docs",
        "get",
        "document-123",
        "--fields",
        "documentId,title",
        "--include-tabs-content",
    ])
    .unwrap();
    match cli.command {
        Command::Docs {
            command:
                DocsCommand::Get {
                    document_id,
                    fields,
                    include_tabs_content,
                },
        } => {
            assert_eq!(document_id, "document-123");
            assert_eq!(fields.as_deref(), Some("documentId,title"));
            assert!(include_tabs_content);
        }
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn docs_map_with_document_id_and_json_flag() {
    let cli = parse(&["docs", "map", "document-123", "--json"]).unwrap();
    match cli.command {
        Command::Docs {
            command:
                DocsCommand::Map {
                    tab_id: None,
                    document_id,
                    type_,
                    index,
                    entry,
                    page,
                    line,
                    heading,
                    json,
                },
        } => {
            assert_eq!(document_id, "document-123");
            assert_eq!(type_, DocsMapType::All);
            assert_eq!(index, None);
            assert_eq!(entry, None);
            assert_eq!(page, None);
            assert_eq!(line, None);
            assert_eq!(heading, None);
            assert!(json);
        }
        _ => panic!("unexpected parse result"),
    }

    let cli = parse(&["docs", "map", "document-123", "--type", "images"]).unwrap();
    match cli.command {
        Command::Docs {
            command: DocsCommand::Map { type_, .. },
        } => assert_eq!(type_, DocsMapType::Images),
        _ => panic!("unexpected parse result"),
    }

    let cli = parse(&["docs", "map", "document-123", "--type", "breaks"]).unwrap();
    match cli.command {
        Command::Docs {
            command: DocsCommand::Map { type_, .. },
        } => assert_eq!(type_, DocsMapType::Breaks),
        _ => panic!("unexpected parse result"),
    }

    let cli = parse(&["docs", "map", "document-123", "--type", "tables"]).unwrap();
    match cli.command {
        Command::Docs {
            command: DocsCommand::Map { type_, .. },
        } => assert_eq!(type_, DocsMapType::Tables),
        _ => panic!("unexpected parse result"),
    }

    let cli = parse(&["docs", "map", "document-123", "--type", "lists"]).unwrap();
    match cli.command {
        Command::Docs {
            command: DocsCommand::Map { type_, .. },
        } => assert_eq!(type_, DocsMapType::Lists),
        _ => panic!("unexpected parse result"),
    }

    let cli = parse(&["docs", "map", "document-123", "--type", "segments"]).unwrap();
    match cli.command {
        Command::Docs {
            command: DocsCommand::Map { type_, .. },
        } => assert_eq!(type_, DocsMapType::Segments),
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn docs_compare_accepts_document_ids_urls_and_json() {
    let mut cli = parse(&[
        "docs",
        "compare",
        "https://docs.google.com/document/d/source-123/edit",
        "target-456",
        "--source-account",
        "alice@example.com",
        "--target-account",
        "bob@example.com",
        "--json",
        "--scope",
        "visual-system",
        "--fail-on-difference",
        "--max-differences",
        "7",
        "--summary-only",
        "--difference-pattern",
        "/entries/*/paragraphStyle/alignment",
        "--required-executable-sha256",
        "abc123",
        "--required-source-revision-id",
        "source-revision",
        "--required-target-revision-id",
        "target-revision",
    ])
    .unwrap();
    let Command::Docs { command } = &mut cli.command else {
        panic!("unexpected parse result");
    };
    command.normalize_document_id();
    match command {
        DocsCommand::Compare {
            source_document_id,
            target_document_id,
            source_account,
            target_account,
            json,
            scope,
            fail_on_difference,
            max_differences,
            summary_only,
            difference_pattern,
            required_executable_sha256,
            required_source_revision_id,
            required_target_revision_id,
        } => {
            assert_eq!(source_document_id, "source-123");
            assert_eq!(target_document_id, "target-456");
            assert_eq!(source_account.as_deref(), Some("alice@example.com"));
            assert_eq!(target_account.as_deref(), Some("bob@example.com"));
            assert!(*json);
            assert_eq!(*scope, DocsCompareScope::VisualSystem);
            assert!(*fail_on_difference);
            assert_eq!(*max_differences, 7);
            assert!(*summary_only);
            assert_eq!(
                difference_pattern.as_deref(),
                Some("/entries/*/paragraphStyle/alignment")
            );
            assert_eq!(required_executable_sha256.as_deref(), Some("abc123"));
            assert_eq!(
                required_source_revision_id.as_deref(),
                Some("source-revision")
            );
            assert_eq!(
                required_target_revision_id.as_deref(),
                Some("target-revision")
            );
        }
        _ => panic!("unexpected parse result"),
    }

    let cli = parse(&[
        "docs",
        "compare",
        "source-123",
        "target-456",
        "--max-differences",
        "0",
    ])
    .unwrap();
    let Command::Docs {
        command: DocsCommand::Compare {
            max_differences, ..
        },
    } = cli.command
    else {
        panic!("unexpected parse result");
    };
    assert_eq!(max_differences, 0);

    let cli = parse(&["docs", "compare", "source-123", "target-456"]).unwrap();
    let Command::Docs {
        command: DocsCommand::Compare { scope, .. },
    } = cli.command
    else {
        panic!("unexpected parse result");
    };
    assert_eq!(scope, DocsCompareScope::All);

    let cli = parse(&[
        "docs",
        "compare",
        "source-123",
        "target-456",
        "--scope",
        "formatting",
    ])
    .unwrap();
    let Command::Docs {
        command: DocsCommand::Compare { scope, .. },
    } = cli.command
    else {
        panic!("unexpected parse result");
    };
    assert_eq!(scope, DocsCompareScope::Formatting);
}

#[test]
fn docs_map_rejects_removed_list_object_verbs() {
    assert!(parse(&["docs", "list-images", "document-123", "--json"]).is_err());
    assert!(parse(&["docs", "list-tables", "document-123", "--json"]).is_err());
}

#[test]
fn docs_search_text_with_document_id_text_and_json_flag() {
    let cli = parse(&["docs", "text", "search", "document-123", "Plan", "--json"]).unwrap();
    match cli.command {
        Command::Docs {
            command:
                DocsCommand::Text {
                    command:
                        DocsTextCommand::Search {
                            tab_id: None,
                            document_id,
                            text,
                            json,
                        },
                },
        } => {
            assert_eq!(document_id, "document-123");
            assert_eq!(text, "Plan");
            assert!(json);
        }
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn docs_map_accepts_content_location_selectors() {
    let by_index = parse(&["docs", "map", "document-123", "--index", "44"]).unwrap();
    match by_index.command {
        Command::Docs {
            command:
                DocsCommand::Map {
                    tab_id: None,
                    document_id,
                    type_,
                    index,
                    entry,
                    page,
                    line,
                    heading,
                    json,
                },
        } => {
            assert_eq!(document_id, "document-123");
            assert_eq!(type_, DocsMapType::All);
            assert_eq!(index, Some(44));
            assert_eq!(entry, None);
            assert_eq!(page, None);
            assert_eq!(line, None);
            assert_eq!(heading, None);
            assert!(!json);
        }
        _ => panic!("unexpected parse result"),
    }

    let by_entry = parse(&["docs", "map", "document-123", "--entry", "44"]).unwrap();
    match by_entry.command {
        Command::Docs {
            command: DocsCommand::Map { index, entry, .. },
        } => {
            assert_eq!(index, None);
            assert_eq!(entry, Some(44));
        }
        _ => panic!("unexpected parse result"),
    }

    assert!(parse(&["docs", "map", "document-123", "--page", "2", "--line", "1",]).is_ok());
    assert!(parse(&[
        "docs",
        "map",
        "document-123",
        "--heading",
        "Appendix",
        "--json",
    ])
    .is_ok());
    assert!(parse(&["docs", "get-content", "document-123", "--entry", "44"]).is_err());
}

#[test]
fn docs_insert_text_parses_location_and_write_options() {
    let cli = parse(&[
        "docs",
        "text",
        "insert",
        "document-123",
        "Hello",
        "--at",
        "page:2,line:1",
        "--suggest",
        "--dry-run",
        "--json",
        "--required-revision-id",
        "rev-123",
    ])
    .unwrap();

    let Command::Docs { command } = cli.command else {
        panic!("unexpected parse result");
    };
    let DocsCommand::Text {
        command:
            DocsTextCommand::Insert {
                tab_id: None,
                document_id,
                text,
                markdown: None,
                at,
                suggest,
                dry_run,
                json,
                required_revision_id,
            },
    } = command
    else {
        panic!("unexpected parse result");
    };

    assert_eq!(document_id, "document-123");
    assert_eq!(text.as_deref(), Some("Hello"));
    assert_eq!(at, "page:2,line:1");
    assert!(suggest);
    assert!(dry_run);
    assert!(json);
    assert_eq!(required_revision_id.as_deref(), Some("rev-123"));
}

#[test]
fn docs_insert_commands_accept_at_selector() {
    let Command::Docs {
        command:
            DocsCommand::Text {
                command: DocsTextCommand::Insert { at, .. },
            },
    } = parse(&[
        "docs",
        "text",
        "insert",
        "document-123",
        "Hello",
        "--at",
        "after-text:quarterly plan",
    ])
    .unwrap()
    .command
    else {
        panic!("unexpected parse result");
    };
    assert_eq!(at, "after-text:quarterly plan");

    let Command::Docs {
        command:
            DocsCommand::Table {
                command: DocsTableCommand::Insert { at, .. },
            },
    } = parse(&[
        "docs",
        "table",
        "insert",
        "document-123",
        "--rows",
        "2",
        "--columns",
        "2",
        "--at",
        "page:1,line:3",
    ])
    .unwrap()
    .command
    else {
        panic!("unexpected parse result");
    };
    assert_eq!(at, "page:1,line:3");
}

#[test]
fn docs_insert_text_rejects_legacy_heading_selector() {
    assert!(parse(&[
        "docs",
        "text",
        "insert",
        "document-123",
        "Hello",
        "--heading",
        "Summary",
    ])
    .is_err());
}

#[test]
fn docs_insert_commands_reject_legacy_selector_flags() {
    assert!(parse(&[
        "docs",
        "text",
        "insert",
        "document-123",
        "Hello",
        "--page",
        "2",
        "--line",
        "1",
    ])
    .is_err());
    assert!(parse(&[
        "docs",
        "footnote",
        "insert",
        "document-123",
        "--after-text",
        "quarterly plan",
    ])
    .is_err());
}

#[test]
fn docs_replace_text_parses_match_and_write_options() {
    let cli = parse(&[
        "docs",
        "text",
        "replace",
        "document-123",
        "--find",
        "old",
        "--replace",
        "new",
        "--match",
        "2",
        "--dry-run",
        "--json",
        "--required-revision-id",
        "rev-123",
    ])
    .unwrap();

    let Command::Docs { command } = cli.command else {
        panic!("unexpected parse result");
    };
    let DocsCommand::Text {
        command:
            DocsTextCommand::Replace {
                tab_id: None,
                document_id,
                old_text,
                new_text,
                match_number,
                all,
                markdown: None,
                suggest,
                dry_run,
                json,
                required_revision_id,
                ..
            },
    } = command
    else {
        panic!("unexpected parse result");
    };

    assert_eq!(document_id, "document-123");
    assert_eq!(old_text.as_deref(), Some("old"));
    assert_eq!(new_text.as_deref(), Some("new"));
    assert_eq!(match_number, Some(2));
    assert!(!all);
    assert!(!suggest);
    assert!(dry_run);
    assert!(json);
    assert_eq!(required_revision_id.as_deref(), Some("rev-123"));
}

#[test]
fn docs_replace_text_rejects_order_sensitive_text_positionals() {
    assert!(parse(&["docs", "text", "replace", "document-123", "old", "new"]).is_err());
}

#[test]
fn docs_flat_text_commands_are_removed() {
    assert!(parse(&["docs", "search-text", "document-123", "Plan"]).is_err());
    assert!(parse(&["docs", "insert-text", "document-123", "Hello"]).is_err());
    assert!(parse(&[
        "docs",
        "replace-text",
        "document-123",
        "--find",
        "old",
        "--replace",
        "new",
    ])
    .is_err());
}

#[test]
fn docs_flat_table_commands_are_removed() {
    assert!(parse(&[
        "docs",
        "insert-table",
        "document-123",
        "--rows",
        "2",
        "--columns",
        "2",
        "--at",
        "index:1",
    ])
    .is_err());
    assert!(parse(&[
        "docs",
        "edit-table",
        "document-123",
        "--table-id",
        "table-3",
        "--data",
        "table.csv",
    ])
    .is_err());
}

#[test]
fn docs_flat_image_commands_are_removed() {
    assert!(parse(&[
        "docs",
        "insert-image",
        "document-123",
        "https://example.test/image.png",
        "--at",
        "index:1",
    ])
    .is_err());
}

#[test]
fn docs_copy_parses_and_normalizes_source_url() {
    let Command::Docs { mut command } = parse(&[
        "docs",
        "copy",
        "https://docs.google.com/document/d/source-document-123/edit?tab=t.0",
        "Customer proposal copy",
        "--required-executable-sha256",
        "abc123",
        "--required-source-revision-id",
        "rev-approved",
        "--verify-fidelity",
        "--json",
    ])
    .unwrap()
    .command
    else {
        panic!("unexpected parse result");
    };

    command.normalize_document_id();
    let DocsCommand::Copy {
        source_document_id,
        title,
        folder,
        required_executable_sha256,
        required_source_revision_id,
        verify_fidelity,
        json,
    } = command
    else {
        panic!("unexpected Docs command");
    };
    assert_eq!(source_document_id, "source-document-123");
    assert_eq!(title, "Customer proposal copy");
    assert_eq!(folder, None);
    assert_eq!(required_executable_sha256.as_deref(), Some("abc123"));
    assert_eq!(required_source_revision_id.as_deref(), Some("rev-approved"));
    assert!(verify_fidelity);
    assert!(json);
}

#[test]
fn docs_export_pdf_parses_and_normalizes_document_url() {
    let Command::Docs { mut command } = parse(&[
        "docs",
        "export-pdf",
        "https://docs.google.com/document/d/document-123/edit?tab=t.0",
        "--output",
        "./document.pdf",
    ])
    .unwrap()
    .command
    else {
        panic!("unexpected parse result");
    };

    command.normalize_document_id();
    let DocsCommand::ExportPdf {
        document_id,
        output,
    } = command
    else {
        panic!("unexpected Docs command");
    };
    assert_eq!(document_id, "document-123");
    assert_eq!(output, "./document.pdf");
}

#[test]
fn docs_comment_create_parses_quote_anchor_and_normalizes_document_url() {
    let Command::Docs { mut command } = parse(&[
        "docs",
        "comment-create",
        "https://docs.google.com/document/d/document-123/edit?tab=t.0",
        "--text",
        "Rewrote this paragraph.",
        "--quote",
        "Project Plan",
        "--match",
        "2",
        "--mention",
        "reviewer@example.com",
        "--dry-run",
    ])
    .unwrap()
    .command
    else {
        panic!("unexpected parse result");
    };

    command.normalize_document_id();
    let DocsCommand::CommentCreate {
        document_id,
        text,
        deleted,
        mentions,
        quote,
        match_number,
        from_index,
        to_index,
        dry_run,
        ..
    } = command
    else {
        panic!("unexpected Docs command");
    };
    assert_eq!(document_id, "document-123");
    assert_eq!(text.as_deref(), Some("Rewrote this paragraph."));
    assert_eq!(deleted, None);
    assert_eq!(mentions, vec!["reviewer@example.com"]);
    assert_eq!(quote.as_deref(), Some("Project Plan"));
    assert_eq!(match_number, Some(2));
    assert_eq!((from_index, to_index), (None, None));
    assert!(dry_run);
}

#[test]
fn docs_comment_create_accepts_deleted_without_text() {
    let Command::Docs {
        command:
            DocsCommand::CommentCreate {
                text,
                deleted,
                from_index,
                to_index,
                ..
            },
    } = parse(&[
        "docs",
        "comment-create",
        "document-123",
        "--deleted",
        "Old sentence.",
        "--from-index",
        "14",
        "--to-index",
        "20",
    ])
    .unwrap()
    .command
    else {
        panic!("unexpected parse result");
    };
    assert_eq!(text, None);
    assert_eq!(deleted.as_deref(), Some("Old sentence."));
    assert_eq!((from_index, to_index), (Some(14), Some(20)));
}

#[test]
fn docs_comment_create_requires_text_or_deleted() {
    let err = help(&["docs", "comment-create", "document-123", "--quote", "Plan"]);
    assert!(err.contains("--text"), "{err}");
}

#[test]
fn docs_comment_management_commands_parse() {
    let Command::Docs {
        command: DocsCommand::Comments { document_id, open },
    } = parse(&["docs", "comments", "document-123", "--open"])
        .unwrap()
        .command
    else {
        panic!("unexpected parse result");
    };
    assert_eq!(document_id, "document-123");
    assert!(open);

    let Command::Docs {
        command: DocsCommand::CommentResolve {
            comment_id, text, ..
        },
    } = parse(&[
        "docs",
        "comment-resolve",
        "document-123",
        "--comment-id",
        "comment-1",
        "--text",
        "Done.",
    ])
    .unwrap()
    .command
    else {
        panic!("unexpected parse result");
    };
    assert_eq!(comment_id, "comment-1");
    assert_eq!(text.as_deref(), Some("Done."));

    for args in [
        [
            "docs",
            "comment-reply",
            "document-123",
            "--comment-id",
            "comment-1",
            "--text",
            "Ok",
        ]
        .as_slice(),
        [
            "docs",
            "comment-edit",
            "document-123",
            "--comment-id",
            "comment-1",
            "--text",
            "Ok",
        ]
        .as_slice(),
        [
            "docs",
            "comment-delete",
            "document-123",
            "--comment-id",
            "comment-1",
        ]
        .as_slice(),
    ] {
        assert!(parse(args).is_ok(), "{args:?}");
    }
}

#[test]
fn docs_flat_footnote_commands_are_removed() {
    assert!(parse(&["docs", "insert-footnote", "document-123", "--at", "index:1",]).is_err());
}

#[test]
fn docs_flat_break_commands_are_removed() {
    assert!(parse(&[
        "docs",
        "insert-page-break",
        "document-123",
        "--at",
        "index:1"
    ])
    .is_err());
    assert!(parse(&[
        "docs",
        "insert-section-break",
        "document-123",
        "--section-type",
        "next-page",
        "--at",
        "index:1",
    ])
    .is_err());
}

#[test]
fn docs_flat_header_command_is_removed() {
    assert!(parse(&["docs", "create-header", "document-123"]).is_err());
}

#[test]
fn docs_flat_footer_command_is_removed() {
    assert!(parse(&["docs", "create-footer", "document-123"]).is_err());
}

#[test]
fn docs_new_high_level_editing_commands_parse() {
    let Command::Docs {
        command:
            DocsCommand::Image {
                command:
                    DocsImageCommand::Insert {
                        image_uri,
                        at,
                        width,
                        height,
                        dry_run,
                        json,
                        ..
                    },
            },
    } = parse(&[
        "docs",
        "image",
        "insert",
        "document-123",
        "https://example.test/image.png",
        "--at",
        "page:2,line:1",
        "--width",
        "468",
        "--height",
        "240",
        "--dry-run",
        "--json",
    ])
    .unwrap()
    .command
    else {
        panic!("unexpected parse result");
    };
    assert_eq!(image_uri.as_deref(), Some("https://example.test/image.png"));
    assert_eq!(at.as_deref(), Some("page:2,line:1"));
    assert_eq!(width, Some(468.0));
    assert_eq!(height, Some(240.0));
    assert!(dry_run);
    assert!(json);

    let Command::Docs {
        command:
            DocsCommand::Table {
                command:
                    DocsTableCommand::HeaderRows {
                        table_id,
                        rows,
                        dry_run,
                        json,
                        required_revision_id,
                        ..
                    },
            },
    } = parse(&[
        "docs",
        "table",
        "header-rows",
        "document-123",
        "--table-id",
        "table-1",
        "--rows",
        "1",
        "--dry-run",
        "--json",
        "--required-revision-id",
        "rev-1",
    ])
    .unwrap()
    .command
    else {
        panic!("unexpected parse result");
    };
    assert_eq!(table_id, "table-1");
    assert_eq!(rows, 1);
    assert!(dry_run);
    assert!(json);
    assert_eq!(required_revision_id.as_deref(), Some("rev-1"));

    let Command::Docs {
        command:
            DocsCommand::Image {
                command: DocsImageCommand::Insert { at, segment_id, .. },
            },
    } = parse(&[
        "docs",
        "image",
        "insert",
        "document-123",
        "https://example.test/logo.png",
        "--segment-id",
        "header-123",
    ])
    .unwrap()
    .command
    else {
        panic!("unexpected parse result");
    };
    assert_eq!(at, None);
    assert_eq!(segment_id.as_deref(), Some("header-123"));
    assert!(parse(&[
        "docs",
        "image",
        "insert",
        "document-123",
        "https://example.test/logo.png",
    ])
    .is_err());
    assert!(parse(&[
        "docs",
        "image",
        "insert",
        "document-123",
        "https://example.test/logo.png",
        "--at",
        "index:1",
        "--segment-id",
        "header-123",
    ])
    .is_err());

    let Command::Docs {
        command:
            DocsCommand::Table {
                command:
                    DocsTableCommand::Columns {
                        table_id,
                        widths,
                        dry_run,
                        json,
                        ..
                    },
            },
    } = parse(&[
        "docs",
        "table",
        "columns",
        "document-123",
        "--table-id",
        "table-1",
        "--widths",
        "104.25,363.75",
        "--dry-run",
        "--json",
    ])
    .unwrap()
    .command
    else {
        panic!("unexpected parse result");
    };
    assert_eq!(table_id, "table-1");
    assert_eq!(widths, vec![104.25, 363.75]);
    assert!(dry_run);
    assert!(json);
    assert!(parse(&[
        "docs",
        "table",
        "columns",
        "document-123",
        "--table-id",
        "table-1",
    ])
    .is_err());

    let Command::Docs {
        command:
            DocsCommand::Footnote {
                command:
                    DocsFootnoteCommand::Insert {
                        at, dry_run, json, ..
                    },
            },
    } = parse(&[
        "docs",
        "footnote",
        "insert",
        "document-123",
        "--at",
        "after-text:quarterly plan",
        "--dry-run",
        "--json",
    ])
    .unwrap()
    .command
    else {
        panic!("unexpected parse result");
    };
    assert_eq!(at, "after-text:quarterly plan");
    assert!(dry_run);
    assert!(json);

    let Command::Docs {
        command:
            DocsCommand::Break {
                command:
                    DocsBreakCommand::Page {
                        at, dry_run, json, ..
                    },
            },
    } = parse(&[
        "docs",
        "break",
        "page",
        "document-123",
        "--at",
        "heading:Summary",
        "--dry-run",
        "--json",
    ])
    .unwrap()
    .command
    else {
        panic!("unexpected parse result");
    };
    assert_eq!(at, "heading:Summary");
    assert!(dry_run);
    assert!(json);

    let Command::Docs {
        command:
            DocsCommand::Break {
                command:
                    DocsBreakCommand::Section {
                        section_type, at, ..
                    },
            },
    } = parse(&[
        "docs",
        "break",
        "section",
        "document-123",
        "--section-type",
        "continuous",
        "--at",
        "heading:Appendix",
    ])
    .unwrap()
    .command
    else {
        panic!("unexpected parse result");
    };
    assert_eq!(section_type, crate::cli::DocsSectionBreakType::Continuous);
    assert_eq!(at, "heading:Appendix");

    let Command::Docs {
        command:
            DocsCommand::Header {
                command:
                    DocsHeaderCommand::Create {
                        document_id,
                        text,
                        section_break_index,
                        dry_run,
                        json,
                        ..
                    },
            },
    } = parse(&[
        "docs",
        "header",
        "create",
        "document-123",
        "--text",
        "Confidential",
        "--section-break-index",
        "16",
        "--dry-run",
        "--json",
    ])
    .unwrap()
    .command
    else {
        panic!("unexpected parse result");
    };
    assert_eq!(document_id, "document-123");
    assert_eq!(text.as_deref(), Some("Confidential"));
    assert_eq!(section_break_index, Some(16));
    assert!(dry_run);
    assert!(json);

    let Command::Docs {
        command:
            DocsCommand::Footer {
                command:
                    DocsFooterCommand::Create {
                        document_id,
                        text,
                        section_break_index,
                        dry_run,
                        json,
                        ..
                    },
            },
    } = parse(&[
        "docs",
        "footer",
        "create",
        "document-123",
        "--text",
        "Page footer",
        "--section-break-index",
        "16",
        "--dry-run",
        "--json",
    ])
    .unwrap()
    .command
    else {
        panic!("unexpected parse result");
    };
    assert_eq!(document_id, "document-123");
    assert_eq!(text.as_deref(), Some("Page footer"));
    assert_eq!(section_break_index, Some(16));
    assert!(dry_run);
    assert!(json);

    let Command::Docs {
        command:
            DocsCommand::ListFormat {
                command:
                    DocsListCommand::Apply {
                        list_type, entry, ..
                    },
            },
    } = parse(&[
        "docs",
        "list-format",
        "apply",
        "document-123",
        "--entry",
        "2",
        "--type",
        "checkbox",
    ])
    .unwrap()
    .command
    else {
        panic!("unexpected parse result");
    };
    assert_eq!(entry, Some(2));
    assert_eq!(list_type, Some(crate::cli::DocsListType::Checkbox));

    for (value, expected) in [
        ("bullet", DocsListType::Bullet),
        ("numbered", DocsListType::Numbered),
        ("dash", DocsListType::Dash),
        ("checkbox", DocsListType::Checkbox),
    ] {
        let Command::Docs {
            command:
                DocsCommand::ListFormat {
                    command:
                        DocsListCommand::Apply {
                            list_type,
                            from_index,
                            to_index,
                            ..
                        },
                },
        } = parse(&[
            "docs",
            "list-format",
            "apply",
            "document-123",
            "--from-index",
            "4",
            "--to-index",
            "12",
            "--type",
            value,
        ])
        .unwrap()
        .command
        else {
            panic!("unexpected parse result");
        };
        assert_eq!(from_index, Some(4));
        assert_eq!(to_index, Some(12));
        assert_eq!(list_type, Some(expected));
    }

    let Command::Docs {
        command:
            DocsCommand::ListFormat {
                command:
                    DocsListCommand::Apply {
                        preset,
                        list_type,
                        page,
                        line,
                        ..
                    },
            },
    } = parse(&[
        "docs",
        "list-format",
        "apply",
        "document-123",
        "--page",
        "3",
        "--line",
        "4",
        "--preset",
        "BULLET_STAR_CIRCLE_SQUARE",
    ])
    .unwrap()
    .command
    else {
        panic!("unexpected parse result");
    };
    assert_eq!(page, Some(3));
    assert_eq!(line, Some(4));
    assert_eq!(list_type, None);
    assert_eq!(preset.as_deref(), Some("BULLET_STAR_CIRCLE_SQUARE"));

    let Command::Docs {
        command:
            DocsCommand::ListFormat {
                command:
                    DocsListCommand::Apply {
                        text,
                        match_number,
                        list_type,
                        ..
                    },
            },
    } = parse(&[
        "docs",
        "list-format",
        "apply",
        "document-123",
        "--text",
        "Plan",
        "--match",
        "2",
        "--type",
        "numbered",
    ])
    .unwrap()
    .command
    else {
        panic!("unexpected parse result");
    };
    assert_eq!(text.as_deref(), Some("Plan"));
    assert_eq!(match_number, Some(2));
    assert_eq!(list_type, Some(DocsListType::Numbered));

    let Command::Docs {
        command:
            DocsCommand::Style {
                command:
                    DocsStyleCommand::Apply {
                        style_json,
                        from_index,
                        to_index,
                        segment_id,
                        link_heading_id,
                        ..
                    },
            },
    } = parse(&[
        "docs",
        "style",
        "apply",
        "document-123",
        "--from-index",
        "1",
        "--to-index",
        "9",
        "--segment-id",
        "header-123",
        "--style-json",
        r#"{"textStyle":{"underline":true}}"#,
        "--link-heading-id",
        "h.target-heading",
    ])
    .unwrap()
    .command
    else {
        panic!("unexpected parse result");
    };
    assert_eq!(from_index, Some(1));
    assert_eq!(to_index, Some(9));
    assert_eq!(
        segment_id.as_deref().map(String::as_str),
        Some("header-123")
    );
    assert_eq!(
        style_json.as_deref().map(String::as_str),
        Some(r#"{"textStyle":{"underline":true}}"#)
    );
    assert_eq!(
        link_heading_id.as_deref().map(String::as_str),
        Some("h.target-heading")
    );

    let Command::Docs {
        command:
            DocsCommand::Table {
                command:
                    DocsTableCommand::Insert {
                        data,
                        at,
                        dry_run,
                        json,
                        ..
                    },
            },
    } = parse(&[
        "docs",
        "table",
        "insert",
        "document-123",
        "--data",
        "table.csv",
        "--at",
        "page:2,line:1",
        "--dry-run",
        "--json",
    ])
    .unwrap()
    .command
    else {
        panic!("unexpected parse result");
    };
    assert_eq!(data.as_deref(), Some("table.csv"));
    assert_eq!(at, "page:2,line:1");
    assert!(dry_run);
    assert!(json);

    let Command::Docs {
        command:
            DocsCommand::Table {
                command:
                    DocsTableCommand::Edit {
                        table_id,
                        data,
                        dry_run,
                        json,
                        ..
                    },
            },
    } = parse(&[
        "docs",
        "table",
        "edit",
        "document-123",
        "--table-id",
        "table-3",
        "--data",
        "table.csv",
        "--dry-run",
        "--json",
    ])
    .unwrap()
    .command
    else {
        panic!("unexpected parse result");
    };
    assert_eq!(table_id, "table-3");
    assert_eq!(data, "table.csv");
    assert!(dry_run);
    assert!(json);

    let Command::Docs {
        command:
            DocsCommand::Table {
                command:
                    DocsTableCommand::Insert {
                        rows,
                        columns,
                        no_auto_style,
                        ..
                    },
            },
    } = parse(&[
        "docs",
        "table",
        "insert",
        "document-123",
        "--rows",
        "2",
        "--columns",
        "3",
        "--at",
        "index:44",
        "--no-auto-style",
    ])
    .unwrap()
    .command
    else {
        panic!("unexpected parse result");
    };
    assert_eq!(rows, Some(2));
    assert_eq!(columns, Some(3));
    assert!(no_auto_style);

    let Command::Docs {
        command:
            DocsCommand::Table {
                command:
                    DocsTableCommand::Style {
                        table_id,
                        row,
                        column,
                        background_color,
                        content_alignment,
                        border_color,
                        border_width,
                        dry_run,
                        json,
                        ..
                    },
            },
    } = parse(&[
        "docs",
        "table",
        "style",
        "document-123",
        "--table-id",
        "table-1",
        "--row",
        "1",
        "--column",
        "2",
        "--background-color",
        "#D9EAF7",
        "--content-alignment",
        "middle",
        "--border-color",
        "#FFFFFF",
        "--border-width",
        "1",
        "--dry-run",
        "--json",
    ])
    .unwrap()
    .command
    else {
        panic!("unexpected parse result");
    };
    assert_eq!(table_id, "table-1");
    assert_eq!(row, 1);
    assert_eq!(column, Some(2));
    assert_eq!(background_color.as_deref(), Some("#D9EAF7"));
    assert_eq!(border_color.as_deref(), Some("#FFFFFF"));
    assert_eq!(border_width, Some(1.0));
    assert_eq!(
        content_alignment,
        Some(crate::cli::DocsTableCellAlignment::Middle)
    );
    assert!(dry_run);
    assert!(json);

    let Command::Docs {
        command:
            DocsCommand::Style {
                command:
                    DocsStyleCommand::Apply {
                        heading,
                        no_cached_style,
                        ..
                    },
            },
    } = parse(&[
        "docs",
        "style",
        "apply",
        "document-123",
        "--entry",
        "2",
        "--paragraph-style",
        "HEADING_2",
        "--no-cached-style",
    ])
    .unwrap()
    .command
    else {
        panic!("unexpected parse result");
    };
    assert_eq!(heading.as_deref(), Some("HEADING_2"));
    assert!(no_cached_style);

    let Command::Docs {
        command:
            DocsCommand::ListFormat {
                command:
                    DocsListCommand::Apply {
                        entry,
                        no_cached_style,
                        ..
                    },
            },
    } = parse(&[
        "docs",
        "list-format",
        "apply",
        "document-123",
        "--entry",
        "2",
        "--no-cached-style",
        "--preset",
        "BULLET_DISC_CIRCLE_SQUARE",
    ])
    .unwrap()
    .command
    else {
        panic!("unexpected parse result");
    };
    assert_eq!(entry, Some(2));
    assert!(no_cached_style);
}

#[test]
fn docs_image_dimensions_must_be_provided_together() {
    let error = parse(&[
        "docs",
        "image",
        "insert",
        "document-123",
        "https://example.test/image.png",
        "--at",
        "index:1",
        "--width",
        "468",
    ])
    .unwrap_err();

    assert!(error.to_string().contains("--height"));
}

#[test]
fn docs_table_border_color_and_width_must_be_provided_together() {
    let missing_width = parse(&[
        "docs",
        "table",
        "style",
        "document-123",
        "--table-id",
        "table-1",
        "--row",
        "1",
        "--border-color",
        "#FFFFFF",
    ])
    .unwrap_err();
    assert!(missing_width.to_string().contains("--border-width"));

    let missing_color = parse(&[
        "docs",
        "table",
        "style",
        "document-123",
        "--table-id",
        "table-1",
        "--row",
        "1",
        "--border-width",
        "1",
    ])
    .unwrap_err();
    assert!(missing_color.to_string().contains("--border-color"));
}

#[test]
fn docs_apply_styles_uses_paragraph_style_flag() {
    let Command::Docs {
        command:
            DocsCommand::Style {
                command: DocsStyleCommand::Apply { heading, entry, .. },
            },
    } = parse(&[
        "docs",
        "style",
        "apply",
        "document-123",
        "--entry",
        "2",
        "--paragraph-style",
        "HEADING_1",
    ])
    .unwrap()
    .command
    else {
        panic!("unexpected parse result");
    };

    assert_eq!(entry, Some(2));
    assert_eq!(heading.as_deref(), Some("HEADING_1"));
    assert!(parse(&[
        "docs",
        "style",
        "apply",
        "document-123",
        "--entry",
        "2",
        "--heading",
        "HEADING_1",
    ])
    .is_err());
}

#[test]
fn docs_apply_styles_accepts_font_family() {
    let Command::Docs {
        command:
            DocsCommand::Style {
                command:
                    DocsStyleCommand::Apply {
                        font_family, text, ..
                    },
            },
    } = parse(&[
        "docs",
        "style",
        "apply",
        "document-123",
        "--text",
        "Customer report",
        "--font-family",
        "Bai Jamjuree",
    ])
    .unwrap()
    .command
    else {
        panic!("unexpected parse result");
    };

    assert_eq!(text.as_deref(), Some("Customer report"));
    assert_eq!(font_family.as_deref(), Some("Bai Jamjuree"));
}

#[test]
fn docs_named_style_accepts_native_style_payload_and_safety_options() {
    let Command::Docs {
        command:
            DocsCommand::Style {
                command:
                    DocsStyleCommand::Named {
                        document_id,
                        named_style,
                        style_json,
                        tab_id,
                        dry_run,
                        json,
                        required_revision_id,
                    },
            },
    } = parse(&[
        "docs",
        "style",
        "named",
        "https://docs.google.com/document/d/document-123/edit",
        "HEADING_1",
        "--style-json",
        r#"{"textStyle":{"bold":true}}"#,
        "--tab-id",
        "t.0",
        "--dry-run",
        "--json",
        "--required-revision-id",
        "rev-123",
    ])
    .unwrap()
    .command
    else {
        panic!("unexpected parse result");
    };

    assert_eq!(
        document_id,
        "https://docs.google.com/document/d/document-123/edit"
    );
    assert_eq!(named_style, "HEADING_1");
    assert_eq!(*style_json, r#"{"textStyle":{"bold":true}}"#);
    assert_eq!(tab_id.as_deref(), Some("t.0"));
    assert!(dry_run);
    assert!(json);
    assert_eq!(required_revision_id.as_deref(), Some("rev-123"));
}

#[test]
fn docs_copy_named_styles_accepts_source_target_tabs_and_safety_options() {
    let Command::Docs {
        command:
            DocsCommand::Style {
                command:
                    DocsStyleCommand::CopyNamed {
                        source_document_id,
                        target_document_id,
                        source_tab_id,
                        target_tab_id,
                        dry_run,
                        json,
                        required_revision_id,
                    },
            },
    } = parse(&[
        "docs",
        "style",
        "copy-named",
        "source-document",
        "target-document",
        "--source-tab-id",
        "source-tab",
        "--target-tab-id",
        "target-tab",
        "--dry-run",
        "--json",
        "--required-revision-id",
        "target-revision",
    ])
    .unwrap()
    .command
    else {
        panic!("unexpected parse result");
    };

    assert_eq!(source_document_id, "source-document");
    assert_eq!(target_document_id, "target-document");
    assert_eq!(source_tab_id.as_deref(), Some("source-tab"));
    assert_eq!(target_tab_id.as_deref(), Some("target-tab"));
    assert!(dry_run);
    assert!(json);
    assert_eq!(required_revision_id.as_deref(), Some("target-revision"));
}

#[test]
fn docs_apply_styles_accepts_underline() {
    let Command::Docs {
        command:
            DocsCommand::Style {
                command:
                    DocsStyleCommand::Apply {
                        underline, text, ..
                    },
            },
    } = parse(&[
        "docs",
        "style",
        "apply",
        "document-123",
        "--text",
        "Expected result:",
        "--underline",
    ])
    .unwrap()
    .command
    else {
        panic!("unexpected parse result");
    };

    assert_eq!(text.as_deref(), Some("Expected result:"));
    assert!(underline);
}

#[test]
fn docs_apply_styles_accepts_paragraph_alignment() {
    let Command::Docs {
        command:
            DocsCommand::Style {
                command:
                    DocsStyleCommand::Apply {
                        alignment, text, ..
                    },
            },
    } = parse(&[
        "docs",
        "style",
        "apply",
        "document-123",
        "--text",
        "Executive summary",
        "--alignment",
        "justified",
    ])
    .unwrap()
    .command
    else {
        panic!("unexpected parse result");
    };

    assert_eq!(text.as_deref(), Some("Executive summary"));
    assert_eq!(alignment, Some(DocsParagraphAlignment::Justified));
}

#[test]
fn docs_apply_styles_accepts_paragraph_layout() {
    let Command::Docs {
        command:
            DocsCommand::Style {
                command:
                    DocsStyleCommand::Apply {
                        space_above,
                        space_below,
                        line_spacing,
                        spacing_mode,
                        direction,
                        indent_start,
                        indent_end,
                        indent_first_line,
                        keep_with_next,
                        keep_lines_together,
                        avoid_widow_and_orphan,
                        page_break_before,
                        text,
                        ..
                    },
            },
    } = parse(&[
        "docs",
        "style",
        "apply",
        "document-123",
        "--text",
        "Executive summary",
        "--space-above",
        "6",
        "--space-below",
        "10",
        "--line-spacing",
        "115",
        "--spacing-mode",
        "never-collapse",
        "--direction",
        "left-to-right",
        "--indent-start",
        "36",
        "--indent-end",
        "12",
        "--indent-first-line",
        "18",
        "--keep-with-next",
        "--keep-lines-together",
        "--avoid-widow-and-orphan",
        "--page-break-before",
    ])
    .unwrap()
    .command
    else {
        panic!("unexpected parse result");
    };

    assert_eq!(text.as_deref(), Some("Executive summary"));
    assert_eq!(space_above, Some(6.0));
    assert_eq!(space_below, Some(10.0));
    assert_eq!(line_spacing, Some(115.0));
    assert_eq!(
        spacing_mode,
        Some(crate::cli::DocsParagraphSpacingMode::NeverCollapse)
    );
    assert_eq!(
        direction,
        Some(crate::cli::DocsParagraphDirection::LeftToRight)
    );
    assert_eq!(indent_start, Some(36.0));
    assert_eq!(indent_end, Some(12.0));
    assert_eq!(indent_first_line, Some(18.0));
    assert!(keep_with_next);
    assert!(keep_lines_together);
    assert!(avoid_widow_and_orphan);
    assert!(page_break_before);
}

#[test]
fn docs_apply_commands_reject_no_auto_style() {
    assert!(parse(&[
        "docs",
        "style",
        "apply",
        "document-123",
        "--entry",
        "2",
        "--no-auto-style"
    ])
    .is_err());

    assert!(parse(&[
        "docs",
        "list-format",
        "apply",
        "document-123",
        "--entry",
        "2",
        "--type",
        "bullet",
        "--no-auto-style"
    ])
    .is_err());
}

#[test]
fn docs_style_template_bypass_help_uses_distinct_flags() {
    let insert_table_help = help(&["docs", "table", "insert", "--help"]);
    assert!(insert_table_help.contains("--no-auto-style"));
    assert!(!insert_table_help.contains("--no-cached-style"));

    let style_apply_help = help(&["docs", "style", "apply", "--help"]);
    assert!(style_apply_help.contains("--no-cached-style"));
    assert!(!style_apply_help.contains("--no-auto-style"));

    let apply_list_help = help(&["docs", "list-format", "apply", "--help"]);
    assert!(apply_list_help.contains("--no-cached-style"));
    assert!(!apply_list_help.contains("--no-auto-style"));
}

#[test]
fn docs_style_template_parse() {
    let cli = parse(&["docs", "style", "template", "document-123", "--json"]).unwrap();

    match cli.command {
        Command::Docs {
            command:
                DocsCommand::Style {
                    command: DocsStyleCommand::Template { document_id, json },
                },
        } => {
            assert_eq!(document_id, "document-123");
            assert!(json);
        }
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn docs_style_page_parse() {
    let cli = parse(&[
        "docs",
        "style",
        "page",
        "document-123",
        "--page-width",
        "612",
        "--page-height",
        "792",
        "--margin-top",
        "72",
        "--margin-header",
        "36",
        "--dry-run",
        "--json",
    ])
    .unwrap();

    let Command::Docs {
        command:
            DocsCommand::Style {
                command:
                    DocsStyleCommand::Page {
                        document_id,
                        page_width,
                        page_height,
                        margin_top,
                        margin_header,
                        dry_run,
                        json,
                        ..
                    },
            },
    } = cli.command
    else {
        panic!("unexpected parse result");
    };
    assert_eq!(document_id, "document-123");
    assert_eq!(page_width, Some(612.0));
    assert_eq!(page_height, Some(792.0));
    assert_eq!(margin_top, Some(72.0));
    assert_eq!(margin_header, Some(36.0));
    assert!(dry_run);
    assert!(json);

    assert!(parse(&[
        "docs",
        "style",
        "page",
        "document-123",
        "--page-width",
        "612"
    ])
    .is_err());
}

#[test]
fn docs_copy_page_style_accepts_source_target_tabs_and_safety_options() {
    let cli = parse(&[
        "docs",
        "style",
        "copy-page",
        "source-document",
        "target-document",
        "--source-tab-id",
        "source-tab",
        "--target-tab-id",
        "target-tab",
        "--required-revision-id",
        "target-revision",
        "--dry-run",
        "--json",
    ])
    .unwrap();

    let Command::Docs {
        command:
            DocsCommand::Style {
                command:
                    DocsStyleCommand::CopyPage {
                        source_document_id,
                        target_document_id,
                        source_tab_id,
                        target_tab_id,
                        required_revision_id,
                        dry_run,
                        json,
                    },
            },
    } = cli.command
    else {
        panic!("unexpected parse result");
    };
    assert_eq!(source_document_id, "source-document");
    assert_eq!(target_document_id, "target-document");
    assert_eq!(source_tab_id.as_deref(), Some("source-tab"));
    assert_eq!(target_tab_id.as_deref(), Some("target-tab"));
    assert_eq!(required_revision_id.as_deref(), Some("target-revision"));
    assert!(dry_run);
    assert!(json);
}

#[test]
fn docs_show_style_template_is_removed() {
    assert!(parse(&["docs", "show-style-template", "document-123"]).is_err());
    assert!(parse(&["docs", "style-template", "document-123"]).is_err());
    assert!(parse(&["docs", "apply-styles", "document-123", "--entry", "1"]).is_err());
    assert!(parse(&["docs", "apply-list", "document-123", "--entry", "1"]).is_err());
}

#[test]
fn docs_batch_update_with_requests_path() {
    let cli = parse(&[
        "docs",
        "batch-update",
        "document-123",
        "--requests",
        "requests.json",
    ])
    .unwrap();
    match cli.command {
        Command::Docs {
            command:
                DocsCommand::BatchUpdate {
                    document_id,
                    requests,
                },
        } => {
            assert_eq!(document_id, "document-123");
            assert_eq!(requests, "requests.json");
        }
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn docs_batch_update_requires_requests() {
    assert!(parse(&["docs", "batch-update", "document-123"]).is_err());
}

#[test]
fn docs_get_help_explains_raw_document_shape() {
    let help = help(&["docs", "get", "--help"]);

    assert!(help.contains("Read a raw Google Docs Document"));
    assert!(help.contains("Document ID or URL to read"));
    assert!(help.contains("Emits the Google Docs API Document JSON unchanged."));
    assert!(help.contains("body.content as ordered structural elements"));
    assert!(help.contains("paragraph.elements[].textRun.content"));
    assert!(help.contains("--include-tabs-content"));
    assert!(!help.contains("Fetch a raw Google Docs Document"));
    assert!(!help.contains("Google Docs Document ID or URL to fetch"));
}

#[test]
fn docs_help_uses_short_document_id_wording() {
    for (args, expected) in [
        (&["docs", "map", "--help"][..], "Document ID or URL to map"),
        (&["docs", "get", "--help"][..], "Document ID or URL to read"),
        (
            &["docs", "batch-update", "--help"][..],
            "Document ID or URL to update",
        ),
        (
            &["docs", "style", "template", "--help"][..],
            "Document ID whose cached style template to read",
        ),
        (
            &["docs", "text", "search", "--help"][..],
            "Document ID or URL to search",
        ),
        (
            &["docs", "text", "insert", "--help"][..],
            "Document ID or URL to update",
        ),
        (
            &["docs", "table", "edit", "--help"][..],
            "Document ID or URL to update",
        ),
        (
            &["docs", "list-format", "apply", "--help"][..],
            "Document ID or URL to update",
        ),
    ] {
        let help = help(args);
        assert!(
            help.contains(expected),
            "{args:?} did not contain {expected}"
        );
        assert!(!help.contains("Google Docs Document ID"));
    }
}

#[test]
fn docs_batch_update_help_explains_request_shape() {
    let help = help(&["docs", "batch-update", "--help"]);

    assert!(help.contains("--requests reads the full Google Docs documents.batchUpdate JSON body"));
    assert!(help.contains("not only the requests array"));
    assert!(help.contains("writeControl"));
    assert!(help.contains("Common request types:"));
    assert!(help.contains("insertText"));
    assert!(help.contains("updateParagraphStyle"));
    assert!(help.contains("insertTable"));
    assert!(help.contains("addDocumentTab"));
    assert!(help
        .contains("developers.google.com/workspace/docs/api/reference/rest/v1/documents/request"));
    assert!(help.contains("location"));
}

#[test]
fn docs_selector_help_explains_exactly_one_selector_rule() {
    let map_help = help(&["docs", "map", "--help"]);
    assert!(map_help.contains("Provide exactly one content selector."));
    assert!(map_help.contains("--page P --line L"));
    assert!(map_help.contains("--heading TEXT"));

    for command in [
        &["docs", "text", "insert", "--help"][..],
        &["docs", "break", "page", "--help"],
        &["docs", "break", "section", "--help"],
        &["docs", "footnote", "insert", "--help"],
        &["docs", "table", "insert", "--help"],
    ] {
        let command_help = help(command);
        assert!(command_help.contains("Provide exactly one insert location selector"));
        assert!(command_help.contains("--at <SELECTOR>"));
        assert!(command_help.contains("--at heading:TEXT"));
        assert!(command_help.contains("--at before-text:TEXT"));
        assert!(!command_help.contains("--after-heading <AFTER_HEADING>"));
    }

    let image_help = help(&["docs", "image", "insert", "--help"]);
    assert!(image_help.contains("Provide exactly one of --at or --segment-id."));
    assert!(image_help.contains("--at <SELECTOR>"));
    assert!(image_help.contains("--segment-id <SEGMENT_ID>"));
    assert!(image_help.contains("--at heading:TEXT"));
    assert!(image_help.contains("--at before-text:TEXT"));
    assert!(!image_help.contains("--after-heading <AFTER_HEADING>"));

    for command in [
        &["docs", "style", "apply", "--help"][..],
        &["docs", "list-format", "apply", "--help"],
    ] {
        let command_help = help(command);
        assert!(command_help.contains("Provide exactly one range selector."));
        assert!(command_help.contains("--from-index START --to-index END"));
        assert!(command_help.contains("--text TEXT with optional --match N"));
    }

    let create_named_range_help = help(&["docs", "named-range", "create", "--help"]);
    assert!(create_named_range_help.contains("Provide exactly one range selector."));
    assert!(create_named_range_help.contains("--from-index START --to-index END"));
    assert!(create_named_range_help.contains("--text TEXT with optional --match N"));

    let apply_styles_help = help(&["docs", "style", "apply", "--help"]);
    assert!(apply_styles_help.contains("--paragraph-style <PARAGRAPH_STYLE>"));
    assert!(!apply_styles_help.contains("--heading <HEADING>"));
}

#[test]
fn docs_named_range_create_accepts_range_selector() {
    let cli = parse(&[
        "docs",
        "named-range",
        "create",
        "document-123",
        "highlights",
        "--text",
        "quarterly plan",
        "--match",
        "2",
        "--dry-run",
    ])
    .unwrap();

    match cli.command {
        Command::Docs {
            command:
                DocsCommand::NamedRange {
                    command:
                        DocsNamedRangeCommand::Create {
                            document_id,
                            name,
                            text,
                            match_number,
                            dry_run,
                            ..
                        },
                },
        } => {
            assert_eq!(document_id, "document-123");
            assert_eq!(name, "highlights");
            assert_eq!(text.as_deref(), Some("quarterly plan"));
            assert_eq!(match_number, Some(2));
            assert!(dry_run);
        }
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn docs_named_range_delete_accepts_name_or_id_selector() {
    let cli = parse(&[
        "docs",
        "named-range",
        "delete",
        "document-123",
        "--name",
        "highlights",
        "--json",
    ])
    .unwrap();

    match cli.command {
        Command::Docs {
            command:
                DocsCommand::NamedRange {
                    command:
                        DocsNamedRangeCommand::Delete {
                            document_id,
                            name,
                            named_range_id,
                            json,
                            ..
                        },
                },
        } => {
            assert_eq!(document_id, "document-123");
            assert_eq!(name.as_deref(), Some("highlights"));
            assert!(named_range_id.is_none());
            assert!(json);
        }
        _ => panic!("unexpected parse result"),
    }

    let cli = parse(&[
        "docs",
        "named-range",
        "delete",
        "document-123",
        "--named-range-id",
        "named-range-123",
    ])
    .unwrap();

    match cli.command {
        Command::Docs {
            command:
                DocsCommand::NamedRange {
                    command: DocsNamedRangeCommand::Delete { named_range_id, .. },
                },
        } => {
            assert_eq!(named_range_id.as_deref(), Some("named-range-123"));
        }
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn docs_flat_named_range_commands_are_removed() {
    assert!(parse(&[
        "docs",
        "create-named-range",
        "document-123",
        "highlights",
        "--text",
        "quarterly plan",
    ])
    .is_err());
    assert!(parse(&[
        "docs",
        "delete-named-range",
        "document-123",
        "--name",
        "highlights",
    ])
    .is_err());
}

#[test]
fn docs_create_footnote_is_not_a_command() {
    assert!(parse(&["docs", "create-footnote", "document-123", "--index", "1"]).is_err());
}

#[test]
fn docs_get_does_not_accept_output_flag() {
    assert!(parse(&["docs", "get", "document-123", "--output", "document.json"]).is_err());
}

#[test]
fn docs_get_accepts_global_account_flag() {
    let cli = parse(&[
        "docs",
        "get",
        "document-123",
        "--account",
        "docs@example.com",
    ])
    .unwrap();
    assert_eq!(cli.account.as_deref(), Some("docs@example.com"));
}

#[test]
fn mail_list_defaults_to_table_with_no_explicit_limit() {
    let cli = parse(&["mail", "list"]).unwrap();
    match cli.command {
        Command::Mail {
            command: MailCommand::List { query, limit, json },
        } => {
            assert!(query.is_none());
            assert!(limit.is_none());
            assert!(!json);
        }
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn mail_list_accepts_limit_and_json() {
    let cli = parse(&["mail", "list", "--limit", "25", "--json"]).unwrap();
    match cli.command {
        Command::Mail {
            command: MailCommand::List { query, limit, json },
        } => {
            assert!(query.is_none());
            assert_eq!(limit, Some(25));
            assert!(json);
        }
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn mail_list_does_not_accept_all() {
    assert!(parse(&["mail", "list", "--all"]).is_err());
}

#[test]
fn mail_list_accepts_query_limit_and_json() {
    let cli = parse(&[
        "mail",
        "list",
        "from:alice@example.com",
        "--limit",
        "25",
        "--json",
    ])
    .unwrap();
    match cli.command {
        Command::Mail {
            command: MailCommand::List { query, limit, json },
        } => {
            assert_eq!(query.as_deref(), Some("from:alice@example.com"));
            assert_eq!(limit, Some(25));
            assert!(json);
        }
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn mail_search_is_not_a_command() {
    assert!(parse(&["mail", "search"]).is_err());
}

#[test]
fn mail_list_with_query_does_not_accept_all() {
    assert!(parse(&["mail", "list", "has:attachment", "--all"]).is_err());
}

#[test]
fn mail_help_uses_plain_gmail_language() {
    let mail_help = help(&["mail", "--help"]);
    let read_help = help(&["mail", "read", "--help"]);
    let download_help = help(&["mail", "download", "--help"]);
    let draft_help = help(&["mail", "draft", "--help"]);

    assert!(mail_help.contains("Interact with Gmail"));
    assert!(read_help.contains("Read a Gmail message"));
    assert!(read_help.contains("Gmail message ID or URL to read"));
    assert!(download_help.contains("Download a Gmail attachment"));
    assert!(download_help.contains("Destination path (defaults to attachment filename)"));
    assert!(draft_help.contains("Create or edit a Gmail draft message"));
    assert!(draft_help.contains("Gmail draft ID or URL to update"));
    assert!(draft_help.contains("Emit JSON instead of human-readable output"));

    for rendered in [mail_help, read_help, download_help, draft_help] {
        assert!(!rendered.contains("GoogleMail"));
        assert!(!rendered.contains("Fetch a"));
        assert!(!rendered.contains("Manage GoogleMail"));
    }
}

#[test]
fn mail_read_with_message_id() {
    let cli = parse(&["mail", "read", "message-123"]).unwrap();
    match cli.command {
        Command::Mail {
            command: MailCommand::Read { message_id, json },
        } => {
            assert_eq!(message_id, "message-123");
            assert!(!json);
        }
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn mail_read_accepts_json_flag() {
    let cli = parse(&["mail", "read", "message-123", "--json"]).unwrap();
    match cli.command {
        Command::Mail {
            command: MailCommand::Read { json, .. },
        } => assert!(json),
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn mail_read_requires_message_id() {
    assert!(parse(&["mail", "read"]).is_err());
}

#[test]
fn mail_read_accepts_global_account_flag() {
    let cli = parse(&[
        "mail",
        "read",
        "message-123",
        "--account",
        "mail@example.com",
    ])
    .unwrap();
    assert_eq!(cli.account.as_deref(), Some("mail@example.com"));
}

#[test]
fn mail_attachment_download_with_explicit_output() {
    let cli = parse(&[
        "mail",
        "download",
        "message-123",
        "attachment-456",
        "--output",
        "report.pdf",
    ])
    .unwrap();
    match cli.command {
        Command::Mail {
            command:
                MailCommand::Download {
                    message_id,
                    attachment_id,
                    output,
                },
        } => {
            assert_eq!(message_id, "message-123");
            assert_eq!(attachment_id.as_deref(), Some("attachment-456"));
            assert_eq!(output.as_deref(), Some("report.pdf"));
        }
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn mail_attachment_download_output_and_attachment_id_are_optional() {
    let cli = parse(&["mail", "download", "message-123", "attachment-456"]).unwrap();
    match cli.command {
        Command::Mail {
            command:
                MailCommand::Download {
                    message_id,
                    attachment_id,
                    output,
                },
        } => {
            assert_eq!(message_id, "message-123");
            assert_eq!(attachment_id.as_deref(), Some("attachment-456"));
            assert!(output.is_none());
        }
        _ => panic!("unexpected parse result"),
    }

    let cli = parse(&["mail", "download", "message-123"]).unwrap();
    match cli.command {
        Command::Mail {
            command:
                MailCommand::Download {
                    message_id,
                    attachment_id,
                    output,
                },
        } => {
            assert_eq!(message_id, "message-123");
            assert!(attachment_id.is_none());
            assert!(output.is_none());
        }
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn mail_attachment_group_is_not_a_command() {
    assert!(parse(&[
        "mail",
        "attachment",
        "download",
        "message-123",
        "attachment-456"
    ])
    .is_err());
}

#[test]
fn mail_draft_create_with_body_flags() {
    let cli = parse(&[
        "mail",
        "draft",
        "--to",
        "alice@example.com",
        "--to",
        "bob@example.com",
        "--cc",
        "carol@example.com",
        "--bcc",
        "dave@example.com",
        "--subject",
        "Draft subject",
        "--body",
        "<p>Hello from <strong>goog</strong></p>",
        "--html",
        "--json",
    ])
    .unwrap();
    match cli.command {
        Command::Mail {
            command: MailCommand::Draft(draft),
        } => {
            let MailDraftArgs {
                draft_id,
                json,
                compose:
                    MailComposeArgs {
                        to,
                        cc,
                        bcc,
                        subject,
                        body,
                        html,
                        attachment,
                        ..
                    },
                ..
            } = *draft;
            assert!(draft_id.is_none());
            assert_eq!(to, ["alice@example.com", "bob@example.com"]);
            assert_eq!(cc, ["carol@example.com"]);
            assert_eq!(bcc, ["dave@example.com"]);
            assert_eq!(subject.as_deref(), Some("Draft subject"));
            assert_eq!(
                body.as_deref(),
                Some("<p>Hello from <strong>goog</strong></p>")
            );
            assert!(html);
            assert!(attachment.is_empty());
            assert!(json);
        }
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn mail_draft_create_with_attachment_paths() {
    let cli = parse(&[
        "mail",
        "draft",
        "--to",
        "alice@example.com",
        "--subject",
        "Draft subject",
        "--body",
        "Hello from goog",
        "--attachment",
        "./invoice.pdf",
        "--attachment",
        "./terms.txt",
    ])
    .unwrap();
    match cli.command {
        Command::Mail {
            command: MailCommand::Draft(draft),
        } => {
            let MailDraftArgs {
                draft_id,
                json,
                compose: MailComposeArgs { attachment, .. },
                ..
            } = *draft;
            assert!(draft_id.is_none());
            assert_eq!(attachment, ["./invoice.pdf", "./terms.txt"]);
            assert!(!json);
        }
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn mail_draft_create_requires_to_recipient() {
    let err = parse(&[
        "mail",
        "draft",
        "--subject",
        "Draft subject",
        "--body",
        "Hello from goog",
    ])
    .unwrap_err();

    assert!(err.to_string().contains("--to <TO>"));
}

#[test]
fn mail_draft_edit_with_body_and_attachment_paths() {
    let cli = parse(&[
        "mail",
        "draft",
        "draft-123",
        "--to",
        "alice@example.com",
        "--subject",
        "Updated draft",
        "--body",
        "Updated body",
        "--attachment",
        "./updated.pdf",
        "--json",
    ])
    .unwrap();
    match cli.command {
        Command::Mail {
            command: MailCommand::Draft(draft),
        } => {
            let MailDraftArgs {
                draft_id,
                json,
                compose:
                    MailComposeArgs {
                        to,
                        cc,
                        bcc,
                        subject,
                        body,
                        html,
                        attachment,
                        ..
                    },
                ..
            } = *draft;
            assert_eq!(draft_id.as_deref(), Some("draft-123"));
            assert_eq!(to, ["alice@example.com"]);
            assert!(cc.is_empty());
            assert!(bcc.is_empty());
            assert_eq!(subject.as_deref(), Some("Updated draft"));
            assert_eq!(body.as_deref(), Some("Updated body"));
            assert!(!html);
            assert_eq!(attachment, ["./updated.pdf"]);
            assert!(json);
        }
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn mail_draft_edit_accepts_only_the_changed_fields() {
    let cli = parse(&[
        "mail",
        "draft",
        "draft-123",
        "--add-to",
        "bob@example.com",
        "--add-cc",
        "carol@example.com",
        "--remove-attachment",
        "old.pdf",
    ])
    .unwrap();
    match cli.command {
        Command::Mail {
            command: MailCommand::Draft(draft),
        } => {
            let MailDraftArgs {
                draft_id,
                add_to,
                add_cc,
                remove_attachment,
                compose:
                    MailComposeArgs {
                        to, subject, body, ..
                    },
                ..
            } = *draft;
            assert_eq!(draft_id.as_deref(), Some("draft-123"));
            assert!(to.is_empty());
            assert_eq!(add_to, ["bob@example.com"]);
            assert_eq!(add_cc, ["carol@example.com"]);
            assert!(subject.is_none());
            assert!(body.is_none());
            assert_eq!(remove_attachment, ["old.pdf"]);
        }
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn mail_draft_edit_only_flags_require_draft_id() {
    for flag in ["--add-to", "--add-cc", "--add-bcc", "--remove-attachment"] {
        let err = parse(&[
            "mail",
            "draft",
            "--to",
            "alice@example.com",
            "--subject",
            "Draft subject",
            flag,
            "value",
        ])
        .unwrap_err();
        assert!(err.to_string().contains("<DRAFT_ID>"), "{flag}: {err}");
    }
}

#[test]
fn mail_draft_create_requires_subject() {
    let err = parse(&["mail", "draft", "--to", "alice@example.com"]).unwrap_err();

    assert!(err.to_string().contains("--subject <SUBJECT>"));
}

#[test]
fn mail_draft_reply_defaults_recipient_and_subject() {
    let cli = parse(&[
        "mail",
        "draft",
        "--reply-to",
        "message-123",
        "--body",
        "Thanks",
    ])
    .unwrap();
    match cli.command {
        Command::Mail {
            command: MailCommand::Draft(draft),
        } => {
            let MailDraftArgs {
                compose:
                    MailComposeArgs {
                        reply_to,
                        to,
                        subject,
                        ..
                    },
                ..
            } = *draft;
            assert_eq!(reply_to.as_deref(), Some("message-123"));
            assert!(to.is_empty());
            assert!(subject.is_none());
        }
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn mail_draft_reply_to_conflicts_with_draft_id() {
    assert!(parse(&["mail", "draft", "draft-123", "--reply-to", "message-123"]).is_err());
}

#[test]
fn mail_drafts_and_read_draft_parse() {
    let cli = parse(&["mail", "drafts", "subject:plan", "--limit", "5", "--json"]).unwrap();
    match cli.command {
        Command::Mail {
            command: MailCommand::Drafts { query, limit, json },
        } => {
            assert_eq!(query.as_deref(), Some("subject:plan"));
            assert_eq!(limit, Some(5));
            assert!(json);
        }
        _ => panic!("unexpected parse result"),
    }

    let cli = parse(&["mail", "read-draft", "draft-123"]).unwrap();
    match cli.command {
        Command::Mail {
            command: MailCommand::ReadDraft { draft_id, json },
        } => {
            assert_eq!(draft_id, "draft-123");
            assert!(!json);
        }
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn mail_discard_draft_parses() {
    let cli = parse(&["mail", "discard-draft", "draft-123"]).unwrap();
    match cli.command {
        Command::Mail {
            command: MailCommand::DiscardDraft { draft_id },
        } => assert_eq!(draft_id, "draft-123"),
        _ => panic!("unexpected parse result"),
    }
    assert!(parse(&["mail", "discard-draft"]).is_err());
}

#[test]
fn mail_draft_create_and_edit_subcommands_are_removed() {
    assert!(parse(&[
        "mail",
        "draft",
        "create",
        "--to",
        "alice@example.com",
        "--subject",
        "Draft subject",
    ])
    .is_err());
    assert!(parse(&[
        "mail",
        "draft",
        "edit",
        "draft-123",
        "--to",
        "alice@example.com",
        "--subject",
        "Draft subject",
    ])
    .is_err());
}

#[test]
fn mail_draft_body_file_flag_is_removed() {
    assert!(parse(&[
        "mail",
        "draft",
        "--to",
        "alice@example.com",
        "--subject",
        "Draft subject",
        "--body-file",
        "message.txt",
    ])
    .is_err());
}

#[test]
fn sheets_get_with_spreadsheet_id() {
    let cli = parse(&["sheets", "get", "spreadsheet-123"]).unwrap();
    match cli.command {
        Command::Sheets {
            command:
                SheetsCommand::Get {
                    spreadsheet_id,
                    fields,
                    include_grid_data,
                    ranges,
                },
        } => {
            assert_eq!(spreadsheet_id, "spreadsheet-123");
            assert!(fields.is_none());
            assert!(!include_grid_data);
            assert!(ranges.is_empty());
        }
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn sheets_comments_accepts_spreadsheet_id_and_open_filter() {
    let cli = parse(&["sheets", "comments", "spreadsheet-123", "--open"]).unwrap();

    match cli.command {
        Command::Sheets {
            command:
                SheetsCommand::Comments {
                    spreadsheet_id,
                    open,
                },
        } => {
            assert_eq!(spreadsheet_id, "spreadsheet-123");
            assert!(open);
        }
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn sheets_comment_create_accepts_text_and_mentions() {
    let cli = parse(&[
        "sheets",
        "comment-create",
        "spreadsheet-123",
        "--text",
        "Please review this.",
        "--mention",
        "reviewer@example.com",
    ])
    .unwrap();

    match cli.command {
        Command::Sheets {
            command:
                SheetsCommand::CommentCreate {
                    spreadsheet_id,
                    text,
                    mentions,
                },
        } => {
            assert_eq!(spreadsheet_id, "spreadsheet-123");
            assert_eq!(text, "Please review this.");
            assert_eq!(mentions, vec!["reviewer@example.com"]);
        }
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn sheets_comment_edit_accepts_replacement_content() {
    let cli = parse(&[
        "sheets",
        "comment-edit",
        "spreadsheet-123",
        "--comment-id",
        "comment-456",
        "--text",
        "Updated comment.",
        "--mention",
        "reviewer@example.com",
    ])
    .unwrap();

    match cli.command {
        Command::Sheets {
            command:
                SheetsCommand::CommentEdit {
                    spreadsheet_id,
                    comment_id,
                    text,
                    mentions,
                },
        } => {
            assert_eq!(spreadsheet_id, "spreadsheet-123");
            assert_eq!(comment_id, "comment-456");
            assert_eq!(text, "Updated comment.");
            assert_eq!(mentions, vec!["reviewer@example.com"]);
        }
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn sheets_comment_reply_accepts_text_and_mentions() {
    let cli = parse(&[
        "sheets",
        "comment-reply",
        "spreadsheet-123",
        "--comment-id",
        "comment-456",
        "--text",
        "Updated as requested.",
        "--mention",
        "owner@example.com",
    ])
    .unwrap();

    match cli.command {
        Command::Sheets {
            command:
                SheetsCommand::CommentReply {
                    spreadsheet_id,
                    comment_id,
                    text,
                    mentions,
                },
        } => {
            assert_eq!(spreadsheet_id, "spreadsheet-123");
            assert_eq!(comment_id, "comment-456");
            assert_eq!(text, "Updated as requested.");
            assert_eq!(mentions, vec!["owner@example.com"]);
        }
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn sheets_comment_resolve_accepts_optional_reply_content() {
    let cli = parse(&[
        "sheets",
        "comment-resolve",
        "spreadsheet-123",
        "--comment-id",
        "comment-456",
        "--text",
        "Addressed.",
        "--mention",
        "reviewer@example.com",
    ])
    .unwrap();

    match cli.command {
        Command::Sheets {
            command:
                SheetsCommand::CommentResolve {
                    spreadsheet_id,
                    comment_id,
                    text,
                    mentions,
                },
        } => {
            assert_eq!(spreadsheet_id, "spreadsheet-123");
            assert_eq!(comment_id, "comment-456");
            assert_eq!(text.as_deref(), Some("Addressed."));
            assert_eq!(mentions, vec!["reviewer@example.com"]);
        }
        _ => panic!("unexpected parse result"),
    }

    assert!(parse(&[
        "sheets",
        "comment-resolve",
        "spreadsheet-123",
        "--comment-id",
        "comment-456",
    ])
    .is_ok());
}

#[test]
fn sheets_comment_delete_requires_comment_id() {
    let cli = parse(&[
        "sheets",
        "comment-delete",
        "spreadsheet-123",
        "--comment-id",
        "comment-456",
    ])
    .unwrap();

    match cli.command {
        Command::Sheets {
            command:
                SheetsCommand::CommentDelete {
                    spreadsheet_id,
                    comment_id,
                },
        } => {
            assert_eq!(spreadsheet_id, "spreadsheet-123");
            assert_eq!(comment_id, "comment-456");
        }
        _ => panic!("unexpected parse result"),
    }

    assert!(parse(&["sheets", "comment-delete", "spreadsheet-123"]).is_err());
}

#[test]
fn sheets_create_with_title() {
    let cli = parse(&["sheets", "create", "Quarterly Plan"]).unwrap();
    match cli.command {
        Command::Sheets {
            command: SheetsCommand::Create { title, folder },
        } => {
            assert_eq!(title, "Quarterly Plan");
            assert_eq!(folder, None);
        }
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn create_commands_accept_a_destination_folder() {
    let docs = parse(&["docs", "create", "Plan", "--folder", "folder-123"]).unwrap();
    assert!(matches!(
        docs.command,
        Command::Docs {
            command: DocsCommand::Create { folder: Some(ref folder), .. }
        } if folder == "folder-123"
    ));

    let sheets = parse(&["sheets", "create", "Plan", "--folder", "folder-123"]).unwrap();
    assert!(matches!(
        sheets.command,
        Command::Sheets {
            command: SheetsCommand::Create { folder: Some(ref folder), .. }
        } if folder == "folder-123"
    ));

    let slides = parse(&["slides", "create", "Deck", "--folder", "folder-123"]).unwrap();
    assert!(matches!(
        slides.command,
        Command::Slides {
            command: SlidesCommand::Create { folder: Some(ref folder), .. }
        } if folder == "folder-123"
    ));

    let copy = parse(&[
        "docs",
        "copy",
        "source-document-123",
        "Copy",
        "--folder",
        "folder-123",
    ])
    .unwrap();
    assert!(matches!(
        copy.command,
        Command::Docs {
            command: DocsCommand::Copy { folder: Some(ref folder), .. }
        } if folder == "folder-123"
    ));

    let convert = parse(&[
        "drive",
        "convert",
        "office-document-123",
        "--to",
        "google-doc",
        "--folder",
        "folder-123",
    ])
    .unwrap();
    assert!(matches!(
        convert.command,
        Command::Drive {
            command: DriveCommand::Convert { folder: Some(ref folder), .. }
        } if folder == "folder-123"
    ));
}

#[test]
fn slides_create_with_title() {
    let cli = parse(&["slides", "create", "Quarterly Deck"]).unwrap();
    match cli.command {
        Command::Slides {
            command: SlidesCommand::Create { title, folder },
        } => {
            assert_eq!(title, "Quarterly Deck");
            assert_eq!(folder, None);
        }
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn slides_comments_accepts_presentation_url_and_open_filter() {
    let cli = parse(&[
        "slides",
        "comments",
        "https://docs.google.com/presentation/d/presentation-123/edit",
        "--open",
    ])
    .unwrap();

    match cli.command {
        Command::Slides {
            command:
                SlidesCommand::Comments {
                    presentation_id,
                    open,
                },
        } => {
            assert_eq!(
                presentation_id,
                "https://docs.google.com/presentation/d/presentation-123/edit"
            );
            assert!(open);
        }
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn slides_comment_create_accepts_text_and_mentions() {
    let cli = parse(&[
        "slides",
        "comment-create",
        "presentation-123",
        "--text",
        "Please review this.",
        "--mention",
        "reviewer@example.com",
    ])
    .unwrap();

    match cli.command {
        Command::Slides {
            command:
                SlidesCommand::CommentCreate {
                    presentation_id,
                    text,
                    mentions,
                },
        } => {
            assert_eq!(presentation_id, "presentation-123");
            assert_eq!(text, "Please review this.");
            assert_eq!(mentions, vec!["reviewer@example.com"]);
        }
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn slides_comment_edit_accepts_replacement_content() {
    let cli = parse(&[
        "slides",
        "comment-edit",
        "presentation-123",
        "--comment-id",
        "comment-456",
        "--text",
        "Updated comment.",
        "--mention",
        "reviewer@example.com",
    ])
    .unwrap();

    match cli.command {
        Command::Slides {
            command:
                SlidesCommand::CommentEdit {
                    presentation_id,
                    comment_id,
                    text,
                    mentions,
                },
        } => {
            assert_eq!(presentation_id, "presentation-123");
            assert_eq!(comment_id, "comment-456");
            assert_eq!(text, "Updated comment.");
            assert_eq!(mentions, vec!["reviewer@example.com"]);
        }
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn slides_comment_reply_accepts_text_and_mentions() {
    let cli = parse(&[
        "slides",
        "comment-reply",
        "presentation-123",
        "--comment-id",
        "comment-456",
        "--text",
        "Updated as requested.",
        "--mention",
        "owner@example.com",
    ])
    .unwrap();

    match cli.command {
        Command::Slides {
            command:
                SlidesCommand::CommentReply {
                    presentation_id,
                    comment_id,
                    text,
                    mentions,
                },
        } => {
            assert_eq!(presentation_id, "presentation-123");
            assert_eq!(comment_id, "comment-456");
            assert_eq!(text, "Updated as requested.");
            assert_eq!(mentions, vec!["owner@example.com"]);
        }
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn slides_comment_resolve_accepts_optional_reply_content() {
    let cli = parse(&[
        "slides",
        "comment-resolve",
        "presentation-123",
        "--comment-id",
        "comment-456",
        "--text",
        "Addressed.",
        "--mention",
        "reviewer@example.com",
    ])
    .unwrap();

    match cli.command {
        Command::Slides {
            command:
                SlidesCommand::CommentResolve {
                    presentation_id,
                    comment_id,
                    text,
                    mentions,
                },
        } => {
            assert_eq!(presentation_id, "presentation-123");
            assert_eq!(comment_id, "comment-456");
            assert_eq!(text.as_deref(), Some("Addressed."));
            assert_eq!(mentions, vec!["reviewer@example.com"]);
        }
        _ => panic!("unexpected parse result"),
    }

    assert!(parse(&[
        "slides",
        "comment-resolve",
        "presentation-123",
        "--comment-id",
        "comment-456",
    ])
    .is_ok());
}

#[test]
fn slides_comment_delete_requires_comment_id() {
    let cli = parse(&[
        "slides",
        "comment-delete",
        "presentation-123",
        "--comment-id",
        "comment-456",
    ])
    .unwrap();

    match cli.command {
        Command::Slides {
            command:
                SlidesCommand::CommentDelete {
                    presentation_id,
                    comment_id,
                },
        } => {
            assert_eq!(presentation_id, "presentation-123");
            assert_eq!(comment_id, "comment-456");
        }
        _ => panic!("unexpected parse result"),
    }

    assert!(parse(&["slides", "comment-delete", "presentation-123"]).is_err());
}

#[test]
fn slides_deck_inspect_accepts_qa_and_export_paths() {
    let cli = parse(&[
        "slides",
        "deck",
        "inspect",
        "https://docs.google.com/presentation/d/presentation-123/edit",
        "--qa-dir",
        "./qa",
        "--export-pptx",
        "./deck.pptx",
        "--export-pdf",
        "./deck.pdf",
        "--json",
    ])
    .unwrap();

    match cli.command {
        Command::Slides {
            command:
                SlidesCommand::Deck {
                    command:
                        SlidesDeckCommand::Inspect {
                            presentation_id,
                            qa_dir,
                            export_pptx,
                            export_pdf,
                            json,
                        },
                },
        } => {
            assert_eq!(
                presentation_id,
                "https://docs.google.com/presentation/d/presentation-123/edit"
            );
            assert_eq!(qa_dir, "./qa");
            assert_eq!(export_pptx.as_deref(), Some("./deck.pptx"));
            assert_eq!(export_pdf.as_deref(), Some("./deck.pdf"));
            assert!(json);
        }
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn slides_text_box_with_flags() {
    let cli = parse(&[
        "slides",
        "text-box",
        "presentation-123",
        "--page-id",
        "slide-1",
        "--text",
        "Quarterly plan",
        "--object-id",
        "box-1",
        "--x",
        "48",
        "--y",
        "96",
        "--width",
        "300",
        "--height",
        "80",
    ])
    .unwrap();
    match cli.command {
        Command::Slides {
            command:
                SlidesCommand::TextBox {
                    presentation_id,
                    page_id,
                    text,
                    object_id,
                    x,
                    y,
                    width,
                    height,
                },
        } => {
            assert_eq!(presentation_id, "presentation-123");
            assert_eq!(page_id, "slide-1");
            assert_eq!(text, "Quarterly plan");
            assert_eq!(object_id.as_deref(), Some("box-1"));
            assert_eq!(x, 48.0);
            assert_eq!(y, 96.0);
            assert_eq!(width, 300.0);
            assert_eq!(height, 80.0);
        }
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn slides_image_with_flags() {
    let cli = parse(&[
        "slides",
        "image",
        "presentation-123",
        "--page-id",
        "slide-1",
        "--url",
        "https://example.com/chart.png",
        "--object-id",
        "image-1",
        "--x",
        "48",
        "--y",
        "96",
        "--width",
        "300",
        "--height",
        "180",
    ])
    .unwrap();
    match cli.command {
        Command::Slides {
            command:
                SlidesCommand::Image {
                    presentation_id,
                    page_id,
                    url,
                    object_id,
                    x,
                    y,
                    width,
                    height,
                },
        } => {
            assert_eq!(presentation_id, "presentation-123");
            assert_eq!(page_id, "slide-1");
            assert_eq!(url, "https://example.com/chart.png");
            assert_eq!(object_id.as_deref(), Some("image-1"));
            assert_eq!(x, 48.0);
            assert_eq!(y, 96.0);
            assert_eq!(width, 300.0);
            assert_eq!(height, 180.0);
        }
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn slides_video_with_flags() {
    let cli = parse(&[
        "slides",
        "video",
        "presentation-123",
        "--page-id",
        "slide-1",
        "--video-id",
        "dQw4w9WgXcQ",
        "--object-id",
        "video-1",
        "--x",
        "48",
        "--y",
        "96",
        "--width",
        "300",
        "--height",
        "180",
    ])
    .unwrap();
    match cli.command {
        Command::Slides {
            command:
                SlidesCommand::Video {
                    presentation_id,
                    page_id,
                    video_id,
                    object_id,
                    x,
                    y,
                    width,
                    height,
                },
        } => {
            assert_eq!(presentation_id, "presentation-123");
            assert_eq!(page_id, "slide-1");
            assert_eq!(video_id, "dQw4w9WgXcQ");
            assert_eq!(object_id.as_deref(), Some("video-1"));
            assert_eq!(x, 48.0);
            assert_eq!(y, 96.0);
            assert_eq!(width, 300.0);
            assert_eq!(height, 180.0);
        }
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn slides_object_replace_image_with_flags() {
    let cli = parse(&[
        "slides",
        "object",
        "replace-image",
        "presentation-123",
        "image-1",
        "--url",
        "https://example.com/new-chart.png",
        "--method",
        "center-crop",
    ])
    .unwrap();
    match cli.command {
        Command::Slides {
            command:
                SlidesCommand::Object {
                    command:
                        SlidesObjectCommand::ReplaceImage {
                            presentation_id,
                            image_id,
                            url,
                            method,
                        },
                },
        } => {
            assert_eq!(presentation_id, "presentation-123");
            assert_eq!(image_id, "image-1");
            assert_eq!(url, "https://example.com/new-chart.png");
            assert_eq!(method, SlidesImageReplaceMethod::CenterCrop);
        }
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn slides_table_with_flags() {
    let cli = parse(&[
        "slides",
        "table",
        "presentation-123",
        "--page-id",
        "slide-1",
        "--rows",
        "3",
        "--columns",
        "4",
        "--object-id",
        "table-1",
        "--x",
        "48",
        "--y",
        "96",
        "--width",
        "300",
        "--height",
        "180",
    ])
    .unwrap();
    match cli.command {
        Command::Slides {
            command:
                SlidesCommand::Table {
                    presentation_id,
                    page_id,
                    rows,
                    columns,
                    object_id,
                    x,
                    y,
                    width,
                    height,
                },
        } => {
            assert_eq!(presentation_id, "presentation-123");
            assert_eq!(page_id, "slide-1");
            assert_eq!(rows, 3);
            assert_eq!(columns, 4);
            assert_eq!(object_id.as_deref(), Some("table-1"));
            assert_eq!(x, 48.0);
            assert_eq!(y, 96.0);
            assert_eq!(width, 300.0);
            assert_eq!(height, 180.0);
        }
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn slides_table_fill_with_rows() {
    let cli = parse(&[
        "slides",
        "table-fill",
        "presentation-123",
        "table-1",
        "--row",
        "Metric|Value",
        "--row",
        "ARR|1200000",
        "--delimiter",
        "|",
        "--start-row",
        "1",
        "--start-column",
        "2",
    ])
    .unwrap();
    match cli.command {
        Command::Slides {
            command:
                SlidesCommand::TableFill {
                    presentation_id,
                    table_id,
                    rows,
                    delimiter,
                    start_row,
                    start_column,
                },
        } => {
            assert_eq!(presentation_id, "presentation-123");
            assert_eq!(table_id, "table-1");
            assert_eq!(rows, vec!["Metric|Value", "ARR|1200000"]);
            assert_eq!(delimiter, "|");
            assert_eq!(start_row, 1);
            assert_eq!(start_column, 2);
        }
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn slides_table_insert_rows_with_reference_cell() {
    let cli = parse(&[
        "slides",
        "table-insert-rows",
        "presentation-123",
        "table-1",
        "--reference-row",
        "2",
        "--reference-column",
        "1",
        "--number",
        "3",
        "--below",
    ])
    .unwrap();
    match cli.command {
        Command::Slides {
            command:
                SlidesCommand::TableInsertRows {
                    presentation_id,
                    table_id,
                    reference_row,
                    reference_column,
                    number,
                    below,
                },
        } => {
            assert_eq!(presentation_id, "presentation-123");
            assert_eq!(table_id, "table-1");
            assert_eq!(reference_row, 2);
            assert_eq!(reference_column, 1);
            assert_eq!(number, 3);
            assert!(below);
        }
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn slides_table_delete_row_with_reference_cell() {
    let cli = parse(&[
        "slides",
        "table-delete-row",
        "presentation-123",
        "table-1",
        "--reference-row",
        "2",
        "--reference-column",
        "1",
    ])
    .unwrap();
    match cli.command {
        Command::Slides {
            command:
                SlidesCommand::TableDeleteRow {
                    presentation_id,
                    table_id,
                    reference_row,
                    reference_column,
                },
        } => {
            assert_eq!(presentation_id, "presentation-123");
            assert_eq!(table_id, "table-1");
            assert_eq!(reference_row, 2);
            assert_eq!(reference_column, 1);
        }
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn slides_table_insert_columns_with_reference_cell() {
    let cli = parse(&[
        "slides",
        "table-insert-columns",
        "presentation-123",
        "table-1",
        "--reference-row",
        "2",
        "--reference-column",
        "1",
        "--number",
        "3",
        "--right",
    ])
    .unwrap();
    match cli.command {
        Command::Slides {
            command:
                SlidesCommand::TableInsertColumns {
                    presentation_id,
                    table_id,
                    reference_row,
                    reference_column,
                    number,
                    right,
                },
        } => {
            assert_eq!(presentation_id, "presentation-123");
            assert_eq!(table_id, "table-1");
            assert_eq!(reference_row, 2);
            assert_eq!(reference_column, 1);
            assert_eq!(number, 3);
            assert!(right);
        }
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn slides_table_delete_column_with_reference_cell() {
    let cli = parse(&[
        "slides",
        "table-delete-column",
        "presentation-123",
        "table-1",
        "--reference-row",
        "2",
        "--reference-column",
        "1",
    ])
    .unwrap();
    match cli.command {
        Command::Slides {
            command:
                SlidesCommand::TableDeleteColumn {
                    presentation_id,
                    table_id,
                    reference_row,
                    reference_column,
                },
        } => {
            assert_eq!(presentation_id, "presentation-123");
            assert_eq!(table_id, "table-1");
            assert_eq!(reference_row, 2);
            assert_eq!(reference_column, 1);
        }
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn slides_table_merge_cells_with_table_range() {
    let cli = parse(&[
        "slides",
        "table-merge-cells",
        "presentation-123",
        "table-1",
        "--start-row",
        "1",
        "--start-column",
        "2",
        "--row-span",
        "2",
        "--column-span",
        "3",
    ])
    .unwrap();
    match cli.command {
        Command::Slides {
            command:
                SlidesCommand::TableMergeCells {
                    presentation_id,
                    table_id,
                    start_row,
                    start_column,
                    row_span,
                    column_span,
                },
        } => {
            assert_eq!(presentation_id, "presentation-123");
            assert_eq!(table_id, "table-1");
            assert_eq!(start_row, 1);
            assert_eq!(start_column, 2);
            assert_eq!(row_span, 2);
            assert_eq!(column_span, 3);
        }
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn slides_table_merge_cells_rejects_zero_span() {
    assert!(parse(&[
        "slides",
        "table-merge-cells",
        "presentation-123",
        "table-1",
        "--start-row",
        "0",
        "--start-column",
        "0",
        "--row-span",
        "0",
        "--column-span",
        "2",
    ])
    .is_err());
}

#[test]
fn slides_table_unmerge_cells_with_table_range() {
    let cli = parse(&[
        "slides",
        "table-unmerge-cells",
        "presentation-123",
        "table-1",
        "--start-row",
        "1",
        "--start-column",
        "2",
        "--row-span",
        "2",
        "--column-span",
        "3",
    ])
    .unwrap();
    match cli.command {
        Command::Slides {
            command:
                SlidesCommand::TableUnmergeCells {
                    presentation_id,
                    table_id,
                    start_row,
                    start_column,
                    row_span,
                    column_span,
                },
        } => {
            assert_eq!(presentation_id, "presentation-123");
            assert_eq!(table_id, "table-1");
            assert_eq!(start_row, 1);
            assert_eq!(start_column, 2);
            assert_eq!(row_span, 2);
            assert_eq!(column_span, 3);
        }
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn slides_table_unmerge_cells_rejects_zero_span() {
    assert!(parse(&[
        "slides",
        "table-unmerge-cells",
        "presentation-123",
        "table-1",
        "--start-row",
        "0",
        "--start-column",
        "0",
        "--row-span",
        "0",
        "--column-span",
        "2",
    ])
    .is_err());
}

#[test]
fn slides_shape_with_flags() {
    let cli = parse(&[
        "slides",
        "shape",
        "presentation-123",
        "--page-id",
        "slide-1",
        "--type",
        "round-rectangle",
        "--object-id",
        "shape-1",
        "--x",
        "48",
        "--y",
        "96",
        "--width",
        "300",
        "--height",
        "180",
    ])
    .unwrap();
    match cli.command {
        Command::Slides {
            command:
                SlidesCommand::Shape {
                    presentation_id,
                    page_id,
                    shape_type,
                    object_id,
                    x,
                    y,
                    width,
                    height,
                },
        } => {
            assert_eq!(presentation_id, "presentation-123");
            assert_eq!(page_id, "slide-1");
            assert_eq!(shape_type, SlidesShapeType::RoundRectangle);
            assert_eq!(object_id.as_deref(), Some("shape-1"));
            assert_eq!(x, 48.0);
            assert_eq!(y, 96.0);
            assert_eq!(width, 300.0);
            assert_eq!(height, 180.0);
        }
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn slides_line_with_flags() {
    let cli = parse(&[
        "slides",
        "line",
        "presentation-123",
        "--page-id",
        "slide-1",
        "--category",
        "curved",
        "--object-id",
        "line-1",
        "--x",
        "48",
        "--y",
        "96",
        "--width",
        "300",
        "--height",
        "120",
    ])
    .unwrap();
    match cli.command {
        Command::Slides {
            command:
                SlidesCommand::Line {
                    presentation_id,
                    page_id,
                    category,
                    object_id,
                    x,
                    y,
                    width,
                    height,
                },
        } => {
            assert_eq!(presentation_id, "presentation-123");
            assert_eq!(page_id, "slide-1");
            assert_eq!(category, SlidesLineCategory::Curved);
            assert_eq!(object_id.as_deref(), Some("line-1"));
            assert_eq!(x, 48.0);
            assert_eq!(y, 96.0);
            assert_eq!(width, 300.0);
            assert_eq!(height, 120.0);
        }
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn slides_replace_text_with_flags() {
    let cli = parse(&[
        "slides",
        "replace-text",
        "presentation-123",
        "--find",
        "{{title}}",
        "--replace",
        "Quarterly plan",
        "--match-case",
        "--page-id",
        "slide-1",
        "--page-id",
        "slide-2",
    ])
    .unwrap();
    match cli.command {
        Command::Slides {
            command:
                SlidesCommand::ReplaceText {
                    presentation_id,
                    find,
                    replacement,
                    match_case,
                    page_ids,
                },
        } => {
            assert_eq!(presentation_id, "presentation-123");
            assert_eq!(find, "{{title}}");
            assert_eq!(replacement, "Quarterly plan");
            assert!(match_case);
            assert_eq!(page_ids, vec!["slide-1", "slide-2"]);
        }
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn slides_slide_create_with_flags() {
    let cli = parse(&[
        "slides",
        "slide",
        "create",
        "presentation-123",
        "--object-id",
        "slide-2",
        "--insertion-index",
        "1",
        "--layout",
        "title-and-body",
    ])
    .unwrap();
    match cli.command {
        Command::Slides {
            command:
                SlidesCommand::Slide {
                    command:
                        SlidesSlideCommand::Create {
                            presentation_id,
                            object_id,
                            insertion_index,
                            layout,
                        },
                },
        } => {
            assert_eq!(presentation_id, "presentation-123");
            assert_eq!(object_id.as_deref(), Some("slide-2"));
            assert_eq!(insertion_index, Some(1));
            assert_eq!(layout, SlidesPredefinedLayout::TitleAndBody);
        }
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn slides_slide_move_with_repeated_page_ids() {
    let cli = parse(&[
        "slides",
        "slide",
        "move",
        "presentation-123",
        "--page-id",
        "slide-2",
        "--page-id",
        "slide-3",
        "--insertion-index",
        "1",
    ])
    .unwrap();
    match cli.command {
        Command::Slides {
            command:
                SlidesCommand::Slide {
                    command:
                        SlidesSlideCommand::Move {
                            presentation_id,
                            page_ids,
                            insertion_index,
                        },
                },
        } => {
            assert_eq!(presentation_id, "presentation-123");
            assert_eq!(page_ids, vec!["slide-2", "slide-3"]);
            assert_eq!(insertion_index, 1);
        }
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn slides_slide_move_requires_page_id() {
    assert!(parse(&[
        "slides",
        "slide",
        "move",
        "presentation-123",
        "--insertion-index",
        "1",
    ])
    .is_err());
}

#[test]
fn slides_slide_delete_with_page_id() {
    let cli = parse(&["slides", "slide", "delete", "presentation-123", "slide-2"]).unwrap();
    match cli.command {
        Command::Slides {
            command:
                SlidesCommand::Slide {
                    command:
                        SlidesSlideCommand::Delete {
                            presentation_id,
                            page_id,
                        },
                },
        } => {
            assert_eq!(presentation_id, "presentation-123");
            assert_eq!(page_id, "slide-2");
        }
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn slides_slide_background_with_color() {
    let cli = parse(&[
        "slides",
        "slide",
        "background",
        "presentation-123",
        "slide-2",
        "--color",
        "#fbbc04",
    ])
    .unwrap();
    match cli.command {
        Command::Slides {
            command:
                SlidesCommand::Slide {
                    command:
                        SlidesSlideCommand::Background {
                            presentation_id,
                            page_id,
                            color,
                        },
                },
        } => {
            assert_eq!(presentation_id, "presentation-123");
            assert_eq!(page_id, "slide-2");
            assert_eq!(color, "#fbbc04");
        }
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn slides_object_delete_with_object_id() {
    let cli = parse(&["slides", "object", "delete", "presentation-123", "box-1"]).unwrap();
    match cli.command {
        Command::Slides {
            command:
                SlidesCommand::Object {
                    command:
                        SlidesObjectCommand::Delete {
                            presentation_id,
                            object_id,
                        },
                },
        } => {
            assert_eq!(presentation_id, "presentation-123");
            assert_eq!(object_id, "box-1");
        }
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn slides_object_move_with_transform_flags() {
    let cli = parse(&[
        "slides",
        "object",
        "move",
        "presentation-123",
        "box-1",
        "--x",
        "120",
        "--y",
        "240",
        "--scale-x",
        "1.5",
        "--scale-y",
        "0.75",
    ])
    .unwrap();
    match cli.command {
        Command::Slides {
            command:
                SlidesCommand::Object {
                    command:
                        SlidesObjectCommand::Move {
                            presentation_id,
                            object_id,
                            x,
                            y,
                            scale_x,
                            scale_y,
                        },
                },
        } => {
            assert_eq!(presentation_id, "presentation-123");
            assert_eq!(object_id, "box-1");
            assert_eq!(x, 120.0);
            assert_eq!(y, 240.0);
            assert_eq!(scale_x, 1.5);
            assert_eq!(scale_y, 0.75);
        }
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn slides_object_order_with_repeated_object_ids() {
    let cli = parse(&[
        "slides",
        "object",
        "order",
        "presentation-123",
        "--object-id",
        "box-1",
        "--object-id",
        "image-1",
        "--operation",
        "bring-to-front",
    ])
    .unwrap();
    match cli.command {
        Command::Slides {
            command:
                SlidesCommand::Object {
                    command:
                        SlidesObjectCommand::Order {
                            presentation_id,
                            object_ids,
                            operation,
                        },
                },
        } => {
            assert_eq!(presentation_id, "presentation-123");
            assert_eq!(object_ids, vec!["box-1", "image-1"]);
            assert_eq!(operation, SlidesZOrderOperation::BringToFront);
        }
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn slides_object_order_requires_object_id() {
    assert!(parse(&[
        "slides",
        "object",
        "order",
        "presentation-123",
        "--operation",
        "send-to-back",
    ])
    .is_err());
}

#[test]
fn slides_object_group_with_repeated_object_ids() {
    let cli = parse(&[
        "slides",
        "object",
        "group",
        "presentation-123",
        "--object-id",
        "box-1",
        "--object-id",
        "image-1",
        "--group-id",
        "group-1",
    ])
    .unwrap();
    match cli.command {
        Command::Slides {
            command:
                SlidesCommand::Object {
                    command:
                        SlidesObjectCommand::Group {
                            presentation_id,
                            object_ids,
                            group_id,
                        },
                },
        } => {
            assert_eq!(presentation_id, "presentation-123");
            assert_eq!(object_ids, vec!["box-1", "image-1"]);
            assert_eq!(group_id.as_deref(), Some("group-1"));
        }
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn slides_object_group_requires_at_least_two_object_ids() {
    assert!(parse(&["slides", "object", "group", "presentation-123",]).is_err());
}

#[test]
fn slides_object_ungroup_with_repeated_object_ids() {
    let cli = parse(&[
        "slides",
        "object",
        "ungroup",
        "presentation-123",
        "--object-id",
        "group-1",
        "--object-id",
        "group-2",
    ])
    .unwrap();
    match cli.command {
        Command::Slides {
            command:
                SlidesCommand::Object {
                    command:
                        SlidesObjectCommand::Ungroup {
                            presentation_id,
                            object_ids,
                        },
                },
        } => {
            assert_eq!(presentation_id, "presentation-123");
            assert_eq!(object_ids, vec!["group-1", "group-2"]);
        }
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn slides_object_ungroup_requires_object_id() {
    assert!(parse(&["slides", "object", "ungroup", "presentation-123"]).is_err());
}

#[test]
fn slides_object_style_with_shape_properties() {
    let cli = parse(&[
        "slides",
        "object",
        "style",
        "presentation-123",
        "shape-1",
        "--fill-color",
        "#1a73e8",
        "--outline-color",
        "202124",
        "--outline-weight",
        "2",
    ])
    .unwrap();
    match cli.command {
        Command::Slides {
            command:
                SlidesCommand::Object {
                    command:
                        SlidesObjectCommand::Style {
                            presentation_id,
                            object_id,
                            fill_color,
                            outline_color,
                            outline_weight,
                        },
                },
        } => {
            assert_eq!(presentation_id, "presentation-123");
            assert_eq!(object_id, "shape-1");
            assert_eq!(fill_color.as_deref(), Some("#1a73e8"));
            assert_eq!(outline_color.as_deref(), Some("202124"));
            assert_eq!(outline_weight, Some(2.0));
        }
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn slides_object_line_style_with_line_properties() {
    let cli = parse(&[
        "slides",
        "object",
        "line-style",
        "presentation-123",
        "line-1",
        "--color",
        "#1a73e8",
        "--weight",
        "3",
    ])
    .unwrap();
    match cli.command {
        Command::Slides {
            command:
                SlidesCommand::Object {
                    command:
                        SlidesObjectCommand::LineStyle {
                            presentation_id,
                            object_id,
                            color,
                            weight,
                        },
                },
        } => {
            assert_eq!(presentation_id, "presentation-123");
            assert_eq!(object_id, "line-1");
            assert_eq!(color.as_deref(), Some("#1a73e8"));
            assert_eq!(weight, Some(3.0));
        }
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn slides_object_text_style_with_flags() {
    let cli = parse(&[
        "slides",
        "object",
        "text-style",
        "presentation-123",
        "shape-1",
        "--color",
        "#1a73e8",
        "--font-family",
        "Georgia",
        "--font-size",
        "18",
        "--bold",
        "--italic",
        "false",
        "--underline",
        "--start-index",
        "2",
        "--end-index",
        "12",
    ])
    .unwrap();
    match cli.command {
        Command::Slides {
            command:
                SlidesCommand::Object {
                    command:
                        SlidesObjectCommand::TextStyle {
                            presentation_id,
                            object_id,
                            color,
                            font_family,
                            font_size,
                            bold,
                            italic,
                            underline,
                            start_index,
                            end_index,
                        },
                },
        } => {
            assert_eq!(presentation_id, "presentation-123");
            assert_eq!(object_id, "shape-1");
            assert_eq!(color.as_deref(), Some("#1a73e8"));
            assert_eq!(font_family.as_deref(), Some("Georgia"));
            assert_eq!(font_size, Some(18.0));
            assert_eq!(bold, Some(true));
            assert_eq!(italic, Some(false));
            assert_eq!(underline, Some(true));
            assert_eq!(start_index, Some(2));
            assert_eq!(end_index, Some(12));
        }
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn slides_object_insert_text_with_flags() {
    let cli = parse(&[
        "slides",
        "object",
        "insert-text",
        "presentation-123",
        "shape-1",
        "--text",
        "Quarterly plan",
        "--index",
        "3",
    ])
    .unwrap();
    match cli.command {
        Command::Slides {
            command:
                SlidesCommand::Object {
                    command:
                        SlidesObjectCommand::InsertText {
                            presentation_id,
                            object_id,
                            text,
                            index,
                        },
                },
        } => {
            assert_eq!(presentation_id, "presentation-123");
            assert_eq!(object_id, "shape-1");
            assert_eq!(text, "Quarterly plan");
            assert_eq!(index, 3);
        }
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn slides_object_delete_text_with_range_flags() {
    let cli = parse(&[
        "slides",
        "object",
        "delete-text",
        "presentation-123",
        "shape-1",
        "--start-index",
        "3",
        "--end-index",
        "12",
    ])
    .unwrap();
    match cli.command {
        Command::Slides {
            command:
                SlidesCommand::Object {
                    command:
                        SlidesObjectCommand::DeleteText {
                            presentation_id,
                            object_id,
                            all,
                            start_index,
                            end_index,
                        },
                },
        } => {
            assert_eq!(presentation_id, "presentation-123");
            assert_eq!(object_id, "shape-1");
            assert!(!all);
            assert_eq!(start_index, Some(3));
            assert_eq!(end_index, Some(12));
        }
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn slides_object_alt_text_with_flags() {
    let cli = parse(&[
        "slides",
        "object",
        "alt-text",
        "presentation-123",
        "image-1",
        "--title",
        "Pipeline chart",
        "--description",
        "Bar chart showing qualified pipeline by stage",
    ])
    .unwrap();
    match cli.command {
        Command::Slides {
            command:
                SlidesCommand::Object {
                    command:
                        SlidesObjectCommand::AltText {
                            presentation_id,
                            object_id,
                            title,
                            description,
                        },
                },
        } => {
            assert_eq!(presentation_id, "presentation-123");
            assert_eq!(object_id, "image-1");
            assert_eq!(title.as_deref(), Some("Pipeline chart"));
            assert_eq!(
                description.as_deref(),
                Some("Bar chart showing qualified pipeline by stage")
            );
        }
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn slides_slide_duplicate_with_flags() {
    let cli = parse(&[
        "slides",
        "slide",
        "duplicate",
        "presentation-123",
        "slide-1",
        "--object-id",
        "slide-2",
        "--insertion-index",
        "1",
    ])
    .unwrap();
    match cli.command {
        Command::Slides {
            command:
                SlidesCommand::Slide {
                    command:
                        SlidesSlideCommand::Duplicate {
                            presentation_id,
                            page_id,
                            object_id,
                            insertion_index,
                        },
                },
        } => {
            assert_eq!(presentation_id, "presentation-123");
            assert_eq!(page_id, "slide-1");
            assert_eq!(object_id.as_deref(), Some("slide-2"));
            assert_eq!(insertion_index, Some(1));
        }
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn slides_slide_duplicate_requires_object_id_for_insertion_index() {
    assert!(parse(&[
        "slides",
        "slide",
        "duplicate",
        "presentation-123",
        "slide-1",
        "--insertion-index",
        "1",
    ])
    .is_err());
}

#[test]
fn slides_get_with_json_flag() {
    let cli = parse(&["slides", "get", "presentation-123", "--json"]).unwrap();
    match cli.command {
        Command::Slides {
            command:
                SlidesCommand::Get {
                    presentation_id,
                    fields,
                    json,
                },
        } => {
            assert_eq!(presentation_id, "presentation-123");
            assert!(fields.is_none());
            assert!(json);
        }
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn slides_slide_create_rejects_negative_insertion_index() {
    assert!(parse(&[
        "slides",
        "slide",
        "create",
        "presentation-123",
        "--insertion-index",
        "-1",
    ])
    .is_err());
}

#[test]
fn calendar_event_create_with_json_body_path() {
    let cli = parse(&[
        "calendar",
        "events",
        "create",
        "primary",
        "--event",
        "event.json",
    ])
    .unwrap();
    match cli.command {
        Command::Calendar {
            command:
                CalendarCommand::Events {
                    command:
                        CalendarEventsCommand::Create {
                            calendar_id, event, ..
                        },
                },
        } => {
            assert_eq!(calendar_id, "primary");
            assert_eq!(event.as_deref(), Some("event.json"));
        }
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn calendar_event_get_with_json_flag() {
    let cli = parse(&[
        "calendar",
        "events",
        "get",
        "primary",
        "event-123",
        "--json",
    ])
    .unwrap();
    match cli.command {
        Command::Calendar {
            command:
                CalendarCommand::Events {
                    command:
                        CalendarEventsCommand::Get {
                            calendar_id,
                            event_id,
                            json,
                        },
                },
        } => {
            assert_eq!(calendar_id, "primary");
            assert_eq!(event_id, "event-123");
            assert!(json);
        }
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn calendar_event_create_with_flags() {
    let cli = parse(&[
        "calendar",
        "events",
        "create",
        "primary",
        "--summary",
        "Planning",
        "--start",
        "2026-07-09T09:00:00+07:00",
        "--end",
        "2026-07-09T09:30:00+07:00",
        "--time-zone",
        "Asia/Bangkok",
        "--location",
        "Office",
        "--color-id",
        "5",
        "--attendee",
        "teammate@example.com",
        "--attendee",
        "lead@example.com",
        "--recurrence",
        "RRULE:FREQ=WEEKLY;COUNT=4",
        "--reminder",
        "popup:10",
        "--reminder",
        "email:60",
        "--google-meet",
        "--meet-request-id",
        "meet-request-1",
        "--send-updates",
        "all",
    ])
    .unwrap();
    match cli.command {
        Command::Calendar {
            command:
                CalendarCommand::Events {
                    command:
                        CalendarEventsCommand::Create {
                            calendar_id,
                            event,
                            summary,
                            start,
                            end,
                            time_zone,
                            location,
                            color_id,
                            attendee,
                            recurrence,
                            reminder,
                            no_reminders,
                            google_meet,
                            meet_request_id,
                            send_updates,
                            ..
                        },
                },
        } => {
            assert_eq!(calendar_id, "primary");
            assert_eq!(event, None);
            assert_eq!(summary.as_deref(), Some("Planning"));
            assert_eq!(start.as_deref(), Some("2026-07-09T09:00:00+07:00"));
            assert_eq!(end.as_deref(), Some("2026-07-09T09:30:00+07:00"));
            assert_eq!(time_zone.as_deref(), Some("Asia/Bangkok"));
            assert_eq!(location.as_deref(), Some("Office"));
            assert_eq!(color_id.as_deref(), Some("5"));
            assert_eq!(
                attendee,
                vec![
                    "teammate@example.com".to_string(),
                    "lead@example.com".to_string()
                ]
            );
            assert_eq!(recurrence, vec!["RRULE:FREQ=WEEKLY;COUNT=4".to_string()]);
            assert_eq!(
                reminder,
                vec!["popup:10".to_string(), "email:60".to_string()]
            );
            assert!(!no_reminders);
            assert!(google_meet);
            assert_eq!(meet_request_id.as_deref(), Some("meet-request-1"));
            assert!(matches!(send_updates, Some(CalendarSendUpdates::All)));
        }
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn calendar_event_create_rejects_mixed_json_body_and_flags() {
    let err = parse(&[
        "calendar",
        "events",
        "create",
        "primary",
        "--event",
        "event.json",
        "--summary",
        "Planning",
    ])
    .unwrap_err();

    assert!(err.to_string().contains("cannot be used with"));
}

#[test]
fn calendar_event_create_rejects_meet_request_id_without_google_meet() {
    assert!(parse(&[
        "calendar",
        "events",
        "create",
        "primary",
        "--summary",
        "Planning",
        "--start",
        "2026-07-09T09:00:00+07:00",
        "--end",
        "2026-07-09T09:30:00+07:00",
        "--meet-request-id",
        "meet-request-1",
    ])
    .is_err());
}

#[test]
fn calendar_event_import_with_flags() {
    let cli = parse(&[
        "calendar",
        "events",
        "import",
        "primary",
        "--summary",
        "Imported planning",
        "--start",
        "2026-07-09T09:00:00+07:00",
        "--end",
        "2026-07-09T09:30:00+07:00",
        "--time-zone",
        "Asia/Bangkok",
        "--attendee",
        "teammate@example.com",
        "--recurrence",
        "RRULE:FREQ=WEEKLY;COUNT=4",
        "--reminder",
        "popup:10",
    ])
    .unwrap();
    match cli.command {
        Command::Calendar {
            command:
                CalendarCommand::Events {
                    command:
                        CalendarEventsCommand::Import {
                            calendar_id,
                            event,
                            summary,
                            start,
                            end,
                            time_zone,
                            attendee,
                            recurrence,
                            reminder,
                            ..
                        },
                },
        } => {
            assert_eq!(calendar_id, "primary");
            assert_eq!(event, None);
            assert_eq!(summary.as_deref(), Some("Imported planning"));
            assert_eq!(start.as_deref(), Some("2026-07-09T09:00:00+07:00"));
            assert_eq!(end.as_deref(), Some("2026-07-09T09:30:00+07:00"));
            assert_eq!(time_zone.as_deref(), Some("Asia/Bangkok"));
            assert_eq!(attendee, vec!["teammate@example.com".to_string()]);
            assert_eq!(recurrence, vec!["RRULE:FREQ=WEEKLY;COUNT=4".to_string()]);
            assert_eq!(reminder, vec!["popup:10".to_string()]);
        }
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn calendar_event_import_rejects_mixed_json_body_and_flags() {
    let err = parse(&[
        "calendar",
        "events",
        "import",
        "primary",
        "--event",
        "event.json",
        "--summary",
        "Planning",
    ])
    .unwrap_err();

    assert!(err.to_string().contains("cannot be used with"));
}

#[test]
fn calendar_event_update_with_flags() {
    let cli = parse(&[
        "calendar",
        "events",
        "update",
        "primary",
        "event-123",
        "--summary",
        "Planning moved",
        "--start",
        "2026-07-09T10:00:00+07:00",
        "--end",
        "2026-07-09T10:30:00+07:00",
        "--time-zone",
        "Asia/Bangkok",
        "--location",
        "Office",
        "--color-id",
        "7",
        "--attendee",
        "teammate@example.com",
        "--recurrence",
        "RRULE:FREQ=DAILY;COUNT=3",
        "--no-reminders",
        "--send-updates",
        "external-only",
    ])
    .unwrap();
    match cli.command {
        Command::Calendar {
            command:
                CalendarCommand::Events {
                    command:
                        CalendarEventsCommand::Update {
                            calendar_id,
                            event_id,
                            event,
                            summary,
                            start,
                            end,
                            time_zone,
                            location,
                            color_id,
                            attendee,
                            recurrence,
                            no_reminders,
                            send_updates,
                            ..
                        },
                },
        } => {
            assert_eq!(calendar_id, "primary");
            assert_eq!(event_id, "event-123");
            assert_eq!(event, None);
            assert_eq!(summary.as_deref(), Some("Planning moved"));
            assert_eq!(start.as_deref(), Some("2026-07-09T10:00:00+07:00"));
            assert_eq!(end.as_deref(), Some("2026-07-09T10:30:00+07:00"));
            assert_eq!(time_zone.as_deref(), Some("Asia/Bangkok"));
            assert_eq!(location.as_deref(), Some("Office"));
            assert_eq!(color_id.as_deref(), Some("7"));
            assert_eq!(attendee, vec!["teammate@example.com".to_string()]);
            assert_eq!(recurrence, vec!["RRULE:FREQ=DAILY;COUNT=3".to_string()]);
            assert!(no_reminders);
            assert!(matches!(
                send_updates,
                Some(CalendarSendUpdates::ExternalOnly)
            ));
        }
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn calendar_event_update_rejects_mixed_json_body_and_flags() {
    let err = parse(&[
        "calendar",
        "events",
        "update",
        "primary",
        "event-123",
        "--event",
        "event.json",
        "--summary",
        "Planning",
    ])
    .unwrap_err();

    assert!(err.to_string().contains("cannot be used with"));
}

#[test]
fn calendar_event_patch_with_flags() {
    let cli = parse(&[
        "calendar",
        "events",
        "patch",
        "primary",
        "event-123",
        "--summary",
        "Planning renamed",
        "--location",
        "Office",
        "--color-id",
        "9",
        "--recurrence",
        "RRULE:FREQ=MONTHLY;COUNT=2",
        "--reminder",
        "popup:5",
        "--send-updates",
        "none",
    ])
    .unwrap();
    match cli.command {
        Command::Calendar {
            command:
                CalendarCommand::Events {
                    command:
                        CalendarEventsCommand::Patch {
                            calendar_id,
                            event_id,
                            event,
                            summary,
                            location,
                            color_id,
                            recurrence,
                            reminder,
                            send_updates,
                            ..
                        },
                },
        } => {
            assert_eq!(calendar_id, "primary");
            assert_eq!(event_id, "event-123");
            assert_eq!(event, None);
            assert_eq!(summary.as_deref(), Some("Planning renamed"));
            assert_eq!(location.as_deref(), Some("Office"));
            assert_eq!(color_id.as_deref(), Some("9"));
            assert_eq!(recurrence, vec!["RRULE:FREQ=MONTHLY;COUNT=2".to_string()]);
            assert_eq!(reminder, vec!["popup:5".to_string()]);
            assert!(matches!(send_updates, Some(CalendarSendUpdates::None)));
        }
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn calendar_event_patch_rejects_mixed_json_body_and_flags() {
    let err = parse(&[
        "calendar",
        "events",
        "patch",
        "primary",
        "event-123",
        "--event",
        "event.json",
        "--summary",
        "Planning",
    ])
    .unwrap_err();

    assert!(err.to_string().contains("cannot be used with"));
}

#[test]
fn calendar_event_move_with_destination() {
    let cli = parse(&[
        "calendar",
        "events",
        "move",
        "primary",
        "event-123",
        "--destination",
        "team@example.com",
    ])
    .unwrap();
    match cli.command {
        Command::Calendar {
            command:
                CalendarCommand::Events {
                    command:
                        CalendarEventsCommand::Move {
                            source_calendar_id,
                            event_id,
                            destination,
                        },
                },
        } => {
            assert_eq!(source_calendar_id, "primary");
            assert_eq!(event_id, "event-123");
            assert_eq!(destination, "team@example.com");
        }
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn calendar_event_quick_add_with_text_and_send_updates() {
    let cli = parse(&[
        "calendar",
        "events",
        "quick-add",
        "primary",
        "Lunch with Sam tomorrow at noon",
        "--send-updates",
        "external-only",
    ])
    .unwrap();
    match cli.command {
        Command::Calendar {
            command:
                CalendarCommand::Events {
                    command:
                        CalendarEventsCommand::QuickAdd {
                            calendar_id,
                            text,
                            send_updates,
                        },
                },
        } => {
            assert_eq!(calendar_id, "primary");
            assert_eq!(text, "Lunch with Sam tomorrow at noon");
            assert!(matches!(
                send_updates,
                Some(CalendarSendUpdates::ExternalOnly)
            ));
        }
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn calendar_event_delete_with_send_updates() {
    let cli = parse(&[
        "calendar",
        "events",
        "delete",
        "primary",
        "event-123",
        "--send-updates",
        "all",
    ])
    .unwrap();
    match cli.command {
        Command::Calendar {
            command:
                CalendarCommand::Events {
                    command:
                        CalendarEventsCommand::Delete {
                            calendar_id,
                            event_id,
                            send_updates,
                        },
                },
        } => {
            assert_eq!(calendar_id, "primary");
            assert_eq!(event_id, "event-123");
            assert!(matches!(send_updates, Some(CalendarSendUpdates::All)));
        }
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn calendar_freebusy_with_flags() {
    let cli = parse(&[
        "calendar",
        "freebusy",
        "--time-min",
        "2026-07-09T09:00:00Z",
        "--time-max",
        "2026-07-09T17:00:00Z",
        "--calendar",
        "primary",
        "--calendar",
        "team@example.com",
        "--time-zone",
        "Asia/Bangkok",
        "--group-expansion-max",
        "10",
        "--calendar-expansion-max",
        "20",
        "--json",
    ])
    .unwrap();
    match cli.command {
        Command::Calendar {
            command:
                CalendarCommand::Freebusy {
                    time_min,
                    time_max,
                    calendars,
                    time_zone,
                    group_expansion_max,
                    calendar_expansion_max,
                    json,
                },
        } => {
            assert_eq!(time_min, "2026-07-09T09:00:00Z");
            assert_eq!(time_max, "2026-07-09T17:00:00Z");
            assert_eq!(
                calendars,
                vec!["primary".to_string(), "team@example.com".to_string()]
            );
            assert_eq!(time_zone.as_deref(), Some("Asia/Bangkok"));
            assert_eq!(group_expansion_max, Some(10));
            assert_eq!(calendar_expansion_max, Some(20));
            assert!(json);
        }
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn calendar_calendars_list_with_flags() {
    let cli = parse(&[
        "calendar",
        "calendars",
        "list",
        "--limit",
        "10",
        "--all",
        "--json",
    ])
    .unwrap();
    match cli.command {
        Command::Calendar {
            command:
                CalendarCommand::Calendars {
                    command: CalendarCalendarsCommand::List { limit, all, json },
                },
        } => {
            assert_eq!(limit, Some(10));
            assert!(all);
            assert!(json);
        }
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn calendar_calendars_create_with_metadata_flags() {
    let cli = parse(&[
        "calendar",
        "calendars",
        "create",
        "--summary",
        "Team Launches",
        "--description",
        "Launch planning calendar",
        "--location",
        "Bangkok",
        "--time-zone",
        "Asia/Bangkok",
    ])
    .unwrap();
    match cli.command {
        Command::Calendar {
            command:
                CalendarCommand::Calendars {
                    command:
                        CalendarCalendarsCommand::Create {
                            summary,
                            description,
                            location,
                            time_zone,
                        },
                },
        } => {
            assert_eq!(summary, "Team Launches");
            assert_eq!(description.as_deref(), Some("Launch planning calendar"));
            assert_eq!(location.as_deref(), Some("Bangkok"));
            assert_eq!(time_zone.as_deref(), Some("Asia/Bangkok"));
        }
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn calendar_calendars_update_with_metadata_flags() {
    let cli = parse(&[
        "calendar",
        "calendars",
        "update",
        "team-launches@example.com",
        "--summary",
        "Team Launches Updated",
        "--description",
        "Launch planning and retros",
        "--location",
        "Bangkok",
        "--time-zone",
        "Asia/Bangkok",
    ])
    .unwrap();
    match cli.command {
        Command::Calendar {
            command:
                CalendarCommand::Calendars {
                    command:
                        CalendarCalendarsCommand::Update {
                            calendar_id,
                            summary,
                            description,
                            location,
                            time_zone,
                        },
                },
        } => {
            assert_eq!(calendar_id, "team-launches@example.com");
            assert_eq!(summary, "Team Launches Updated");
            assert_eq!(description.as_deref(), Some("Launch planning and retros"));
            assert_eq!(location.as_deref(), Some("Bangkok"));
            assert_eq!(time_zone.as_deref(), Some("Asia/Bangkok"));
        }
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn calendar_calendars_patch_with_metadata_flags() {
    let cli = parse(&[
        "calendar",
        "calendars",
        "patch",
        "team-launches@example.com",
        "--description",
        "Launch planning and retros",
        "--time-zone",
        "Asia/Bangkok",
    ])
    .unwrap();
    match cli.command {
        Command::Calendar {
            command:
                CalendarCommand::Calendars {
                    command:
                        CalendarCalendarsCommand::Patch {
                            calendar_id,
                            summary,
                            description,
                            location,
                            time_zone,
                        },
                },
        } => {
            assert_eq!(calendar_id, "team-launches@example.com");
            assert_eq!(summary, None);
            assert_eq!(description.as_deref(), Some("Launch planning and retros"));
            assert_eq!(location, None);
            assert_eq!(time_zone.as_deref(), Some("Asia/Bangkok"));
        }
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn calendar_calendars_delete_parses_calendar_id() {
    let cli = parse(&[
        "calendar",
        "calendars",
        "delete",
        "team-launches@example.com",
    ])
    .unwrap();
    match cli.command {
        Command::Calendar {
            command:
                CalendarCommand::Calendars {
                    command: CalendarCalendarsCommand::Delete { calendar_id },
                },
        } => {
            assert_eq!(calendar_id, "team-launches@example.com");
        }
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn calendar_calendars_list_entry_add_with_flags() {
    let cli = parse(&[
        "calendar",
        "calendars",
        "list-entry",
        "add",
        "team-launches@example.com",
        "--summary-override",
        "Launches",
        "--color-id",
        "2",
        "--hidden",
        "false",
        "--selected",
        "true",
        "--default-reminder",
        "popup:10",
        "--json",
    ])
    .unwrap();
    match cli.command {
        Command::Calendar {
            command:
                CalendarCommand::Calendars {
                    command:
                        CalendarCalendarsCommand::ListEntry {
                            command:
                                CalendarListEntryCommand::Add {
                                    calendar_id,
                                    summary_override,
                                    color_id,
                                    hidden,
                                    selected,
                                    default_reminder,
                                    json,
                                },
                        },
                },
        } => {
            assert_eq!(calendar_id, "team-launches@example.com");
            assert_eq!(summary_override.as_deref(), Some("Launches"));
            assert_eq!(color_id.as_deref(), Some("2"));
            assert_eq!(hidden, Some(false));
            assert_eq!(selected, Some(true));
            assert_eq!(default_reminder, vec!["popup:10"]);
            assert!(json);
        }
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn calendar_calendars_list_entry_patch_with_flags() {
    let cli = parse(&[
        "calendar",
        "calendars",
        "list-entry",
        "patch",
        "primary",
        "--summary-override",
        "Focus",
        "--color-id",
        "2",
        "--hidden",
        "false",
        "--selected",
        "true",
        "--default-reminder",
        "popup:10",
        "--json",
    ])
    .unwrap();
    match cli.command {
        Command::Calendar {
            command:
                CalendarCommand::Calendars {
                    command:
                        CalendarCalendarsCommand::ListEntry {
                            command:
                                CalendarListEntryCommand::Patch {
                                    calendar_id,
                                    summary_override,
                                    color_id,
                                    hidden,
                                    selected,
                                    default_reminder,
                                    clear_default_reminders,
                                    json,
                                },
                        },
                },
        } => {
            assert_eq!(calendar_id, "primary");
            assert_eq!(summary_override.as_deref(), Some("Focus"));
            assert_eq!(color_id.as_deref(), Some("2"));
            assert_eq!(hidden, Some(false));
            assert_eq!(selected, Some(true));
            assert_eq!(default_reminder, vec!["popup:10"]);
            assert!(!clear_default_reminders);
            assert!(json);
        }
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn calendar_calendars_list_entry_update_with_flags() {
    let cli = parse(&[
        "calendar",
        "calendars",
        "list-entry",
        "update",
        "primary",
        "--summary-override",
        "Focus",
        "--color-id",
        "2",
        "--hidden",
        "false",
        "--selected",
        "true",
        "--default-reminder",
        "popup:10",
        "--json",
    ])
    .unwrap();
    match cli.command {
        Command::Calendar {
            command:
                CalendarCommand::Calendars {
                    command:
                        CalendarCalendarsCommand::ListEntry {
                            command:
                                CalendarListEntryCommand::Update {
                                    calendar_id,
                                    summary_override,
                                    color_id,
                                    hidden,
                                    selected,
                                    default_reminder,
                                    clear_default_reminders,
                                    json,
                                },
                        },
                },
        } => {
            assert_eq!(calendar_id, "primary");
            assert_eq!(summary_override.as_deref(), Some("Focus"));
            assert_eq!(color_id.as_deref(), Some("2"));
            assert_eq!(hidden, Some(false));
            assert_eq!(selected, Some(true));
            assert_eq!(default_reminder, vec!["popup:10"]);
            assert!(!clear_default_reminders);
            assert!(json);
        }
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn calendar_calendars_list_entry_get_with_json() {
    let cli = parse(&[
        "calendar",
        "calendars",
        "list-entry",
        "get",
        "team-launches@example.com",
        "--json",
    ])
    .unwrap();
    match cli.command {
        Command::Calendar {
            command:
                CalendarCommand::Calendars {
                    command:
                        CalendarCalendarsCommand::ListEntry {
                            command: CalendarListEntryCommand::Get { calendar_id, json },
                        },
                },
        } => {
            assert_eq!(calendar_id, "team-launches@example.com");
            assert!(json);
        }
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn calendar_calendars_list_entry_delete_parses_calendar_id() {
    let cli = parse(&[
        "calendar",
        "calendars",
        "list-entry",
        "delete",
        "team-launches@example.com",
    ])
    .unwrap();
    match cli.command {
        Command::Calendar {
            command:
                CalendarCommand::Calendars {
                    command:
                        CalendarCalendarsCommand::ListEntry {
                            command: CalendarListEntryCommand::Delete { calendar_id },
                        },
                },
        } => {
            assert_eq!(calendar_id, "team-launches@example.com");
        }
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn calendar_acl_list_with_flags() {
    let cli = parse(&[
        "calendar",
        "acl",
        "list",
        "team-launches@example.com",
        "--limit",
        "10",
        "--all",
        "--json",
    ])
    .unwrap();
    match cli.command {
        Command::Calendar {
            command:
                CalendarCommand::Acl {
                    command:
                        CalendarAclCommand::List {
                            calendar_id,
                            limit,
                            all,
                            json,
                        },
                },
        } => {
            assert_eq!(calendar_id, "team-launches@example.com");
            assert_eq!(limit, Some(10));
            assert!(all);
            assert!(json);
        }
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn calendar_colors_get_with_json_flag() {
    let cli = parse(&["calendar", "colors", "get", "--json"]).unwrap();
    match cli.command {
        Command::Calendar {
            command:
                CalendarCommand::Colors {
                    command: CalendarColorsCommand::Get { json },
                },
        } => {
            assert!(json);
        }
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn calendar_acl_add_with_flags() {
    let cli = parse(&[
        "calendar",
        "acl",
        "add",
        "team-launches@example.com",
        "--scope",
        "user",
        "--value",
        "teammate@example.com",
        "--role",
        "writer",
        "--no-send-notifications",
        "--json",
    ])
    .unwrap();
    match cli.command {
        Command::Calendar {
            command:
                CalendarCommand::Acl {
                    command:
                        CalendarAclCommand::Add {
                            calendar_id,
                            scope,
                            value,
                            role,
                            no_send_notifications,
                            json,
                        },
                },
        } => {
            assert_eq!(calendar_id, "team-launches@example.com");
            assert_eq!(scope, CalendarAclScope::User);
            assert_eq!(value.as_deref(), Some("teammate@example.com"));
            assert_eq!(role, CalendarAclRole::Writer);
            assert!(no_send_notifications);
            assert!(json);
        }
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn calendar_acl_patch_with_role_and_json_flag() {
    let cli = parse(&[
        "calendar",
        "acl",
        "patch",
        "team-launches@example.com",
        "user:teammate@example.com",
        "--role",
        "reader",
        "--json",
    ])
    .unwrap();
    match cli.command {
        Command::Calendar {
            command:
                CalendarCommand::Acl {
                    command:
                        CalendarAclCommand::Patch {
                            calendar_id,
                            rule_id,
                            role,
                            json,
                        },
                },
        } => {
            assert_eq!(calendar_id, "team-launches@example.com");
            assert_eq!(rule_id, "user:teammate@example.com");
            assert_eq!(role, CalendarAclRole::Reader);
            assert!(json);
        }
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn calendar_acl_update_with_full_rule_flags() {
    let cli = parse(&[
        "calendar",
        "acl",
        "update",
        "team-launches@example.com",
        "user:teammate@example.com",
        "--scope",
        "user",
        "--value",
        "teammate@example.com",
        "--role",
        "writer",
        "--json",
    ])
    .unwrap();
    match cli.command {
        Command::Calendar {
            command:
                CalendarCommand::Acl {
                    command:
                        CalendarAclCommand::Update {
                            calendar_id,
                            rule_id,
                            scope,
                            value,
                            role,
                            json,
                        },
                },
        } => {
            assert_eq!(calendar_id, "team-launches@example.com");
            assert_eq!(rule_id, "user:teammate@example.com");
            assert_eq!(scope, CalendarAclScope::User);
            assert_eq!(value.as_deref(), Some("teammate@example.com"));
            assert_eq!(role, CalendarAclRole::Writer);
            assert!(json);
        }
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn calendar_acl_delete_with_rule_id() {
    let cli = parse(&[
        "calendar",
        "acl",
        "delete",
        "team-launches@example.com",
        "user:teammate@example.com",
    ])
    .unwrap();
    match cli.command {
        Command::Calendar {
            command:
                CalendarCommand::Acl {
                    command:
                        CalendarAclCommand::Delete {
                            calendar_id,
                            rule_id,
                        },
                },
        } => {
            assert_eq!(calendar_id, "team-launches@example.com");
            assert_eq!(rule_id, "user:teammate@example.com");
        }
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn calendar_acl_get_with_json_flag() {
    let cli = parse(&[
        "calendar",
        "acl",
        "get",
        "team-launches@example.com",
        "user:teammate@example.com",
        "--json",
    ])
    .unwrap();
    match cli.command {
        Command::Calendar {
            command:
                CalendarCommand::Acl {
                    command:
                        CalendarAclCommand::Get {
                            calendar_id,
                            rule_id,
                            json,
                        },
                },
        } => {
            assert_eq!(calendar_id, "team-launches@example.com");
            assert_eq!(rule_id, "user:teammate@example.com");
            assert!(json);
        }
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn sheets_get_with_google_query_flags() {
    let cli = parse(&[
        "sheets",
        "get",
        "spreadsheet-123",
        "--fields",
        "spreadsheetId,properties.title",
        "--include-grid-data",
        "--range",
        "Sheet1!A1:B2",
        "--range",
        "Summary!A:A",
    ])
    .unwrap();
    match cli.command {
        Command::Sheets {
            command:
                SheetsCommand::Get {
                    spreadsheet_id,
                    fields,
                    include_grid_data,
                    ranges,
                },
        } => {
            assert_eq!(spreadsheet_id, "spreadsheet-123");
            assert_eq!(fields.as_deref(), Some("spreadsheetId,properties.title"));
            assert!(include_grid_data);
            assert_eq!(ranges, vec!["Sheet1!A1:B2", "Summary!A:A"]);
        }
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn sheets_values_get_defaults_to_formatted_values() {
    let cli = parse(&["sheets", "values", "get", "spreadsheet-123", "Sheet1!A1:B2"]).unwrap();
    match cli.command {
        Command::Sheets {
            command:
                SheetsCommand::Values {
                    command:
                        SheetsValuesCommand::Get {
                            spreadsheet_id,
                            range,
                            ranges,
                            value_render_option,
                        },
                },
        } => {
            assert_eq!(spreadsheet_id, "spreadsheet-123");
            assert_eq!(range.as_deref(), Some("Sheet1!A1:B2"));
            assert!(ranges.is_empty());
            assert_eq!(value_render_option, SheetsValueRenderOption::FormattedValue);
        }
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn sheets_values_get_accepts_formula_render_option() {
    let cli = parse(&[
        "sheets",
        "values",
        "get",
        "spreadsheet-123",
        "Sheet1!C1:C3",
        "--value-render-option",
        "formula",
    ])
    .unwrap();
    match cli.command {
        Command::Sheets {
            command:
                SheetsCommand::Values {
                    command:
                        SheetsValuesCommand::Get {
                            spreadsheet_id,
                            range,
                            ranges,
                            value_render_option,
                        },
                },
        } => {
            assert_eq!(spreadsheet_id, "spreadsheet-123");
            assert_eq!(range.as_deref(), Some("Sheet1!C1:C3"));
            assert!(ranges.is_empty());
            assert_eq!(value_render_option, SheetsValueRenderOption::Formula);
        }
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn sheets_values_get_accepts_repeated_ranges_and_render_option() {
    let cli = parse(&[
        "sheets",
        "values",
        "get",
        "spreadsheet-123",
        "--range",
        "Sheet1!A1:B2",
        "--range",
        "Summary!A:A",
        "--value-render-option",
        "unformatted-value",
    ])
    .unwrap();
    match cli.command {
        Command::Sheets {
            command:
                SheetsCommand::Values {
                    command:
                        SheetsValuesCommand::Get {
                            spreadsheet_id,
                            range,
                            ranges,
                            value_render_option,
                        },
                },
        } => {
            assert_eq!(spreadsheet_id, "spreadsheet-123");
            assert!(range.is_none());
            assert_eq!(ranges, vec!["Sheet1!A1:B2", "Summary!A:A"]);
            assert_eq!(
                value_render_option,
                SheetsValueRenderOption::UnformattedValue
            );
        }
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn sheets_values_get_requires_range() {
    assert!(parse(&["sheets", "values", "get", "spreadsheet-123"]).is_err());
}

#[test]
fn sheets_values_batch_get_command_is_removed() {
    assert!(parse(&[
        "sheets",
        "values",
        "batch-get",
        "spreadsheet-123",
        "--range",
        "Sheet1!A1:B2",
    ])
    .is_err());
}

#[test]
fn sheets_values_update_defaults_to_user_entered() {
    let cli = parse(&[
        "sheets",
        "values",
        "update",
        "spreadsheet-123",
        "Sheet1!A1:B2",
        "--values",
        "values.json",
    ])
    .unwrap();
    match cli.command {
        Command::Sheets {
            command:
                SheetsCommand::Values {
                    command:
                        SheetsValuesCommand::Update {
                            spreadsheet_id,
                            range,
                            values,
                            value_input_option,
                        },
                },
        } => {
            assert_eq!(spreadsheet_id, "spreadsheet-123");
            assert_eq!(range.as_deref(), Some("Sheet1!A1:B2"));
            assert_eq!(values, "values.json");
            assert_eq!(value_input_option, SheetsValueInputOption::UserEntered);
        }
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn sheets_values_update_requires_values() {
    assert!(parse(&[
        "sheets",
        "values",
        "update",
        "spreadsheet-123",
        "Sheet1!A1:B2",
    ])
    .is_err());
}

#[test]
fn sheets_values_update_table_accepts_data_file() {
    let cli = parse(&[
        "sheets",
        "values",
        "update-table",
        "spreadsheet-123",
        "Sheet1!A1:C3",
        "--data",
        "./rows.tsv",
        "--value-input-option",
        "raw",
    ])
    .unwrap();
    match cli.command {
        Command::Sheets {
            command:
                SheetsCommand::Values {
                    command:
                        SheetsValuesCommand::UpdateTable {
                            spreadsheet_id,
                            range,
                            data,
                            format,
                            value_input_option,
                        },
                },
        } => {
            assert_eq!(spreadsheet_id, "spreadsheet-123");
            assert_eq!(range, "Sheet1!A1:C3");
            assert_eq!(data, "./rows.tsv");
            assert_eq!(format, SheetsTableInputFormat::Auto);
            assert_eq!(value_input_option, SheetsValueInputOption::Raw);
        }
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn sheets_values_update_table_accepts_stdin_and_format() {
    let cli = parse(&[
        "sheets",
        "values",
        "update-table",
        "spreadsheet-123",
        "Sheet1!A1:C3",
        "--data",
        "-",
        "--format",
        "csv",
    ])
    .unwrap();
    match cli.command {
        Command::Sheets {
            command:
                SheetsCommand::Values {
                    command: SheetsValuesCommand::UpdateTable { data, format, .. },
                },
        } => {
            assert_eq!(data, "-");
            assert_eq!(format, SheetsTableInputFormat::Csv);
        }
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn sheets_values_update_table_requires_data_file() {
    assert!(parse(&[
        "sheets",
        "values",
        "update-table",
        "spreadsheet-123",
        "Sheet1!A1:C3",
    ])
    .is_err());
}

#[test]
fn sheets_values_get_cell_accepts_range_and_render_option() {
    let cli = parse(&[
        "sheets",
        "values",
        "get-cell",
        "spreadsheet-123",
        "Sheet1!D2",
        "--value-render-option",
        "formula",
    ])
    .unwrap();
    match cli.command {
        Command::Sheets {
            command:
                SheetsCommand::Values {
                    command:
                        SheetsValuesCommand::GetCell {
                            spreadsheet_id,
                            range,
                            value_render_option,
                        },
                },
        } => {
            assert_eq!(spreadsheet_id, "spreadsheet-123");
            assert_eq!(range, "Sheet1!D2");
            assert_eq!(value_render_option, SheetsValueRenderOption::Formula);
        }
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn sheets_values_get_row_accepts_range_and_render_option() {
    let cli = parse(&[
        "sheets",
        "values",
        "get-row",
        "spreadsheet-123",
        "Sheet1!A2:C2",
        "--value-render-option",
        "formula",
    ])
    .unwrap();
    match cli.command {
        Command::Sheets {
            command:
                SheetsCommand::Values {
                    command:
                        SheetsValuesCommand::GetRow {
                            spreadsheet_id,
                            range,
                            value_render_option,
                        },
                },
        } => {
            assert_eq!(spreadsheet_id, "spreadsheet-123");
            assert_eq!(range, "Sheet1!A2:C2");
            assert_eq!(value_render_option, SheetsValueRenderOption::Formula);
        }
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn sheets_values_get_column_accepts_range_and_render_option() {
    let cli = parse(&[
        "sheets",
        "values",
        "get-column",
        "spreadsheet-123",
        "Sheet1!D2:D10",
        "--value-render-option",
        "unformatted-value",
    ])
    .unwrap();
    match cli.command {
        Command::Sheets {
            command:
                SheetsCommand::Values {
                    command:
                        SheetsValuesCommand::GetColumn {
                            spreadsheet_id,
                            range,
                            value_render_option,
                        },
                },
        } => {
            assert_eq!(spreadsheet_id, "spreadsheet-123");
            assert_eq!(range, "Sheet1!D2:D10");
            assert_eq!(
                value_render_option,
                SheetsValueRenderOption::UnformattedValue
            );
        }
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn sheets_values_get_table_accepts_range_and_render_option() {
    let cli = parse(&[
        "sheets",
        "values",
        "get-table",
        "spreadsheet-123",
        "Sheet1!A1:C10",
        "--value-render-option",
        "formula",
    ])
    .unwrap();
    match cli.command {
        Command::Sheets {
            command:
                SheetsCommand::Values {
                    command:
                        SheetsValuesCommand::GetTable {
                            spreadsheet_id,
                            range,
                            value_render_option,
                            format,
                        },
                },
        } => {
            assert_eq!(spreadsheet_id, "spreadsheet-123");
            assert_eq!(range, "Sheet1!A1:C10");
            assert_eq!(value_render_option, SheetsValueRenderOption::Formula);
            assert_eq!(format, SheetsTableOutputFormat::Tsv);
        }
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn sheets_values_get_table_accepts_csv_format() {
    let cli = parse(&[
        "sheets",
        "values",
        "get-table",
        "spreadsheet-123",
        "Sheet1!A1:C10",
        "--format",
        "csv",
    ])
    .unwrap();
    match cli.command {
        Command::Sheets {
            command:
                SheetsCommand::Values {
                    command: SheetsValuesCommand::GetTable { format, .. },
                },
        } => {
            assert_eq!(format, SheetsTableOutputFormat::Csv);
        }
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn sheets_values_update_cell_accepts_value_argument() {
    let cli = parse(&[
        "sheets",
        "values",
        "update-cell",
        "spreadsheet-123",
        "Sheet1!D2",
        "=SUM(B2:B4)",
        "--value-input-option",
        "raw",
    ])
    .unwrap();
    match cli.command {
        Command::Sheets {
            command:
                SheetsCommand::Values {
                    command:
                        SheetsValuesCommand::UpdateCell {
                            spreadsheet_id,
                            range,
                            value,
                            value_input_option,
                        },
                },
        } => {
            assert_eq!(spreadsheet_id, "spreadsheet-123");
            assert_eq!(range, "Sheet1!D2");
            assert_eq!(value, "=SUM(B2:B4)");
            assert_eq!(value_input_option, SheetsValueInputOption::Raw);
        }
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn sheets_values_update_cell_requires_value() {
    assert!(parse(&[
        "sheets",
        "values",
        "update-cell",
        "spreadsheet-123",
        "Sheet1!D2",
    ])
    .is_err());
}

#[test]
fn sheets_values_update_row_accepts_repeated_values() {
    let cli = parse(&[
        "sheets",
        "values",
        "update-row",
        "spreadsheet-123",
        "Sheet1!A2:C2",
        "--value",
        "Grace",
        "--value",
        "99",
        "--value",
        "=SUM(B2:B4)",
        "--value-input-option",
        "raw",
    ])
    .unwrap();
    match cli.command {
        Command::Sheets {
            command:
                SheetsCommand::Values {
                    command:
                        SheetsValuesCommand::UpdateRow {
                            spreadsheet_id,
                            range,
                            values,
                            value_input_option,
                        },
                },
        } => {
            assert_eq!(spreadsheet_id, "spreadsheet-123");
            assert_eq!(range, "Sheet1!A2:C2");
            assert_eq!(values, ["Grace", "99", "=SUM(B2:B4)"]);
            assert_eq!(value_input_option, SheetsValueInputOption::Raw);
        }
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn sheets_values_update_row_requires_value() {
    assert!(parse(&[
        "sheets",
        "values",
        "update-row",
        "spreadsheet-123",
        "Sheet1!A2:C2",
    ])
    .is_err());
}

#[test]
fn sheets_values_update_column_accepts_repeated_values() {
    let cli = parse(&[
        "sheets",
        "values",
        "update-column",
        "spreadsheet-123",
        "Sheet1!D2:D4",
        "--value",
        "Open",
        "--value",
        "Closed",
        "--value",
        "Blocked",
        "--value-input-option",
        "raw",
    ])
    .unwrap();
    match cli.command {
        Command::Sheets {
            command:
                SheetsCommand::Values {
                    command:
                        SheetsValuesCommand::UpdateColumn {
                            spreadsheet_id,
                            range,
                            values,
                            value_input_option,
                        },
                },
        } => {
            assert_eq!(spreadsheet_id, "spreadsheet-123");
            assert_eq!(range, "Sheet1!D2:D4");
            assert_eq!(values, ["Open", "Closed", "Blocked"]);
            assert_eq!(value_input_option, SheetsValueInputOption::Raw);
        }
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn sheets_values_update_column_requires_value() {
    assert!(parse(&[
        "sheets",
        "values",
        "update-column",
        "spreadsheet-123",
        "Sheet1!D2:D4",
    ])
    .is_err());
}

#[test]
fn sheets_values_update_without_range_accepts_batch_update_body() {
    let cli = parse(&[
        "sheets",
        "values",
        "update",
        "spreadsheet-123",
        "--values",
        "values.json",
    ])
    .unwrap();
    match cli.command {
        Command::Sheets {
            command:
                SheetsCommand::Values {
                    command:
                        SheetsValuesCommand::Update {
                            spreadsheet_id,
                            range,
                            values,
                            value_input_option,
                        },
                },
        } => {
            assert_eq!(spreadsheet_id, "spreadsheet-123");
            assert!(range.is_none());
            assert_eq!(values, "values.json");
            assert_eq!(value_input_option, SheetsValueInputOption::UserEntered);
        }
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn sheets_values_batch_update_command_is_removed() {
    assert!(parse(&["sheets", "values", "batch-update", "spreadsheet-123"]).is_err());
}

#[test]
fn sheets_values_append_defaults_to_user_entered_and_insert_rows() {
    let cli = parse(&[
        "sheets",
        "values",
        "append",
        "spreadsheet-123",
        "Sheet1!A:B",
        "--values",
        "values.json",
    ])
    .unwrap();
    match cli.command {
        Command::Sheets {
            command:
                SheetsCommand::Values {
                    command:
                        SheetsValuesCommand::Append {
                            spreadsheet_id,
                            range,
                            values,
                            value_input_option,
                            insert_data_option,
                        },
                },
        } => {
            assert_eq!(spreadsheet_id, "spreadsheet-123");
            assert_eq!(range, "Sheet1!A:B");
            assert_eq!(values, "values.json");
            assert_eq!(value_input_option, SheetsValueInputOption::UserEntered);
            assert_eq!(insert_data_option, SheetsInsertDataOption::InsertRows);
        }
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn sheets_values_append_requires_values() {
    assert!(parse(&[
        "sheets",
        "values",
        "append",
        "spreadsheet-123",
        "Sheet1!A:B",
    ])
    .is_err());
}

#[test]
fn sheets_values_append_accepts_raw_and_overwrite_options() {
    let cli = parse(&[
        "sheets",
        "values",
        "append",
        "spreadsheet-123",
        "Sheet1!A:B",
        "--values",
        "-",
        "--value-input-option",
        "raw",
        "--insert-data-option",
        "overwrite",
    ])
    .unwrap();
    match cli.command {
        Command::Sheets {
            command:
                SheetsCommand::Values {
                    command:
                        SheetsValuesCommand::Append {
                            spreadsheet_id,
                            range,
                            values,
                            value_input_option,
                            insert_data_option,
                        },
                },
        } => {
            assert_eq!(spreadsheet_id, "spreadsheet-123");
            assert_eq!(range, "Sheet1!A:B");
            assert_eq!(values, "-");
            assert_eq!(value_input_option, SheetsValueInputOption::Raw);
            assert_eq!(insert_data_option, SheetsInsertDataOption::Overwrite);
        }
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn sheets_values_append_row_accepts_repeated_values() {
    let cli = parse(&[
        "sheets",
        "values",
        "append-row",
        "spreadsheet-123",
        "Sheet1!A:C",
        "--value",
        "Grace",
        "--value",
        "99",
        "--value",
        "=SUM(B2:B4)",
        "--value-input-option",
        "raw",
        "--insert-data-option",
        "overwrite",
    ])
    .unwrap();
    match cli.command {
        Command::Sheets {
            command:
                SheetsCommand::Values {
                    command:
                        SheetsValuesCommand::AppendRow {
                            spreadsheet_id,
                            range,
                            values,
                            value_input_option,
                            insert_data_option,
                        },
                },
        } => {
            assert_eq!(spreadsheet_id, "spreadsheet-123");
            assert_eq!(range, "Sheet1!A:C");
            assert_eq!(values, ["Grace", "99", "=SUM(B2:B4)"]);
            assert_eq!(value_input_option, SheetsValueInputOption::Raw);
            assert_eq!(insert_data_option, SheetsInsertDataOption::Overwrite);
        }
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn sheets_values_append_row_requires_value() {
    assert!(parse(&[
        "sheets",
        "values",
        "append-row",
        "spreadsheet-123",
        "Sheet1!A:C",
    ])
    .is_err());
}

#[test]
fn sheets_values_append_column_accepts_repeated_values() {
    let cli = parse(&[
        "sheets",
        "values",
        "append-column",
        "spreadsheet-123",
        "Sheet1!A:D",
        "--value",
        "Open",
        "--value",
        "Closed",
        "--value",
        "Blocked",
        "--value-input-option",
        "raw",
        "--insert-data-option",
        "overwrite",
    ])
    .unwrap();
    match cli.command {
        Command::Sheets {
            command:
                SheetsCommand::Values {
                    command:
                        SheetsValuesCommand::AppendColumn {
                            spreadsheet_id,
                            range,
                            values,
                            value_input_option,
                            insert_data_option,
                        },
                },
        } => {
            assert_eq!(spreadsheet_id, "spreadsheet-123");
            assert_eq!(range, "Sheet1!A:D");
            assert_eq!(values, ["Open", "Closed", "Blocked"]);
            assert_eq!(value_input_option, SheetsValueInputOption::Raw);
            assert_eq!(insert_data_option, SheetsInsertDataOption::Overwrite);
        }
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn sheets_values_append_column_requires_value() {
    assert!(parse(&[
        "sheets",
        "values",
        "append-column",
        "spreadsheet-123",
        "Sheet1!A:D",
    ])
    .is_err());
}

#[test]
fn sheets_values_append_table_accepts_data_file() {
    let cli = parse(&[
        "sheets",
        "values",
        "append-table",
        "spreadsheet-123",
        "Sheet1!A:C",
        "--data",
        "./rows.tsv",
        "--value-input-option",
        "raw",
        "--insert-data-option",
        "overwrite",
    ])
    .unwrap();
    match cli.command {
        Command::Sheets {
            command:
                SheetsCommand::Values {
                    command:
                        SheetsValuesCommand::AppendTable {
                            spreadsheet_id,
                            range,
                            data,
                            format,
                            value_input_option,
                            insert_data_option,
                        },
                },
        } => {
            assert_eq!(spreadsheet_id, "spreadsheet-123");
            assert_eq!(range, "Sheet1!A:C");
            assert_eq!(data, "./rows.tsv");
            assert_eq!(format, SheetsTableInputFormat::Auto);
            assert_eq!(value_input_option, SheetsValueInputOption::Raw);
            assert_eq!(insert_data_option, SheetsInsertDataOption::Overwrite);
        }
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn sheets_values_append_table_accepts_stdin_and_format() {
    let cli = parse(&[
        "sheets",
        "values",
        "append-table",
        "spreadsheet-123",
        "Sheet1!A:C",
        "--data",
        "-",
        "--format",
        "tsv",
    ])
    .unwrap();
    match cli.command {
        Command::Sheets {
            command:
                SheetsCommand::Values {
                    command: SheetsValuesCommand::AppendTable { data, format, .. },
                },
        } => {
            assert_eq!(data, "-");
            assert_eq!(format, SheetsTableInputFormat::Tsv);
        }
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn sheets_values_append_table_requires_data_file() {
    assert!(parse(&[
        "sheets",
        "values",
        "append-table",
        "spreadsheet-123",
        "Sheet1!A:C",
    ])
    .is_err());
}

#[test]
fn sheets_values_clear_with_range() {
    let cli = parse(&[
        "sheets",
        "values",
        "clear",
        "spreadsheet-123",
        "Sheet1!A1:B2",
    ])
    .unwrap();
    match cli.command {
        Command::Sheets {
            command:
                SheetsCommand::Values {
                    command:
                        SheetsValuesCommand::Clear {
                            spreadsheet_id,
                            range,
                            ranges,
                        },
                },
        } => {
            assert_eq!(spreadsheet_id, "spreadsheet-123");
            assert_eq!(range.as_deref(), Some("Sheet1!A1:B2"));
            assert!(ranges.is_empty());
        }
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn sheets_values_clear_accepts_repeated_ranges() {
    let cli = parse(&[
        "sheets",
        "values",
        "clear",
        "spreadsheet-123",
        "--range",
        "Sheet1!A1:B2",
        "--range",
        "Summary!A:A",
    ])
    .unwrap();
    match cli.command {
        Command::Sheets {
            command:
                SheetsCommand::Values {
                    command:
                        SheetsValuesCommand::Clear {
                            spreadsheet_id,
                            range,
                            ranges,
                        },
                },
        } => {
            assert_eq!(spreadsheet_id, "spreadsheet-123");
            assert_eq!(range, None);
            assert_eq!(ranges, vec!["Sheet1!A1:B2", "Summary!A:A"]);
        }
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn sheets_values_clear_requires_range() {
    assert!(parse(&["sheets", "values", "clear", "spreadsheet-123"]).is_err());
}

#[test]
fn sheets_values_batch_clear_command_is_removed() {
    assert!(parse(&[
        "sheets",
        "values",
        "batch-clear",
        "spreadsheet-123",
        "--range",
        "Sheet1!A1:B2",
    ])
    .is_err());
}

#[test]
fn sheets_sheet_add_accepts_title_and_optional_properties() {
    let cli = parse(&[
        "sheets",
        "sheet",
        "add",
        "spreadsheet-123",
        "Planning",
        "--sheet-id",
        "42",
        "--index",
        "1",
    ])
    .unwrap();
    match cli.command {
        Command::Sheets {
            command:
                SheetsCommand::Sheet {
                    command:
                        SheetsSheetCommand::Add {
                            spreadsheet_id,
                            title,
                            sheet_id,
                            index,
                        },
                },
        } => {
            assert_eq!(spreadsheet_id, "spreadsheet-123");
            assert_eq!(title, "Planning");
            assert_eq!(sheet_id, Some(42));
            assert_eq!(index, Some(1));
        }
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn sheets_sheet_delete_accepts_sheet_id() {
    let cli = parse(&["sheets", "sheet", "delete", "spreadsheet-123", "42"]).unwrap();
    match cli.command {
        Command::Sheets {
            command:
                SheetsCommand::Sheet {
                    command:
                        SheetsSheetCommand::Delete {
                            spreadsheet_id,
                            sheet_id,
                        },
                },
        } => {
            assert_eq!(spreadsheet_id, "spreadsheet-123");
            assert_eq!(sheet_id, 42);
        }
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn sheets_sheet_rename_accepts_sheet_id_and_title() {
    let cli = parse(&[
        "sheets",
        "sheet",
        "rename",
        "spreadsheet-123",
        "42",
        "Archive",
    ])
    .unwrap();
    match cli.command {
        Command::Sheets {
            command:
                SheetsCommand::Sheet {
                    command:
                        SheetsSheetCommand::Rename {
                            spreadsheet_id,
                            sheet_id,
                            title,
                        },
                },
        } => {
            assert_eq!(spreadsheet_id, "spreadsheet-123");
            assert_eq!(sheet_id, 42);
            assert_eq!(title, "Archive");
        }
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn sheets_sheet_move_accepts_sheet_id_and_index() {
    let cli = parse(&["sheets", "sheet", "move", "spreadsheet-123", "42", "3"]).unwrap();
    match cli.command {
        Command::Sheets {
            command:
                SheetsCommand::Sheet {
                    command:
                        SheetsSheetCommand::Move {
                            spreadsheet_id,
                            sheet_id,
                            index,
                        },
                },
        } => {
            assert_eq!(spreadsheet_id, "spreadsheet-123");
            assert_eq!(sheet_id, 42);
            assert_eq!(index, 3);
        }
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn sheets_sheet_duplicate_accepts_source_sheet_id_title_and_optional_properties() {
    let cli = parse(&[
        "sheets",
        "sheet",
        "duplicate",
        "spreadsheet-123",
        "42",
        "Planning Copy",
        "--sheet-id",
        "43",
        "--index",
        "2",
    ])
    .unwrap();
    match cli.command {
        Command::Sheets {
            command:
                SheetsCommand::Sheet {
                    command:
                        SheetsSheetCommand::Duplicate {
                            spreadsheet_id,
                            source_sheet_id,
                            title,
                            sheet_id,
                            index,
                        },
                },
        } => {
            assert_eq!(spreadsheet_id, "spreadsheet-123");
            assert_eq!(source_sheet_id, 42);
            assert_eq!(title, "Planning Copy");
            assert_eq!(sheet_id, Some(43));
            assert_eq!(index, Some(2));
        }
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn sheets_sheet_copy_to_accepts_destination_and_optional_properties() {
    let cli = parse(&[
        "sheets",
        "sheet",
        "copy-to",
        "spreadsheet-123",
        "42",
        "destination-456",
        "--title",
        "Planning",
        "--index",
        "0",
    ])
    .unwrap();
    match cli.command {
        Command::Sheets {
            command:
                SheetsCommand::Sheet {
                    command:
                        SheetsSheetCommand::CopyTo {
                            spreadsheet_id,
                            sheet_id,
                            destination_spreadsheet_id,
                            title,
                            index,
                        },
                },
        } => {
            assert_eq!(spreadsheet_id, "spreadsheet-123");
            assert_eq!(sheet_id, 42);
            assert_eq!(destination_spreadsheet_id, "destination-456");
            assert_eq!(title.as_deref(), Some("Planning"));
            assert_eq!(index, Some(0));
        }
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn sheets_sheet_copy_to_requires_destination_spreadsheet_id() {
    let err = parse(&["sheets", "sheet", "copy-to", "spreadsheet-123", "42"]).unwrap_err();

    assert_eq!(err.kind(), clap::error::ErrorKind::MissingRequiredArgument);
}

#[test]
fn sheets_sheet_freeze_accepts_rows_and_columns() {
    let cli = parse(&[
        "sheets",
        "sheet",
        "freeze",
        "spreadsheet-123",
        "42",
        "--rows",
        "1",
        "--columns",
        "2",
    ])
    .unwrap();
    match cli.command {
        Command::Sheets {
            command:
                SheetsCommand::Sheet {
                    command:
                        SheetsSheetCommand::Freeze {
                            spreadsheet_id,
                            sheet_id,
                            rows,
                            columns,
                        },
                },
        } => {
            assert_eq!(spreadsheet_id, "spreadsheet-123");
            assert_eq!(sheet_id, 42);
            assert_eq!(rows, Some(1));
            assert_eq!(columns, Some(2));
        }
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn sheets_sheet_freeze_requires_rows_or_columns() {
    assert!(parse(&["sheets", "sheet", "freeze", "spreadsheet-123", "42"]).is_err());
}

#[test]
fn sheets_sheet_freeze_rejects_negative_counts() {
    assert!(parse(&[
        "sheets",
        "sheet",
        "freeze",
        "spreadsheet-123",
        "42",
        "--rows",
        "-1",
    ])
    .is_err());
}

#[test]
fn sheets_sheet_resize_accepts_rows_and_columns() {
    let cli = parse(&[
        "sheets",
        "sheet",
        "resize",
        "spreadsheet-123",
        "42",
        "--rows",
        "200",
        "--columns",
        "12",
    ])
    .unwrap();
    match cli.command {
        Command::Sheets {
            command:
                SheetsCommand::Sheet {
                    command:
                        SheetsSheetCommand::Resize {
                            spreadsheet_id,
                            sheet_id,
                            rows,
                            columns,
                        },
                },
        } => {
            assert_eq!(spreadsheet_id, "spreadsheet-123");
            assert_eq!(sheet_id, 42);
            assert_eq!(rows, Some(200));
            assert_eq!(columns, Some(12));
        }
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn sheets_sheet_resize_requires_rows_or_columns() {
    assert!(parse(&["sheets", "sheet", "resize", "spreadsheet-123", "42"]).is_err());
}

#[test]
fn sheets_sheet_resize_rejects_zero_counts() {
    assert!(parse(&[
        "sheets",
        "sheet",
        "resize",
        "spreadsheet-123",
        "42",
        "--rows",
        "0",
    ])
    .is_err());
}

#[test]
fn sheets_sheet_auto_resize_accepts_dimension_and_indexes() {
    let cli = parse(&[
        "sheets",
        "sheet",
        "auto-resize",
        "spreadsheet-123",
        "42",
        "--dimension",
        "columns",
        "--start-index",
        "0",
        "--end-index",
        "5",
    ])
    .unwrap();
    match cli.command {
        Command::Sheets {
            command:
                SheetsCommand::Sheet {
                    command:
                        SheetsSheetCommand::AutoResize {
                            spreadsheet_id,
                            sheet_id,
                            dimension,
                            start_index,
                            end_index,
                        },
                },
        } => {
            assert_eq!(spreadsheet_id, "spreadsheet-123");
            assert_eq!(sheet_id, 42);
            assert_eq!(dimension, SheetsDimension::Columns);
            assert_eq!(start_index, 0);
            assert_eq!(end_index, 5);
        }
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn sheets_sheet_auto_resize_rejects_negative_indexes() {
    assert!(parse(&[
        "sheets",
        "sheet",
        "auto-resize",
        "spreadsheet-123",
        "42",
        "--dimension",
        "rows",
        "--start-index",
        "-1",
        "--end-index",
        "5",
    ])
    .is_err());
}

#[test]
fn sheets_sheet_set_dimension_size_accepts_dimension_indexes_and_pixel_size() {
    let cli = parse(&[
        "sheets",
        "sheet",
        "set-dimension-size",
        "spreadsheet-123",
        "42",
        "--dimension",
        "rows",
        "--start-index",
        "1",
        "--end-index",
        "3",
        "--pixel-size",
        "28",
    ])
    .unwrap();
    match cli.command {
        Command::Sheets {
            command:
                SheetsCommand::Sheet {
                    command:
                        SheetsSheetCommand::SetDimensionSize {
                            spreadsheet_id,
                            sheet_id,
                            dimension,
                            start_index,
                            end_index,
                            pixel_size,
                        },
                },
        } => {
            assert_eq!(spreadsheet_id, "spreadsheet-123");
            assert_eq!(sheet_id, 42);
            assert_eq!(dimension, SheetsDimension::Rows);
            assert_eq!(start_index, 1);
            assert_eq!(end_index, 3);
            assert_eq!(pixel_size, 28);
        }
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn sheets_sheet_set_dimension_size_rejects_negative_indexes() {
    assert!(parse(&[
        "sheets",
        "sheet",
        "set-dimension-size",
        "spreadsheet-123",
        "42",
        "--dimension",
        "columns",
        "--start-index",
        "-1",
        "--end-index",
        "5",
        "--pixel-size",
        "80",
    ])
    .is_err());
}

#[test]
fn sheets_sheet_set_dimension_size_rejects_zero_pixel_size() {
    assert!(parse(&[
        "sheets",
        "sheet",
        "set-dimension-size",
        "spreadsheet-123",
        "42",
        "--dimension",
        "columns",
        "--start-index",
        "0",
        "--end-index",
        "5",
        "--pixel-size",
        "0",
    ])
    .is_err());
}

#[test]
fn sheets_sheet_hide_dimension_accepts_dimension_and_indexes() {
    let cli = parse(&[
        "sheets",
        "sheet",
        "hide-dimension",
        "spreadsheet-123",
        "42",
        "--dimension",
        "columns",
        "--start-index",
        "1",
        "--end-index",
        "3",
    ])
    .unwrap();
    match cli.command {
        Command::Sheets {
            command:
                SheetsCommand::Sheet {
                    command:
                        SheetsSheetCommand::HideDimension {
                            spreadsheet_id,
                            sheet_id,
                            dimension,
                            start_index,
                            end_index,
                        },
                },
        } => {
            assert_eq!(spreadsheet_id, "spreadsheet-123");
            assert_eq!(sheet_id, 42);
            assert_eq!(dimension, SheetsDimension::Columns);
            assert_eq!(start_index, 1);
            assert_eq!(end_index, 3);
        }
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn sheets_sheet_hide_dimension_rejects_negative_indexes() {
    assert!(parse(&[
        "sheets",
        "sheet",
        "hide-dimension",
        "spreadsheet-123",
        "42",
        "--dimension",
        "rows",
        "--start-index",
        "-1",
        "--end-index",
        "5",
    ])
    .is_err());
}

#[test]
fn sheets_sheet_unhide_dimension_accepts_dimension_and_indexes() {
    let cli = parse(&[
        "sheets",
        "sheet",
        "unhide-dimension",
        "spreadsheet-123",
        "42",
        "--dimension",
        "rows",
        "--start-index",
        "4",
        "--end-index",
        "8",
    ])
    .unwrap();
    match cli.command {
        Command::Sheets {
            command:
                SheetsCommand::Sheet {
                    command:
                        SheetsSheetCommand::UnhideDimension {
                            spreadsheet_id,
                            sheet_id,
                            dimension,
                            start_index,
                            end_index,
                        },
                },
        } => {
            assert_eq!(spreadsheet_id, "spreadsheet-123");
            assert_eq!(sheet_id, 42);
            assert_eq!(dimension, SheetsDimension::Rows);
            assert_eq!(start_index, 4);
            assert_eq!(end_index, 8);
        }
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn sheets_sheet_unhide_dimension_rejects_negative_indexes() {
    assert!(parse(&[
        "sheets",
        "sheet",
        "unhide-dimension",
        "spreadsheet-123",
        "42",
        "--dimension",
        "columns",
        "--start-index",
        "0",
        "--end-index",
        "-5",
    ])
    .is_err());
}

#[test]
fn sheets_sheet_group_dimension_accepts_dimension_and_indexes() {
    let cli = parse(&[
        "sheets",
        "sheet",
        "group-dimension",
        "spreadsheet-123",
        "42",
        "--dimension",
        "rows",
        "--start-index",
        "1",
        "--end-index",
        "5",
    ])
    .unwrap();
    match cli.command {
        Command::Sheets {
            command:
                SheetsCommand::Sheet {
                    command:
                        SheetsSheetCommand::GroupDimension {
                            spreadsheet_id,
                            sheet_id,
                            dimension,
                            start_index,
                            end_index,
                        },
                },
        } => {
            assert_eq!(spreadsheet_id, "spreadsheet-123");
            assert_eq!(sheet_id, 42);
            assert_eq!(dimension, SheetsDimension::Rows);
            assert_eq!(start_index, 1);
            assert_eq!(end_index, 5);
        }
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn sheets_sheet_group_dimension_rejects_negative_indexes() {
    assert!(parse(&[
        "sheets",
        "sheet",
        "group-dimension",
        "spreadsheet-123",
        "42",
        "--dimension",
        "columns",
        "--start-index",
        "-1",
        "--end-index",
        "5",
    ])
    .is_err());
}

#[test]
fn sheets_sheet_ungroup_dimension_accepts_dimension_and_indexes() {
    let cli = parse(&[
        "sheets",
        "sheet",
        "ungroup-dimension",
        "spreadsheet-123",
        "42",
        "--dimension",
        "columns",
        "--start-index",
        "2",
        "--end-index",
        "6",
    ])
    .unwrap();
    match cli.command {
        Command::Sheets {
            command:
                SheetsCommand::Sheet {
                    command:
                        SheetsSheetCommand::UngroupDimension {
                            spreadsheet_id,
                            sheet_id,
                            dimension,
                            start_index,
                            end_index,
                        },
                },
        } => {
            assert_eq!(spreadsheet_id, "spreadsheet-123");
            assert_eq!(sheet_id, 42);
            assert_eq!(dimension, SheetsDimension::Columns);
            assert_eq!(start_index, 2);
            assert_eq!(end_index, 6);
        }
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn sheets_sheet_ungroup_dimension_rejects_negative_indexes() {
    assert!(parse(&[
        "sheets",
        "sheet",
        "ungroup-dimension",
        "spreadsheet-123",
        "42",
        "--dimension",
        "rows",
        "--start-index",
        "0",
        "--end-index",
        "-1",
    ])
    .is_err());
}

#[test]
fn sheets_sheet_collapse_dimension_group_accepts_dimension_and_indexes() {
    let cli = parse(&[
        "sheets",
        "sheet",
        "collapse-dimension-group",
        "spreadsheet-123",
        "42",
        "--dimension",
        "rows",
        "--start-index",
        "1",
        "--end-index",
        "5",
    ])
    .unwrap();
    match cli.command {
        Command::Sheets {
            command:
                SheetsCommand::Sheet {
                    command:
                        SheetsSheetCommand::CollapseDimensionGroup {
                            spreadsheet_id,
                            sheet_id,
                            dimension,
                            start_index,
                            end_index,
                        },
                },
        } => {
            assert_eq!(spreadsheet_id, "spreadsheet-123");
            assert_eq!(sheet_id, 42);
            assert_eq!(dimension, SheetsDimension::Rows);
            assert_eq!(start_index, 1);
            assert_eq!(end_index, 5);
        }
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn sheets_sheet_collapse_dimension_group_rejects_negative_indexes() {
    assert!(parse(&[
        "sheets",
        "sheet",
        "collapse-dimension-group",
        "spreadsheet-123",
        "42",
        "--dimension",
        "columns",
        "--start-index",
        "-1",
        "--end-index",
        "5",
    ])
    .is_err());
}

#[test]
fn sheets_sheet_expand_dimension_group_accepts_dimension_and_indexes() {
    let cli = parse(&[
        "sheets",
        "sheet",
        "expand-dimension-group",
        "spreadsheet-123",
        "42",
        "--dimension",
        "columns",
        "--start-index",
        "2",
        "--end-index",
        "6",
    ])
    .unwrap();
    match cli.command {
        Command::Sheets {
            command:
                SheetsCommand::Sheet {
                    command:
                        SheetsSheetCommand::ExpandDimensionGroup {
                            spreadsheet_id,
                            sheet_id,
                            dimension,
                            start_index,
                            end_index,
                        },
                },
        } => {
            assert_eq!(spreadsheet_id, "spreadsheet-123");
            assert_eq!(sheet_id, 42);
            assert_eq!(dimension, SheetsDimension::Columns);
            assert_eq!(start_index, 2);
            assert_eq!(end_index, 6);
        }
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn sheets_sheet_expand_dimension_group_rejects_negative_indexes() {
    assert!(parse(&[
        "sheets",
        "sheet",
        "expand-dimension-group",
        "spreadsheet-123",
        "42",
        "--dimension",
        "rows",
        "--start-index",
        "0",
        "--end-index",
        "-1",
    ])
    .is_err());
}

#[test]
fn sheets_sheet_insert_dimension_accepts_dimension_indexes_and_inheritance() {
    let cli = parse(&[
        "sheets",
        "sheet",
        "insert-dimension",
        "spreadsheet-123",
        "42",
        "--dimension",
        "rows",
        "--start-index",
        "2",
        "--end-index",
        "4",
        "--inherit-from-before",
    ])
    .unwrap();
    match cli.command {
        Command::Sheets {
            command:
                SheetsCommand::Sheet {
                    command:
                        SheetsSheetCommand::InsertDimension {
                            spreadsheet_id,
                            sheet_id,
                            dimension,
                            start_index,
                            end_index,
                            inherit_from_before,
                        },
                },
        } => {
            assert_eq!(spreadsheet_id, "spreadsheet-123");
            assert_eq!(sheet_id, 42);
            assert_eq!(dimension, SheetsDimension::Rows);
            assert_eq!(start_index, 2);
            assert_eq!(end_index, 4);
            assert!(inherit_from_before);
        }
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn sheets_sheet_insert_dimension_rejects_negative_indexes() {
    assert!(parse(&[
        "sheets",
        "sheet",
        "insert-dimension",
        "spreadsheet-123",
        "42",
        "--dimension",
        "columns",
        "--start-index",
        "-1",
        "--end-index",
        "5",
    ])
    .is_err());
}

#[test]
fn sheets_sheet_delete_dimension_accepts_dimension_and_indexes() {
    let cli = parse(&[
        "sheets",
        "sheet",
        "delete-dimension",
        "spreadsheet-123",
        "42",
        "--dimension",
        "columns",
        "--start-index",
        "3",
        "--end-index",
        "6",
    ])
    .unwrap();
    match cli.command {
        Command::Sheets {
            command:
                SheetsCommand::Sheet {
                    command:
                        SheetsSheetCommand::DeleteDimension {
                            spreadsheet_id,
                            sheet_id,
                            dimension,
                            start_index,
                            end_index,
                        },
                },
        } => {
            assert_eq!(spreadsheet_id, "spreadsheet-123");
            assert_eq!(sheet_id, 42);
            assert_eq!(dimension, SheetsDimension::Columns);
            assert_eq!(start_index, 3);
            assert_eq!(end_index, 6);
        }
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn sheets_sheet_delete_dimension_rejects_negative_indexes() {
    assert!(parse(&[
        "sheets",
        "sheet",
        "delete-dimension",
        "spreadsheet-123",
        "42",
        "--dimension",
        "rows",
        "--start-index",
        "0",
        "--end-index",
        "-1",
    ])
    .is_err());
}

#[test]
fn sheets_sheet_basic_filter_accepts_grid_range() {
    let cli = parse(&[
        "sheets",
        "sheet",
        "basic-filter",
        "spreadsheet-123",
        "42",
        "--start-row",
        "0",
        "--end-row",
        "100",
        "--start-column",
        "0",
        "--end-column",
        "5",
    ])
    .unwrap();
    match cli.command {
        Command::Sheets {
            command:
                SheetsCommand::Sheet {
                    command:
                        SheetsSheetCommand::BasicFilter {
                            spreadsheet_id,
                            sheet_id,
                            start_row,
                            end_row,
                            start_column,
                            end_column,
                        },
                },
        } => {
            assert_eq!(spreadsheet_id, "spreadsheet-123");
            assert_eq!(sheet_id, 42);
            assert_eq!(start_row, 0);
            assert_eq!(end_row, 100);
            assert_eq!(start_column, 0);
            assert_eq!(end_column, 5);
        }
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn sheets_sheet_basic_filter_rejects_negative_indexes() {
    assert!(parse(&[
        "sheets",
        "sheet",
        "basic-filter",
        "spreadsheet-123",
        "42",
        "--start-row",
        "-1",
        "--end-row",
        "100",
        "--start-column",
        "0",
        "--end-column",
        "5",
    ])
    .is_err());
}

#[test]
fn sheets_sheet_clear_basic_filter_accepts_sheet_id() {
    let cli = parse(&[
        "sheets",
        "sheet",
        "clear-basic-filter",
        "spreadsheet-123",
        "42",
    ])
    .unwrap();
    match cli.command {
        Command::Sheets {
            command:
                SheetsCommand::Sheet {
                    command:
                        SheetsSheetCommand::ClearBasicFilter {
                            spreadsheet_id,
                            sheet_id,
                        },
                },
        } => {
            assert_eq!(spreadsheet_id, "spreadsheet-123");
            assert_eq!(sheet_id, 42);
        }
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn sheets_sheet_merge_accepts_grid_range_and_merge_type() {
    let cli = parse(&[
        "sheets",
        "sheet",
        "merge",
        "spreadsheet-123",
        "42",
        "--start-row",
        "0",
        "--end-row",
        "2",
        "--start-column",
        "1",
        "--end-column",
        "4",
        "--merge-type",
        "rows",
    ])
    .unwrap();
    match cli.command {
        Command::Sheets {
            command:
                SheetsCommand::Sheet {
                    command:
                        SheetsSheetCommand::Merge {
                            spreadsheet_id,
                            sheet_id,
                            start_row,
                            end_row,
                            start_column,
                            end_column,
                            merge_type,
                        },
                },
        } => {
            assert_eq!(spreadsheet_id, "spreadsheet-123");
            assert_eq!(sheet_id, 42);
            assert_eq!(start_row, 0);
            assert_eq!(end_row, 2);
            assert_eq!(start_column, 1);
            assert_eq!(end_column, 4);
            assert_eq!(merge_type, SheetsMergeType::Rows);
        }
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn sheets_sheet_merge_rejects_negative_indexes() {
    assert!(parse(&[
        "sheets",
        "sheet",
        "merge",
        "spreadsheet-123",
        "42",
        "--start-row",
        "-1",
        "--end-row",
        "2",
        "--start-column",
        "1",
        "--end-column",
        "4",
    ])
    .is_err());
}

#[test]
fn sheets_sheet_unmerge_accepts_grid_range() {
    let cli = parse(&[
        "sheets",
        "sheet",
        "unmerge",
        "spreadsheet-123",
        "42",
        "--start-row",
        "0",
        "--end-row",
        "2",
        "--start-column",
        "1",
        "--end-column",
        "4",
    ])
    .unwrap();
    match cli.command {
        Command::Sheets {
            command:
                SheetsCommand::Sheet {
                    command:
                        SheetsSheetCommand::Unmerge {
                            spreadsheet_id,
                            sheet_id,
                            start_row,
                            end_row,
                            start_column,
                            end_column,
                        },
                },
        } => {
            assert_eq!(spreadsheet_id, "spreadsheet-123");
            assert_eq!(sheet_id, 42);
            assert_eq!(start_row, 0);
            assert_eq!(end_row, 2);
            assert_eq!(start_column, 1);
            assert_eq!(end_column, 4);
        }
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn sheets_sheet_sort_range_accepts_grid_range_and_order() {
    let cli = parse(&[
        "sheets",
        "sheet",
        "sort-range",
        "spreadsheet-123",
        "42",
        "--start-row",
        "1",
        "--end-row",
        "100",
        "--start-column",
        "0",
        "--end-column",
        "5",
        "--sort-column",
        "3",
        "--order",
        "descending",
    ])
    .unwrap();
    match cli.command {
        Command::Sheets {
            command:
                SheetsCommand::Sheet {
                    command:
                        SheetsSheetCommand::SortRange {
                            spreadsheet_id,
                            sheet_id,
                            start_row,
                            end_row,
                            start_column,
                            end_column,
                            sort_column,
                            order,
                        },
                },
        } => {
            assert_eq!(spreadsheet_id, "spreadsheet-123");
            assert_eq!(sheet_id, 42);
            assert_eq!(start_row, 1);
            assert_eq!(end_row, 100);
            assert_eq!(start_column, 0);
            assert_eq!(end_column, 5);
            assert_eq!(sort_column, 3);
            assert_eq!(order, SheetsSortOrder::Descending);
        }
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn sheets_sheet_sort_range_rejects_negative_indexes() {
    assert!(parse(&[
        "sheets",
        "sheet",
        "sort-range",
        "spreadsheet-123",
        "42",
        "--start-row",
        "1",
        "--end-row",
        "100",
        "--start-column",
        "0",
        "--end-column",
        "5",
        "--sort-column",
        "-1",
    ])
    .is_err());
}

#[test]
fn sheets_sheet_delete_duplicates_accepts_grid_range_and_comparison_columns() {
    let cli = parse(&[
        "sheets",
        "sheet",
        "delete-duplicates",
        "spreadsheet-123",
        "42",
        "--start-row",
        "1",
        "--end-row",
        "100",
        "--start-column",
        "0",
        "--end-column",
        "5",
        "--comparison-column",
        "1",
        "--comparison-column",
        "3",
    ])
    .unwrap();
    match cli.command {
        Command::Sheets {
            command:
                SheetsCommand::Sheet {
                    command:
                        SheetsSheetCommand::DeleteDuplicates {
                            spreadsheet_id,
                            sheet_id,
                            start_row,
                            end_row,
                            start_column,
                            end_column,
                            comparison_columns,
                        },
                },
        } => {
            assert_eq!(spreadsheet_id, "spreadsheet-123");
            assert_eq!(sheet_id, 42);
            assert_eq!(start_row, 1);
            assert_eq!(end_row, 100);
            assert_eq!(start_column, 0);
            assert_eq!(end_column, 5);
            assert_eq!(comparison_columns, vec![1, 3]);
        }
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn sheets_sheet_delete_duplicates_rejects_negative_indexes() {
    assert!(parse(&[
        "sheets",
        "sheet",
        "delete-duplicates",
        "spreadsheet-123",
        "42",
        "--start-row",
        "1",
        "--end-row",
        "100",
        "--start-column",
        "0",
        "--end-column",
        "5",
        "--comparison-column",
        "-1",
    ])
    .is_err());
}

#[test]
fn sheets_sheet_trim_whitespace_accepts_grid_range() {
    let cli = parse(&[
        "sheets",
        "sheet",
        "trim-whitespace",
        "spreadsheet-123",
        "42",
        "--start-row",
        "1",
        "--end-row",
        "100",
        "--start-column",
        "0",
        "--end-column",
        "5",
    ])
    .unwrap();
    match cli.command {
        Command::Sheets {
            command:
                SheetsCommand::Sheet {
                    command:
                        SheetsSheetCommand::TrimWhitespace {
                            spreadsheet_id,
                            sheet_id,
                            start_row,
                            end_row,
                            start_column,
                            end_column,
                        },
                },
        } => {
            assert_eq!(spreadsheet_id, "spreadsheet-123");
            assert_eq!(sheet_id, 42);
            assert_eq!(start_row, 1);
            assert_eq!(end_row, 100);
            assert_eq!(start_column, 0);
            assert_eq!(end_column, 5);
        }
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn sheets_sheet_trim_whitespace_rejects_negative_indexes() {
    assert!(parse(&[
        "sheets",
        "sheet",
        "trim-whitespace",
        "spreadsheet-123",
        "42",
        "--start-row",
        "-1",
        "--end-row",
        "100",
        "--start-column",
        "0",
        "--end-column",
        "5",
    ])
    .is_err());
}

#[test]
fn sheets_sheet_randomize_range_accepts_grid_range() {
    let cli = parse(&[
        "sheets",
        "sheet",
        "randomize-range",
        "spreadsheet-123",
        "42",
        "--start-row",
        "1",
        "--end-row",
        "100",
        "--start-column",
        "0",
        "--end-column",
        "5",
    ])
    .unwrap();
    match cli.command {
        Command::Sheets {
            command:
                SheetsCommand::Sheet {
                    command:
                        SheetsSheetCommand::RandomizeRange {
                            spreadsheet_id,
                            sheet_id,
                            start_row,
                            end_row,
                            start_column,
                            end_column,
                        },
                },
        } => {
            assert_eq!(spreadsheet_id, "spreadsheet-123");
            assert_eq!(sheet_id, 42);
            assert_eq!(start_row, 1);
            assert_eq!(end_row, 100);
            assert_eq!(start_column, 0);
            assert_eq!(end_column, 5);
        }
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn sheets_sheet_randomize_range_rejects_negative_indexes() {
    assert!(parse(&[
        "sheets",
        "sheet",
        "randomize-range",
        "spreadsheet-123",
        "42",
        "--start-row",
        "-1",
        "--end-row",
        "100",
        "--start-column",
        "0",
        "--end-column",
        "5",
    ])
    .is_err());
}

#[test]
fn sheets_sheet_find_replace_accepts_scope_and_match_options() {
    let cli = parse(&[
        "sheets",
        "sheet",
        "find-replace",
        "spreadsheet-123",
        "old",
        "new",
        "--sheet-id",
        "42",
        "--match-case",
        "--match-entire-cell",
        "--regex",
        "--include-formulas",
    ])
    .unwrap();
    match cli.command {
        Command::Sheets {
            command:
                SheetsCommand::Sheet {
                    command:
                        SheetsSheetCommand::FindReplace {
                            spreadsheet_id,
                            find,
                            replacement,
                            sheet_id,
                            match_case,
                            match_entire_cell,
                            search_by_regex,
                            include_formulas,
                        },
                },
        } => {
            assert_eq!(spreadsheet_id, "spreadsheet-123");
            assert_eq!(find, "old");
            assert_eq!(replacement, "new");
            assert_eq!(sheet_id, Some(42));
            assert!(match_case);
            assert!(match_entire_cell);
            assert!(search_by_regex);
            assert!(include_formulas);
        }
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn sheets_sheet_copy_paste_accepts_source_destination_and_paste_options() {
    let cli = parse(&[
        "sheets",
        "sheet",
        "copy-paste",
        "spreadsheet-123",
        "42",
        "--source-start-row",
        "1",
        "--source-end-row",
        "4",
        "--source-start-column",
        "0",
        "--source-end-column",
        "3",
        "--destination-sheet-id",
        "99",
        "--destination-start-row",
        "10",
        "--destination-end-row",
        "13",
        "--destination-start-column",
        "5",
        "--destination-end-column",
        "8",
        "--paste-type",
        "values",
        "--paste-orientation",
        "transposed",
    ])
    .unwrap();
    match cli.command {
        Command::Sheets {
            command:
                SheetsCommand::Sheet {
                    command:
                        SheetsSheetCommand::CopyPaste {
                            spreadsheet_id,
                            source_sheet_id,
                            source_start_row,
                            source_end_row,
                            source_start_column,
                            source_end_column,
                            destination_sheet_id,
                            destination_start_row,
                            destination_end_row,
                            destination_start_column,
                            destination_end_column,
                            paste_type,
                            paste_orientation,
                        },
                },
        } => {
            assert_eq!(spreadsheet_id, "spreadsheet-123");
            assert_eq!(source_sheet_id, 42);
            assert_eq!(source_start_row, 1);
            assert_eq!(source_end_row, 4);
            assert_eq!(source_start_column, 0);
            assert_eq!(source_end_column, 3);
            assert_eq!(destination_sheet_id, 99);
            assert_eq!(destination_start_row, 10);
            assert_eq!(destination_end_row, 13);
            assert_eq!(destination_start_column, 5);
            assert_eq!(destination_end_column, 8);
            assert_eq!(paste_type, SheetsPasteType::Values);
            assert_eq!(paste_orientation, SheetsPasteOrientation::Transposed);
        }
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn sheets_sheet_copy_paste_rejects_negative_indexes() {
    assert!(parse(&[
        "sheets",
        "sheet",
        "copy-paste",
        "spreadsheet-123",
        "42",
        "--source-start-row",
        "-1",
        "--source-end-row",
        "4",
        "--source-start-column",
        "0",
        "--source-end-column",
        "3",
        "--destination-sheet-id",
        "99",
        "--destination-start-row",
        "10",
        "--destination-end-row",
        "13",
        "--destination-start-column",
        "5",
        "--destination-end-column",
        "8",
    ])
    .is_err());
}

#[test]
fn sheets_sheet_cut_paste_accepts_source_range_destination_coordinate_and_paste_type() {
    let cli = parse(&[
        "sheets",
        "sheet",
        "cut-paste",
        "spreadsheet-123",
        "42",
        "--source-start-row",
        "1",
        "--source-end-row",
        "4",
        "--source-start-column",
        "0",
        "--source-end-column",
        "3",
        "--destination-sheet-id",
        "99",
        "--destination-row",
        "10",
        "--destination-column",
        "5",
        "--paste-type",
        "values",
    ])
    .unwrap();
    match cli.command {
        Command::Sheets {
            command:
                SheetsCommand::Sheet {
                    command:
                        SheetsSheetCommand::CutPaste {
                            spreadsheet_id,
                            source_sheet_id,
                            source_start_row,
                            source_end_row,
                            source_start_column,
                            source_end_column,
                            destination_sheet_id,
                            destination_row,
                            destination_column,
                            paste_type,
                        },
                },
        } => {
            assert_eq!(spreadsheet_id, "spreadsheet-123");
            assert_eq!(source_sheet_id, 42);
            assert_eq!(source_start_row, 1);
            assert_eq!(source_end_row, 4);
            assert_eq!(source_start_column, 0);
            assert_eq!(source_end_column, 3);
            assert_eq!(destination_sheet_id, 99);
            assert_eq!(destination_row, 10);
            assert_eq!(destination_column, 5);
            assert_eq!(paste_type, SheetsPasteType::Values);
        }
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn sheets_sheet_cut_paste_rejects_negative_destination_indexes() {
    assert!(parse(&[
        "sheets",
        "sheet",
        "cut-paste",
        "spreadsheet-123",
        "42",
        "--source-start-row",
        "1",
        "--source-end-row",
        "4",
        "--source-start-column",
        "0",
        "--source-end-column",
        "3",
        "--destination-sheet-id",
        "99",
        "--destination-row",
        "-1",
        "--destination-column",
        "5",
    ])
    .is_err());
}

#[test]
fn sheets_sheet_background_color_accepts_grid_range_and_color() {
    let cli = parse(&[
        "sheets",
        "sheet",
        "background-color",
        "spreadsheet-123",
        "42",
        "--start-row",
        "0",
        "--end-row",
        "10",
        "--start-column",
        "1",
        "--end-column",
        "4",
        "#ffcc00",
    ])
    .unwrap();
    match cli.command {
        Command::Sheets {
            command:
                SheetsCommand::Sheet {
                    command:
                        SheetsSheetCommand::BackgroundColor {
                            spreadsheet_id,
                            sheet_id,
                            start_row,
                            end_row,
                            start_column,
                            end_column,
                            color,
                        },
                },
        } => {
            assert_eq!(spreadsheet_id, "spreadsheet-123");
            assert_eq!(sheet_id, 42);
            assert_eq!(start_row, 0);
            assert_eq!(end_row, 10);
            assert_eq!(start_column, 1);
            assert_eq!(end_column, 4);
            assert_eq!(color, "#ffcc00");
        }
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn sheets_sheet_background_color_rejects_negative_indexes() {
    assert!(parse(&[
        "sheets",
        "sheet",
        "background-color",
        "spreadsheet-123",
        "42",
        "--start-row",
        "-1",
        "--end-row",
        "10",
        "--start-column",
        "1",
        "--end-column",
        "4",
        "#ffcc00",
    ])
    .is_err());
}

#[test]
fn sheets_sheet_text_color_accepts_grid_range_and_color() {
    let cli = parse(&[
        "sheets",
        "sheet",
        "text-color",
        "spreadsheet-123",
        "42",
        "--start-row",
        "0",
        "--end-row",
        "10",
        "--start-column",
        "1",
        "--end-column",
        "4",
        "#3366cc",
    ])
    .unwrap();
    match cli.command {
        Command::Sheets {
            command:
                SheetsCommand::Sheet {
                    command:
                        SheetsSheetCommand::TextColor {
                            spreadsheet_id,
                            sheet_id,
                            start_row,
                            end_row,
                            start_column,
                            end_column,
                            color,
                        },
                },
        } => {
            assert_eq!(spreadsheet_id, "spreadsheet-123");
            assert_eq!(sheet_id, 42);
            assert_eq!(start_row, 0);
            assert_eq!(end_row, 10);
            assert_eq!(start_column, 1);
            assert_eq!(end_column, 4);
            assert_eq!(color, "#3366cc");
        }
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn sheets_sheet_text_color_rejects_negative_indexes() {
    assert!(parse(&[
        "sheets",
        "sheet",
        "text-color",
        "spreadsheet-123",
        "42",
        "--start-row",
        "0",
        "--end-row",
        "10",
        "--start-column",
        "-1",
        "--end-column",
        "4",
        "#3366cc",
    ])
    .is_err());
}

#[test]
fn sheets_sheet_font_size_accepts_grid_range_and_size() {
    let cli = parse(&[
        "sheets",
        "sheet",
        "font-size",
        "spreadsheet-123",
        "42",
        "--start-row",
        "0",
        "--end-row",
        "10",
        "--start-column",
        "1",
        "--end-column",
        "4",
        "--size",
        "14",
    ])
    .unwrap();
    match cli.command {
        Command::Sheets {
            command:
                SheetsCommand::Sheet {
                    command:
                        SheetsSheetCommand::FontSize {
                            spreadsheet_id,
                            sheet_id,
                            start_row,
                            end_row,
                            start_column,
                            end_column,
                            size,
                        },
                },
        } => {
            assert_eq!(spreadsheet_id, "spreadsheet-123");
            assert_eq!(sheet_id, 42);
            assert_eq!(start_row, 0);
            assert_eq!(end_row, 10);
            assert_eq!(start_column, 1);
            assert_eq!(end_column, 4);
            assert_eq!(size, 14);
        }
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn sheets_sheet_font_size_rejects_negative_indexes() {
    assert!(parse(&[
        "sheets",
        "sheet",
        "font-size",
        "spreadsheet-123",
        "42",
        "--start-row",
        "0",
        "--end-row",
        "10",
        "--start-column",
        "-1",
        "--end-column",
        "4",
        "--size",
        "14",
    ])
    .is_err());
}

#[test]
fn sheets_sheet_font_size_rejects_zero_size() {
    assert!(parse(&[
        "sheets",
        "sheet",
        "font-size",
        "spreadsheet-123",
        "42",
        "--start-row",
        "0",
        "--end-row",
        "10",
        "--start-column",
        "1",
        "--end-column",
        "4",
        "--size",
        "0",
    ])
    .is_err());
}

#[test]
fn sheets_sheet_font_family_accepts_grid_range_and_family() {
    let cli = parse(&[
        "sheets",
        "sheet",
        "font-family",
        "spreadsheet-123",
        "42",
        "--start-row",
        "0",
        "--end-row",
        "10",
        "--start-column",
        "1",
        "--end-column",
        "4",
        "--family",
        "Roboto",
    ])
    .unwrap();
    match cli.command {
        Command::Sheets {
            command:
                SheetsCommand::Sheet {
                    command:
                        SheetsSheetCommand::FontFamily {
                            spreadsheet_id,
                            sheet_id,
                            start_row,
                            end_row,
                            start_column,
                            end_column,
                            family,
                        },
                },
        } => {
            assert_eq!(spreadsheet_id, "spreadsheet-123");
            assert_eq!(sheet_id, 42);
            assert_eq!(start_row, 0);
            assert_eq!(end_row, 10);
            assert_eq!(start_column, 1);
            assert_eq!(end_column, 4);
            assert_eq!(family, "Roboto");
        }
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn sheets_sheet_font_family_rejects_negative_indexes() {
    assert!(parse(&[
        "sheets",
        "sheet",
        "font-family",
        "spreadsheet-123",
        "42",
        "--start-row",
        "0",
        "--end-row",
        "10",
        "--start-column",
        "-1",
        "--end-column",
        "4",
        "--family",
        "Roboto",
    ])
    .is_err());
}

#[test]
fn sheets_sheet_number_format_accepts_grid_range_type_and_pattern() {
    let cli = parse(&[
        "sheets",
        "sheet",
        "number-format",
        "spreadsheet-123",
        "42",
        "--start-row",
        "1",
        "--end-row",
        "10",
        "--start-column",
        "2",
        "--end-column",
        "3",
        "--type",
        "currency",
        "--pattern",
        "$#,##0.00",
    ])
    .unwrap();
    match cli.command {
        Command::Sheets {
            command:
                SheetsCommand::Sheet {
                    command:
                        SheetsSheetCommand::NumberFormat {
                            spreadsheet_id,
                            sheet_id,
                            start_row,
                            end_row,
                            start_column,
                            end_column,
                            format_type,
                            pattern,
                        },
                },
        } => {
            assert_eq!(spreadsheet_id, "spreadsheet-123");
            assert_eq!(sheet_id, 42);
            assert_eq!(start_row, 1);
            assert_eq!(end_row, 10);
            assert_eq!(start_column, 2);
            assert_eq!(end_column, 3);
            assert_eq!(format_type, SheetsNumberFormatType::Currency);
            assert_eq!(pattern.as_deref(), Some("$#,##0.00"));
        }
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn sheets_sheet_number_format_rejects_negative_indexes() {
    assert!(parse(&[
        "sheets",
        "sheet",
        "number-format",
        "spreadsheet-123",
        "42",
        "--start-row",
        "1",
        "--end-row",
        "10",
        "--start-column",
        "-1",
        "--end-column",
        "3",
        "--type",
        "number",
    ])
    .is_err());
}

#[test]
fn sheets_sheet_borders_accepts_grid_range_edges_style_and_color() {
    let cli = parse(&[
        "sheets",
        "sheet",
        "borders",
        "spreadsheet-123",
        "42",
        "--start-row",
        "0",
        "--end-row",
        "10",
        "--start-column",
        "1",
        "--end-column",
        "4",
        "--edge",
        "outer",
        "--edge",
        "inner",
        "--style",
        "solid-thick",
        "--color",
        "#3366cc",
    ])
    .unwrap();
    match cli.command {
        Command::Sheets {
            command:
                SheetsCommand::Sheet {
                    command:
                        SheetsSheetCommand::Borders {
                            spreadsheet_id,
                            sheet_id,
                            start_row,
                            end_row,
                            start_column,
                            end_column,
                            edge,
                            style,
                            color,
                        },
                },
        } => {
            assert_eq!(spreadsheet_id, "spreadsheet-123");
            assert_eq!(sheet_id, 42);
            assert_eq!(start_row, 0);
            assert_eq!(end_row, 10);
            assert_eq!(start_column, 1);
            assert_eq!(end_column, 4);
            assert_eq!(edge, vec![SheetsBorderEdge::Outer, SheetsBorderEdge::Inner]);
            assert_eq!(style, SheetsBorderStyle::SolidThick);
            assert_eq!(color.as_deref(), Some("#3366cc"));
        }
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn sheets_sheet_borders_defaults_to_all_solid() {
    let cli = parse(&[
        "sheets",
        "sheet",
        "borders",
        "spreadsheet-123",
        "42",
        "--start-row",
        "0",
        "--end-row",
        "10",
        "--start-column",
        "1",
        "--end-column",
        "4",
    ])
    .unwrap();
    match cli.command {
        Command::Sheets {
            command:
                SheetsCommand::Sheet {
                    command:
                        SheetsSheetCommand::Borders {
                            edge, style, color, ..
                        },
                },
        } => {
            assert_eq!(edge, vec![SheetsBorderEdge::All]);
            assert_eq!(style, SheetsBorderStyle::Solid);
            assert_eq!(color, None);
        }
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn sheets_sheet_borders_rejects_negative_indexes() {
    assert!(parse(&[
        "sheets",
        "sheet",
        "borders",
        "spreadsheet-123",
        "42",
        "--start-row",
        "0",
        "--end-row",
        "10",
        "--start-column",
        "-1",
        "--end-column",
        "4",
    ])
    .is_err());
}

#[test]
fn sheets_sheet_clear_format_accepts_grid_range() {
    let cli = parse(&[
        "sheets",
        "sheet",
        "clear-format",
        "spreadsheet-123",
        "42",
        "--start-row",
        "0",
        "--end-row",
        "10",
        "--start-column",
        "1",
        "--end-column",
        "4",
    ])
    .unwrap();
    match cli.command {
        Command::Sheets {
            command:
                SheetsCommand::Sheet {
                    command:
                        SheetsSheetCommand::ClearFormat {
                            spreadsheet_id,
                            sheet_id,
                            start_row,
                            end_row,
                            start_column,
                            end_column,
                        },
                },
        } => {
            assert_eq!(spreadsheet_id, "spreadsheet-123");
            assert_eq!(sheet_id, 42);
            assert_eq!(start_row, 0);
            assert_eq!(end_row, 10);
            assert_eq!(start_column, 1);
            assert_eq!(end_column, 4);
        }
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn sheets_sheet_clear_format_rejects_negative_indexes() {
    assert!(parse(&[
        "sheets",
        "sheet",
        "clear-format",
        "spreadsheet-123",
        "42",
        "--start-row",
        "0",
        "--end-row",
        "10",
        "--start-column",
        "-1",
        "--end-column",
        "4",
    ])
    .is_err());
}

#[test]
fn sheets_sheet_bold_accepts_grid_range() {
    let cli = parse(&[
        "sheets",
        "sheet",
        "bold",
        "spreadsheet-123",
        "42",
        "--start-row",
        "0",
        "--end-row",
        "10",
        "--start-column",
        "1",
        "--end-column",
        "4",
    ])
    .unwrap();
    match cli.command {
        Command::Sheets {
            command:
                SheetsCommand::Sheet {
                    command:
                        SheetsSheetCommand::Bold {
                            spreadsheet_id,
                            sheet_id,
                            start_row,
                            end_row,
                            start_column,
                            end_column,
                            off,
                        },
                },
        } => {
            assert_eq!(spreadsheet_id, "spreadsheet-123");
            assert_eq!(sheet_id, 42);
            assert_eq!(start_row, 0);
            assert_eq!(end_row, 10);
            assert_eq!(start_column, 1);
            assert_eq!(end_column, 4);
            assert!(!off);
        }
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn sheets_sheet_bold_accepts_off_flag() {
    let cli = parse(&[
        "sheets",
        "sheet",
        "bold",
        "spreadsheet-123",
        "42",
        "--start-row",
        "0",
        "--end-row",
        "10",
        "--start-column",
        "1",
        "--end-column",
        "4",
        "--off",
    ])
    .unwrap();
    match cli.command {
        Command::Sheets {
            command:
                SheetsCommand::Sheet {
                    command: SheetsSheetCommand::Bold { off, .. },
                },
        } => assert!(off),
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn sheets_sheet_bold_rejects_negative_indexes() {
    assert!(parse(&[
        "sheets",
        "sheet",
        "bold",
        "spreadsheet-123",
        "42",
        "--start-row",
        "0",
        "--end-row",
        "10",
        "--start-column",
        "-1",
        "--end-column",
        "4",
    ])
    .is_err());
}

#[test]
fn sheets_sheet_italic_accepts_grid_range() {
    let cli = parse(&[
        "sheets",
        "sheet",
        "italic",
        "spreadsheet-123",
        "42",
        "--start-row",
        "0",
        "--end-row",
        "10",
        "--start-column",
        "1",
        "--end-column",
        "4",
    ])
    .unwrap();
    match cli.command {
        Command::Sheets {
            command:
                SheetsCommand::Sheet {
                    command:
                        SheetsSheetCommand::Italic {
                            spreadsheet_id,
                            sheet_id,
                            start_row,
                            end_row,
                            start_column,
                            end_column,
                            off,
                        },
                },
        } => {
            assert_eq!(spreadsheet_id, "spreadsheet-123");
            assert_eq!(sheet_id, 42);
            assert_eq!(start_row, 0);
            assert_eq!(end_row, 10);
            assert_eq!(start_column, 1);
            assert_eq!(end_column, 4);
            assert!(!off);
        }
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn sheets_sheet_italic_accepts_off_flag() {
    let cli = parse(&[
        "sheets",
        "sheet",
        "italic",
        "spreadsheet-123",
        "42",
        "--start-row",
        "0",
        "--end-row",
        "10",
        "--start-column",
        "1",
        "--end-column",
        "4",
        "--off",
    ])
    .unwrap();
    match cli.command {
        Command::Sheets {
            command:
                SheetsCommand::Sheet {
                    command: SheetsSheetCommand::Italic { off, .. },
                },
        } => assert!(off),
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn sheets_sheet_italic_rejects_negative_indexes() {
    assert!(parse(&[
        "sheets",
        "sheet",
        "italic",
        "spreadsheet-123",
        "42",
        "--start-row",
        "0",
        "--end-row",
        "10",
        "--start-column",
        "-1",
        "--end-column",
        "4",
    ])
    .is_err());
}

#[test]
fn sheets_sheet_underline_accepts_grid_range() {
    let cli = parse(&[
        "sheets",
        "sheet",
        "underline",
        "spreadsheet-123",
        "42",
        "--start-row",
        "0",
        "--end-row",
        "10",
        "--start-column",
        "1",
        "--end-column",
        "4",
    ])
    .unwrap();
    match cli.command {
        Command::Sheets {
            command:
                SheetsCommand::Sheet {
                    command:
                        SheetsSheetCommand::Underline {
                            spreadsheet_id,
                            sheet_id,
                            start_row,
                            end_row,
                            start_column,
                            end_column,
                            off,
                        },
                },
        } => {
            assert_eq!(spreadsheet_id, "spreadsheet-123");
            assert_eq!(sheet_id, 42);
            assert_eq!(start_row, 0);
            assert_eq!(end_row, 10);
            assert_eq!(start_column, 1);
            assert_eq!(end_column, 4);
            assert!(!off);
        }
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn sheets_sheet_underline_accepts_off_flag() {
    let cli = parse(&[
        "sheets",
        "sheet",
        "underline",
        "spreadsheet-123",
        "42",
        "--start-row",
        "0",
        "--end-row",
        "10",
        "--start-column",
        "1",
        "--end-column",
        "4",
        "--off",
    ])
    .unwrap();
    match cli.command {
        Command::Sheets {
            command:
                SheetsCommand::Sheet {
                    command: SheetsSheetCommand::Underline { off, .. },
                },
        } => assert!(off),
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn sheets_sheet_underline_rejects_negative_indexes() {
    assert!(parse(&[
        "sheets",
        "sheet",
        "underline",
        "spreadsheet-123",
        "42",
        "--start-row",
        "0",
        "--end-row",
        "10",
        "--start-column",
        "-1",
        "--end-column",
        "4",
    ])
    .is_err());
}

#[test]
fn sheets_sheet_strikethrough_accepts_grid_range() {
    let cli = parse(&[
        "sheets",
        "sheet",
        "strikethrough",
        "spreadsheet-123",
        "42",
        "--start-row",
        "0",
        "--end-row",
        "10",
        "--start-column",
        "1",
        "--end-column",
        "4",
    ])
    .unwrap();
    match cli.command {
        Command::Sheets {
            command:
                SheetsCommand::Sheet {
                    command:
                        SheetsSheetCommand::Strikethrough {
                            spreadsheet_id,
                            sheet_id,
                            start_row,
                            end_row,
                            start_column,
                            end_column,
                            off,
                        },
                },
        } => {
            assert_eq!(spreadsheet_id, "spreadsheet-123");
            assert_eq!(sheet_id, 42);
            assert_eq!(start_row, 0);
            assert_eq!(end_row, 10);
            assert_eq!(start_column, 1);
            assert_eq!(end_column, 4);
            assert!(!off);
        }
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn sheets_sheet_strikethrough_accepts_off_flag() {
    let cli = parse(&[
        "sheets",
        "sheet",
        "strikethrough",
        "spreadsheet-123",
        "42",
        "--start-row",
        "0",
        "--end-row",
        "10",
        "--start-column",
        "1",
        "--end-column",
        "4",
        "--off",
    ])
    .unwrap();
    match cli.command {
        Command::Sheets {
            command:
                SheetsCommand::Sheet {
                    command: SheetsSheetCommand::Strikethrough { off, .. },
                },
        } => assert!(off),
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn sheets_sheet_strikethrough_rejects_negative_indexes() {
    assert!(parse(&[
        "sheets",
        "sheet",
        "strikethrough",
        "spreadsheet-123",
        "42",
        "--start-row",
        "0",
        "--end-row",
        "10",
        "--start-column",
        "-1",
        "--end-column",
        "4",
    ])
    .is_err());
}

#[test]
fn sheets_sheet_horizontal_align_accepts_grid_range_and_alignment() {
    let cli = parse(&[
        "sheets",
        "sheet",
        "horizontal-align",
        "spreadsheet-123",
        "42",
        "--start-row",
        "0",
        "--end-row",
        "10",
        "--start-column",
        "1",
        "--end-column",
        "4",
        "--alignment",
        "center",
    ])
    .unwrap();
    match cli.command {
        Command::Sheets {
            command:
                SheetsCommand::Sheet {
                    command:
                        SheetsSheetCommand::HorizontalAlign {
                            spreadsheet_id,
                            sheet_id,
                            start_row,
                            end_row,
                            start_column,
                            end_column,
                            alignment,
                        },
                },
        } => {
            assert_eq!(spreadsheet_id, "spreadsheet-123");
            assert_eq!(sheet_id, 42);
            assert_eq!(start_row, 0);
            assert_eq!(end_row, 10);
            assert_eq!(start_column, 1);
            assert_eq!(end_column, 4);
            assert_eq!(alignment, SheetsHorizontalAlignment::Center);
        }
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn sheets_sheet_horizontal_align_rejects_unknown_alignment() {
    assert!(parse(&[
        "sheets",
        "sheet",
        "horizontal-align",
        "spreadsheet-123",
        "42",
        "--start-row",
        "0",
        "--end-row",
        "10",
        "--start-column",
        "1",
        "--end-column",
        "4",
        "--alignment",
        "justify",
    ])
    .is_err());
}

#[test]
fn sheets_sheet_horizontal_align_rejects_negative_indexes() {
    assert!(parse(&[
        "sheets",
        "sheet",
        "horizontal-align",
        "spreadsheet-123",
        "42",
        "--start-row",
        "-1",
        "--end-row",
        "10",
        "--start-column",
        "1",
        "--end-column",
        "4",
        "--alignment",
        "left",
    ])
    .is_err());
}

#[test]
fn sheets_sheet_vertical_align_accepts_grid_range_and_alignment() {
    let cli = parse(&[
        "sheets",
        "sheet",
        "vertical-align",
        "spreadsheet-123",
        "42",
        "--start-row",
        "0",
        "--end-row",
        "10",
        "--start-column",
        "1",
        "--end-column",
        "4",
        "--alignment",
        "middle",
    ])
    .unwrap();
    match cli.command {
        Command::Sheets {
            command:
                SheetsCommand::Sheet {
                    command:
                        SheetsSheetCommand::VerticalAlign {
                            spreadsheet_id,
                            sheet_id,
                            start_row,
                            end_row,
                            start_column,
                            end_column,
                            alignment,
                        },
                },
        } => {
            assert_eq!(spreadsheet_id, "spreadsheet-123");
            assert_eq!(sheet_id, 42);
            assert_eq!(start_row, 0);
            assert_eq!(end_row, 10);
            assert_eq!(start_column, 1);
            assert_eq!(end_column, 4);
            assert_eq!(alignment, SheetsVerticalAlignment::Middle);
        }
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn sheets_sheet_vertical_align_rejects_unknown_alignment() {
    assert!(parse(&[
        "sheets",
        "sheet",
        "vertical-align",
        "spreadsheet-123",
        "42",
        "--start-row",
        "0",
        "--end-row",
        "10",
        "--start-column",
        "1",
        "--end-column",
        "4",
        "--alignment",
        "center",
    ])
    .is_err());
}

#[test]
fn sheets_sheet_vertical_align_rejects_negative_indexes() {
    assert!(parse(&[
        "sheets",
        "sheet",
        "vertical-align",
        "spreadsheet-123",
        "42",
        "--start-row",
        "0",
        "--end-row",
        "10",
        "--start-column",
        "-1",
        "--end-column",
        "4",
        "--alignment",
        "top",
    ])
    .is_err());
}

#[test]
fn sheets_sheet_text_wrap_accepts_grid_range_and_strategy() {
    let cli = parse(&[
        "sheets",
        "sheet",
        "text-wrap",
        "spreadsheet-123",
        "42",
        "--start-row",
        "0",
        "--end-row",
        "10",
        "--start-column",
        "1",
        "--end-column",
        "4",
        "--strategy",
        "wrap",
    ])
    .unwrap();
    match cli.command {
        Command::Sheets {
            command:
                SheetsCommand::Sheet {
                    command:
                        SheetsSheetCommand::TextWrap {
                            spreadsheet_id,
                            sheet_id,
                            start_row,
                            end_row,
                            start_column,
                            end_column,
                            strategy,
                        },
                },
        } => {
            assert_eq!(spreadsheet_id, "spreadsheet-123");
            assert_eq!(sheet_id, 42);
            assert_eq!(start_row, 0);
            assert_eq!(end_row, 10);
            assert_eq!(start_column, 1);
            assert_eq!(end_column, 4);
            assert_eq!(strategy, SheetsWrapStrategy::Wrap);
        }
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn sheets_sheet_text_wrap_rejects_unknown_strategy() {
    assert!(parse(&[
        "sheets",
        "sheet",
        "text-wrap",
        "spreadsheet-123",
        "42",
        "--start-row",
        "0",
        "--end-row",
        "10",
        "--start-column",
        "1",
        "--end-column",
        "4",
        "--strategy",
        "shrink",
    ])
    .is_err());
}

#[test]
fn sheets_sheet_text_wrap_rejects_negative_indexes() {
    assert!(parse(&[
        "sheets",
        "sheet",
        "text-wrap",
        "spreadsheet-123",
        "42",
        "--start-row",
        "0",
        "--end-row",
        "10",
        "--start-column",
        "-1",
        "--end-column",
        "4",
        "--strategy",
        "clip",
    ])
    .is_err());
}

#[test]
fn sheets_sheet_text_rotation_accepts_grid_range_and_angle() {
    let cli = parse(&[
        "sheets",
        "sheet",
        "text-rotation",
        "spreadsheet-123",
        "42",
        "--start-row",
        "0",
        "--end-row",
        "10",
        "--start-column",
        "1",
        "--end-column",
        "4",
        "--angle",
        "45",
    ])
    .unwrap();
    match cli.command {
        Command::Sheets {
            command:
                SheetsCommand::Sheet {
                    command:
                        SheetsSheetCommand::TextRotation {
                            spreadsheet_id,
                            sheet_id,
                            start_row,
                            end_row,
                            start_column,
                            end_column,
                            angle,
                        },
                },
        } => {
            assert_eq!(spreadsheet_id, "spreadsheet-123");
            assert_eq!(sheet_id, 42);
            assert_eq!(start_row, 0);
            assert_eq!(end_row, 10);
            assert_eq!(start_column, 1);
            assert_eq!(end_column, 4);
            assert_eq!(angle, 45);
        }
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn sheets_sheet_text_rotation_rejects_out_of_range_angle() {
    assert!(parse(&[
        "sheets",
        "sheet",
        "text-rotation",
        "spreadsheet-123",
        "42",
        "--start-row",
        "0",
        "--end-row",
        "10",
        "--start-column",
        "1",
        "--end-column",
        "4",
        "--angle",
        "91",
    ])
    .is_err());
}

#[test]
fn sheets_sheet_text_rotation_rejects_negative_indexes() {
    assert!(parse(&[
        "sheets",
        "sheet",
        "text-rotation",
        "spreadsheet-123",
        "42",
        "--start-row",
        "0",
        "--end-row",
        "10",
        "--start-column",
        "-1",
        "--end-column",
        "4",
        "--angle",
        "45",
    ])
    .is_err());
}

#[test]
fn sheets_sheet_text_direction_accepts_grid_range_and_direction() {
    let cli = parse(&[
        "sheets",
        "sheet",
        "text-direction",
        "spreadsheet-123",
        "42",
        "--start-row",
        "0",
        "--end-row",
        "10",
        "--start-column",
        "1",
        "--end-column",
        "4",
        "--direction",
        "right-to-left",
    ])
    .unwrap();
    match cli.command {
        Command::Sheets {
            command:
                SheetsCommand::Sheet {
                    command:
                        SheetsSheetCommand::TextDirection {
                            spreadsheet_id,
                            sheet_id,
                            start_row,
                            end_row,
                            start_column,
                            end_column,
                            direction,
                        },
                },
        } => {
            assert_eq!(spreadsheet_id, "spreadsheet-123");
            assert_eq!(sheet_id, 42);
            assert_eq!(start_row, 0);
            assert_eq!(end_row, 10);
            assert_eq!(start_column, 1);
            assert_eq!(end_column, 4);
            assert_eq!(direction, SheetsTextDirection::RightToLeft);
        }
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn sheets_sheet_text_direction_rejects_negative_indexes() {
    assert!(parse(&[
        "sheets",
        "sheet",
        "text-direction",
        "spreadsheet-123",
        "42",
        "--start-row",
        "0",
        "--end-row",
        "10",
        "--start-column",
        "-1",
        "--end-column",
        "4",
        "--direction",
        "left-to-right",
    ])
    .is_err());
}

#[test]
fn sheets_sheet_note_accepts_grid_range_and_note() {
    let cli = parse(&[
        "sheets",
        "sheet",
        "note",
        "spreadsheet-123",
        "42",
        "--start-row",
        "0",
        "--end-row",
        "10",
        "--start-column",
        "1",
        "--end-column",
        "4",
        "Review this input",
    ])
    .unwrap();
    match cli.command {
        Command::Sheets {
            command:
                SheetsCommand::Sheet {
                    command:
                        SheetsSheetCommand::Note {
                            spreadsheet_id,
                            sheet_id,
                            start_row,
                            end_row,
                            start_column,
                            end_column,
                            note,
                            clear,
                        },
                },
        } => {
            assert_eq!(spreadsheet_id, "spreadsheet-123");
            assert_eq!(sheet_id, 42);
            assert_eq!(start_row, 0);
            assert_eq!(end_row, 10);
            assert_eq!(start_column, 1);
            assert_eq!(end_column, 4);
            assert_eq!(note.as_deref(), Some("Review this input"));
            assert!(!clear);
        }
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn sheets_sheet_note_rejects_negative_indexes() {
    assert!(parse(&[
        "sheets",
        "sheet",
        "note",
        "spreadsheet-123",
        "42",
        "--start-row",
        "0",
        "--end-row",
        "10",
        "--start-column",
        "-1",
        "--end-column",
        "4",
        "Review this input",
    ])
    .is_err());
}

#[test]
fn sheets_sheet_note_clear_accepts_grid_range() {
    let cli = parse(&[
        "sheets",
        "sheet",
        "note",
        "spreadsheet-123",
        "42",
        "--start-row",
        "0",
        "--end-row",
        "10",
        "--start-column",
        "1",
        "--end-column",
        "4",
        "--clear",
    ])
    .unwrap();
    match cli.command {
        Command::Sheets {
            command:
                SheetsCommand::Sheet {
                    command:
                        SheetsSheetCommand::Note {
                            spreadsheet_id,
                            sheet_id,
                            start_row,
                            end_row,
                            start_column,
                            end_column,
                            note,
                            clear,
                        },
                },
        } => {
            assert_eq!(spreadsheet_id, "spreadsheet-123");
            assert_eq!(sheet_id, 42);
            assert_eq!(start_row, 0);
            assert_eq!(end_row, 10);
            assert_eq!(start_column, 1);
            assert_eq!(end_column, 4);
            assert_eq!(note, None);
            assert!(clear);
        }
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn sheets_sheet_note_clear_rejects_negative_indexes() {
    assert!(parse(&[
        "sheets",
        "sheet",
        "note",
        "spreadsheet-123",
        "42",
        "--start-row",
        "0",
        "--end-row",
        "10",
        "--start-column",
        "-1",
        "--end-column",
        "4",
        "--clear",
    ])
    .is_err());
}

#[test]
fn sheets_sheet_data_validation_list_accepts_values_and_options() {
    let cli = parse(&[
        "sheets",
        "sheet",
        "data-validation-list",
        "spreadsheet-123",
        "42",
        "--start-row",
        "1",
        "--end-row",
        "20",
        "--start-column",
        "3",
        "--end-column",
        "4",
        "--value",
        "Open",
        "--value",
        "Closed",
        "--allow-invalid",
        "--hide-dropdown",
        "--input-message",
        "Pick a status",
    ])
    .unwrap();
    match cli.command {
        Command::Sheets {
            command:
                SheetsCommand::Sheet {
                    command:
                        SheetsSheetCommand::DataValidationList {
                            spreadsheet_id,
                            sheet_id,
                            start_row,
                            end_row,
                            start_column,
                            end_column,
                            values,
                            allow_invalid,
                            hide_dropdown,
                            input_message,
                            clear,
                        },
                },
        } => {
            assert_eq!(spreadsheet_id, "spreadsheet-123");
            assert_eq!(sheet_id, 42);
            assert_eq!(start_row, 1);
            assert_eq!(end_row, 20);
            assert_eq!(start_column, 3);
            assert_eq!(end_column, 4);
            assert_eq!(values, vec!["Open", "Closed"]);
            assert!(allow_invalid);
            assert!(hide_dropdown);
            assert_eq!(input_message.as_deref(), Some("Pick a status"));
            assert!(!clear);
        }
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn sheets_sheet_data_validation_list_clear_accepts_grid_range() {
    let cli = parse(&[
        "sheets",
        "sheet",
        "data-validation-list",
        "spreadsheet-123",
        "42",
        "--start-row",
        "1",
        "--end-row",
        "20",
        "--start-column",
        "3",
        "--end-column",
        "4",
        "--clear",
    ])
    .unwrap();
    match cli.command {
        Command::Sheets {
            command:
                SheetsCommand::Sheet {
                    command:
                        SheetsSheetCommand::DataValidationList {
                            spreadsheet_id,
                            sheet_id,
                            start_row,
                            end_row,
                            start_column,
                            end_column,
                            values,
                            clear,
                            ..
                        },
                },
        } => {
            assert_eq!(spreadsheet_id, "spreadsheet-123");
            assert_eq!(sheet_id, 42);
            assert_eq!(start_row, 1);
            assert_eq!(end_row, 20);
            assert_eq!(start_column, 3);
            assert_eq!(end_column, 4);
            assert!(values.is_empty());
            assert!(clear);
        }
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn sheets_sheet_data_validation_list_rejects_values_with_clear() {
    assert!(parse(&[
        "sheets",
        "sheet",
        "data-validation-list",
        "spreadsheet-123",
        "42",
        "--start-row",
        "1",
        "--end-row",
        "20",
        "--start-column",
        "3",
        "--end-column",
        "4",
        "--value",
        "Open",
        "--clear",
    ])
    .is_err());
}

#[test]
fn sheets_sheet_data_validation_checkbox_accepts_options() {
    let cli = parse(&[
        "sheets",
        "sheet",
        "data-validation-checkbox",
        "spreadsheet-123",
        "42",
        "--start-row",
        "1",
        "--end-row",
        "20",
        "--start-column",
        "3",
        "--end-column",
        "4",
        "--checked-value",
        "Done",
        "--unchecked-value",
        "Todo",
        "--allow-invalid",
        "--input-message",
        "Mark complete",
    ])
    .unwrap();
    match cli.command {
        Command::Sheets {
            command:
                SheetsCommand::Sheet {
                    command:
                        SheetsSheetCommand::DataValidationCheckbox {
                            spreadsheet_id,
                            sheet_id,
                            start_row,
                            end_row,
                            start_column,
                            end_column,
                            checked_value,
                            unchecked_value,
                            allow_invalid,
                            input_message,
                            clear,
                        },
                },
        } => {
            assert_eq!(spreadsheet_id, "spreadsheet-123");
            assert_eq!(sheet_id, 42);
            assert_eq!(start_row, 1);
            assert_eq!(end_row, 20);
            assert_eq!(start_column, 3);
            assert_eq!(end_column, 4);
            assert_eq!(checked_value.as_deref(), Some("Done"));
            assert_eq!(unchecked_value.as_deref(), Some("Todo"));
            assert!(allow_invalid);
            assert_eq!(input_message.as_deref(), Some("Mark complete"));
            assert!(!clear);
        }
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn sheets_sheet_data_validation_checkbox_clear_accepts_grid_range() {
    let cli = parse(&[
        "sheets",
        "sheet",
        "data-validation-checkbox",
        "spreadsheet-123",
        "42",
        "--start-row",
        "1",
        "--end-row",
        "20",
        "--start-column",
        "3",
        "--end-column",
        "4",
        "--clear",
    ])
    .unwrap();
    match cli.command {
        Command::Sheets {
            command:
                SheetsCommand::Sheet {
                    command:
                        SheetsSheetCommand::DataValidationCheckbox {
                            spreadsheet_id,
                            sheet_id,
                            start_row,
                            end_row,
                            start_column,
                            end_column,
                            checked_value,
                            unchecked_value,
                            clear,
                            ..
                        },
                },
        } => {
            assert_eq!(spreadsheet_id, "spreadsheet-123");
            assert_eq!(sheet_id, 42);
            assert_eq!(start_row, 1);
            assert_eq!(end_row, 20);
            assert_eq!(start_column, 3);
            assert_eq!(end_column, 4);
            assert!(checked_value.is_none());
            assert!(unchecked_value.is_none());
            assert!(clear);
        }
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn sheets_sheet_data_validation_checkbox_requires_checked_value_before_unchecked_value() {
    assert!(parse(&[
        "sheets",
        "sheet",
        "data-validation-checkbox",
        "spreadsheet-123",
        "42",
        "--start-row",
        "1",
        "--end-row",
        "20",
        "--start-column",
        "3",
        "--end-column",
        "4",
        "--unchecked-value",
        "Todo",
    ])
    .is_err());
}

#[test]
fn sheets_sheet_data_validation_checkbox_rejects_options_with_clear() {
    assert!(parse(&[
        "sheets",
        "sheet",
        "data-validation-checkbox",
        "spreadsheet-123",
        "42",
        "--start-row",
        "1",
        "--end-row",
        "20",
        "--start-column",
        "3",
        "--end-column",
        "4",
        "--checked-value",
        "Done",
        "--clear",
    ])
    .is_err());
}

#[test]
fn sheets_sheet_conditional_format_color_accepts_rule_options() {
    let cli = parse(&[
        "sheets",
        "sheet",
        "conditional-format-color",
        "spreadsheet-123",
        "42",
        "--start-row",
        "1",
        "--end-row",
        "20",
        "--start-column",
        "3",
        "--end-column",
        "4",
        "--condition",
        "number-greater",
        "--value",
        "100",
        "--background-color",
        "#ffcccc",
        "--text-color",
        "990000",
        "--index",
        "2",
    ])
    .unwrap();
    match cli.command {
        Command::Sheets {
            command:
                SheetsCommand::Sheet {
                    command:
                        SheetsSheetCommand::ConditionalFormatColor {
                            spreadsheet_id,
                            sheet_id,
                            start_row,
                            end_row,
                            start_column,
                            end_column,
                            condition,
                            value,
                            background_color,
                            text_color,
                            index,
                        },
                },
        } => {
            assert_eq!(spreadsheet_id, "spreadsheet-123");
            assert_eq!(sheet_id, 42);
            assert_eq!(start_row, 1);
            assert_eq!(end_row, 20);
            assert_eq!(start_column, 3);
            assert_eq!(end_column, 4);
            assert_eq!(condition, SheetsConditionalFormatCondition::NumberGreater);
            assert_eq!(value, "100");
            assert_eq!(background_color.as_deref(), Some("#ffcccc"));
            assert_eq!(text_color.as_deref(), Some("990000"));
            assert_eq!(index, 2);
        }
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn sheets_sheet_conditional_format_color_rejects_negative_index() {
    assert!(parse(&[
        "sheets",
        "sheet",
        "conditional-format-color",
        "spreadsheet-123",
        "42",
        "--start-row",
        "1",
        "--end-row",
        "20",
        "--start-column",
        "3",
        "--end-column",
        "4",
        "--condition",
        "text-contains",
        "--value",
        "Blocked",
        "--background-color",
        "#ffeeee",
        "--index",
        "-1",
    ])
    .is_err());
}

#[test]
fn sheets_sheet_conditional_format_update_accepts_replacement_rule_options() {
    let cli = parse(&[
        "sheets",
        "sheet",
        "conditional-format-update",
        "spreadsheet-123",
        "42",
        "3",
        "--start-row",
        "1",
        "--end-row",
        "20",
        "--start-column",
        "3",
        "--end-column",
        "4",
        "--condition",
        "text-contains",
        "--value",
        "Blocked",
        "--background-color",
        "#ffeeee",
    ])
    .unwrap();
    match cli.command {
        Command::Sheets {
            command:
                SheetsCommand::Sheet {
                    command:
                        SheetsSheetCommand::ConditionalFormatUpdate {
                            spreadsheet_id,
                            sheet_id,
                            index,
                            start_row,
                            end_row,
                            start_column,
                            end_column,
                            condition,
                            value,
                            background_color,
                            text_color,
                        },
                },
        } => {
            assert_eq!(spreadsheet_id, "spreadsheet-123");
            assert_eq!(sheet_id, 42);
            assert_eq!(index, 3);
            assert_eq!(start_row, 1);
            assert_eq!(end_row, 20);
            assert_eq!(start_column, 3);
            assert_eq!(end_column, 4);
            assert_eq!(condition, SheetsConditionalFormatCondition::TextContains);
            assert_eq!(value, "Blocked");
            assert_eq!(background_color.as_deref(), Some("#ffeeee"));
            assert_eq!(text_color, None);
        }
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn sheets_sheet_conditional_format_update_rejects_negative_index() {
    assert!(parse(&[
        "sheets",
        "sheet",
        "conditional-format-update",
        "spreadsheet-123",
        "42",
        "-1",
        "--start-row",
        "1",
        "--end-row",
        "20",
        "--start-column",
        "3",
        "--end-column",
        "4",
        "--condition",
        "text-contains",
        "--value",
        "Blocked",
        "--background-color",
        "#ffeeee",
    ])
    .is_err());
}

#[test]
fn sheets_sheet_conditional_format_delete_accepts_sheet_id_and_index() {
    let cli = parse(&[
        "sheets",
        "sheet",
        "conditional-format-delete",
        "spreadsheet-123",
        "42",
        "3",
    ])
    .unwrap();
    match cli.command {
        Command::Sheets {
            command:
                SheetsCommand::Sheet {
                    command:
                        SheetsSheetCommand::ConditionalFormatDelete {
                            spreadsheet_id,
                            sheet_id,
                            index,
                        },
                },
        } => {
            assert_eq!(spreadsheet_id, "spreadsheet-123");
            assert_eq!(sheet_id, 42);
            assert_eq!(index, 3);
        }
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn sheets_sheet_conditional_format_delete_rejects_negative_index() {
    assert!(parse(&[
        "sheets",
        "sheet",
        "conditional-format-delete",
        "spreadsheet-123",
        "42",
        "-1",
    ])
    .is_err());
}

#[test]
fn sheets_sheet_conditional_format_move_accepts_sheet_id_and_indexes() {
    let cli = parse(&[
        "sheets",
        "sheet",
        "conditional-format-move",
        "spreadsheet-123",
        "42",
        "3",
        "0",
    ])
    .unwrap();
    match cli.command {
        Command::Sheets {
            command:
                SheetsCommand::Sheet {
                    command:
                        SheetsSheetCommand::ConditionalFormatMove {
                            spreadsheet_id,
                            sheet_id,
                            index,
                            new_index,
                        },
                },
        } => {
            assert_eq!(spreadsheet_id, "spreadsheet-123");
            assert_eq!(sheet_id, 42);
            assert_eq!(index, 3);
            assert_eq!(new_index, 0);
        }
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn sheets_sheet_conditional_format_move_rejects_negative_indexes() {
    assert!(parse(&[
        "sheets",
        "sheet",
        "conditional-format-move",
        "spreadsheet-123",
        "42",
        "-1",
        "0",
    ])
    .is_err());
    assert!(parse(&[
        "sheets",
        "sheet",
        "conditional-format-move",
        "spreadsheet-123",
        "42",
        "1",
        "-1",
    ])
    .is_err());
}

#[test]
fn sheets_sheet_protect_range_accepts_grid_range_and_options() {
    let cli = parse(&[
        "sheets",
        "sheet",
        "protect-range",
        "spreadsheet-123",
        "42",
        "--start-row",
        "0",
        "--end-row",
        "1",
        "--start-column",
        "0",
        "--end-column",
        "5",
        "--description",
        "Lock headers",
        "--warning-only",
    ])
    .unwrap();
    match cli.command {
        Command::Sheets {
            command:
                SheetsCommand::Sheet {
                    command:
                        SheetsSheetCommand::ProtectRange {
                            spreadsheet_id,
                            sheet_id,
                            start_row,
                            end_row,
                            start_column,
                            end_column,
                            description,
                            warning_only,
                        },
                },
        } => {
            assert_eq!(spreadsheet_id, "spreadsheet-123");
            assert_eq!(sheet_id, 42);
            assert_eq!(start_row, 0);
            assert_eq!(end_row, 1);
            assert_eq!(start_column, 0);
            assert_eq!(end_column, 5);
            assert_eq!(description.as_deref(), Some("Lock headers"));
            assert!(warning_only);
        }
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn sheets_sheet_protect_range_rejects_negative_indexes() {
    assert!(parse(&[
        "sheets",
        "sheet",
        "protect-range",
        "spreadsheet-123",
        "42",
        "--start-row",
        "-1",
        "--end-row",
        "1",
        "--start-column",
        "0",
        "--end-column",
        "5",
    ])
    .is_err());
}

#[test]
fn sheets_sheet_add_named_range_accepts_grid_range_and_optional_id() {
    let cli = parse(&[
        "sheets",
        "sheet",
        "add-named-range",
        "spreadsheet-123",
        "42",
        "HeaderCells",
        "--start-row",
        "0",
        "--end-row",
        "1",
        "--start-column",
        "0",
        "--end-column",
        "5",
        "--named-range-id",
        "header_cells",
    ])
    .unwrap();
    match cli.command {
        Command::Sheets {
            command:
                SheetsCommand::Sheet {
                    command:
                        SheetsSheetCommand::AddNamedRange {
                            spreadsheet_id,
                            sheet_id,
                            name,
                            start_row,
                            end_row,
                            start_column,
                            end_column,
                            named_range_id,
                        },
                },
        } => {
            assert_eq!(spreadsheet_id, "spreadsheet-123");
            assert_eq!(sheet_id, 42);
            assert_eq!(name, "HeaderCells");
            assert_eq!(start_row, 0);
            assert_eq!(end_row, 1);
            assert_eq!(start_column, 0);
            assert_eq!(end_column, 5);
            assert_eq!(named_range_id.as_deref(), Some("header_cells"));
        }
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn sheets_sheet_add_named_range_rejects_negative_indexes() {
    assert!(parse(&[
        "sheets",
        "sheet",
        "add-named-range",
        "spreadsheet-123",
        "42",
        "HeaderCells",
        "--start-row",
        "-1",
        "--end-row",
        "1",
        "--start-column",
        "0",
        "--end-column",
        "5",
    ])
    .is_err());
}

#[test]
fn sheets_sheet_delete_named_range_accepts_named_range_id() {
    let cli = parse(&[
        "sheets",
        "sheet",
        "delete-named-range",
        "spreadsheet-123",
        "header_cells",
    ])
    .unwrap();
    match cli.command {
        Command::Sheets {
            command:
                SheetsCommand::Sheet {
                    command:
                        SheetsSheetCommand::DeleteNamedRange {
                            spreadsheet_id,
                            named_range_id,
                        },
                },
        } => {
            assert_eq!(spreadsheet_id, "spreadsheet-123");
            assert_eq!(named_range_id, "header_cells");
        }
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn sheets_sheet_update_named_range_accepts_name_and_grid_range() {
    let cli = parse(&[
        "sheets",
        "sheet",
        "update-named-range",
        "spreadsheet-123",
        "header_cells",
        "--name",
        "HeaderRows",
        "--sheet-id",
        "42",
        "--start-row",
        "0",
        "--end-row",
        "2",
        "--start-column",
        "0",
        "--end-column",
        "5",
    ])
    .unwrap();
    match cli.command {
        Command::Sheets {
            command:
                SheetsCommand::Sheet {
                    command:
                        SheetsSheetCommand::UpdateNamedRange {
                            spreadsheet_id,
                            named_range_id,
                            name,
                            sheet_id,
                            start_row,
                            end_row,
                            start_column,
                            end_column,
                        },
                },
        } => {
            assert_eq!(spreadsheet_id, "spreadsheet-123");
            assert_eq!(named_range_id, "header_cells");
            assert_eq!(name.as_deref(), Some("HeaderRows"));
            assert_eq!(sheet_id, Some(42));
            assert_eq!(start_row, Some(0));
            assert_eq!(end_row, Some(2));
            assert_eq!(start_column, Some(0));
            assert_eq!(end_column, Some(5));
        }
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn sheets_sheet_update_named_range_rejects_negative_indexes() {
    assert!(parse(&[
        "sheets",
        "sheet",
        "update-named-range",
        "spreadsheet-123",
        "header_cells",
        "--sheet-id",
        "42",
        "--start-row",
        "-1",
        "--end-row",
        "2",
        "--start-column",
        "0",
        "--end-column",
        "5",
    ])
    .is_err());
}

#[test]
fn sheets_sheet_update_protected_range_accepts_description_and_mode() {
    let cli = parse(&[
        "sheets",
        "sheet",
        "update-protected-range",
        "spreadsheet-123",
        "7",
        "--description",
        "Editable warning",
        "--warning-only",
    ])
    .unwrap();
    match cli.command {
        Command::Sheets {
            command:
                SheetsCommand::Sheet {
                    command:
                        SheetsSheetCommand::UpdateProtectedRange {
                            spreadsheet_id,
                            protected_range_id,
                            description,
                            warning_only,
                            enforce,
                        },
                },
        } => {
            assert_eq!(spreadsheet_id, "spreadsheet-123");
            assert_eq!(protected_range_id, 7);
            assert_eq!(description.as_deref(), Some("Editable warning"));
            assert!(warning_only);
            assert!(!enforce);
        }
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn sheets_sheet_update_protected_range_requires_one_update() {
    assert!(parse(&[
        "sheets",
        "sheet",
        "update-protected-range",
        "spreadsheet-123",
        "7",
    ])
    .is_err());
}

#[test]
fn sheets_sheet_update_protected_range_rejects_conflicting_modes() {
    assert!(parse(&[
        "sheets",
        "sheet",
        "update-protected-range",
        "spreadsheet-123",
        "7",
        "--warning-only",
        "--enforce",
    ])
    .is_err());
}

#[test]
fn sheets_sheet_unprotect_range_accepts_protected_range_id() {
    let cli = parse(&["sheets", "sheet", "unprotect-range", "spreadsheet-123", "7"]).unwrap();
    match cli.command {
        Command::Sheets {
            command:
                SheetsCommand::Sheet {
                    command:
                        SheetsSheetCommand::UnprotectRange {
                            spreadsheet_id,
                            protected_range_id,
                        },
                },
        } => {
            assert_eq!(spreadsheet_id, "spreadsheet-123");
            assert_eq!(protected_range_id, 7);
        }
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn sheets_sheet_unprotect_range_rejects_negative_protected_range_id() {
    assert!(parse(&[
        "sheets",
        "sheet",
        "unprotect-range",
        "spreadsheet-123",
        "-1",
    ])
    .is_err());
}

#[test]
fn sheets_sheet_tab_color_accepts_sheet_id_and_color() {
    let cli = parse(&[
        "sheets",
        "sheet",
        "tab-color",
        "spreadsheet-123",
        "42",
        "#3366cc",
    ])
    .unwrap();
    match cli.command {
        Command::Sheets {
            command:
                SheetsCommand::Sheet {
                    command:
                        SheetsSheetCommand::TabColor {
                            spreadsheet_id,
                            sheet_id,
                            color,
                        },
                },
        } => {
            assert_eq!(spreadsheet_id, "spreadsheet-123");
            assert_eq!(sheet_id, 42);
            assert_eq!(color, "#3366cc");
        }
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn sheets_sheet_clear_tab_color_accepts_sheet_id() {
    let cli = parse(&[
        "sheets",
        "sheet",
        "clear-tab-color",
        "spreadsheet-123",
        "42",
    ])
    .unwrap();
    match cli.command {
        Command::Sheets {
            command:
                SheetsCommand::Sheet {
                    command:
                        SheetsSheetCommand::ClearTabColor {
                            spreadsheet_id,
                            sheet_id,
                        },
                },
        } => {
            assert_eq!(spreadsheet_id, "spreadsheet-123");
            assert_eq!(sheet_id, 42);
        }
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn sheets_sheet_hide_accepts_sheet_id() {
    let cli = parse(&["sheets", "sheet", "hide", "spreadsheet-123", "42"]).unwrap();
    match cli.command {
        Command::Sheets {
            command:
                SheetsCommand::Sheet {
                    command:
                        SheetsSheetCommand::Hide {
                            spreadsheet_id,
                            sheet_id,
                        },
                },
        } => {
            assert_eq!(spreadsheet_id, "spreadsheet-123");
            assert_eq!(sheet_id, 42);
        }
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn sheets_sheet_unhide_accepts_sheet_id() {
    let cli = parse(&["sheets", "sheet", "unhide", "spreadsheet-123", "42"]).unwrap();
    match cli.command {
        Command::Sheets {
            command:
                SheetsCommand::Sheet {
                    command:
                        SheetsSheetCommand::Unhide {
                            spreadsheet_id,
                            sheet_id,
                        },
                },
        } => {
            assert_eq!(spreadsheet_id, "spreadsheet-123");
            assert_eq!(sheet_id, 42);
        }
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn sheets_values_rejects_unknown_enum_values() {
    assert!(parse(&[
        "sheets",
        "values",
        "get",
        "spreadsheet-123",
        "Sheet1!A1:B2",
        "--value-render-option",
        "displayed",
    ])
    .is_err());
    assert!(parse(&[
        "sheets",
        "values",
        "update",
        "spreadsheet-123",
        "Sheet1!A1:B2",
        "--values",
        "-",
        "--value-input-option",
        "typed",
    ])
    .is_err());
    assert!(parse(&[
        "sheets",
        "values",
        "append",
        "spreadsheet-123",
        "Sheet1!A:B",
        "--values",
        "-",
        "--insert-data-option",
        "replace",
    ])
    .is_err());
}

#[test]
fn sheets_help_uses_short_spreadsheet_id_wording() {
    for args in [
        &["sheets", "get", "--help"][..],
        &["sheets", "batch-update", "--help"],
        &["sheets", "values", "get", "--help"],
        &["sheets", "values", "update", "--help"],
        &["sheets", "values", "append", "--help"],
        &["sheets", "values", "clear", "--help"],
    ] {
        let help = help(args);

        assert!(help.contains("Spreadsheet ID"));
        assert!(!help.contains("Google Sheets Spreadsheet ID"));
    }

    let get_help = help(&["sheets", "get", "--help"]);
    assert!(get_help.contains("Read raw spreadsheet metadata"));
    assert!(get_help.contains("Spreadsheet ID to read"));
    assert!(get_help.contains("Limit returned grid data to an A1 range"));
    assert!(!get_help.contains("Fetch raw Google Sheets Spreadsheet metadata"));
    assert!(!get_help.contains("Google Sheets A1 Range"));

    let values_get_help = help(&["sheets", "values", "get", "--help"]);
    assert!(values_get_help.contains("Read raw sheet values"));
    assert!(values_get_help.contains("Spreadsheet ID to read"));
    assert!(values_get_help.contains("Single A1 range to read"));
    assert!(values_get_help.contains("A1 range to read. Repeat for multiple ranges"));
    assert!(values_get_help.contains("Return values formatted as displayed in the sheet"));
    assert!(!values_get_help.contains("Fetch raw Google Sheets values"));
    assert!(!values_get_help.contains("Single Google Sheets A1 Range to fetch"));
    assert!(!values_get_help.contains("Google Sheets A1 Range to fetch"));
    assert!(!values_get_help.contains("Return values formatted as displayed in Google Sheets"));

    let values_help = help(&["sheets", "values", "--help"]);
    assert!(values_help.contains("Read and write sheet values"));
    assert!(!values_help.contains("Read and write Google Sheets cell values"));

    for args in [
        &["sheets", "values", "get", "--help"][..],
        &["sheets", "values", "update", "--help"],
        &["sheets", "values", "append", "--help"],
        &["sheets", "values", "clear", "--help"],
    ] {
        let help = help(args);

        assert!(!help.contains("Google Sheets A1 range"));
        assert!(!help.contains("Google Sheets A1 Range"));
    }

    let batch_update_help = help(&["sheets", "batch-update", "--help"]);
    assert!(batch_update_help.contains("Apply a raw structural spreadsheet update request body"));
    assert!(!batch_update_help
        .contains("Apply a raw Google Sheets structural Batch Update request body"));

    let values_update_help = help(&["sheets", "values", "update", "--help"]);
    assert!(values_update_help.contains("Update sheet values"));
    assert!(values_update_help.contains("Path to a ValueRange JSON request body"));
    assert!(!values_update_help.contains("Update a Google Sheets ValueRange"));
    assert!(!values_update_help.contains("Path to a Google ValueRange JSON request body"));

    let values_append_help = help(&["sheets", "values", "append", "--help"]);
    assert!(values_append_help.contains("Path to a ValueRange JSON request body"));
    assert!(values_append_help.contains("How appended data should be inserted"));
    assert!(!values_append_help.contains("Path to a Google ValueRange JSON request body"));
    assert!(!values_append_help.contains("How Google Sheets should insert appended data"));
}

#[test]
fn sheets_batch_update_with_requests_path() {
    let cli = parse(&[
        "sheets",
        "batch-update",
        "spreadsheet-123",
        "--requests",
        "requests.json",
    ])
    .unwrap();
    match cli.command {
        Command::Sheets {
            command:
                SheetsCommand::BatchUpdate {
                    spreadsheet_id,
                    requests,
                },
        } => {
            assert_eq!(spreadsheet_id, "spreadsheet-123");
            assert_eq!(requests, "requests.json");
        }
        _ => panic!("unexpected parse result"),
    }
}

#[test]
fn sheets_batch_update_requires_requests() {
    assert!(parse(&["sheets", "batch-update", "spreadsheet-123"]).is_err());
}

#[test]
fn sheets_batch_update_help_explains_request_shape() {
    let help = help(&["sheets", "batch-update", "--help"]);

    assert!(
        help.contains("--requests reads the full Google Sheets spreadsheets.batchUpdate JSON body")
    );
    assert!(help.contains("not only the requests array"));
}

#[test]
fn sheets_parent_help_surfaces_nested_commands() {
    let help = help(&["sheets", "--help"]);

    for expected in [
        "Common nested commands:",
        "goog sheets values get-cell",
        "goog sheets values update-table",
        "goog sheets values append-row",
        "goog sheets values append-table",
        "goog sheets sheet copy-to",
        "goog sheets sheet sort-range",
        "goog sheets sheet delete-duplicates",
        "goog sheets sheet protect-range",
        "goog sheets values --help",
        "goog sheets sheet --help",
    ] {
        assert!(
            help.contains(expected),
            "sheets parent help should contain {expected:?}"
        );
    }
}

#[test]
fn global_account_flag() {
    let cli = parse(&["--account", "me@example.com", "auth", "list"]).unwrap();
    assert_eq!(cli.account.as_deref(), Some("me@example.com"));
}

#[test]
fn global_account_flag_after_subcommand() {
    let cli = parse(&["drive", "ls", "--account", "me@example.com"]).unwrap();
    assert_eq!(cli.account.as_deref(), Some("me@example.com"));
}

#[test]
fn global_quiet_flag() {
    let cli = parse(&["--quiet", "auth", "list"]).unwrap();
    assert!(cli.quiet);
}

#[test]
fn docs_suggestion_commands_parse_and_normalize_document_url() {
    let Command::Docs { mut command } = parse(&[
        "docs",
        "suggestion-accept",
        "https://docs.google.com/document/d/document-123/edit",
        "--suggestion-id",
        "suggest.a",
        "--suggestion-id",
        "suggest.b",
    ])
    .unwrap()
    .command
    else {
        panic!("unexpected parse result");
    };
    command.normalize_document_id();
    let DocsCommand::SuggestionAccept {
        document_id,
        suggestion_ids,
        all,
    } = command
    else {
        panic!("unexpected Docs command");
    };
    assert_eq!(document_id, "document-123");
    assert_eq!(suggestion_ids, ["suggest.a", "suggest.b"]);
    assert!(!all);

    let Command::Docs {
        command:
            DocsCommand::SuggestionReject {
                suggestion_ids,
                all,
                ..
            },
    } = parse(&["docs", "suggestion-reject", "document-123", "--all"])
        .unwrap()
        .command
    else {
        panic!("unexpected parse result");
    };
    assert!(suggestion_ids.is_empty());
    assert!(all);

    let Command::Docs {
        command: DocsCommand::Suggestions { document_id, open },
    } = parse(&["docs", "suggestions", "document-123", "--open"])
        .unwrap()
        .command
    else {
        panic!("unexpected parse result");
    };
    assert_eq!(document_id, "document-123");
    assert!(open);
}

#[test]
fn docs_suggestion_actions_require_one_selection() {
    assert!(parse(&["docs", "suggestion-accept", "document-123"]).is_err());
    assert!(parse(&[
        "docs",
        "suggestion-reject",
        "document-123",
        "--all",
        "--suggestion-id",
        "suggest.a",
    ])
    .is_err());
    assert!(parse(&["docs", "suggestion-delete", "document-123", "--all"]).is_err());
    assert!(parse(&["docs", "suggestion-delete", "document-123"]).is_err());
}
