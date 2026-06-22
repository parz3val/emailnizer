use crate::db::Database;
use crate::models::{
    EmailCategory, ProcessedEmail, SyncCompleteEvent, SyncErrorEvent, SyncLogEvent,
    SyncLogLevel, SyncProgressEvent, SyncResult,
};
use crate::services::classifier::{heuristic_category, triage_strategy, TriageStrategy};
use crate::services::gmail::oauth::get_valid_access_token;
use crate::services::gmail::{fetch_message, list_inbox_message_ids, RawEmail};
use crate::services::ollama::{analyze_email, analyze_email_cautious, quick_analysis};
use tauri::{AppHandle, Emitter};

const SYNC_LOG_EVENT: &str = "sync-log";
const SYNC_PROGRESS_EVENT: &str = "sync-progress";
const SYNC_EMAIL_EVENT: &str = "sync-email";
const SYNC_COMPLETE_EVENT: &str = "sync-complete";
const SYNC_ERROR_EVENT: &str = "sync-error";

pub async fn sync_inbox(
    app: &AppHandle,
    db: &Database,
    max_results: Option<u32>,
) -> Result<SyncResult, String> {
    emit_log(app, SyncLogLevel::Info, "Starting inbox sync...");

    let access_token = get_valid_access_token()
        .await?
        .ok_or_else(|| "Connect Gmail before syncing.".to_string())?;

    emit_log(
        app,
        SyncLogLevel::Info,
        "Fetching inbox messages (newest first)...",
    );
    let message_ids = list_inbox_message_ids(&access_token, max_results).await?;
    let total = message_ids.len();

    emit_log(
        app,
        SyncLogLevel::Info,
        &format!("Found {total} inbox message(s), starting with the newest."),
    );

    if total == 0 {
        emit_complete(app, 0, 0);
        return Ok(SyncResult {
            fetched: 0,
            processed: 0,
            emails: vec![],
        });
    }

    let mut pending_ids = Vec::new();
    let mut skipped = 0usize;

    for message_id in message_ids {
        if db.email_exists(&message_id)? {
            skipped += 1;
        } else {
            pending_ids.push(message_id);
        }
    }

    if skipped > 0 {
        emit_log(
            app,
            SyncLogLevel::Info,
            &format!("Skipping {skipped} message(s) already processed."),
        );
    }

    let remaining = pending_ids.len();
    if remaining == 0 {
        emit_log(app, SyncLogLevel::Success, "Inbox is already up to date.");
        emit_complete(app, total, 0);
        return Ok(SyncResult {
            fetched: total,
            processed: 0,
            emails: vec![],
        });
    }

    emit_log(
        app,
        SyncLogLevel::Info,
        &format!("Processing {remaining} new message(s)..."),
    );

    let mut processed = Vec::new();

    for (index, message_id) in pending_ids.iter().enumerate() {
        let step = index + 1;
        emit_log(
            app,
            SyncLogLevel::Info,
            &format!("[{step}/{remaining}] Fetching message {message_id}..."),
        );

        let raw = fetch_message(&access_token, message_id).await?;
        emit_log(
            app,
            SyncLogLevel::Info,
            &format!("[{step}/{remaining}] Analyzing: {}", raw.subject),
        );
        emit_progress(app, step, remaining, &raw.subject);

        let plain_body = raw.body.plain.as_str();
        let analysis = match triage_strategy(&raw.subject, &raw.from, &raw.snippet, plain_body) {
            TriageStrategy::SkipLlmNotImportant => {
                let category = heuristic_category(&raw.subject, &raw.from, &raw.snippet, plain_body);
                emit_log(
                    app,
                    SyncLogLevel::Info,
                    &format!(
                        "[{step}/{remaining}] Bulk/low-value mail, skipping deep analysis: {}",
                        raw.subject
                    ),
                );
                quick_analysis(&raw.subject, &raw.from, &raw.snippet, category)
            }
            TriageStrategy::RunLlmCautious => {
                emit_log(
                    app,
                    SyncLogLevel::Info,
                    &format!(
                        "[{step}/{remaining}] Automated sender with possible real deadline: {}",
                        raw.subject
                    ),
                );
                analyze_email_cautious(&raw.subject, &raw.from, &raw.snippet, plain_body).await?
            }
            TriageStrategy::RunLlm => {
                analyze_email(&raw.subject, &raw.from, &raw.snippet, plain_body).await?
            }
        };

        let email = to_processed_email(&raw, analysis);
        db.upsert_email(
            &email,
            plain_body,
            raw.body.html.as_deref(),
        )?;

        emit_log(
            app,
            SyncLogLevel::Success,
            &format!(
                "[{step}/{remaining}] Done: {} -> {}",
                email.subject,
                category_label(&email)
            ),
        );

        let _ = app.emit(SYNC_EMAIL_EVENT, email.clone());
        processed.push(email);
    }

    emit_log(
        app,
        SyncLogLevel::Success,
        &format!(
            "Sync complete. Processed {} new message(s) out of {total} inbox message(s).",
            processed.len()
        ),
    );
    emit_complete(app, total, processed.len());

    Ok(SyncResult {
        fetched: total,
        processed: processed.len(),
        emails: processed,
    })
}

pub fn list_cached_emails(db: &Database) -> Result<Vec<ProcessedEmail>, String> {
    db.list_emails()
}

fn to_processed_email(raw: &RawEmail, analysis: crate::models::EmailAnalysis) -> ProcessedEmail {
    ProcessedEmail {
        id: raw.id.clone(),
        thread_id: raw.thread_id.clone(),
        subject: raw.subject.clone(),
        from: raw.from.clone(),
        snippet: raw.snippet.clone(),
        received_at: raw.received_at.clone(),
        internal_date: raw.internal_date,
        analysis,
    }
}

fn emit_log(app: &AppHandle, level: SyncLogLevel, message: &str) {
    println!("[emailnizer] {message}");
    let _ = app.emit(
        SYNC_LOG_EVENT,
        SyncLogEvent {
            message: message.to_string(),
            level,
        },
    );
}

fn emit_progress(app: &AppHandle, current: usize, total: usize, subject: &str) {
    let _ = app.emit(
        SYNC_PROGRESS_EVENT,
        SyncProgressEvent {
            current,
            total,
            subject: subject.to_string(),
        },
    );
}

fn emit_complete(app: &AppHandle, fetched: usize, processed: usize) {
    let _ = app.emit(
        SYNC_COMPLETE_EVENT,
        SyncCompleteEvent {
            fetched,
            processed,
        },
    );
}

pub fn emit_sync_error(app: &AppHandle, message: &str) {
    eprintln!("[emailnizer] ERROR: {message}");
    let _ = app.emit(
        SYNC_ERROR_EVENT,
        SyncErrorEvent {
            message: message.to_string(),
        },
    );
}

fn category_label(email: &ProcessedEmail) -> &'static str {
    match email.analysis.category {
        EmailCategory::Important => "important",
        EmailCategory::Marketing => "marketing",
        EmailCategory::Promotion => "promotion",
        EmailCategory::Updates => "updates",
        EmailCategory::Useless => "useless",
    }
}
