use serde::Deserialize;

use super::draft::{draft_message_from_payload, PayloadPart};
use super::{
    hydrate_attachment_data, message_url, parse_json_response, DraftBody, DraftMessage,
    DraftThread, MailError, GMAIL_MESSAGES_URL, GMAIL_SCOPES,
};
use crate::auth::account::AccountStore;
use crate::auth::client::AuthClient;

const FORWARD_SEPARATOR: &str = "---------- Forwarded message ---------";
const FORWARD_HEADER_FIELDS: &[&str] = &["From", "Date", "Subject", "To", "Cc"];

/// A Message being forwarded: its quoted headers, its body and attachments
/// with their data, and the Thread a forward joins.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ForwardedMessage {
    pub thread_id: String,
    pub message_id_header: Option<String>,
    pub references: Option<String>,
    pub headers: Vec<(String, String)>,
    pub content: DraftMessage,
}

impl ForwardedMessage {
    pub fn from_payload(thread_id: String, payload: &PayloadPart) -> Result<Self, MailError> {
        let headers = FORWARD_HEADER_FIELDS
            .iter()
            .filter_map(|name| {
                payload
                    .header(name)
                    .map(|value| (name.to_string(), value.to_string()))
            })
            .collect();
        Ok(Self {
            thread_id,
            message_id_header: payload.header("Message-ID").map(str::to_string),
            references: payload.header("References").map(str::to_string),
            headers,
            content: draft_message_from_payload(payload, None)?,
        })
    }

    /// Quotes this Message below the new Message's body the way Gmail's
    /// Forward does, carries its attachments, defaults the subject to
    /// "Fwd: <subject>", and keeps the forward in the original Thread.
    pub fn address_forward(&self, mut message: DraftMessage) -> DraftMessage {
        if message.subject.is_empty() {
            message.subject = self.forward_subject();
        }
        message.body = self.forward_body(&message.body);
        let mut attachments = self.content.attachments.clone();
        attachments.append(&mut message.attachments);
        message.attachments = attachments;
        message.thread = Some(DraftThread {
            thread_id: self.thread_id.clone(),
            in_reply_to: self.message_id_header.clone(),
            references: match (&self.references, &self.message_id_header) {
                (Some(references), Some(message_id)) => Some(format!("{references} {message_id}")),
                (None, Some(message_id)) => Some(message_id.clone()),
                (references, None) => references.clone(),
            },
        });
        message
    }

    fn forward_subject(&self) -> String {
        let subject = self.header("Subject").unwrap_or_default().trim();
        if subject.len() >= 4 && subject[..4].eq_ignore_ascii_case("fwd:") {
            subject.to_string()
        } else {
            format!("Fwd: {subject}")
        }
    }

    fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(header, _)| header == name)
            .map(|(_, value)| value.as_str())
    }

    fn forward_body(&self, note: &DraftBody) -> DraftBody {
        let original = &self.content.body;
        let html_needed = note.html.is_some() || original.html.is_some();
        let text = if html_needed {
            match (&note.text, &original.text) {
                (Some(note_text), Some(original_text)) => {
                    Some(self.text_forward(note_text, original_text))
                }
                _ => None,
            }
        } else {
            Some(self.text_forward(
                note.text.as_deref().unwrap_or_default(),
                original.text.as_deref().unwrap_or_default(),
            ))
        };
        let html = html_needed.then(|| {
            let note_html = note
                .html
                .clone()
                .or_else(|| note.text.as_deref().map(text_to_html))
                .unwrap_or_default();
            let original_html = original
                .html
                .clone()
                .or_else(|| original.text.as_deref().map(text_to_html))
                .unwrap_or_default();
            self.html_forward(&note_html, &original_html)
        });
        DraftBody { text, html }
    }

    fn text_forward(&self, note: &str, original: &str) -> String {
        let mut body = String::new();
        if !note.trim().is_empty() {
            body.push_str(note.trim_end());
            body.push_str("\n\n");
        }
        body.push_str(FORWARD_SEPARATOR);
        body.push('\n');
        for (name, value) in &self.headers {
            body.push_str(&format!("{name}: {value}\n"));
        }
        body.push_str("\n\n");
        body.push_str(original);
        body
    }

    fn html_forward(&self, note: &str, original: &str) -> String {
        let mut body = String::new();
        if !note.trim().is_empty() {
            body.push_str(&format!("<div dir=\"ltr\">{note}</div><br>"));
        }
        body.push_str("<div class=\"gmail_quote\">");
        body.push_str(FORWARD_SEPARATOR);
        body.push_str("<br>");
        for (name, value) in &self.headers {
            body.push_str(&format!("{name}: {}<br>", escape_html(value)));
        }
        body.push_str("<br><br>");
        body.push_str(original);
        body.push_str("</div>");
        body
    }
}

fn text_to_html(text: &str) -> String {
    escape_html(text)
        .replace("\r\n", "\n")
        .replace('\n', "<br>")
}

fn escape_html(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

#[derive(Debug, Deserialize)]
struct FullMessage {
    #[serde(default, rename = "threadId")]
    thread_id: String,
    #[serde(default)]
    payload: PayloadPart,
}

/// Reads a Message with its attachment data so it can be forwarded.
pub async fn get_forwarded_message<S: AccountStore>(
    client: &AuthClient<'_, S>,
    message_id: &str,
    messages_url: Option<&str>,
) -> Result<ForwardedMessage, MailError> {
    let messages_url = messages_url.unwrap_or(GMAIL_MESSAGES_URL);
    let mut url = message_url(messages_url, message_id)?;
    url.query_pairs_mut().append_pair("format", "full");
    let response = client
        .send_with_scopes(client.get(url), GMAIL_SCOPES)
        .await
        .map_err(MailError::Auth)?;
    let FullMessage {
        thread_id,
        mut payload,
    } = parse_json_response(response).await?;
    hydrate_attachment_data(client, messages_url, message_id, &mut payload).await?;
    ForwardedMessage::from_payload(thread_id, &payload)
}
