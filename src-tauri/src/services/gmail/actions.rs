use base64::{engine::general_purpose::URL_SAFE, Engine as _};
use crate::models::EmailDetail;
use reqwest::Client;
use serde::Deserialize;

#[derive(Debug, Deserialize)]
struct MetadataHeader {
    name: String,
    value: String,
}

pub async fn get_email_detail(
    access_token: &str,
    email: &crate::models::ProcessedEmail,
    body: &str,
    body_html: Option<&str>,
) -> Result<EmailDetail, String> {
    let metadata = fetch_message_metadata(access_token, &email.id).await?;
    let reply_to = metadata
        .reply_to
        .or(metadata.from)
        .unwrap_or_else(|| parse_email_address(&email.from));

    Ok(EmailDetail {
        email: email.clone(),
        body: body.to_string(),
        body_html: body_html.map(str::to_string),
        reply_to,
        message_id_header: metadata.message_id,
    })
}

pub async fn trash_message(access_token: &str, message_id: &str) -> Result<(), String> {
    let client = Client::new();
    let response = client
        .post(format!(
            "https://gmail.googleapis.com/gmail/v1/users/me/messages/{message_id}/trash"
        ))
        .bearer_auth(access_token)
        .send()
        .await
        .map_err(|e| e.to_string())?;

    if !response.status().is_success() {
        return Err(format!(
            "Failed to trash message: {}",
            response.text().await.unwrap_or_default()
        ));
    }

    Ok(())
}

pub async fn send_reply(
    access_token: &str,
    thread_id: &str,
    to: &str,
    subject: &str,
    in_reply_to: Option<&str>,
    body: &str,
    sender_email: &str,
) -> Result<(), String> {
    let subject = normalize_reply_subject(subject);
    let mut headers = vec![
        format!("From: {sender_email}"),
        format!("To: {to}"),
        format!("Subject: {subject}"),
        "MIME-Version: 1.0".to_string(),
        "Content-Type: text/plain; charset=UTF-8".to_string(),
    ];

    if let Some(message_id) = in_reply_to {
        headers.push(format!("In-Reply-To: {message_id}"));
        headers.push(format!("References: {message_id}"));
    }

    let raw_message = format!("{}\r\n\r\n{}", headers.join("\r\n"), body.trim());
    let encoded = URL_SAFE.encode(raw_message.as_bytes());

    let client = Client::new();
    let response = client
        .post("https://gmail.googleapis.com/gmail/v1/users/me/messages/send")
        .bearer_auth(access_token)
        .json(&serde_json::json!({
            "raw": encoded,
            "threadId": thread_id,
        }))
        .send()
        .await
        .map_err(|e| e.to_string())?;

    if !response.status().is_success() {
        return Err(format!(
            "Failed to send reply: {}",
            response.text().await.unwrap_or_default()
        ));
    }

    Ok(())
}

#[derive(Debug, Default)]
struct MessageMetadata {
    from: Option<String>,
    reply_to: Option<String>,
    message_id: Option<String>,
}

async fn fetch_message_metadata(
    access_token: &str,
    message_id: &str,
) -> Result<MessageMetadata, String> {
    let client = Client::new();
    let response = client
        .get(format!(
            "https://gmail.googleapis.com/gmail/v1/users/me/messages/{message_id}"
        ))
        .bearer_auth(access_token)
        .query(&[
            ("format", "metadata"),
            ("metadataHeaders", "From"),
            ("metadataHeaders", "Reply-To"),
            ("metadataHeaders", "Message-ID"),
        ])
        .send()
        .await
        .map_err(|e| e.to_string())?;

    if !response.status().is_success() {
        return Err(format!(
            "Failed to fetch message metadata: {}",
            response.text().await.unwrap_or_default()
        ));
    }

    #[derive(Debug, Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct MetadataMessage {
        payload: MetadataPayload,
    }

    #[derive(Debug, Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct MetadataPayload {
        headers: Option<Vec<MetadataHeader>>,
    }

    let payload: MetadataMessage = response.json().await.map_err(|e| e.to_string())?;
    let headers = payload.payload.headers.unwrap_or_default();

    Ok(MessageMetadata {
        from: header_value(&headers, "From"),
        reply_to: header_value(&headers, "Reply-To"),
        message_id: header_value(&headers, "Message-ID"),
    })
}

fn header_value(headers: &[MetadataHeader], name: &str) -> Option<String> {
    headers
        .iter()
        .find(|header| header.name.eq_ignore_ascii_case(name))
        .map(|header| header.value.clone())
}

fn parse_email_address(value: &str) -> String {
    if let Some(start) = value.find('<') {
        if let Some(end) = value.find('>') {
            return value[start + 1..end].trim().to_string();
        }
    }
    value.trim().to_string()
}

fn normalize_reply_subject(subject: &str) -> String {
    let trimmed = subject.trim();
    if trimmed.len() >= 3 && trimmed[..3].eq_ignore_ascii_case("re:") {
        trimmed.to_string()
    } else {
        format!("Re: {trimmed}")
    }
}
