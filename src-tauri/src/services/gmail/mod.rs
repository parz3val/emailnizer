pub mod actions;
pub mod oauth;

use base64::{engine::general_purpose::{STANDARD, URL_SAFE, URL_SAFE_NO_PAD}, Engine as _};
use reqwest::Client;
use serde::Deserialize;

#[derive(Debug, Clone)]
pub struct EmailBodyContent {
    pub plain: String,
    pub html: Option<String>,
}

#[derive(Debug, Clone)]
pub struct RawEmail {
    pub id: String,
    pub thread_id: String,
    pub subject: String,
    pub from: String,
    pub snippet: String,
    pub received_at: String,
    pub internal_date: i64,
    pub body: EmailBodyContent,
}

pub async fn list_inbox_message_ids(
    access_token: &str,
    max_results: Option<u32>,
) -> Result<Vec<String>, String> {
    let client = Client::new();
    let mut all_ids = Vec::new();
    let mut page_token: Option<String> = None;
    let hard_limit = max_results.map(|value| value as usize);

    loop {
        let remaining = hard_limit.map(|limit| limit.saturating_sub(all_ids.len()));
        if remaining == Some(0) {
            break;
        }

        let page_size = remaining
            .map(|value| value.min(500))
            .unwrap_or(500)
            .max(1) as u32;

        let mut query: Vec<(String, String)> = vec![
            ("maxResults".to_string(), page_size.to_string()),
            ("labelIds".to_string(), "INBOX".to_string()),
        ];

        if let Some(token) = &page_token {
            query.push(("pageToken".to_string(), token.clone()));
        }

        let response = client
            .get("https://gmail.googleapis.com/gmail/v1/users/me/messages")
            .bearer_auth(access_token)
            .query(&query)
            .send()
            .await
            .map_err(|e| e.to_string())?;

        if !response.status().is_success() {
            return Err(format!(
                "Failed to list Gmail messages: {}",
                response.text().await.unwrap_or_default()
            ));
        }

        #[derive(Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct MessageList {
            messages: Option<Vec<MessageRef>>,
            next_page_token: Option<String>,
        }

        #[derive(Deserialize)]
        struct MessageRef {
            id: String,
        }

        let body = response
            .text()
            .await
            .map_err(|e| format!("Failed to read Gmail message list: {e}"))?;

        let list: MessageList = serde_json::from_str(&body)
            .map_err(|e| format!("Failed to parse Gmail message list: {e}"))?;

        all_ids.extend(
            list.messages
                .unwrap_or_default()
                .into_iter()
                .map(|message| message.id),
        );

        page_token = list.next_page_token;
        if page_token.is_none() {
            break;
        }
    }

    Ok(all_ids)
}

pub async fn fetch_message(access_token: &str, message_id: &str) -> Result<RawEmail, String> {
    let client = Client::new();
    let response = client
        .get(format!(
            "https://gmail.googleapis.com/gmail/v1/users/me/messages/{message_id}"
        ))
        .bearer_auth(access_token)
        .query(&[("format", "full")])
        .send()
        .await
        .map_err(|e| e.to_string())?;

    if !response.status().is_success() {
        return Err(format!(
            "Failed to fetch Gmail message {message_id}: {}",
            response.text().await.unwrap_or_default()
        ));
    }

    let body = response
        .text()
        .await
        .map_err(|e| format!("Failed to read Gmail message {message_id}: {e}"))?;

    let message: GmailMessage = serde_json::from_str(&body).map_err(|e| {
        format!("Failed to parse Gmail message {message_id}: {e}")
    })?;
    let headers = message.payload.headers();
    Ok(RawEmail {
        id: message.id,
        thread_id: message.thread_id,
        subject: header_value(&headers, "Subject").unwrap_or_else(|| "(No subject)".to_string()),
        from: header_value(&headers, "From").unwrap_or_else(|| "Unknown sender".to_string()),
        snippet: message.snippet,
        received_at: header_value(&headers, "Date").unwrap_or_default(),
        internal_date: message
            .internal_date
            .parse::<i64>()
            .unwrap_or(0),
        body: extract_body(&message.payload),
    })
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct GmailMessage {
    id: String,
    thread_id: String,
    internal_date: String,
    snippet: String,
    payload: GmailPayload,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct GmailPayload {
    mime_type: Option<String>,
    body: Option<GmailBody>,
    parts: Option<Vec<GmailPayload>>,
    headers: Option<Vec<GmailHeader>>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct GmailBody {
    data: Option<String>,
    size: Option<u64>,
}

#[derive(Debug, Clone, Deserialize)]
struct GmailHeader {
    name: String,
    value: String,
}

impl GmailPayload {
    fn headers(&self) -> Vec<GmailHeader> {
        self.headers.clone().unwrap_or_default()
    }
}

fn header_value(headers: &[GmailHeader], name: &str) -> Option<String> {
    headers
        .iter()
        .find(|header| header.name.eq_ignore_ascii_case(name))
        .map(|header| header.value.clone())
}

fn extract_body(payload: &GmailPayload) -> EmailBodyContent {
    let mut plain = None;
    let mut html = None;
    collect_body(payload, &mut plain, &mut html);
    EmailBodyContent {
        plain: plain.unwrap_or_default().trim().to_string(),
        html: html.map(|value| value.trim().to_string()).filter(|value| !value.is_empty()),
    }
}

fn collect_body(payload: &GmailPayload, plain: &mut Option<String>, html: &mut Option<String>) {
    if let Some(body) = payload.body.as_ref().and_then(|body| body.data.as_ref()) {
        if let Ok(decoded) = decode_base64_url(body) {
            match payload.mime_type.as_deref() {
                Some("text/plain") => push_longer(plain, decoded),
                Some("text/html") => push_longer(html, decoded),
                _ => push_longer(plain, decoded),
            }
        }
    }

    if let Some(parts) = &payload.parts {
        for part in parts {
            collect_body(part, plain, html);
        }
    }
}

fn push_longer(target: &mut Option<String>, value: String) {
    if value.trim().is_empty() {
        return;
    }

    match target {
        Some(existing) if existing.len() >= value.len() => {}
        _ => *target = Some(value),
    }
}

fn decode_base64_url(input: &str) -> Result<String, String> {
    let normalized = input.replace('-', "+").replace('_', "/");
    let bytes = URL_SAFE_NO_PAD
        .decode(input)
        .or_else(|_| URL_SAFE.decode(input))
        .or_else(|_| URL_SAFE.decode(normalized.as_bytes()))
        .or_else(|_| STANDARD.decode(normalized.as_bytes()))
        .map_err(|e| e.to_string())?;
    String::from_utf8(bytes).map_err(|e| e.to_string())
}
