use anyhow::{Context, Result, anyhow};
use chrono::{DateTime, Duration, Local, TimeZone, Utc};
use icalendar::{Calendar, CalendarComponent, Component, DatePerhapsTime, EventLike};

use crate::config::IcsFeedConfig;
use crate::models::{CalendarSource, Meeting, MeetingPlatform, extract_meeting_url};

/// Fetch and parse an ICS feed URL (Outlook/Teams published calendar or Google secret ICS).
pub async fn fetch_ics_meetings(
    http: &reqwest::Client,
    feed: &IcsFeedConfig,
) -> Result<Vec<Meeting>> {
    if !feed.enabled || feed.url.trim().is_empty() {
        return Ok(Vec::new());
    }

    let resp = http
        .get(feed.url.trim())
        .send()
        .await
        .with_context(|| format!("failed to fetch ICS feed '{}'", feed.name))?;

    if !resp.status().is_success() {
        return Err(anyhow!(
            "ICS feed '{}' returned HTTP {}",
            feed.name,
            resp.status()
        ));
    }

    let body = resp.text().await?;
    parse_ics_str(&body, &feed.name)
}

pub fn parse_ics_str(ics_content: &str, feed_name: &str) -> Result<Vec<Meeting>> {
    let calendar: Calendar = ics_content
        .parse()
        .map_err(|e| anyhow!("failed to parse ICS content: {e}"))?;

    let now = Utc::now();
    let window_start = now - Duration::hours(2);
    let window_end = now + Duration::hours(24);

    let mut meetings = Vec::new();
    for component in &calendar.components {
        let CalendarComponent::Event(ev) = component else {
            continue;
        };

        let Some(start) = ev.get_start().and_then(date_perhaps_time_to_utc) else {
            continue;
        };
        let end = ev
            .get_end()
            .and_then(date_perhaps_time_to_utc)
            .unwrap_or_else(|| start + Duration::minutes(30));

        if end < window_start || start > window_end {
            continue;
        }

        let summary = ev.get_summary().unwrap_or("(No Title)").to_string();
        let location = ev.get_location().map(|s| s.to_string());
        let description = ev.get_description().map(|s| s.to_string());
        let uid = ev
            .get_uid()
            .map(|s| s.to_string())
            .unwrap_or_else(|| format!("{}_{}", feed_name, start.timestamp()));

        let join_url = extract_meeting_url(&[
            ev.property_value("X-MICROSOFT-SKYPETEAMSMEETINGURL"),
            ev.property_value("URL"),
            location.as_deref(),
            description.as_deref(),
        ]);

        let platform = join_url
            .as_deref()
            .map(MeetingPlatform::detect_from_url)
            .unwrap_or(MeetingPlatform::Other);

        meetings.push(Meeting {
            id: format!("ics_{uid}"),
            title: summary,
            start,
            end,
            join_url,
            platform,
            source: CalendarSource::Ics {
                feed_name: feed_name.to_string(),
            },
            organizer: None,
            location,
            is_all_day: false,
        });
    }

    Ok(meetings)
}

fn date_perhaps_time_to_utc(dpt: DatePerhapsTime) -> Option<DateTime<Utc>> {
    match dpt {
        DatePerhapsTime::DateTime(cal_dt) => match cal_dt {
            icalendar::CalendarDateTime::Utc(dt) => Some(dt),
            icalendar::CalendarDateTime::Floating(naive) => Local
                .from_local_datetime(&naive)
                .single()
                .map(|dt| dt.with_timezone(&Utc)),
            icalendar::CalendarDateTime::WithTimezone { date_time, .. } => Local
                .from_local_datetime(&date_time)
                .single()
                .map(|dt| dt.with_timezone(&Utc)),
        },
        // Skip all-day dates
        DatePerhapsTime::Date(_) => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_basic_ics_with_teams_link() {
        let start = (Utc::now() + Duration::minutes(15)).format("%Y%m%dT%H%M%SZ");
        let end = (Utc::now() + Duration::minutes(45)).format("%Y%m%dT%H%M%SZ");
        let ics = format!(
            "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:test-123\r\nDTSTART:{start}\r\nDTEND:{end}\r\nSUMMARY:Sprint Sync\r\nDESCRIPTION:Join at https://teams.microsoft.com/l/meetup-join/abc123\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n"
        );
        let events = parse_ics_str(&ics, "Work Outlook").unwrap();
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].title, "Sprint Sync");
        assert_eq!(events[0].platform, MeetingPlatform::MicrosoftTeams);
        assert!(events[0].join_url.is_some());
    }
}
