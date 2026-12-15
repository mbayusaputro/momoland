use chrono::{Duration, Utc};

use crate::models::{CalendarSource, Meeting, MeetingPlatform};

/// Generate realistic demo meetings (spanning separate Teams & Google emails)
/// so the user can immediately test H-5m compact pill, H-1m auto-popup, sound, Join, and Snooze.
pub fn generate_demo_meetings() -> Vec<Meeting> {
    let now = Utc::now();

    vec![
        Meeting {
            id: "demo_standup".into(),
            title: "Daily Engineering Standup".into(),
            start: now + Duration::seconds(95), // Triggers H-5m now, and H-1m auto-popup in ~35s!
            end: now + Duration::minutes(31),
            join_url: Some("https://teams.microsoft.com/l/meetup-join/demo-standup".into()),
            platform: MeetingPlatform::MicrosoftTeams,
            source: CalendarSource::MicrosoftTeams {
                account_label: "work@company.com".into(),
            },
            organizer: Some("Tech Lead".into()),
            location: Some("Microsoft Teams".into()),
            is_all_day: false,
        },
        Meeting {
            id: "demo_design_review".into(),
            title: "Product & UI Design Review".into(),
            start: now + Duration::minutes(48),
            end: now + Duration::minutes(95),
            join_url: Some("https://meet.google.com/abc-defg-hij".into()),
            platform: MeetingPlatform::GoogleMeet,
            source: CalendarSource::Google {
                account_label: "personal@gmail.com".into(),
            },
            organizer: Some("Product Designer".into()),
            location: Some("Google Meet".into()),
            is_all_day: false,
        },
        Meeting {
            id: "demo_sprint_retro".into(),
            title: "Sprint 24 Retrospective".into(),
            start: now + Duration::hours(2) + Duration::minutes(15),
            end: now + Duration::hours(3),
            join_url: Some("https://teams.microsoft.com/l/meetup-join/demo-retro".into()),
            platform: MeetingPlatform::MicrosoftTeams,
            source: CalendarSource::MicrosoftTeams {
                account_label: "work@company.com".into(),
            },
            organizer: Some("Scrum Master".into()),
            location: Some("Microsoft Teams".into()),
            is_all_day: false,
        },
    ]
}
