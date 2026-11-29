use base64::Engine;

use super::draft::{PayloadBody, PayloadHeader, PayloadPart};
use super::{DraftAttachment, DraftBody, DraftBodyFormat, DraftMessage, ForwardedMessage};

fn encoded(value: &[u8]) -> Option<String> {
    Some(base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(value))
}

fn header(name: &str, value: &str) -> PayloadHeader {
    PayloadHeader {
        name: name.into(),
        value: value.into(),
    }
}

fn leaf(mime_type: &str, filename: &str, headers: Vec<PayloadHeader>, data: &[u8]) -> PayloadPart {
    PayloadPart {
        mime_type: mime_type.into(),
        filename: filename.into(),
        headers,
        body: PayloadBody {
            attachment_id: None,
            data: encoded(data),
        },
        parts: vec![],
    }
}

fn original_payload() -> PayloadPart {
    PayloadPart {
        mime_type: "multipart/mixed".into(),
        headers: vec![
            header("From", "Alice <alice@example.com>"),
            header("To", "me@example.com"),
            header("Date", "Mon, 1 Jun 2026 09:00:00 +0700"),
            header("Subject", "Plan"),
            header("Message-ID", "<original@example.com>"),
        ],
        parts: vec![
            PayloadPart {
                mime_type: "multipart/alternative".into(),
                parts: vec![
                    leaf("text/plain", "", vec![], b"Original text"),
                    leaf("text/html", "", vec![], b"<p>Original <b>html</b></p>"),
                ],
                ..PayloadPart::default()
            },
            leaf(
                "application/pdf",
                "plan.pdf",
                vec![header(
                    "Content-Disposition",
                    "attachment; filename=\"plan.pdf\"",
                )],
                b"pdf bytes",
            ),
        ],
        ..PayloadPart::default()
    }
}

#[test]
fn forward_quotes_headers_and_body_and_keeps_attachments() {
    let forwarded =
        ForwardedMessage::from_payload("thread-123".into(), &original_payload()).unwrap();

    let message = forwarded.address_forward(DraftMessage {
        to: vec!["bob@example.com".into()],
        body: DraftBody::new("FYI <see below>", DraftBodyFormat::PlainText),
        attachments: vec![DraftAttachment {
            filename: "notes.txt".into(),
            content_type: "text/plain".into(),
            data: b"notes".to_vec(),
            content_id: None,
        }],
        ..DraftMessage::default()
    });

    assert_eq!(message.subject, "Fwd: Plan");
    assert_eq!(
        message.body.text.as_deref(),
        Some(
            "FYI <see below>\n\n---------- Forwarded message ---------\nFrom: Alice <alice@example.com>\nDate: Mon, 1 Jun 2026 09:00:00 +0700\nSubject: Plan\nTo: me@example.com\n\n\nOriginal text"
        )
    );
    let html = message.body.html.unwrap();
    assert!(html.starts_with(
        "<div dir=\"ltr\">FYI &lt;see below&gt;</div><br><div class=\"gmail_quote\">"
    ));
    assert!(html.contains("From: Alice &lt;alice@example.com&gt;<br>"));
    assert!(html.ends_with("<p>Original <b>html</b></p></div>"));
    let filenames: Vec<_> = message
        .attachments
        .iter()
        .map(|attachment| attachment.filename.as_str())
        .collect();
    assert_eq!(filenames, ["plan.pdf", "notes.txt"]);
    assert_eq!(message.attachments[0].data, b"pdf bytes");
    let thread = message.thread.unwrap();
    assert_eq!(thread.thread_id, "thread-123");
    assert_eq!(
        thread.in_reply_to.as_deref(),
        Some("<original@example.com>")
    );
}

#[test]
fn forward_of_plain_text_stays_plain_text_and_keeps_fwd_subject() {
    let mut payload = leaf(
        "text/plain",
        "",
        vec![header("Subject", "FWD: Plan")],
        b"Original text",
    );
    payload.headers.push(header("From", "alice@example.com"));
    let forwarded = ForwardedMessage::from_payload("thread-123".into(), &payload).unwrap();

    let message = forwarded.address_forward(DraftMessage {
        subject: String::new(),
        body: DraftBody::new("", DraftBodyFormat::PlainText),
        ..DraftMessage::default()
    });

    assert_eq!(message.subject, "FWD: Plan");
    assert!(message.body.html.is_none());
    assert_eq!(
        message.body.text.as_deref(),
        Some("---------- Forwarded message ---------\nFrom: alice@example.com\nSubject: FWD: Plan\n\n\nOriginal text")
    );
}
