mod commands;
mod config;
mod db;
mod models;
mod services;
mod state;

use db::Database;
use state::AppState;
use std::sync::Arc;
use tauri::Manager;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    config::init();

    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            let data_dir = app
                .path()
                .app_data_dir()
                .map_err(|error| error.to_string())?;
            let db = Database::new(data_dir.join("emailnizer.db"))?;
            app.manage(AppState {
                db: Arc::new(db),
                sync_running: std::sync::atomic::AtomicBool::new(false),
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_gmail_account,
            commands::connect_gmail_account,
            commands::disconnect_gmail_account,
            commands::get_ollama_status,
            commands::is_sync_running,
            commands::start_gmail_sync,
            commands::list_processed_emails,
            commands::get_email_detail,
            commands::trash_email,
            commands::send_email_reply,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
