use anyhow::{Context, Result, anyhow};
use chrono::{DateTime, Duration, Utc};
use serde::Deserialize;

use crate::calendar::oauth::{OAuthFlowParams, refresh_access_token, run_pkce_loopback_flow};
use crate::config::GoogleAccountConfig;
use crate::models::{CalendarSource, Meeting, MeetingPlatform, extract_meeting_url};
use crate::secrets::{self, StoredOAuthToken};

const GOOGLE_AUTH_URL: &str = "https://accounts.google.com/o/oauth2/v2/auth";
const GOOGLE_TOKEN_URL: &str = "https://oauth2.googleapis.com/token";
const GOOGLE_SCOPES: &[&str] = &[
    "https://www.googleapis.com/auth/calendar.readonly",
    "https://www.googleapis.com/auth/userinfo.email",
];

#[derive(Debug, Deserialize)]
struct GoogleEventsResponse {
    #[serde(default)]
    items: Vec<GoogleEvent>,
}

#[derive(Debug, Deserialize)]
struct GoogleEvent {
    id: String,
    #[serde(default)]
    summary: Option<String>,
    #[serde(default)]
    status: Option<String>,
    #[serde(default)]
    description: Option<String>,
    #[serde(default)]
    location: Option<String>,
    #[serde(rename = "hangoutLink", default)]
    hangout_link: Option<String>,
    #[serde(rename = "conferenceData", default)]
    conference_data: Option<GoogleConferenceData>,
    #[serde(default)]
    organizer: Option<GoogleOrganizer>,
    #[serde(default)]
    start: Option<GoogleEventTime>,
    #[serde(default)]
    end: Option<GoogleEventTime>,
}

#[derive(Debug, Deserialize)]
struct GoogleConferenceData {
    #[serde(rename = "entryPoints", default)]
    entry_points: Vec<GoogleEntryPoint>,
}

#[derive(Debug, Deserialize)]
struct GoogleEntryPoint {
    #[serde(rename = "entryPointType", default)]
    entry_point_type: Option<String>,
    #[serde(default)]
    uri: Option<String>,
}

#[derive(Debug, Deserialize)]
struct GoogleOrganizer {
    #[serde(rename = "displayName", default)]
    display_name: Option<String>,
    #[serde(default)]
    email: Option<String>,
}

#[derive(Debug, Deserialize)]
struct GoogleEventTime {
    #[serde(rename = "dateTime", default)]
    date_time: Option<String>,
    #[serde(default)]
    date: Option<String>,
}

#[derive(Debug, Deserialize)]
struct GoogleUserInfo {
    email: Option<String>,
}

/// Interactive OAuth2 sign-in for Google Calendar (can use a different email from Teams).
pub async fn connect_google(
    http: &reqwest::Client,
    cfg: &GoogleAccountConfig,
) -> Result<StoredOAuthToken> {
    if cfg.client_id.trim().is_empty() {
        return Err(anyhow!(
            "Google Client ID is empty. Please enter your Google OAuth Desktop Client ID in Settings."
        ));
    }

    let mut token = run_pkce_loopback_flow(
        http,
        OAuthFlowParams {
            auth_url: GOOGLE_AUTH_URL,
            token_url: GOOGLE_TOKEN_URL,
            client_id: cfg.client_id.trim(),
            client_secret: if cfg.client_secret.trim().is_empty() {
                None
            } else {
                Some(cfg.client_secret.trim())
            },
            scopes: GOOGLE_SCOPES,
            extra_auth_params: &[("access_type", "offline"), ("prompt", "consent")],
        },
    )
    .await?;

    // Fetch email label for display
    if let Ok(resp) = http
        .get("https://www.googleapis.com/oauth2/v2/userinfo")
        .bearer_auth(&token.access_token)
        .send()
        .await
    {
        if let Ok(info) = resp.json::<GoogleUserInfo>().await {
            token.account_email = info.email;
        }
    }

    secrets::save_token(&cfg.id, &token)?;
    Ok(token)
}

/// Fetch today's and upcoming meetings from Google Calendar API v3.
pub async fn fetch_google_meetings(
    http: &reqwest::Client,
    cfg: &GoogleAccountConfig,
) -> Result<Vec<Meeting>> {
    if !cfg.enabled || !cfg.connected {
        return Ok(Vec::new());
    }

    let mut token = secrets::load_token(&cfg.id)
        .ok_or_else(|| anyhow!("Google token not found; please reconnect in Settings"))?;

    if token.is_expired() {
        token = refresh_access_token(
            http,
            GOOGLE_TOKEN_URL,
            cfg.client_id.trim(),
            if cfg.client_secret.trim().is_empty() {
                None
            } else {
                Some(cfg.client_secret.trim())
            },
            &token,
        )
        .await?;
        secrets::save_token(&cfg.id, &token)?;
    }

    let now = Utc::now();
    let time_min = (now - Duration::hours(2)).to_rfc3339();
    let time_max = (now + Duration::hours(24)).to_rfc3339();

    let resp = http
        .get("https://www.googleapis.com/calendar/v3/calendars/primary/events")
        .bearer_auth(&token.access_token)
        .query(&[
            ("singleEvents", "true"),
            ("orderBy", "startTime"),
            ("timeMin", time_min.as_str()),
            ("timeMax", time_max.as_str()),
            ("maxResults", "40"),
        ])
        .send()
        .await
        .context("failed to query Google Calendar API")?;

    if !resp.status().is_success() {
        let status = resp.status();
        let body = resp.text().await.unwrap_or_default();
        return Err(anyhow!("Google Calendar API error ({status}): {body}"));
    }

    let data: GoogleEventsResponse = resp.json().await?;
    let account_label = token
        .account_email
        .clone()
        .unwrap_or_else(|| cfg.label.clone());

    let mut meetings = Vec::new();
    for ev in data.items {
        if ev.status.as_deref() == Some("cancelled") {
            continue;
        }
        let Some(start_obj) = ev.start else { continue };
        let Some(end_obj) = ev.end else { continue };

        // Skip all-day events
        if start_obj.date_time.is_none() && start_obj.date.is_some() {
            continue;
        }

        let Some(start_str) = start_obj.date_time else {
            continue;
        };
        let Some(end_str) = end_obj.date_time else {
            continue;
        };

        let Ok(start) = DateTime::parse_from_rfc3339(&start_str) else {
            continue;
        };
        let Ok(end) = DateTime::parse_from_rfc3339(&end_str) else {
            continue;
        };

        // Prefer conferenceData video entry point -> hangoutLink -> URL in location/description
        let conf_uri = ev.conference_data.as_ref().and_then(|cd| {
            cd.entry_points
                .iter()
                .find(|ep| ep.entry_point_type.as_deref() == Some("video"))
                .and_then(|ep| ep.uri.clone())
        });

        let join_url = conf_uri.or(ev.hangout_link).or_else(|| {
            extract_meeting_url(&[ev.location.as_deref(), ev.description.as_deref()])
        });

        let platform = join_url
            .as_deref()
            .map(MeetingPlatform::detect_from_url)
            .unwrap_or(MeetingPlatform::Other);

        let organizer = ev
            .organizer
            .and_then(|o| o.display_name.or(o.email));

        meetings.push(Meeting {
            id: format!("gcal_{}", ev.id),
            title: ev.summary.unwrap_or_else(|| "(No Title)".into()),
            start: start.with_timezone(&Utc),
            end: end.with_timezone(&Utc),
            join_url,
            platform,
            source: CalendarSource::Google {
                account_label: account_label.clone(),
            },
            organizer,
            location: ev.location,
            is_all_day: false,
        });
    }

    Ok(meetings)
}
