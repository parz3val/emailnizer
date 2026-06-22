use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum EmailCategory {
    Important,
    Marketing,
    Promotion,
    Updates,
    Useless,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EmailAnalysis {
    pub category: EmailCategory,
    pub summary: String,
    pub needs_reply: bool,
    pub reminder: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProcessedEmail {
    pub id: String,
    pub thread_id: String,
    pub subject: String,
    pub from: String,
    pub snippet: String,
    pub received_at: String,
    pub internal_date: i64,
    pub analysis: EmailAnalysis,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GmailAccount {
    pub email: String,
    pub connected: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OllamaStatus {
    pub reachable: bool,
    pub model: String,
    pub models: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SyncResult {
    pub fetched: usize,
    pub processed: usize,
    pub emails: Vec<ProcessedEmail>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SyncLogLevel {
    Info,
    Success,
    Error,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SyncLogEvent {
    pub message: String,
    pub level: SyncLogLevel,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SyncProgressEvent {
    pub current: usize,
    pub total: usize,
    pub subject: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SyncCompleteEvent {
    pub fetched: usize,
    pub processed: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SyncErrorEvent {
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EmailDetail {
    pub email: ProcessedEmail,
    pub body: String,
    pub body_html: Option<String>,
    pub reply_to: String,
    pub message_id_header: Option<String>,
}
