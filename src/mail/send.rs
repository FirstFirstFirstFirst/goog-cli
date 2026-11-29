use serde_json::Value;
use url::Url;

use super::{
    gmail_message_body, parse_json_response, DraftMessage, MailError, GMAIL_DRAFTS_URL,
    GMAIL_MESSAGES_URL, GMAIL_SCOPES,
};
use crate::auth::account::AccountStore;
use crate::auth::client::AuthClient;

pub const SEND_MAIL_ENV_VAR: &str = "GOOG_SEND_MAIL";

/// Decides whether this run may send mail. Sending stays off until the
/// owner sets `send_mail = true` under `[settings]`, and `GOOG_SEND_MAIL=off`
/// blocks it again for one environment.
pub fn ensure_sending_allowed(
    send_mail_setting: Option<bool>,
    send_mail_env: Option<&str>,
) -> Result<(), MailError> {
    if send_mail_env.is_some_and(is_off) {
        return Err(MailError::SendingBlocked);
    }
    if send_mail_setting != Some(true) {
        return Err(MailError::SendingOff);
    }
    Ok(())
}

fn is_off(value: &str) -> bool {
    matches!(
        value.trim().to_ascii_lowercase().as_str(),
        "0" | "off" | "false" | "no"
    )
}

#[derive(Debug, Clone)]
pub struct SendMessageOptions {
    pub message: DraftMessage,
    messages_url: String,
}

impl SendMessageOptions {
    pub fn new(message: DraftMessage) -> Self {
        Self {
            message,
            messages_url: GMAIL_MESSAGES_URL.to_string(),
        }
    }

    pub fn with_messages_url(mut self, messages_url: impl Into<String>) -> Self {
        self.messages_url = messages_url.into();
        self
    }

    fn request_url(&self) -> Result<Url, MailError> {
        action_url(&self.messages_url, "send")
    }
}

#[derive(Debug, Clone)]
pub struct SendDraftOptions {
    pub draft_id: String,
    drafts_url: String,
}

impl SendDraftOptions {
    pub fn new(draft_id: impl Into<String>) -> Self {
        Self {
            draft_id: draft_id.into(),
            drafts_url: GMAIL_DRAFTS_URL.to_string(),
        }
    }

    pub fn with_drafts_url(mut self, drafts_url: impl Into<String>) -> Self {
        self.drafts_url = drafts_url.into();
        self
    }

    fn request_url(&self) -> Result<Url, MailError> {
        action_url(&self.drafts_url, "send")
    }
}

fn action_url(collection_url: &str, action: &str) -> Result<Url, MailError> {
    let mut url = Url::parse(collection_url)?;
    url.path_segments_mut()
        .map_err(|_| MailError::InvalidResponse("Gmail API URL cannot be a base".into()))?
        .push(action);
    Ok(url)
}

/// Sends a new Message, or a reply or forward when the Message carries a Thread.
pub async fn send_message<S: AccountStore>(
    client: &AuthClient<'_, S>,
    options: &SendMessageOptions,
) -> Result<Value, MailError> {
    let response = client
        .send_with_scopes(
            client
                .post(options.request_url()?)
                .json(&gmail_message_body(&options.message)?),
            GMAIL_SCOPES,
        )
        .await
        .map_err(MailError::Auth)?;
    parse_json_response(response).await
}

/// Sends an existing Draft as it stands. Gmail removes the Draft once it is sent.
pub async fn send_draft<S: AccountStore>(
    client: &AuthClient<'_, S>,
    options: &SendDraftOptions,
) -> Result<Value, MailError> {
    let response = client
        .send_with_scopes(
            client
                .post(options.request_url()?)
                .json(&serde_json::json!({ "id": options.draft_id })),
            GMAIL_SCOPES,
        )
        .await
        .map_err(MailError::Auth)?;
    parse_json_response(response).await
}
