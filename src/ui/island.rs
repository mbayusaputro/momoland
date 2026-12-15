use egui::{Color32, CornerRadius, Pos2, Rect, Stroke, StrokeKind, Ui, Vec2};

use crate::config::PillStyle;
use crate::models::{IslandViewState, Meeting, MeetingPlatform};

pub const BG_ISLAND: Color32 = Color32::from_rgb(14, 16, 22);
pub const BG_CARD: Color32 = Color32::from_rgb(24, 27, 36);
pub const BG_CARD_URGENT: Color32 = Color32::from_rgb(38, 25, 30);
pub const BORDER_SUBTLE: Color32 = Color32::from_rgb(46, 51, 66);
pub const TEXT_PRIMARY: Color32 = Color32::from_rgb(242, 244, 248);
pub const TEXT_MUTED: Color32 = Color32::from_rgb(154, 162, 180);
pub const ACCENT_CAT_PINK: Color32 = Color32::from_rgb(242, 162, 184);
pub const ACCENT_AMBER: Color32 = Color32::from_rgb(251, 191, 36);
pub const ACCENT_CORAL: Color32 = Color32::from_rgb(248, 113, 113);
pub const ACCENT_GREEN: Color32 = Color32::from_rgb(52, 211, 153);

pub fn platform_color(platform: MeetingPlatform) -> Color32 {
    match platform {
        MeetingPlatform::MicrosoftTeams => Color32::from_rgb(104, 111, 216),
        MeetingPlatform::GoogleMeet => Color32::from_rgb(38, 166, 126),
        MeetingPlatform::Zoom => Color32::from_rgb(45, 140, 255),
        MeetingPlatform::Webex => Color32::from_rgb(0, 188, 235),
        MeetingPlatform::Other => Color32::from_rgb(140, 148, 168),
    }
}

/// Top padding reserved above the pill body.
pub fn ear_headroom(style: PillStyle) -> f32 {
    match style {
        PillStyle::Cat => 2.0,
        PillStyle::Slim => 2.0,
    }
}

/// Paint the Dynamic Island matte-black body, subtle glow, and border.
pub fn paint_island_shell(
    ui: &Ui,
    body_rect: Rect,
    _style: PillStyle,
    view_state: IslandViewState,
    time_secs: f64,
) {
    let painter = ui.painter();
    let is_urgent = view_state == IslandViewState::AutoPopup;
    let is_alert = view_state == IslandViewState::CompactAlert;

    let radius = match view_state {
        IslandViewState::Idle | IslandViewState::HoverPill => (body_rect.height() * 0.5).min(28.0),
        IslandViewState::CompactAlert => (body_rect.height() * 0.5).min(20.0),
        IslandViewState::AutoPopup | IslandViewState::Expanded | IslandViewState::Settings => 22.0,
    };

    // Subtle urgency aura when H-1m auto-popup is active
    if is_urgent {
        let pulse = ((time_secs * 4.0).sin() * 0.5 + 0.5) as f32;
        let glow_alpha = (35.0 + pulse * 45.0) as u8;
        let glow_color = Color32::from_rgba_unmultiplied(248, 113, 113, glow_alpha);
        painter.rect_stroke(
            body_rect.expand(2.5),
            CornerRadius::same((radius + 2.5) as u8),
            Stroke::new(3.0_f32, glow_color),
            StrokeKind::Outside,
        );
    }

    // Main pill body
    let border_color = if is_urgent {
        Color32::from_rgba_unmultiplied(248, 113, 113, 190)
    } else if is_alert {
        Color32::from_rgba_unmultiplied(251, 191, 36, 140)
    } else {
        BORDER_SUBTLE
    };

    painter.rect(
        body_rect,
        CornerRadius::same(radius as u8),
        BG_ISLAND,
        Stroke::new(1.2_f32, border_color),
        StrokeKind::Inside,
    );
}

/// Render the Idle pill content (compact round cat paw or slim pill).
pub fn paint_idle_content(
    ui: &Ui,
    body_rect: Rect,
    style: PillStyle,
    next_meeting: Option<&Meeting>,
    now: chrono::DateTime<chrono::Utc>,
    _time_secs: f64,
) {
    let painter = ui.painter();
    let center = body_rect.center();

    if style == PillStyle::Slim {
        let text = if let Some(m) = next_meeting {
            let start_local = m.start.with_timezone(&chrono::Local).format("%H:%M");
            format!("{} • {}", start_local, truncate_str(&m.title, 16))
        } else {
            chrono::Local::now().format("%H:%M  •  %a, %b %-d").to_string()
        };
        painter.text(
            center,
            egui::Align2::CENTER_CENTER,
            text,
            egui::FontId::proportional(11.5),
            TEXT_MUTED,
        );
        return;
    }

    // Round cat paw badge centered in the circular idle pill
    let paw_color = if let Some(m) = next_meeting {
        if m.is_ongoing(now) || m.seconds_until_start(now) <= 15 * 60 {
            ACCENT_CAT_PINK
        } else {
            Color32::from_rgb(232, 236, 244)
        }
    } else {
        Color32::from_rgb(232, 236, 244)
    };
    paint_paw_icon(painter, center, paw_color, 1.15);
}

fn paint_paw_icon(painter: &egui::Painter, c: Pos2, color: Color32, scale: f32) {
    // Main pad
    painter.circle_filled(Pos2::new(c.x, c.y + 2.2 * scale), 3.1 * scale, color);
    // 4 toe pads
    for (dx, dy) in [(-4.1_f32, -1.2), (-1.6, -3.6), (1.6, -3.6), (4.1, -1.2)] {
        painter.circle_filled(
            Pos2::new(c.x + dx * scale, c.y + dy * scale),
            1.4 * scale,
            color,
        );
    }
}

/// Actions triggered from the horizontal HoverPill.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HoverPillAction {
    None,
    ExpandSchedule,
    RefreshNow,
    OpenSettings,
    ToggleSound,
}

/// Render the horizontal HoverPill: [paw | next meeting | sync, settings, sound, expand].
pub fn render_hover_pill_content(
    ui: &mut Ui,
    body_rect: Rect,
    next_meeting: Option<&Meeting>,
    now: chrono::DateTime<chrono::Utc>,
    sound_enabled: bool,
) -> HoverPillAction {
    let mut action = HoverPillAction::None;

    let paw_color = if let Some(m) = next_meeting {
        if m.is_ongoing(now) || m.seconds_until_start(now) <= 15 * 60 {
            ACCENT_CAT_PINK
        } else {
            Color32::from_rgb(232, 236, 244)
        }
    } else {
        Color32::from_rgb(232, 236, 244)
    };

    // Draw paw on the left edge of the horizontal pill
    let paw_center = Pos2::new(body_rect.left() + 19.0, body_rect.center().y);
    paint_paw_icon(ui.painter(), paw_center, paw_color, 1.15);

    let content_rect = Rect::from_min_max(
        Pos2::new(body_rect.left() + 36.0, body_rect.top() + 4.0),
        Pos2::new(body_rect.right() - 10.0, body_rect.bottom() - 4.0),
    );
    let mut child = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(content_rect)
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
    );
    child.set_clip_rect(body_rect.shrink2(Vec2::new(4.0, 2.0)));

    child.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
        ui.spacing_mut().item_spacing.x = 3.0;

        if ui
            .small_button(egui::RichText::new("⌃").size(12.0).color(TEXT_PRIMARY))
            .on_hover_text("Show Schedule")
            .clicked()
        {
            action = HoverPillAction::ExpandSchedule;
        }
        if ui
            .small_button(egui::RichText::new("⚙").size(12.0).color(TEXT_MUTED))
            .on_hover_text("Settings")
            .clicked()
        {
            action = HoverPillAction::OpenSettings;
        }
        if ui
            .small_button(egui::RichText::new("↻").size(12.0).color(TEXT_MUTED))
            .on_hover_text("Sync Calendars")
            .clicked()
        {
            action = HoverPillAction::RefreshNow;
        }
        let sound_icon = if sound_enabled { "🔔" } else { "🔕" };
        if ui
            .small_button(egui::RichText::new(sound_icon).size(11.5).color(TEXT_MUTED))
            .on_hover_text(if sound_enabled { "Mute Sound" } else { "Unmute Sound" })
            .clicked()
        {
            action = HoverPillAction::ToggleSound;
        }

        ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
            let summary = if let Some(m) = next_meeting {
                let start_local = m.start.with_timezone(&chrono::Local).format("%H:%M");
                format!("{} {}", start_local, truncate_str(&m.title, 15))
            } else {
                "All clear".to_string()
            };
            if ui
                .add(
                    egui::Button::new(
                        egui::RichText::new(summary).size(11.5).color(TEXT_PRIMARY),
                    )
                    .fill(Color32::TRANSPARENT)
                    .frame(false),
                )
                .on_hover_text("Click to open schedule")
                .clicked()
            {
                action = HoverPillAction::ExpandSchedule;
            }
        });
    });

    action
}

/// Render the H-5m Compact Alert pill content.
pub fn paint_compact_alert_content(
    ui: &Ui,
    body_rect: Rect,
    meeting: &Meeting,
    now: chrono::DateTime<chrono::Utc>,
) {
    let painter = ui.painter();
    let center_y = body_rect.center().y;

    // Platform badge circle on the left
    let badge_center = Pos2::new(body_rect.left() + 22.0, center_y);
    painter.circle_filled(badge_center, 10.0, platform_color(meeting.platform));
    painter.text(
        badge_center,
        egui::Align2::CENTER_CENTER,
        meeting.platform.badge_text(),
        egui::FontId::proportional(11.0),
        Color32::WHITE,
    );

    // Countdown pill on the right
    let countdown = meeting.countdown_label(now);
    let badge_rect = Rect::from_center_size(
        Pos2::new(body_rect.right() - 48.0, center_y),
        Vec2::new(76.0, 22.0),
    );
    let is_ongoing = meeting.is_ongoing(now);
    let pill_bg = if is_ongoing {
        Color32::from_rgba_unmultiplied(52, 211, 153, 45)
    } else {
        Color32::from_rgba_unmultiplied(251, 191, 36, 45)
    };
    let pill_fg = if is_ongoing {
        ACCENT_GREEN
    } else {
        ACCENT_AMBER
    };

    painter.rect_filled(badge_rect, CornerRadius::same(11), pill_bg);
    painter.text(
        badge_rect.center(),
        egui::Align2::CENTER_CENTER,
        countdown,
        egui::FontId::proportional(11.5),
        pill_fg,
    );

    // Meeting title in the middle
    painter.text(
        Pos2::new(body_rect.left() + 39.0, center_y),
        egui::Align2::LEFT_CENTER,
        truncate_str(&meeting.title, 22),
        egui::FontId::proportional(12.5),
        TEXT_PRIMARY,
    );
}

pub fn truncate_str(s: &str, max_chars: usize) -> String {
    let mut chars = s.chars();
    let collected: String = chars.by_ref().take(max_chars).collect();
    if chars.next().is_some() {
        format!("{collected}…")
    } else {
        collected
    }
}
