use crate::models::{EmailDetail, GmailAccount, OllamaStatus, ProcessedEmail};
use crate::services::gmail::actions::{
    get_email_detail as fetch_email_detail, send_reply, trash_message,
};
use crate::services::gmail::oauth::{clear_tokens, connect_gmail, get_valid_access_token, load_tokens};
use crate::services::ollama::check_status;
use crate::services::processor::{emit_sync_error, list_cached_emails, sync_inbox};
use crate::state::AppState;
use tauri::{AppHandle, Manager, State};

#[tauri::command]
pub async fn get_gmail_account() -> Result<GmailAccount, String> {
    match load_tokens()? {
        Some(tokens) => Ok(GmailAccount {
            email: tokens.email,
            connected: true,
        }),
        None => Ok(GmailAccount {
            email: String::new(),
            connected: false,
        }),
    }
}

#[tauri::command]
pub async fn connect_gmail_account(app: AppHandle) -> Result<GmailAccount, String> {
    let tokens = connect_gmail(&app).await?;
    Ok(GmailAccount {
        email: tokens.email,
        connected: true,
    })
}

#[tauri::command]
pub async fn disconnect_gmail_account() -> Result<(), String> {
    clear_tokens()
}

#[tauri::command]
pub async fn get_ollama_status() -> Result<OllamaStatus, String> {
    Ok(check_status().await)
}

#[tauri::command]
pub fn is_sync_running(state: State<'_, AppState>) -> bool {
    state.is_syncing()
}

#[tauri::command]
pub async fn start_gmail_sync(
    app: AppHandle,
    state: State<'_, AppState>,
    max_results: Option<u32>,
) -> Result<(), String> {
    if !state.try_start_sync() {
        return Err("A sync is already running.".to_string());
    }

    let db = state.db.clone();

    tauri::async_runtime::spawn(async move {
        let result = sync_inbox(&app, &db, max_results).await;
        if let Err(error) = result {
            emit_sync_error(&app, &error);
        }
        if let Some(state) = app.try_state::<AppState>() {
            state.finish_sync();
        }
    });

    Ok(())
}

#[tauri::command]
pub async fn list_processed_emails(
    state: State<'_, AppState>,
) -> Result<Vec<ProcessedEmail>, String> {
    list_cached_emails(&state.db)
}

#[tauri::command]
pub async fn get_email_detail(
    state: State<'_, AppState>,
    id: String,
) -> Result<EmailDetail, String> {
    let email = state
        .db
        .get_processed_email(&id)?
        .ok_or_else(|| "Email not found.".to_string())?;
    let (body, body_html) = state
        .db
        .get_email_bodies(&id)?
        .ok_or_else(|| "Email body not found.".to_string())?;
    let access_token = get_valid_access_token()
        .await?
        .ok_or_else(|| "Connect Gmail before reading messages.".to_string())?;

    fetch_email_detail(&access_token, &email, &body, body_html.as_deref()).await
}

#[tauri::command]
pub async fn trash_email(state: State<'_, AppState>, id: String) -> Result<(), String> {
    let access_token = get_valid_access_token()
        .await?
        .ok_or_else(|| "Connect Gmail before deleting messages.".to_string())?;

    trash_message(&access_token, &id).await?;
    state.db.delete_email(&id)?;
    Ok(())
}

#[tauri::command]
pub async fn send_email_reply(
    state: State<'_, AppState>,
    id: String,
    body: String,
) -> Result<(), String> {
    if body.trim().is_empty() {
        return Err("Reply cannot be empty.".to_string());
    }

    let email = state
        .db
        .get_processed_email(&id)?
        .ok_or_else(|| "Email not found.".to_string())?;
    let (stored_body, stored_html) = state
        .db
        .get_email_bodies(&id)?
        .ok_or_else(|| "Email body not found.".to_string())?;
    let access_token = get_valid_access_token()
        .await?
        .ok_or_else(|| "Connect Gmail before sending replies.".to_string())?;
    let account = load_tokens()?.ok_or_else(|| "Connect Gmail before sending replies.".to_string())?;
    let detail = fetch_email_detail(
        &access_token,
        &email,
        &stored_body,
        stored_html.as_deref(),
    )
    .await?;

    send_reply(
        &access_token,
        &detail.email.thread_id,
        &detail.reply_to,
        &detail.email.subject,
        detail.message_id_header.as_deref(),
        &body,
        &account.email,
    )
    .await
}
