use crate::config::{ollama_model, ollama_url};
use crate::models::{EmailAnalysis, EmailCategory, OllamaStatus};
use crate::services::classifier::refine_analysis;
use reqwest::Client;
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Serialize)]
struct ChatRequest {
    model: String,
    messages: Vec<ChatMessage>,
    stream: bool,
    format: String,
}

#[derive(Debug, Serialize)]
struct ChatMessage {
    role: String,
    content: String,
}

#[derive(Debug, Deserialize)]
struct ChatResponse {
    message: ChatResponseMessage,
}

#[derive(Debug, Deserialize)]
struct ChatResponseMessage {
    content: String,
}

#[derive(Debug, Deserialize)]
struct ModelsResponse {
    models: Vec<ModelEntry>,
}

#[derive(Debug, Deserialize)]
struct ModelEntry {
    name: String,
}

const SYSTEM_PROMPT: &str = "You are a strict personal email triage assistant. Most email is low value. Marketing urgency is not real urgency. Default to useless. Respond with valid JSON only.";

const CATEGORY_RULES: &str = "Return JSON with exactly these keys:
- category: one of \"important\", \"marketing\", \"promotion\", \"updates\", or \"useless\"
- summary: one sentence summary
- needs_reply: boolean
- reminder: string action reminder or null

Classification rules:
- \"important\": direct personal/work messages, real appointments, bills, legal/tax/health/travel/housing deadlines, or when a specific person clearly expects a reply.
- \"marketing\": brand newsletters, general company announcements, nurture campaigns, and broad promotional content without a specific sale.
- \"promotion\": sales, discounts, limited-time offers, coupon codes, and fake urgency like \"sale ends\" or \"act now\".
- \"updates\": product updates, changelogs, release notes, digests, service/status notifications, and automated account activity that is informational.
- \"useless\": social notifications, spammy bulk mail, receipts you do not need to act on, and anything with no personal value.
- Ignore fake urgency from brands.
- A real deadline affects life, money, legal status, health, travel, housing, or work obligations.
- When unsure, choose \"useless\".";

pub async fn check_status() -> OllamaStatus {
    let model = ollama_model();
    let client = Client::new();
    let response = client
        .get(format!("{}/api/tags", ollama_url()))
        .send()
        .await;

    match response {
        Ok(response) if response.status().is_success() => {
            let payload: ModelsResponse = response.json().await.unwrap_or(ModelsResponse {
                models: vec![],
            });
            let models = payload
                .models
                .into_iter()
                .map(|entry| entry.name)
                .collect::<Vec<_>>();
            OllamaStatus {
                reachable: true,
                model: model.clone(),
                models,
            }
        }
        _ => OllamaStatus {
            reachable: false,
            model,
            models: vec![],
        },
    }
}

pub fn quick_analysis(
    subject: &str,
    _from: &str,
    snippet: &str,
    category: EmailCategory,
) -> EmailAnalysis {
    let summary = if snippet.is_empty() {
        subject.to_string()
    } else {
        snippet.to_string()
    };

    EmailAnalysis {
        category,
        summary,
        needs_reply: false,
        reminder: None,
    }
}

pub async fn analyze_email(
    subject: &str,
    from: &str,
    snippet: &str,
    body: &str,
) -> Result<EmailAnalysis, String> {
    let trimmed_body = truncate(body, 6000);
    let prompt = format!(
        "Analyze this email for a personal inbox assistant.\nSubject: {subject}\nFrom: {from}\nSnippet: {snippet}\nBody:\n{trimmed_body}\n\n{CATEGORY_RULES}"
    );

    run_analysis(prompt, subject, from, snippet, body).await
}

pub async fn analyze_email_cautious(
    subject: &str,
    from: &str,
    snippet: &str,
    body: &str,
) -> Result<EmailAnalysis, String> {
    let trimmed_body = truncate(body, 6000);
    let prompt = format!(
        "This email comes from an automated sender but may contain a real-life deadline.\nSubject: {subject}\nFrom: {from}\nSnippet: {snippet}\nBody:\n{trimmed_body}\n\n{CATEGORY_RULES}\n\nExtra rule: only choose \"important\" if there is a genuine deadline affecting life, money, legal status, health, travel, housing, school, or work."
    );

    run_analysis(prompt, subject, from, snippet, body).await
}

async fn run_analysis(
    prompt: String,
    subject: &str,
    from: &str,
    snippet: &str,
    body: &str,
) -> Result<EmailAnalysis, String> {
    let request = ChatRequest {
        model: ollama_model(),
        messages: vec![
            ChatMessage {
                role: "system".to_string(),
                content: SYSTEM_PROMPT.to_string(),
            },
            ChatMessage {
                role: "user".to_string(),
                content: prompt,
            },
        ],
        stream: false,
        format: "json".to_string(),
    };

    let client = Client::new();
    let response = client
        .post(format!("{}/api/chat", ollama_url()))
        .json(&request)
        .send()
        .await
        .map_err(|e| format!("Could not reach Ollama at {}: {e}", ollama_url()))?;

    let status = response.status();
    let raw = response
        .text()
        .await
        .map_err(|e| format!("Failed to read Ollama response: {e}"))?;

    if !status.is_success() {
        return Err(format!("Ollama request failed ({status}): {raw}"));
    }

    let payload: ChatResponse = serde_json::from_str(&raw)
        .map_err(|e| format!("Failed to parse Ollama chat response: {e}. Body: {raw}"))?;

    parse_analysis_json(&payload.message.content, subject, from, snippet, body)
}

fn parse_analysis_json(
    content: &str,
    subject: &str,
    from: &str,
    snippet: &str,
    body: &str,
) -> Result<EmailAnalysis, String> {
    let value: Value = serde_json::from_str(content)
        .map_err(|e| format!("Model returned invalid JSON: {e}. Content: {content}"))?;

    let category = value
        .get("category")
        .and_then(Value::as_str)
        .map(parse_category)
        .or_else(|| {
            value
                .get("importance")
                .and_then(Value::as_str)
                .map(parse_legacy_importance)
        })
        .unwrap_or(EmailCategory::Useless);

    let summary = value
        .get("summary")
        .and_then(Value::as_str)
        .unwrap_or("No summary available.")
        .to_string();

    let needs_reply = value
        .get("needs_reply")
        .and_then(|entry| {
            entry.as_bool().or_else(|| {
                entry.as_str().map(|text| {
                    matches!(text.to_ascii_lowercase().as_str(), "true" | "yes" | "1")
                })
            })
        })
        .unwrap_or(false);

    let reminder = value.get("reminder").and_then(|entry| match entry {
        Value::String(text) if !text.is_empty() => Some(text.clone()),
        Value::Bool(true) => Some("Follow up on this email.".to_string()),
        _ => None,
    });

    let mut analysis = EmailAnalysis {
        category,
        summary,
        needs_reply,
        reminder,
    };

    refine_analysis(&mut analysis, subject, from, snippet, body);
    Ok(analysis)
}

fn parse_category(value: &str) -> EmailCategory {
    match value.trim().to_ascii_lowercase().as_str() {
        "important" => EmailCategory::Important,
        "marketing" => EmailCategory::Marketing,
        "promotion" | "promotions" | "promo" => EmailCategory::Promotion,
        "updates" | "update" | "notification" | "notifications" => EmailCategory::Updates,
        "useless" | "junk" | "spam" | "low priority" | "low_priority" => EmailCategory::Useless,
        _ => EmailCategory::Useless,
    }
}

fn parse_legacy_importance(value: &str) -> EmailCategory {
    let normalized = value.trim().to_ascii_lowercase();

    if normalized == "important"
        || normalized.contains("high priority")
        || (normalized.contains("urgent") && !normalized.contains("offer"))
    {
        return EmailCategory::Important;
    }

    EmailCategory::Useless
}

fn truncate(input: &str, max_chars: usize) -> String {
    if input.chars().count() <= max_chars {
        input.to_string()
    } else {
        input.chars().take(max_chars).collect::<String>()
    }
}
