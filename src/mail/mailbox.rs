use serde::{Deserialize, Serialize};

use super::label::{find_label, user_resource_url, Label};
use super::{ensure_success_response, parse_json_response, MailError, GMAIL_SCOPES};
use crate::auth::account::AccountStore;
use crate::auth::client::AuthClient;

pub const INBOX_LABEL_ID: &str = "INBOX";
pub const UNREAD_LABEL_ID: &str = "UNREAD";
pub const TRASH_LABEL_ID: &str = "TRASH";
pub const BATCH_MODIFY_LIMIT: usize = 1000;
pub const QUERY_CHANGE_MAX_MESSAGES: u32 = 50;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MailboxAction {
    AddLabel(String),
    RemoveLabel(String),
    Archive,
    MarkRead,
    MarkUnread,
    Trash,
    Untrash,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LabelChange {
    pub add_label_ids: Vec<String>,
    pub remove_label_ids: Vec<String>,
}

impl LabelChange {
    pub fn resolve(actions: &[MailboxAction], labels: &[Label]) -> Result<Self, MailError> {
        let mut change = Self::default();
        for action in actions {
            match action {
                MailboxAction::AddLabel(reference) => {
                    change.add(&find_label(labels, reference)?.id);
                }
                MailboxAction::RemoveLabel(reference) => {
                    change.remove(&find_label(labels, reference)?.id);
                }
                MailboxAction::Archive => change.remove(INBOX_LABEL_ID),
                MailboxAction::MarkRead => change.remove(UNREAD_LABEL_ID),
                MailboxAction::MarkUnread => change.add(UNREAD_LABEL_ID),
                MailboxAction::Trash => change.add(TRASH_LABEL_ID),
                MailboxAction::Untrash => change.remove(TRASH_LABEL_ID),
            }
        }
        if change.add_label_ids.is_empty() && change.remove_label_ids.is_empty() {
            return Err(MailError::InvalidInput(
                "no mailbox change requested".into(),
            ));
        }
        if let Some(conflict) = change
            .add_label_ids
            .iter()
            .find(|label_id| change.remove_label_ids.contains(label_id))
        {
            return Err(MailError::InvalidInput(format!(
                "label `{conflict}` cannot be both added and removed"
            )));
        }
        Ok(change)
    }

    fn add(&mut self, label_id: &str) {
        if !self.add_label_ids.iter().any(|id| id == label_id) {
            self.add_label_ids.push(label_id.to_string());
        }
    }

    fn remove(&mut self, label_id: &str) {
        if !self.remove_label_ids.iter().any(|id| id == label_id) {
            self.remove_label_ids.push(label_id.to_string());
        }
    }

    pub fn is_trash(&self) -> bool {
        self.add_label_ids == [TRASH_LABEL_ID] && self.remove_label_ids.is_empty()
    }

    pub fn is_untrash(&self) -> bool {
        self.remove_label_ids == [TRASH_LABEL_ID] && self.add_label_ids.is_empty()
    }

    pub fn search_query(&self, query: &str) -> String {
        if self.remove_label_ids.iter().any(|id| id == TRASH_LABEL_ID) {
            format!("in:trash ({query})")
        } else {
            query.to_string()
        }
    }

    pub fn predict(&self, label_ids: &[String]) -> Vec<String> {
        let moves_to_trash = self.add_label_ids.iter().any(|id| id == TRASH_LABEL_ID);
        let mut predicted: Vec<String> = label_ids
            .iter()
            .filter(|id| !self.remove_label_ids.contains(id))
            .filter(|id| !(moves_to_trash && id.as_str() == INBOX_LABEL_ID))
            .cloned()
            .collect();
        for label_id in &self.add_label_ids {
            if !predicted.contains(label_id) {
                predicted.push(label_id.clone());
            }
        }
        predicted
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MailboxTarget {
    Message(String),
    Thread(String),
}

impl MailboxTarget {
    pub fn id(&self) -> &str {
        match self {
            Self::Message(id) | Self::Thread(id) => id,
        }
    }

    pub fn kind(&self) -> &'static str {
        match self {
            Self::Message(_) => "message",
            Self::Thread(_) => "thread",
        }
    }

    fn collection(&self) -> &'static str {
        match self {
            Self::Message(_) => "messages",
            Self::Thread(_) => "threads",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TargetMessage {
    pub id: String,
    #[serde(default)]
    pub label_ids: Vec<String>,
}

#[derive(Debug, Default, Deserialize)]
struct TargetThread {
    #[serde(default)]
    messages: Vec<TargetMessage>,
}

async fn parse_target_messages(
    target: &MailboxTarget,
    response: reqwest::Response,
) -> Result<Vec<TargetMessage>, MailError> {
    match target {
        MailboxTarget::Message(_) => Ok(vec![parse_json_response(response).await?]),
        MailboxTarget::Thread(_) => {
            let thread: TargetThread = parse_json_response(response).await?;
            Ok(thread.messages)
        }
    }
}

pub async fn get_target_messages<S: AccountStore>(
    client: &AuthClient<'_, S>,
    user_url: &str,
    target: &MailboxTarget,
) -> Result<Vec<TargetMessage>, MailError> {
    let mut url = user_resource_url(user_url, &[target.collection(), target.id()])?;
    let fields = match target {
        MailboxTarget::Message(_) => "id,labelIds",
        MailboxTarget::Thread(_) => "messages(id,labelIds)",
    };
    url.query_pairs_mut()
        .append_pair("format", "minimal")
        .append_pair("fields", fields);
    let response = client
        .send_with_scopes(client.get(url), GMAIL_SCOPES)
        .await
        .map_err(MailError::Auth)?;
    parse_target_messages(target, response).await
}

pub async fn change_target<S: AccountStore>(
    client: &AuthClient<'_, S>,
    user_url: &str,
    target: &MailboxTarget,
    change: &LabelChange,
) -> Result<Vec<TargetMessage>, MailError> {
    let collection = target.collection();
    let id = target.id();
    let request = if change.is_trash() {
        client
            .post(user_resource_url(user_url, &[collection, id, "trash"])?)
            .json(&serde_json::json!({}))
    } else if change.is_untrash() {
        client
            .post(user_resource_url(user_url, &[collection, id, "untrash"])?)
            .json(&serde_json::json!({}))
    } else {
        client
            .post(user_resource_url(user_url, &[collection, id, "modify"])?)
            .json(change)
    };
    let response = client
        .send_with_scopes(request, GMAIL_SCOPES)
        .await
        .map_err(MailError::Auth)?;
    parse_target_messages(target, response).await
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct BatchModifyRequest<'a> {
    ids: &'a [String],
    #[serde(flatten)]
    change: &'a LabelChange,
}

pub async fn change_messages<S: AccountStore>(
    client: &AuthClient<'_, S>,
    user_url: &str,
    message_ids: &[String],
    change: &LabelChange,
) -> Result<(), MailError> {
    if message_ids.len() > BATCH_MODIFY_LIMIT {
        return Err(MailError::InvalidInput(format!(
            "Gmail changes at most {BATCH_MODIFY_LIMIT} messages per batch"
        )));
    }
    let url = user_resource_url(user_url, &["messages", "batchModify"])?;
    let body = BatchModifyRequest {
        ids: message_ids,
        change,
    };
    let response = client
        .send_with_scopes(client.post(url).json(&body), GMAIL_SCOPES)
        .await
        .map_err(MailError::Auth)?;
    ensure_success_response(response).await?;
    Ok(())
}
