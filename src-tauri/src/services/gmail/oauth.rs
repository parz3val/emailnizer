use crate::config::{google_client_id, google_client_secret, oauth_redirect_uri, GMAIL_SCOPES, OAUTH_REDIRECT_PATH};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine as _};
use rand::RngCore;
use reqwest::Client;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use url::Url;

const TOKEN_URL: &str = "https://oauth2.googleapis.com/token";
const AUTH_URL: &str = "https://accounts.google.com/o/oauth2/v2/auth";
const KEYRING_SERVICE: &str = "emailnizer";
const KEYRING_USER: &str = "gmail_tokens";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StoredTokens {
    pub access_token: String,
    pub refresh_token: Option<String>,
    pub expires_at: u64,
    pub email: String,
}

#[derive(Debug, Deserialize)]
struct TokenResponse {
    access_token: String,
    expires_in: u64,
    refresh_token: Option<String>,
}

pub fn load_tokens() -> Result<Option<StoredTokens>, String> {
    let entry = keyring::Entry::new(KEYRING_SERVICE, KEYRING_USER).map_err(|e| e.to_string())?;
    match entry.get_password() {
        Ok(raw) => serde_json::from_str(&raw).map(Some).map_err(|e| e.to_string()),
        Err(keyring::Error::NoEntry) => Ok(None),
        Err(error) => Err(error.to_string()),
    }
}

pub fn save_tokens(tokens: &StoredTokens) -> Result<(), String> {
    let entry = keyring::Entry::new(KEYRING_SERVICE, KEYRING_USER).map_err(|e| e.to_string())?;
    entry
        .set_password(&serde_json::to_string(tokens).map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())
}

pub fn clear_tokens() -> Result<(), String> {
    let entry = keyring::Entry::new(KEYRING_SERVICE, KEYRING_USER).map_err(|e| e.to_string())?;
    match entry.delete_credential() {
        Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
        Err(error) => Err(error.to_string()),
    }
}

pub async fn connect_gmail(app: &tauri::AppHandle) -> Result<StoredTokens, String> {
    let client_id = google_client_id()?;
    let redirect_uri = oauth_redirect_uri();
    let code_verifier = generate_code_verifier();
    let code_challenge = generate_code_challenge(&code_verifier);

    let auth_url = build_auth_url(&client_id, &redirect_uri, &code_challenge)?;
    open_auth_url(app, &auth_url)?;

    let auth_code = wait_for_auth_code().await?;
    let mut tokens = exchange_code(&client_id, &redirect_uri, &auth_code, &code_verifier).await?;
    tokens.email = fetch_user_email(&tokens.access_token).await?;
    save_tokens(&tokens)?;
    Ok(tokens)
}

pub async fn get_valid_access_token() -> Result<Option<String>, String> {
    let Some(mut tokens) = load_tokens()? else {
        return Ok(None);
    };

    let now = current_epoch();
    if now + 60 >= tokens.expires_at {
        let Some(refresh_token) = tokens.refresh_token.clone() else {
            return Err("Gmail session expired. Connect your account again.".to_string());
        };
        tokens = refresh_access_token(&refresh_token).await?;
        tokens.email = load_tokens()?.map(|t| t.email).unwrap_or_default();
        save_tokens(&tokens)?;
    }

    Ok(Some(tokens.access_token))
}

pub async fn refresh_access_token(refresh_token: &str) -> Result<StoredTokens, String> {
    let client_id = google_client_id()?;
    let client_secret = google_client_secret()?;
    let client = Client::new();
    let response = client
        .post(TOKEN_URL)
        .form(&[
            ("client_id", client_id.as_str()),
            ("client_secret", client_secret.as_str()),
            ("grant_type", "refresh_token"),
            ("refresh_token", refresh_token),
        ])
        .send()
        .await
        .map_err(|e| e.to_string())?;

    if !response.status().is_success() {
        return Err(format!(
            "Failed to refresh Gmail token: {}",
            response.text().await.unwrap_or_default()
        ));
    }

    let token_response: TokenResponse = response.json().await.map_err(|e| e.to_string())?;
    Ok(StoredTokens {
        access_token: token_response.access_token,
        refresh_token: Some(refresh_token.to_string()),
        expires_at: current_epoch() + token_response.expires_in,
        email: String::new(),
    })
}

async fn exchange_code(
    client_id: &str,
    redirect_uri: &str,
    code: &str,
    code_verifier: &str,
) -> Result<StoredTokens, String> {
    let client_secret = google_client_secret()?;
    let client = Client::new();
    let response = client
        .post(TOKEN_URL)
        .form(&[
            ("client_id", client_id),
            ("client_secret", client_secret.as_str()),
            ("grant_type", "authorization_code"),
            ("code", code),
            ("redirect_uri", redirect_uri),
            ("code_verifier", code_verifier),
        ])
        .send()
        .await
        .map_err(|e| e.to_string())?;

    if !response.status().is_success() {
        return Err(format!(
            "Failed to exchange Gmail auth code: {}",
            response.text().await.unwrap_or_default()
        ));
    }

    let token_response: TokenResponse = response.json().await.map_err(|e| e.to_string())?;
    Ok(StoredTokens {
        access_token: token_response.access_token,
        refresh_token: token_response.refresh_token,
        expires_at: current_epoch() + token_response.expires_in,
        email: String::new(),
    })
}

async fn fetch_user_email(access_token: &str) -> Result<String, String> {
    let client = Client::new();
    let response = client
        .get("https://www.googleapis.com/oauth2/v2/userinfo")
        .bearer_auth(access_token)
        .send()
        .await
        .map_err(|e| e.to_string())?;

    if !response.status().is_success() {
        return Err("Failed to fetch Gmail profile.".to_string());
    }

    #[derive(Deserialize)]
    struct UserInfo {
        email: String,
    }

    let info: UserInfo = response.json().await.map_err(|e| e.to_string())?;
    Ok(info.email)
}

fn build_auth_url(
    client_id: &str,
    redirect_uri: &str,
    code_challenge: &str,
) -> Result<String, String> {
    let mut url = Url::parse(AUTH_URL).map_err(|e| e.to_string())?;
    url.query_pairs_mut()
        .append_pair("client_id", client_id)
        .append_pair("redirect_uri", redirect_uri)
        .append_pair("response_type", "code")
        .append_pair("scope", GMAIL_SCOPES)
        .append_pair("access_type", "offline")
        .append_pair("prompt", "consent")
        .append_pair("code_challenge", code_challenge)
        .append_pair("code_challenge_method", "S256");
    Ok(url.to_string())
}

fn open_auth_url(app: &tauri::AppHandle, url: &str) -> Result<(), String> {
    use tauri_plugin_opener::OpenerExt;
    app.opener()
        .open_url(url, None::<&str>)
        .map_err(|e| e.to_string())
}

async fn wait_for_auth_code() -> Result<String, String> {
    let listener = TcpListener::bind(format!(
        "127.0.0.1:{}",
        crate::config::OAUTH_REDIRECT_PORT
    ))
    .await
    .map_err(|e| {
        format!(
            "Could not bind OAuth callback on port {}: {e}",
            crate::config::OAUTH_REDIRECT_PORT
        )
    })?;

    let result = tokio::time::timeout(Duration::from_secs(120), accept_callback(&listener)).await;

    match result {
        Ok(inner) => inner,
        Err(_) => Err("Gmail sign-in timed out after 2 minutes.".to_string()),
    }
}

async fn accept_callback(listener: &TcpListener) -> Result<String, String> {
    loop {
        let (mut stream, _) = listener.accept().await.map_err(|e| e.to_string())?;
        let mut buffer = vec![0_u8; 4096];
        let read = stream.read(&mut buffer).await.map_err(|e| e.to_string())?;
        let request = String::from_utf8_lossy(&buffer[..read]);

        let request_line = request.lines().next().unwrap_or_default();
        let path = request_line.split_whitespace().nth(1).unwrap_or_default();

        if !path.starts_with(OAUTH_REDIRECT_PATH) {
            write_response(&mut stream, 404, "Not found").await?;
            continue;
        }

        let url = Url::parse(&format!("http://127.0.0.1{path}")).map_err(|e| e.to_string())?;
        let mut error_message = None;
        let mut auth_code = None;

        for (key, value) in url.query_pairs() {
            match key.as_ref() {
                "code" => auth_code = Some(value.into_owned()),
                "error" => error_message = Some(value.into_owned()),
                _ => {}
            }
        }

        if let Some(error) = error_message {
            write_response(
                &mut stream,
                400,
                "Gmail sign-in failed. You can close this tab.",
            )
            .await?;
            return Err(format!("Google OAuth error: {error}"));
        }

        let Some(code) = auth_code else {
            write_response(&mut stream, 400, "Missing auth code.").await?;
            continue;
        };

        write_response(
            &mut stream,
            200,
            "Gmail connected to Emailnizer. You can close this tab and return to the app.",
        )
        .await?;
        return Ok(code);
    }
}

async fn write_response(
    stream: &mut tokio::net::TcpStream,
    status: u16,
    message: &str,
) -> Result<(), String> {
    let status_text = match status {
        200 => "OK",
        400 => "Bad Request",
        _ => "Not Found",
    };
    let body = format!(
        "<html><body style=\"font-family: sans-serif; padding: 2rem;\"><h2>{message}</h2></body></html>"
    );
    let response = format!(
        "HTTP/1.1 {status} {status_text}\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    stream
        .write_all(response.as_bytes())
        .await
        .map_err(|e| e.to_string())?;
    Ok(())
}

fn generate_code_verifier() -> String {
    let mut bytes = [0_u8; 32];
    rand::rng().fill_bytes(&mut bytes);
    URL_SAFE_NO_PAD.encode(bytes)
}

fn generate_code_challenge(code_verifier: &str) -> String {
    let digest = Sha256::digest(code_verifier.as_bytes());
    URL_SAFE_NO_PAD.encode(digest)
}

fn current_epoch() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .unwrap_or(0)
}
