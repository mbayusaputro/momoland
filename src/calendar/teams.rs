use anyhow::{Context, Result, anyhow};
use chrono::{DateTime, Duration, NaiveDateTime, Utc};
use serde::Deserialize;

use crate::calendar::oauth::{OAuthFlowParams, refresh_access_token, run_pkce_loopback_flow};
use crate::config::TeamsAccountConfig;
use crate::models::{CalendarSource, Meeting, MeetingPlatform, extract_meeting_url};
use crate::secrets::{self, StoredOAuthToken};

const MS_SCOPES: &[&str] = &["Calendars.Read", "User.Read", "offline_access"];

#[derive(Debug, Deserialize)]
struct GraphCalendarViewResponse {
    #[serde(default)]
    value: Vec<GraphEvent>,
}

#[derive(Debug, Deserialize)]
struct GraphEvent {
    id: String,
    #[serde(default)]
    subject: Option<String>,
    #[serde(rename = "isCancelled", default)]
    is_cancelled: bool,
    #[serde(rename = "isAllDay", default)]
    is_all_day: bool,
    #[serde(default)]
    start: Option<GraphDateTime>,
    #[serde(default)]
    end: Option<GraphDateTime>,
    #[serde(rename = "onlineMeeting", default)]
    online_meeting: Option<GraphOnlineMeeting>,
    #[serde(rename = "onlineMeetingUrl", default)]
    online_meeting_url: Option<String>,
    #[serde(default)]
    location: Option<GraphLocation>,
    #[serde(rename = "bodyPreview", default)]
    body_preview: Option<String>,
    #[serde(default)]
    organizer: Option<GraphOrganizer>,
}

#[derive(Debug, Deserialize)]
struct GraphDateTime {
    #[serde(rename = "dateTime")]
    date_time: String,
}

#[derive(Debug, Deserialize)]
struct GraphOnlineMeeting {
    #[serde(rename = "joinUrl", default)]
    join_url: Option<String>,
}

#[derive(Debug, Deserialize)]
struct GraphLocation {
    #[serde(rename = "displayName", default)]
    display_name: Option<String>,
}

#[derive(Debug, Deserialize)]
struct GraphOrganizer {
    #[serde(rename = "emailAddress", default)]
    email_address: Option<GraphEmailAddress>,
}

#[derive(Debug, Deserialize)]
struct GraphEmailAddress {
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    address: Option<String>,
}

#[derive(Debug, Deserialize)]
struct GraphMe {
    #[serde(default)]
    mail: Option<String>,
    #[serde(rename = "userPrincipalName", default)]
    user_principal_name: Option<String>,
}

fn auth_url_for_tenant(tenant: &str) -> String {
    let t = if tenant.trim().is_empty() {
        "common"
    } else {
        tenant.trim()
    };
    format!("https://login.microsoftonline.com/{t}/oauth2/v2.0/authorize")
}

fn token_url_for_tenant(tenant: &str) -> String {
    let t = if tenant.trim().is_empty() {
        "common"
    } else {
        tenant.trim()
    };
    format!("https://login.microsoftonline.com/{t}/oauth2/v2.0/token")
}

/// Interactive OAuth2 PKCE sign-in for Microsoft Teams / Microsoft 365 Graph API.
pub async fn connect_teams(
    http: &reqwest::Client,
    cfg: &TeamsAccountConfig,
) -> Result<StoredOAuthToken> {
    if cfg.client_id.trim().is_empty() {
        return Err(anyhow!(
            "Microsoft Client ID is empty. Enter your Entra ID / Azure App Client ID in Settings (or use ICS URL fallback)."
        ));
    }

    let auth_url = auth_url_for_tenant(&cfg.tenant_id);
    let token_url = token_url_for_tenant(&cfg.tenant_id);

    let mut token = run_pkce_loopback_flow(
        http,
        OAuthFlowParams {
            auth_url: &auth_url,
            token_url: &token_url,
            client_id: cfg.client_id.trim(),
            client_secret: None, // Public client PKCE for desktop apps
            scopes: MS_SCOPES,
            extra_auth_params: &[("prompt", "select_account")],
        },
    )
    .await?;

    if let Ok(resp) = http
        .get("https://graph.microsoft.com/v1.0/me")
        .bearer_auth(&token.access_token)
        .send()
        .await
    {
        if let Ok(me) = resp.json::<GraphMe>().await {
            token.account_email = me.mail.or(me.user_principal_name);
        }
    }

    secrets::save_token(&cfg.id, &token)?;
    Ok(token)
}

/// Fetch today's and upcoming Microsoft Teams / Outlook meetings via Microsoft Graph API.
pub async fn fetch_teams_meetings(
    http: &reqwest::Client,
    cfg: &TeamsAccountConfig,
) -> Result<Vec<Meeting>> {
    if !cfg.enabled || !cfg.connected {
        return Ok(Vec::new());
    }

    let mut token = secrets::load_token(&cfg.id)
        .ok_or_else(|| anyhow!("Microsoft Teams token not found; please reconnect in Settings"))?;

    if token.is_expired() {
        let token_url = token_url_for_tenant(&cfg.tenant_id);
        token = refresh_access_token(
            http,
            &token_url,
            cfg.client_id.trim(),
            None,
            &token,
        )
        .await?;
        secrets::save_token(&cfg.id, &token)?;
    }

    let now = Utc::now();
    let start_iso = (now - Duration::hours(2)).to_rfc3339();
    let end_iso = (now + Duration::hours(24)).to_rfc3339();

    let resp = http
        .get("https://graph.microsoft.com/v1.0/me/calendarView")
        .bearer_auth(&token.access_token)
        .header("Prefer", "outlook.timezone=\"UTC\"")
        .query(&[
            ("startDateTime", start_iso.as_str()),
            ("endDateTime", end_iso.as_str()),
            ("$orderby", "start/dateTime"),
            ("$top", "40"),
            (
                "$select",
                "id,subject,isCancelled,isAllDay,start,end,onlineMeeting,onlineMeetingUrl,location,bodyPreview,organizer",
            ),
        ])
        .send()
        .await
        .context("failed to query Microsoft Graph calendarView")?;

    if !resp.status().is_success() {
        let status = resp.status();
        let body = resp.text().await.unwrap_or_default();
        return Err(anyhow!("Microsoft Graph API error ({status}): {body}"));
    }

    let data: GraphCalendarViewResponse = resp.json().await?;
    let account_label = token
        .account_email
        .clone()
        .unwrap_or_else(|| cfg.label.clone());

    let mut meetings = Vec::new();
    for ev in data.value {
        if ev.is_cancelled || ev.is_all_day {
            continue;
        }
        let Some(start_dt) = ev.start.as_ref().and_then(|s| parse_graph_utc(&s.date_time)) else {
            continue;
        };
        let Some(end_dt) = ev.end.as_ref().and_then(|e| parse_graph_utc(&e.date_time)) else {
            continue;
        };

        let location_text = ev.location.and_then(|l| l.display_name);
        let join_url = ev
            .online_meeting
            .and_then(|m| m.join_url)
            .or(ev.online_meeting_url)
            .or_else(|| {
                extract_meeting_url(&[location_text.as_deref(), ev.body_preview.as_deref()])
            });

        let platform = join_url
            .as_deref()
            .map(MeetingPlatform::detect_from_url)
            .unwrap_or(MeetingPlatform::MicrosoftTeams);

        let organizer = ev
            .organizer
            .and_then(|o| o.email_address)
            .and_then(|e| e.name.or(e.address));

        meetings.push(Meeting {
            id: format!("teams_{}", ev.id),
            title: ev.subject.unwrap_or_else(|| "(No Subject)".into()),
            start: start_dt,
            end: end_dt,
            join_url,
            platform,
            source: CalendarSource::MicrosoftTeams {
                account_label: account_label.clone(),
            },
            organizer,
            location: location_text,
            is_all_day: false,
        });
    }

    Ok(meetings)
}

/// Microsoft Graph returns UTC timestamps like "2026-12-15T15:00:00.0000000" without trailing 'Z'.
fn parse_graph_utc(raw: &str) -> Option<DateTime<Utc>> {
    if let Ok(dt) = DateTime::parse_from_rfc3339(raw) {
        return Some(dt.with_timezone(&Utc));
    }
    if let Ok(naive) = NaiveDateTime::parse_from_str(raw, "%Y-%m-%dT%H:%M:%S%.f") {
        return Some(DateTime::<Utc>::from_naive_utc_and_offset(naive, Utc));
    }
    if let Ok(naive) = NaiveDateTime::parse_from_str(raw, "%Y-%m-%dT%H:%M:%S") {
        return Some(DateTime::<Utc>::from_naive_utc_and_offset(naive, Utc));
    }
    None
}
