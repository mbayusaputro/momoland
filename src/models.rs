use chrono::{DateTime, Duration, Local, Utc};
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::sync::OnceLock;

/// Where the calendar event was fetched from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum CalendarSource {
    Google { account_label: String },
    MicrosoftTeams { account_label: String },
    Ics { feed_name: String },
    Demo,
}

impl CalendarSource {
    pub fn short_label(&self) -> &str {
        match self {
            CalendarSource::Google { account_label } => {
                if account_label.is_empty() {
                    "Google"
                } else {
                    account_label
                }
            }
            CalendarSource::MicrosoftTeams { account_label } => {
                if account_label.is_empty() {
                    "Teams"
                } else {
                    account_label
                }
            }
            CalendarSource::Ics { feed_name } => {
                if feed_name.is_empty() {
                    "ICS"
                } else {
                    feed_name
                }
            }
            CalendarSource::Demo => "Demo",
        }
    }
}

/// Video conferencing platform detected from the meeting link.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MeetingPlatform {
    GoogleMeet,
    MicrosoftTeams,
    Zoom,
    Webex,
    Other,
}

impl MeetingPlatform {
    pub fn label(&self) -> &'static str {
        match self {
            MeetingPlatform::GoogleMeet => "Google Meet",
            MeetingPlatform::MicrosoftTeams => "MS Teams",
            MeetingPlatform::Zoom => "Zoom",
            MeetingPlatform::Webex => "Webex",
            MeetingPlatform::Other => "Meeting",
        }
    }

    pub fn badge_text(&self) -> &'static str {
        match self {
            MeetingPlatform::GoogleMeet => "G",
            MeetingPlatform::MicrosoftTeams => "T",
            MeetingPlatform::Zoom => "Z",
            MeetingPlatform::Webex => "W",
            MeetingPlatform::Other => "M",
        }
    }

    pub fn detect_from_url(url: &str) -> Self {
        let lower = url.to_ascii_lowercase();
        if lower.contains("meet.google.com") {
            MeetingPlatform::GoogleMeet
        } else if lower.contains("teams.microsoft.com")
            || lower.contains("teams.live.com")
            || lower.starts_with("msteams:")
        {
            MeetingPlatform::MicrosoftTeams
        } else if lower.contains("zoom.us") || lower.contains("zoom.com") {
            MeetingPlatform::Zoom
        } else if lower.contains("webex.com") {
            MeetingPlatform::Webex
        } else {
            MeetingPlatform::Other
        }
    }
}

/// Normalized calendar meeting model merged across Google Calendar, Teams, and ICS feeds.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Meeting {
    pub id: String,
    pub title: String,
    pub start: DateTime<Utc>,
    pub end: DateTime<Utc>,
    pub join_url: Option<String>,
    pub platform: MeetingPlatform,
    pub source: CalendarSource,
    pub organizer: Option<String>,
    pub location: Option<String>,
    pub is_all_day: bool,
}

impl Meeting {
    /// Seconds until meeting starts (negative if already started).
    pub fn seconds_until_start(&self, now: DateTime<Utc>) -> i64 {
        (self.start - now).num_seconds()
    }

    /// Seconds until meeting ends.
    pub fn seconds_until_end(&self, now: DateTime<Utc>) -> i64 {
        (self.end - now).num_seconds()
    }

    /// True if meeting is currently in progress.
    pub fn is_ongoing(&self, now: DateTime<Utc>) -> bool {
        now >= self.start && now < self.end
    }

    /// True if meeting has already finished.
    pub fn is_past(&self, now: DateTime<Utc>) -> bool {
        now >= self.end
    }

    /// Progress fraction [0.0..=1.0] if ongoing.
    pub fn progress(&self, now: DateTime<Utc>) -> f32 {
        let total = (self.end - self.start).num_seconds().max(1) as f32;
        let elapsed = (now - self.start).num_seconds().clamp(0, total as i64) as f32;
        elapsed / total
    }

    /// Human-readable countdown badge string.
    pub fn countdown_label(&self, now: DateTime<Utc>) -> String {
        let secs = self.seconds_until_start(now);
        if secs <= 0 {
            let rem_min = (self.seconds_until_end(now).max(0) + 59) / 60;
            if rem_min <= 1 {
                "ending".to_string()
            } else {
                format!("live • {}m left", rem_min)
            }
        } else if secs < 60 {
            format!("in {}s", secs)
        } else if secs < 3600 {
            let m = secs / 60;
            let s = secs % 60;
            if m < 5 {
                format!("in {}m {:02}s", m, s)
            } else {
                format!("in {}m", m)
            }
        } else {
            let h = secs / 3600;
            let m = (secs % 3600) / 60;
            if m == 0 {
                format!("in {}h", h)
            } else {
                format!("in {}h {}m", h, m)
            }
        }
    }

    /// Formatted local time range, e.g., "14:00 - 14:30".
    pub fn local_time_range(&self) -> String {
        let s = self.start.with_timezone(&Local);
        let e = self.end.with_timezone(&Local);
        format!("{} – {}", s.format("%H:%M"), e.format("%H:%M"))
    }

    /// Deduplication key so the same invite appearing in both Google & Teams accounts merges cleanly.
    pub fn dedup_key(&self) -> String {
        let normalized_title = self
            .title
            .trim()
            .to_ascii_lowercase()
            .chars()
            .filter(|c| c.is_alphanumeric() || c.is_whitespace())
            .collect::<String>();
        let start_minute = self.start.timestamp() / 60;
        format!("{}::{}", start_minute, normalized_title)
    }

    /// Returns a URL suitable for launching directly (optionally converting Teams web links).
    pub fn launch_url(&self) -> Option<String> {
        self.join_url.clone()
    }
}

/// Extract the best video conferencing join URL from freeform text (location / description / notes).
pub fn extract_meeting_url(candidates: &[Option<&str>]) -> Option<String> {
    static URL_RE: OnceLock<Regex> = OnceLock::new();
    let re = URL_RE.get_or_init(|| {
        Regex::new(r#"(https?://[^\s<>"'\)\]]+|msteams://[^\s<>"'\)\]]+)"#)
            .expect("valid url regex")
    });

    let mut fallback: Option<String> = None;

    for text in candidates.iter().flatten() {
        for m in re.find_iter(text) {
            let raw = m
                .as_str()
                .trim_end_matches(|c: char| matches!(c, '.' | ',' | ';' | '>' | ')' | ']'));
            let platform = MeetingPlatform::detect_from_url(raw);
            match platform {
                MeetingPlatform::MicrosoftTeams
                | MeetingPlatform::GoogleMeet
                | MeetingPlatform::Zoom
                | MeetingPlatform::Webex => {
                    return Some(raw.to_string());
                }
                MeetingPlatform::Other => {
                    if fallback.is_none() && raw.starts_with("http") {
                        fallback = Some(raw.to_string());
                    }
                }
            }
        }
    }

    fallback
}

/// Deduplicate and sort meetings chronologically.
/// If duplicate events exist (e.g. same meeting in both Google & Teams calendars),
/// keep the one that has a join URL (preferring Teams/Google Meet).
pub fn merge_and_deduplicate(mut meetings: Vec<Meeting>) -> Vec<Meeting> {
    use std::collections::HashMap;

    let mut map: HashMap<String, Meeting> = HashMap::new();
    for m in meetings.drain(..) {
        if m.is_all_day {
            continue;
        }
        let key = m.dedup_key();
        match map.get(&key) {
            None => {
                map.insert(key, m);
            }
            Some(existing) => {
                let existing_score = score_meeting(existing);
                let new_score = score_meeting(&m);
                if new_score > existing_score {
                    map.insert(key, m);
                }
            }
        }
    }

    let mut merged: Vec<Meeting> = map.into_values().collect();
    merged.sort_by_key(|m| m.start);
    merged
}

fn score_meeting(m: &Meeting) -> u8 {
    let mut score = 0;
    if m.join_url.is_some() {
        score += 4;
    }
    match m.platform {
        MeetingPlatform::MicrosoftTeams | MeetingPlatform::GoogleMeet => score += 2,
        MeetingPlatform::Zoom | MeetingPlatform::Webex => score += 1,
        MeetingPlatform::Other => {}
    }
    score
}

/// Visual state of the Dynamic Island.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IslandViewState {
    /// Quiet minimal thin pill / cat-ear pill.
    Idle,
    /// Horizontal pill expanded on hover: [paw | next meeting | sync, settings, sound, expand].
    HoverPill,
    /// H-5m (or configured lead time) compact reminder pill with countdown.
    CompactAlert,
    /// H-1m auto-popup urgent card with sound + prominent Join / Snooze.
    AutoPopup,
    /// User hovered or clicked to inspect meeting details & today's agenda.
    Expanded,
    /// Settings panel open inside the island.
    Settings,
}

/// Tracks snooze/dismiss state per meeting ID.
#[derive(Debug, Clone)]
pub struct ReminderState {
    pub snoozed_until: Option<DateTime<Utc>>,
    pub dismissed: bool,
    pub played_h5_sound: bool,
    pub played_h1_sound: bool,
    pub auto_popped_h1: bool,
}

impl Default for ReminderState {
    fn default() -> Self {
        Self {
            snoozed_until: None,
            dismissed: false,
            played_h5_sound: false,
            played_h1_sound: false,
            auto_popped_h1: false,
        }
    }
}

impl ReminderState {
    pub fn snooze_for(&mut self, now: DateTime<Utc>, minutes: i64) {
        self.snoozed_until = Some(now + Duration::minutes(minutes));
        self.dismissed = false;
    }

    pub fn is_snoozed(&self, now: DateTime<Utc>) -> bool {
        self.snoozed_until.map(|until| now < until).unwrap_or(false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_teams_and_meet_urls() {
        let text = "Join here: https://teams.microsoft.com/l/meetup-join/19%3ameeting_abc and notes";
        let url = extract_meeting_url(&[Some(text)]).unwrap();
        assert!(url.contains("teams.microsoft.com"));
        assert_eq!(
            MeetingPlatform::detect_from_url(&url),
            MeetingPlatform::MicrosoftTeams
        );

        let meet = "Video call: https://meet.google.com/abc-defg-hij.";
        let url2 = extract_meeting_url(&[Some(meet)]).unwrap();
        assert_eq!(url2, "https://meet.google.com/abc-defg-hij");
        assert_eq!(
            MeetingPlatform::detect_from_url(&url2),
            MeetingPlatform::GoogleMeet
        );
    }

    #[test]
    fn merges_duplicate_meetings_across_google_and_teams() {
        let start = Utc::now() + Duration::minutes(10);
        let end = start + Duration::minutes(30);

        let m_google = Meeting {
            id: "g1".into(),
            title: "Daily Standup".into(),
            start,
            end,
            join_url: None,
            platform: MeetingPlatform::Other,
            source: CalendarSource::Google {
                account_label: "personal@gmail.com".into(),
            },
            organizer: None,
            location: None,
            is_all_day: false,
        };

        let m_teams = Meeting {
            id: "t1".into(),
            title: "Daily Standup!".into(),
            start,
            end,
            join_url: Some("https://teams.microsoft.com/l/meetup-join/xyz".into()),
            platform: MeetingPlatform::MicrosoftTeams,
            source: CalendarSource::MicrosoftTeams {
                account_label: "work@company.com".into(),
            },
            organizer: None,
            location: None,
            is_all_day: false,
        };

        let merged = merge_and_deduplicate(vec![m_google, m_teams]);
        assert_eq!(merged.len(), 1);
        assert_eq!(merged[0].id, "t1");
        assert_eq!(merged[0].platform, MeetingPlatform::MicrosoftTeams);
    }
}
