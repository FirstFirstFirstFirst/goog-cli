use serde::{Deserialize, Serialize};
use serde_json::json;
use url::Url;

use super::{ensure_success_response, parse_json_response, MailError, GMAIL_SCOPES};
use crate::auth::account::AccountStore;
use crate::auth::client::AuthClient;

pub const GMAIL_USER_URL: &str = "https://gmail.googleapis.com/gmail/v1/users/me";

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LabelType {
    System,
    #[default]
    User,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Label {
    pub id: String,
    pub name: String,
    #[serde(rename = "type", default)]
    pub label_type: LabelType,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LabelDetails {
    #[serde(flatten)]
    pub label: Label,
    #[serde(default)]
    pub messages_total: u64,
    #[serde(default)]
    pub threads_total: u64,
}

#[derive(Debug, Default, Deserialize)]
struct LabelsPage {
    #[serde(default)]
    labels: Vec<Label>,
}

pub(super) fn user_resource_url(user_url: &str, segments: &[&str]) -> Result<Url, MailError> {
    let mut url = Url::parse(user_url)?;
    url.path_segments_mut()
        .map_err(|_| MailError::InvalidResponse("Gmail API URL cannot be a base".into()))?
        .extend(segments);
    Ok(url)
}

pub async fn list_labels<S: AccountStore>(
    client: &AuthClient<'_, S>,
    user_url: &str,
) -> Result<Vec<Label>, MailError> {
    let url = user_resource_url(user_url, &["labels"])?;
    let response = client
        .send_with_scopes(client.get(url), GMAIL_SCOPES)
        .await
        .map_err(MailError::Auth)?;
    let page: LabelsPage = parse_json_response(response).await?;
    Ok(page.labels)
}

pub async fn get_label<S: AccountStore>(
    client: &AuthClient<'_, S>,
    user_url: &str,
    label_id: &str,
) -> Result<LabelDetails, MailError> {
    let url = user_resource_url(user_url, &["labels", label_id])?;
    let response = client
        .send_with_scopes(client.get(url), GMAIL_SCOPES)
        .await
        .map_err(MailError::Auth)?;
    parse_json_response(response).await
}

pub async fn create_label<S: AccountStore>(
    client: &AuthClient<'_, S>,
    user_url: &str,
    name: &str,
) -> Result<Label, MailError> {
    let url = user_resource_url(user_url, &["labels"])?;
    let response = client
        .send_with_scopes(
            client.post(url).json(&json!({ "name": name })),
            GMAIL_SCOPES,
        )
        .await
        .map_err(MailError::Auth)?;
    parse_json_response(response).await
}

pub async fn delete_label<S: AccountStore>(
    client: &AuthClient<'_, S>,
    user_url: &str,
    label_id: &str,
) -> Result<(), MailError> {
    let url = user_resource_url(user_url, &["labels", label_id])?;
    let response = client
        .send_with_scopes(client.delete(url), GMAIL_SCOPES)
        .await
        .map_err(MailError::Auth)?;
    ensure_success_response(response).await?;
    Ok(())
}

pub fn find_label<'a>(labels: &'a [Label], reference: &str) -> Result<&'a Label, MailError> {
    let reference = reference.trim();
    if let Some(label) = labels
        .iter()
        .find(|label| label.id == reference)
        .or_else(|| labels.iter().find(|label| label.name == reference))
    {
        return Ok(label);
    }
    let matches: Vec<&Label> = labels
        .iter()
        .filter(|label| label.name.eq_ignore_ascii_case(reference))
        .collect();
    match matches.as_slice() {
        [label] => Ok(label),
        [] => Err(MailError::InvalidInput(format!(
            "label `{reference}` was not found; list labels with `goog mail labels`"
        ))),
        candidates => Err(MailError::InvalidInput(format!(
            "label `{reference}` matches more than one label: {}",
            candidates
                .iter()
                .map(|label| format!("{} ({})", label.name, label.id))
                .collect::<Vec<_>>()
                .join(", ")
        ))),
    }
}

pub fn label_name<'a>(labels: &'a [Label], label_id: &'a str) -> &'a str {
    labels
        .iter()
        .find(|label| label.id == label_id)
        .map_or(label_id, |label| label.name.as_str())
}
