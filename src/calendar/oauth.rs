use anyhow::{Context, Result, anyhow};
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use chrono::{Duration, Utc};
use rand::Rng;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use url::Url;

use crate::secrets::StoredOAuthToken;

pub struct OAuthFlowParams<'a> {
    pub auth_url: &'a str,
    pub token_url: &'a str,
    pub client_id: &'a str,
    pub client_secret: Option<&'a str>,
    pub scopes: &'a [&'a str],
    pub extra_auth_params: &'a [(&'a str, &'a str)],
}

#[derive(Debug, Deserialize)]
struct TokenEndpointResponse {
    access_token: String,
    #[serde(default)]
    refresh_token: Option<String>,
    #[serde(default = "default_expires_in")]
    expires_in: i64,
}

fn default_expires_in() -> i64 {
    3600
}

/// Generate a PKCE (verifier, S256 challenge) pair.
pub fn generate_pkce() -> (String, String) {
    let mut bytes = [0u8; 32];
    rand::rng().fill(&mut bytes);
    let verifier = URL_SAFE_NO_PAD.encode(bytes);
    let digest = Sha256::digest(verifier.as_bytes());
    let challenge = URL_SAFE_NO_PAD.encode(digest);
    (verifier, challenge)
}

/// Generate a random OAuth2 state token.
fn generate_state() -> String {
    let mut bytes = [0u8; 16];
    rand::rng().fill(&mut bytes);
    URL_SAFE_NO_PAD.encode(bytes)
}

/// Run an interactive browser OAuth2 PKCE flow using a temporary localhost callback listener.
pub async fn run_pkce_loopback_flow(
    http: &reqwest::Client,
    params: OAuthFlowParams<'_>,
) -> Result<StoredOAuthToken> {
    let listener = TcpListener::bind("127.0.0.1:0")
        .await
        .context("failed to bind local OAuth callback port")?;
    let port = listener.local_addr()?.port();
    let redirect_uri = format!("http://127.0.0.1:{port}/callback");

    let (verifier, challenge) = generate_pkce();
    let state = generate_state();
    let scope_str = params.scopes.join(" ");

    let mut auth = Url::parse(params.auth_url)?;
    {
        let mut q = auth.query_pairs_mut();
        q.append_pair("response_type", "code")
            .append_pair("client_id", params.client_id)
            .append_pair("redirect_uri", &redirect_uri)
            .append_pair("scope", &scope_str)
            .append_pair("state", &state)
            .append_pair("code_challenge", &challenge)
            .append_pair("code_challenge_method", "S256");
        for &(k, v) in params.extra_auth_params {
            q.append_pair(k, v);
        }
    }

    open::that(auth.as_str()).context("failed to open system browser for OAuth login")?;

    // Wait up to 3 minutes for the browser callback.
    let code = tokio::time::timeout(
        std::time::Duration::from_secs(180),
        wait_for_callback(listener, &state),
    )
    .await
    .context("OAuth login timed out after 3 minutes")??;

    // Exchange authorization code for tokens.
    let mut form: Vec<(&str, &str)> = vec![
        ("grant_type", "authorization_code"),
        ("code", &code),
        ("redirect_uri", &redirect_uri),
        ("client_id", params.client_id),
        ("code_verifier", &verifier),
    ];
    if let Some(secret) = params.client_secret {
        if !secret.is_empty() {
            form.push(("client_secret", secret));
        }
    }

    let resp = http
        .post(params.token_url)
        .form(&form)
        .send()
        .await
        .context("token exchange request failed")?;

    if !resp.status().is_success() {
        let status = resp.status();
        let body = resp.text().await.unwrap_or_default();
        return Err(anyhow!("OAuth token exchange failed ({status}): {body}"));
    }

    let parsed: TokenEndpointResponse = resp.json().await?;
    Ok(StoredOAuthToken {
        access_token: parsed.access_token,
        refresh_token: parsed.refresh_token,
        expires_at: Utc::now() + Duration::seconds(parsed.expires_in),
        account_email: None,
    })
}

/// Refresh an expired OAuth2 access token using the stored refresh token.
pub async fn refresh_access_token(
    http: &reqwest::Client,
    token_url: &str,
    client_id: &str,
    client_secret: Option<&str>,
    existing: &StoredOAuthToken,
) -> Result<StoredOAuthToken> {
    let refresh_token = existing
        .refresh_token
        .as_deref()
        .ok_or_else(|| anyhow!("no refresh token stored; please reconnect account"))?;

    let mut form: Vec<(&str, &str)> = vec![
        ("grant_type", "refresh_token"),
        ("refresh_token", refresh_token),
        ("client_id", client_id),
    ];
    if let Some(secret) = client_secret {
        if !secret.is_empty() {
            form.push(("client_secret", secret));
        }
    }

    let resp = http
        .post(token_url)
        .form(&form)
        .send()
        .await
        .context("token refresh request failed")?;

    if !resp.status().is_success() {
        let status = resp.status();
        let body = resp.text().await.unwrap_or_default();
        return Err(anyhow!("OAuth token refresh failed ({status}): {body}"));
    }

    let parsed: TokenEndpointResponse = resp.json().await?;
    Ok(StoredOAuthToken {
        access_token: parsed.access_token,
        refresh_token: parsed
            .refresh_token
            .or_else(|| existing.refresh_token.clone()),
        expires_at: Utc::now() + Duration::seconds(parsed.expires_in),
        account_email: existing.account_email.clone(),
    })
}

async fn wait_for_callback(listener: TcpListener, expected_state: &str) -> Result<String> {
    let (mut stream, _) = listener.accept().await?;
    let mut buf = [0u8; 4096];
    let n = stream.read(&mut buf).await?;
    let req_text = String::from_utf8_lossy(&buf[..n]);

    let first_line = req_text.lines().next().unwrap_or_default();
    let path = first_line
        .split_whitespace()
        .nth(1)
        .ok_or_else(|| anyhow!("malformed HTTP callback"))?;

    let parsed = Url::parse(&format!("http://localhost{path}"))?;
    let mut code: Option<String> = None;
    let mut state: Option<String> = None;
    let mut error: Option<String> = None;

    for (k, v) in parsed.query_pairs() {
        match k.as_ref() {
            "code" => code = Some(v.into_owned()),
            "state" => state = Some(v.into_owned()),
            "error" => error = Some(v.into_owned()),
            _ => {}
        }
    }

    let (status_line, html) = if let Some(ref err) = error {
        (
            "HTTP/1.1 400 Bad Request",
            format!(
                "<html><body style='font-family:sans-serif;background:#111;color:#eee;padding:40px;text-align:center'><h2>Momoland</h2><p>Login cancelled or failed: {err}</p><p>You can close this tab.</p></body></html>"
            ),
        )
    } else if state.as_deref() != Some(expected_state) {
        (
            "HTTP/1.1 400 Bad Request",
            "<html><body style='font-family:sans-serif;background:#111;color:#eee;padding:40px;text-align:center'><h2>Momoland</h2><p>OAuth state mismatch. Please try again.</p></body></html>".to_string(),
        )
    } else {
        (
            "HTTP/1.1 200 OK",
            "<html><body style='font-family:sans-serif;background:#111;color:#eee;padding:40px;text-align:center'><h2>Momoland Connected!</h2><p>Calendar sync is ready. You can close this tab and return to Momoland.</p></body></html>".to_string(),
        )
    };

    let response = format!(
        "{status_line}\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{html}",
        html.len()
    );
    let _ = stream.write_all(response.as_bytes()).await;
    let _ = stream.shutdown().await;

    if let Some(err) = error {
        return Err(anyhow!("OAuth provider returned error: {err}"));
    }
    if state.as_deref() != Some(expected_state) {
        return Err(anyhow!("OAuth state mismatch"));
    }
    code.ok_or_else(|| anyhow!("missing authorization code in callback"))
}
