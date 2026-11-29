use thiserror::Error;

#[derive(Debug, Error)]
pub enum MailError {
    #[error("Gmail message was not found")]
    NotFound,

    #[error("Gmail permission denied")]
    PermissionDenied,

    #[error("Gmail API error ({status}): {body}")]
    Api {
        status: reqwest::StatusCode,
        body: String,
    },

    #[error("invalid Gmail API response: {0}")]
    InvalidResponse(String),

    #[error("invalid Gmail input: {0}")]
    InvalidInput(String),

    #[error(
        "sending mail is off for goog. To turn it on, add `send_mail = true` under [settings] in ~/.goog/config.toml. To keep it off, create a draft with `goog mail draft` and send it from Gmail."
    )]
    SendingOff,

    #[error(
        "sending mail is blocked by GOOG_SEND_MAIL=off in this environment. Unset GOOG_SEND_MAIL to allow sending, or create a draft with `goog mail draft` instead."
    )]
    SendingBlocked,

    #[error("Gmail attachment filename was not found; pass --output")]
    MissingAttachmentFilename,

    #[error("invalid Gmail API URL: {0}")]
    InvalidUrl(#[from] url::ParseError),

    #[error("io error: {0}")]
    Io(#[from] std::io::Error),

    #[error("auth error: {0}")]
    Auth(#[from] crate::auth::error::AuthError),
}
