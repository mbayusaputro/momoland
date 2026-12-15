use anyhow::Result;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

const SERVICE_NAME: &str = "neko-island";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StoredOAuthToken {
    pub access_token: String,
    pub refresh_token: Option<String>,
    pub expires_at: DateTime<Utc>,
    pub account_email: Option<String>,
}

impl StoredOAuthToken {
    pub fn is_expired(&self) -> bool {
        // Refresh 90 seconds early to avoid race conditions.
        Utc::now() + chrono::Duration::seconds(90) >= self.expires_at
    }
}

/// Save OAuth token to OS Keychain / Credential Manager, with local file fallback if keychain is unavailable (e.g. headless Linux).
pub fn save_token(account_key: &str, token: &StoredOAuthToken) -> Result<()> {
    let payload = serde_json::to_string(token)?;
    match keyring::Entry::new(SERVICE_NAME, account_key) {
        Ok(entry) => {
            if entry.set_password(&payload).is_ok() {
                return Ok(());
            }
        }
        Err(_) => {}
    }

    // Fallback: user-private config directory
    let path = fallback_token_path(account_key);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::write(path, payload)?;
    Ok(())
}

/// Load OAuth token from OS Keychain / Credential Manager (or fallback).
pub fn load_token(account_key: &str) -> Option<StoredOAuthToken> {
    if let Ok(entry) = keyring::Entry::new(SERVICE_NAME, account_key) {
        if let Ok(raw) = entry.get_password() {
            if let Ok(tok) = serde_json::from_str(&raw) {
                return Some(tok);
            }
        }
    }

    let path = fallback_token_path(account_key);
    if let Ok(raw) = fs::read_to_string(path) {
        if let Ok(tok) = serde_json::from_str(&raw) {
            return Some(tok);
        }
    }
    None
}

/// Remove stored OAuth token on disconnect.
pub fn delete_token(account_key: &str) {
    if let Ok(entry) = keyring::Entry::new(SERVICE_NAME, account_key) {
        let _ = entry.delete_credential();
    }
    let _ = fs::remove_file(fallback_token_path(account_key));
}

fn fallback_token_path(account_key: &str) -> PathBuf {
    let base = directories::ProjectDirs::from("dev", "neko-island", "neko-island")
        .map(|p| p.data_local_dir().to_path_buf())
        .unwrap_or_else(|| PathBuf::from("."));
    base.join(format!("token_{}.json", account_key))
}
