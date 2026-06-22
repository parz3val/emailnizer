use serde::Deserialize;
use std::env;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

pub const GMAIL_SCOPES: &str = "https://www.googleapis.com/auth/gmail.modify https://www.googleapis.com/auth/gmail.compose https://www.googleapis.com/auth/userinfo.email";
pub const OAUTH_REDIRECT_PORT: u16 = 3420;
pub const OAUTH_REDIRECT_PATH: &str = "/callback";
pub const DEFAULT_OLLAMA_URL: &str = "http://127.0.0.1:11434";
pub const DEFAULT_OLLAMA_MODEL: &str = "gemma3n";

pub struct GoogleCredentials {
    pub client_id: String,
    pub client_secret: String,
}

static GOOGLE_CREDENTIALS: OnceLock<Result<GoogleCredentials, String>> = OnceLock::new();

#[derive(Debug, Deserialize)]
struct GoogleClientSecretFile {
    installed: Option<GoogleOAuthClient>,
    web: Option<GoogleOAuthClient>,
}

#[derive(Debug, Deserialize)]
struct GoogleOAuthClient {
    client_id: String,
    client_secret: String,
}

pub fn init() {
    load_dotenv();
    let _ = google_credentials();
}

pub fn oauth_redirect_uri() -> String {
    format!(
        "http://127.0.0.1:{}{}",
        OAUTH_REDIRECT_PORT, OAUTH_REDIRECT_PATH
    )
}

pub fn google_credentials() -> Result<&'static GoogleCredentials, String> {
    GOOGLE_CREDENTIALS
        .get_or_init(resolve_google_credentials)
        .as_ref()
        .map_err(|error| error.clone())
}

pub fn google_client_id() -> Result<String, String> {
    google_credentials().map(|credentials| credentials.client_id.clone())
}

pub fn google_client_secret() -> Result<String, String> {
    google_credentials().map(|credentials| credentials.client_secret.clone())
}

pub fn ollama_url() -> String {
    env::var("OLLAMA_URL").unwrap_or_else(|_| DEFAULT_OLLAMA_URL.to_string())
}

pub fn ollama_model() -> String {
    env::var("OLLAMA_MODEL").unwrap_or_else(|_| DEFAULT_OLLAMA_MODEL.to_string())
}

fn resolve_google_credentials() -> Result<GoogleCredentials, String> {
    let json_credentials = load_google_credentials_from_json_candidates().ok();

    let client_id = env::var("GOOGLE_CLIENT_ID")
        .or_else(|_| env::var("VITE_GOOGLE_CLIENT_ID"))
        .ok()
        .or_else(|| json_credentials.as_ref().map(|credentials| credentials.client_id.clone()))
        .ok_or_else(|| {
            "Missing GOOGLE_CLIENT_ID. Add it to .env or place the downloaded client_secret JSON in the project root.".to_string()
        })?;

    let client_secret = env::var("GOOGLE_CLIENT_SECRET")
        .ok()
        .or_else(|| {
            json_credentials.and_then(|credentials| {
                (credentials.client_id == client_id).then_some(credentials.client_secret)
            })
        })
        .ok_or_else(|| {
            "Missing GOOGLE_CLIENT_SECRET. Add it to .env or keep the downloaded client_secret JSON in the project root.".to_string()
        })?;

    Ok(GoogleCredentials {
        client_id,
        client_secret,
    })
}

fn load_dotenv() {
    for path in env_file_candidates() {
        if path.exists() && dotenvy::from_path(&path).is_ok() {
            return;
        }
    }
}

fn env_file_candidates() -> Vec<PathBuf> {
    let mut paths = vec![PathBuf::from(".env"), PathBuf::from("../.env")];

    if let Ok(manifest_dir) = env::var("CARGO_MANIFEST_DIR") {
        paths.push(PathBuf::from(&manifest_dir).join("../.env"));
    }

    paths
}

fn load_google_credentials_from_json_candidates() -> Result<GoogleCredentials, String> {
    if let Ok(path) = env::var("GOOGLE_CLIENT_SECRET_PATH") {
        return load_google_credentials_from_json(Path::new(&path));
    }

    for path in client_secret_file_candidates() {
        if let Ok(credentials) = load_google_credentials_from_json(&path) {
            return Ok(credentials);
        }
    }

    Err("No Google OAuth JSON file found.".to_string())
}

fn client_secret_file_candidates() -> Vec<PathBuf> {
    let mut candidates = Vec::new();

    for root in project_root_candidates() {
        if let Ok(entries) = std::fs::read_dir(root) {
            for entry in entries.flatten() {
                let path = entry.path();
                let Some(name) = path.file_name().and_then(|value| value.to_str()) else {
                    continue;
                };

                if name.starts_with("client_secret") && name.ends_with(".json") {
                    candidates.push(path);
                }
            }
        }
    }

    candidates
}

fn project_root_candidates() -> Vec<PathBuf> {
    let mut roots = vec![PathBuf::from("."), PathBuf::from("..")];

    if let Ok(manifest_dir) = env::var("CARGO_MANIFEST_DIR") {
        roots.push(PathBuf::from(&manifest_dir).join(".."));
    }

    roots
}

fn load_google_credentials_from_json(path: &Path) -> Result<GoogleCredentials, String> {
    let raw = std::fs::read_to_string(path).map_err(|error| {
        format!(
            "Could not read Google OAuth JSON at {}: {error}",
            path.display()
        )
    })?;

    let file: GoogleClientSecretFile =
        serde_json::from_str(&raw).map_err(|error| format!("Invalid Google OAuth JSON: {error}"))?;

    let client = file
        .installed
        .or(file.web)
        .ok_or_else(|| "Google OAuth JSON is missing installed/web client details.".to_string())?;

    Ok(GoogleCredentials {
        client_id: client.client_id,
        client_secret: client.client_secret,
    })
}
