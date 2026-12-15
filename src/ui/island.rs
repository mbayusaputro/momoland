use egui::{Color32, CornerRadius, Pos2, Rect, Shape, Stroke, StrokeKind, Ui, Vec2};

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

/// Top padding reserved above the pill body so the sleeping cat's head & Zzz can peek out cleanly.
pub fn ear_headroom(style: PillStyle) -> f32 {
    match style {
        PillStyle::Cat => 14.0,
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
        IslandViewState::Idle => (body_rect.height() * 0.5).min(28.0),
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

/// Render the Idle pill content (sleeping tuxedo cat + paw badge + live clock/meeting + chevron).
pub fn paint_idle_content(
    ui: &Ui,
    body_rect: Rect,
    style: PillStyle,
    next_meeting: Option<&Meeting>,
    now: chrono::DateTime<chrono::Utc>,
    time_secs: f64,
) {
    let painter = ui.painter();
    let center = body_rect.center();

    if style == PillStyle::Slim {
        let text = if let Some(m) = next_meeting {
            format!("{} • {}", truncate_str(&m.title, 14), m.countdown_label(now))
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

    // 1. Left circular paw badge
    let badge_r = 12.5_f32;
    let badge_bg = Color32::from_rgb(24, 27, 36);
    let badge_stroke = Stroke::new(1.0_f32, Color32::from_rgb(44, 49, 64));
    let left_badge_c = Pos2::new(body_rect.left() + 26.0, center.y);
    painter.circle(left_badge_c, badge_r, badge_bg, badge_stroke);
    paint_paw_icon(painter, left_badge_c, Color32::from_rgb(225, 229, 238));

    // 2. Sleeping tuxedo cat curled up in the left-center of the pill
    let cat_origin = Pos2::new(body_rect.left() + 86.0, body_rect.bottom() - 3.0);
    paint_sleeping_cat(painter, cat_origin, time_secs);

    // 3. Subtle vertical divider
    let div_x = body_rect.right() - 108.0;
    painter.line_segment(
        [
            Pos2::new(div_x, body_rect.top() + 12.0),
            Pos2::new(div_x, body_rect.bottom() - 12.0),
        ],
        Stroke::new(1.0_f32, Color32::from_rgb(38, 42, 56)),
    );

    // 4. Right block: Live clock on top, next meeting or date below
    let local_now = chrono::Local::now();
    let time_str = local_now.format("%H:%M").to_string();
    let sub_str = if let Some(m) = next_meeting {
        format!("{} • {}", truncate_str(&m.title, 9), m.countdown_label(now))
    } else {
        local_now.format("%a, %b %-d").to_string()
    };

    let info_x = div_x + 12.0;
    painter.text(
        Pos2::new(info_x, center.y - 7.5),
        egui::Align2::LEFT_CENTER,
        time_str,
        egui::FontId::proportional(14.5),
        TEXT_PRIMARY,
    );
    painter.text(
        Pos2::new(info_x, center.y + 8.5),
        egui::Align2::LEFT_CENTER,
        sub_str,
        egui::FontId::proportional(10.0),
        TEXT_MUTED,
    );

    // 5. Right circular chevron button (⌄)
    let right_badge_c = Pos2::new(body_rect.right() - 24.0, center.y);
    painter.circle(right_badge_c, badge_r, badge_bg, badge_stroke);
    let chev_stroke = Stroke::new(1.6_f32, Color32::from_rgb(210, 215, 228));
    painter.line_segment(
        [
            Pos2::new(right_badge_c.x - 4.0, right_badge_c.y - 1.5),
            Pos2::new(right_badge_c.x, right_badge_c.y + 2.5),
        ],
        chev_stroke,
    );
    painter.line_segment(
        [
            Pos2::new(right_badge_c.x, right_badge_c.y + 2.5),
            Pos2::new(right_badge_c.x + 4.0, right_badge_c.y - 1.5),
        ],
        chev_stroke,
    );
}

fn paint_paw_icon(painter: &egui::Painter, c: Pos2, color: Color32) {
    // Main pad
    painter.circle_filled(Pos2::new(c.x, c.y + 2.0), 3.0, color);
    // 4 toe pads
    for (dx, dy) in [(-4.0_f32, -1.2), (-1.6, -3.5), (1.6, -3.5), (4.0, -1.2)] {
        painter.circle_filled(Pos2::new(c.x + dx, c.y + dy), 1.35, color);
    }
}

fn paint_sleeping_cat(painter: &egui::Painter, base: Pos2, time_secs: f64) {
    // Gentle breathing bob
    let breath = (time_secs * 1.6).sin() as f32 * 0.7;

    let fur_gray = Color32::from_rgb(154, 162, 176);
    let fur_marble = Color32::from_rgb(76, 82, 96);
    let fur_outline = Stroke::new(1.0_f32, Color32::from_rgb(94, 102, 120));
    let fur_light = Color32::from_rgb(222, 226, 234);
    let ear_pink = Color32::from_rgb(236, 168, 184);

    // Curled tail on the right with marble bands
    painter.line_segment(
        [
            Pos2::new(base.x + 28.0, base.y - 4.0),
            Pos2::new(base.x + 45.0, base.y - 3.5),
        ],
        Stroke::new(5.5_f32, fur_gray),
    );
    painter.circle_filled(Pos2::new(base.x + 45.5, base.y - 4.5), 2.8, fur_marble);
    painter.circle_filled(Pos2::new(base.x + 37.0, base.y - 3.8), 2.3, fur_marble);

    // Sleeping body (silver-gray base with dark charcoal marble swirls)
    let body_rect = Rect::from_min_max(
        Pos2::new(base.x - 10.0, base.y - 24.0 - breath),
        Pos2::new(base.x + 34.0, base.y - 1.0),
    );
    painter.rect(body_rect, CornerRadius::same(12), fur_gray, fur_outline, StrokeKind::Outside);

    // Marble swirl markings across the back & flank
    painter.circle_filled(Pos2::new(base.x + 12.0, base.y - 14.0 - breath * 0.7), 6.2, fur_marble);
    painter.circle_filled(Pos2::new(base.x + 12.5, base.y - 13.5 - breath * 0.7), 2.8, fur_gray);
    painter.line_segment(
        [
            Pos2::new(base.x + 2.0, base.y - 21.0 - breath * 0.8),
            Pos2::new(base.x + 6.0, base.y - 11.0 - breath * 0.4),
        ],
        Stroke::new(2.4_f32, fur_marble),
    );
    painter.line_segment(
        [
            Pos2::new(base.x + 22.0, base.y - 20.0 - breath * 0.8),
            Pos2::new(base.x + 25.0, base.y - 9.0 - breath * 0.4),
        ],
        Stroke::new(2.4_f32, fur_marble),
    );

    // Soft light-gray belly accent
    let belly_rect = Rect::from_min_max(
        Pos2::new(base.x + 7.0, base.y - 9.0 - breath * 0.3),
        Pos2::new(base.x + 24.0, base.y - 2.0),
    );
    painter.rect_filled(belly_rect, CornerRadius::same(5), fur_light);

    // Head resting on paws (left side)
    let head_c = Pos2::new(base.x - 12.0, base.y - 18.0 - breath * 0.5);
    // Cat ears
    let l_ear = [
        Pos2::new(head_c.x - 11.0, head_c.y - 5.0),
        Pos2::new(head_c.x - 13.0, head_c.y - 17.0),
        Pos2::new(head_c.x - 3.0, head_c.y - 11.0),
    ];
    let r_ear = [
        Pos2::new(head_c.x + 2.0, head_c.y - 11.0),
        Pos2::new(head_c.x + 11.0, head_c.y - 18.0),
        Pos2::new(head_c.x + 11.0, head_c.y - 5.0),
    ];
    for ear in [l_ear, r_ear] {
        painter.add(Shape::convex_polygon(ear.to_vec(), fur_gray, fur_outline));
        let inner = [
            ear[0].lerp(ear[2], 0.3).lerp(ear[1], 0.2),
            ear[1].lerp(ear[0].lerp(ear[2], 0.5), 0.3),
            ear[2].lerp(ear[0], 0.3).lerp(ear[1], 0.2),
        ];
        painter.add(Shape::convex_polygon(inner.to_vec(), ear_pink, Stroke::NONE));
    }

    // Head circle
    painter.circle(head_c, 12.0, fur_gray, fur_outline);

    // Forehead marble stripes
    for dx in [-3.5_f32, 0.0, 3.5] {
        painter.line_segment(
            [
                Pos2::new(head_c.x + dx, head_c.y - 10.5),
                Pos2::new(head_c.x + dx * 0.7, head_c.y - 4.5),
            ],
            Stroke::new(1.5_f32, fur_marble),
        );
    }

    // Light-silver muzzle / cheeks
    let muzzle_c = Pos2::new(head_c.x - 1.0, head_c.y + 4.5);
    painter.circle_filled(muzzle_c, 6.5, fur_light);
    painter.circle_filled(Pos2::new(head_c.x + 3.0, head_c.y + 4.0), 4.5, fur_light);

    // Closed sleeping eyes (gentle downward arcs)
    let eye_stroke = Stroke::new(1.3_f32, Color32::from_rgb(38, 42, 54));
    painter.line_segment(
        [
            Pos2::new(head_c.x - 6.5, head_c.y + 1.0),
            Pos2::new(head_c.x - 3.0, head_c.y + 2.2),
        ],
        eye_stroke,
    );
    painter.line_segment(
        [
            Pos2::new(head_c.x + 2.0, head_c.y + 2.2),
            Pos2::new(head_c.x + 5.5, head_c.y + 1.0),
        ],
        eye_stroke,
    );

    // Tiny pink nose
    painter.circle_filled(Pos2::new(head_c.x - 0.5, head_c.y + 4.5), 1.2, ear_pink);

    // Front light-gray paws tucked under head
    for px in [-20.0_f32, -11.5] {
        let paw_rect = Rect::from_min_max(
            Pos2::new(base.x + px, base.y - 6.5),
            Pos2::new(base.x + px + 8.5, base.y - 1.0),
        );
        painter.rect(paw_rect, CornerRadius::same(3), fur_light, fur_outline, StrokeKind::Outside);
    }

    // Floating animated "Z z z"
    for (idx, (ox, oy, size)) in [
        (4.0_f32, -31.0_f32, 8.5_f32),
        (11.0, -37.0, 10.5),
        (19.0, -44.0, 12.5),
    ]
    .iter()
    .enumerate()
    {
        let phase = (time_secs * 1.4 + idx as f64 * 0.7) % 2.4;
        let drift = (phase as f32) * 2.2;
        let alpha = ((1.0 - (phase / 2.4)).clamp(0.15, 1.0) * 215.0) as u8;
        painter.text(
            Pos2::new(base.x + ox + drift * 0.4, base.y + oy - drift),
            egui::Align2::CENTER_CENTER,
            "Z",
            egui::FontId::proportional(*size),
            Color32::from_rgba_unmultiplied(220, 226, 238, alpha),
        );
    }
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
