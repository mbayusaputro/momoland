use chrono::{DateTime, Utc};
use egui::{Align, Color32, CornerRadius, Layout, RichText, Stroke, Ui, Vec2};

use crate::config::{AppConfig, PillStyle};
use crate::models::{IslandViewState, Meeting};
use crate::ui::island::{
    ACCENT_AMBER, ACCENT_CAT_PINK, ACCENT_CORAL, ACCENT_GREEN, BG_CARD, BG_CARD_URGENT,
    BORDER_SUBTLE, TEXT_MUTED, TEXT_PRIMARY, platform_color, truncate_str,
};

/// Actions returned from the expanded/auto-popup panel back to the main app controller.
#[derive(Debug, Clone)]
pub enum ExpandedAction {
    None,
    JoinMeeting(String),
    Snooze { meeting_id: String, minutes: i64 },
    Dismiss { meeting_id: String },
    RefreshNow,
    TogglePillStyle,
    ToggleSound,
    OpenSettings,
    Collapse,
    TestAutoPopup,
}

/// Render either the H-1m Auto-Popup urgent card or the full Hover/Click Expanded view.
pub fn render_expanded_content(
    ui: &mut Ui,
    view_state: IslandViewState,
    meetings: &[Meeting],
    now: DateTime<Utc>,
    config: &AppConfig,
    last_sync_label: &str,
    status_banner: Option<&str>,
) -> ExpandedAction {
    let mut action = ExpandedAction::None;
    let is_auto_popup = view_state == IslandViewState::AutoPopup;

    // Filter upcoming & ongoing meetings for today
    let active_meetings: Vec<&Meeting> = meetings.iter().filter(|m| !m.is_past(now)).collect();
    let hero = active_meetings.first().copied();

    // Top header bar
    ui.horizontal(|ui| {
        let title_text = if is_auto_popup {
            "Meeting Starting Soon!"
        } else if config.pill_style == PillStyle::Cat {
            "Momoland"
        } else {
            "Meeting Island"
        };
        let title_color = if is_auto_popup {
            ACCENT_CORAL
        } else {
            TEXT_PRIMARY
        };
        ui.label(RichText::new(title_text).size(13.5).strong().color(title_color));

        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if ui
                .small_button(RichText::new("✕").color(TEXT_MUTED))
                .on_hover_text("Collapse")
                .clicked()
            {
                action = ExpandedAction::Collapse;
            }
            if !is_auto_popup {
                if ui
                    .small_button(RichText::new("⚙").color(TEXT_MUTED))
                    .on_hover_text("Settings & Accounts")
                    .clicked()
                {
                    action = ExpandedAction::OpenSettings;
                }
                if ui
                    .small_button(RichText::new("↻").color(TEXT_MUTED))
                    .on_hover_text(format!("Sync now (last: {last_sync_label})"))
                    .clicked()
                {
                    action = ExpandedAction::RefreshNow;
                }
            }
        });
    });

    if let Some(banner) = status_banner {
        ui.add_space(4.0);
        ui.label(RichText::new(banner).size(11.0).color(ACCENT_AMBER));
    }

    ui.add_space(8.0);

    // Hero Meeting Card (Next or Ongoing)
    if let Some(m) = hero {
        let card_bg = if is_auto_popup {
            BG_CARD_URGENT
        } else {
            BG_CARD
        };
        let card_border = if is_auto_popup {
            Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(248, 113, 113, 150))
        } else {
            Stroke::new(1.0_f32, BORDER_SUBTLE)
        };

        egui::Frame::NONE
            .fill(card_bg)
            .stroke(card_border)
            .corner_radius(CornerRadius::same(14))
            .inner_margin(12.0)
            .show(ui, |ui| {
                // Platform & Account badge row
                ui.horizontal(|ui| {
                    let p_col = platform_color(m.platform);
                    egui::Frame::NONE
                        .fill(Color32::from_rgba_unmultiplied(p_col.r(), p_col.g(), p_col.b(), 45))
                        .corner_radius(CornerRadius::same(6))
                        .inner_margin(egui::Margin::symmetric(6, 2))
                        .show(ui, |ui| {
                            ui.label(RichText::new(m.platform.label()).size(10.5).strong().color(p_col));
                        });

                    ui.label(
                        RichText::new(truncate_str(m.source.short_label(), 22))
                            .size(10.5)
                            .color(TEXT_MUTED),
                    );

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let cd_color = if m.is_ongoing(now) {
                            ACCENT_GREEN
                        } else if m.seconds_until_start(now) <= 60 {
                            ACCENT_CORAL
                        } else {
                            ACCENT_AMBER
                        };
                        ui.label(
                            RichText::new(m.countdown_label(now))
                                .size(11.5)
                                .strong()
                                .color(cd_color),
                        );
                    });
                });

                ui.add_space(6.0);
                ui.label(
                    RichText::new(&m.title)
                        .size(15.0)
                        .strong()
                        .color(TEXT_PRIMARY),
                );
                ui.label(
                    RichText::new(m.local_time_range())
                        .size(11.5)
                        .color(TEXT_MUTED),
                );

                // Progress bar if ongoing
                if m.is_ongoing(now) {
                    ui.add_space(6.0);
                    let progress = m.progress(now);
                    let (rect, _) =
                        ui.allocate_exact_size(Vec2::new(ui.available_width(), 4.0), egui::Sense::hover());
                    ui.painter()
                        .rect_filled(rect, CornerRadius::same(2), Color32::from_rgb(40, 45, 58));
                    let mut filled = rect;
                    filled.set_width(rect.width() * progress);
                    ui.painter()
                        .rect_filled(filled, CornerRadius::same(2), ACCENT_GREEN);
                }

                ui.add_space(10.0);

                // Action buttons: 1-Click Join + Snooze + Dismiss
                ui.horizontal(|ui| {
                    let join_btn_color = if is_auto_popup {
                        ACCENT_CORAL
                    } else {
                        platform_color(m.platform)
                    };

                    if let Some(url) = m.launch_url() {
                        let btn = egui::Button::new(
                            RichText::new("▶ Join Meeting").size(12.5).strong().color(Color32::WHITE),
                        )
                        .fill(join_btn_color)
                        .corner_radius(CornerRadius::same(8))
                        .min_size(Vec2::new(118.0, 28.0));

                        if ui.add(btn).clicked() {
                            action = ExpandedAction::JoinMeeting(url);
                        }
                    } else {
                        ui.label(RichText::new("No join link").size(11.5).color(TEXT_MUTED));
                    }

                    ui.add_space(4.0);

                    // Snooze buttons
                    for mins in [1_i64, 3, 5] {
                        let snooze_btn = egui::Button::new(
                            RichText::new(format!("+{mins}m")).size(11.0).color(TEXT_PRIMARY),
                        )
                        .fill(Color32::from_rgb(38, 42, 54))
                        .corner_radius(CornerRadius::same(7))
                        .min_size(Vec2::new(34.0, 26.0));
                        if ui
                            .add(snooze_btn)
                            .on_hover_text(format!("Snooze reminder {mins} min"))
                            .clicked()
                        {
                            action = ExpandedAction::Snooze {
                                meeting_id: m.id.clone(),
                                minutes: mins,
                            };
                        }
                    }

                    if is_auto_popup {
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            let dismiss_btn = egui::Button::new(
                                RichText::new("Dismiss").size(11.0).color(TEXT_MUTED),
                            )
                            .fill(Color32::TRANSPARENT)
                            .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE))
                            .corner_radius(CornerRadius::same(7));
                            if ui.add(dismiss_btn).clicked() {
                                action = ExpandedAction::Dismiss {
                                    meeting_id: m.id.clone(),
                                };
                            }
                        });
                    }
                });
            });
    } else {
        egui::Frame::NONE
            .fill(BG_CARD)
            .corner_radius(CornerRadius::same(14))
            .inner_margin(14.0)
            .show(ui, |ui| {
                ui.vertical_centered(|ui| {
                    ui.label(
                        RichText::new("All clear for today!")
                            .size(13.5)
                            .strong()
                            .color(TEXT_PRIMARY),
                    );
                    ui.label(
                        RichText::new("Add an ICS calendar feed in Settings.")
                            .size(11.5)
                            .color(TEXT_MUTED),
                    );
                });
            });
    }

    // In full Expanded mode (not AutoPopup), show the rest of today's meetings + bottom toolbar
    if !is_auto_popup {
        if active_meetings.len() > 1 {
            ui.add_space(10.0);
            ui.label(
                RichText::new("UPCOMING TODAY")
                    .size(10.0)
                    .strong()
                    .color(TEXT_MUTED),
            );
            ui.add_space(4.0);

            egui::ScrollArea::vertical()
                .max_height(130.0)
                .show(ui, |ui| {
                    for m in active_meetings.iter().skip(1) {
                        egui::Frame::NONE
                            .fill(Color32::from_rgb(20, 22, 30))
                            .corner_radius(CornerRadius::same(10))
                            .inner_margin(egui::Margin::symmetric(10, 6))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    let p_col = platform_color(m.platform);
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        if let Some(url) = m.launch_url() {
                                            if ui
                                                .small_button(RichText::new("Join").size(10.5).color(p_col))
                                                .clicked()
                                            {
                                                action = ExpandedAction::JoinMeeting(url);
                                            }
                                        }
                                        ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                                            let (dot_rect, _) = ui.allocate_exact_size(
                                                Vec2::new(8.0, 8.0),
                                                egui::Sense::hover(),
                                            );
                                            ui.painter().circle_filled(dot_rect.center(), 4.0, p_col);

                                            ui.vertical(|ui| {
                                                ui.label(
                                                    RichText::new(truncate_str(&m.title, 26))
                                                        .size(12.0)
                                                        .color(TEXT_PRIMARY),
                                                );
                                                ui.label(
                                                    RichText::new(format!(
                                                        "{}  •  {}",
                                                        m.local_time_range(),
                                                        truncate_str(m.source.short_label(), 16)
                                                    ))
                                                    .size(10.5)
                                                    .color(TEXT_MUTED),
                                                );
                                            });
                                        });
                                    });
                                });
                            });
                        ui.add_space(4.0);
                    }
                });
        }

        ui.add_space(8.0);
        ui.separator();
        ui.add_space(4.0);

        // Quick footer controls
        ui.horizontal(|ui| {
            let cat_label = match config.pill_style {
                PillStyle::Cat => "🐱 Cat Pill",
                PillStyle::Slim => "▬ Slim Pill",
            };
            if ui
                .small_button(RichText::new(cat_label).size(11.0).color(ACCENT_CAT_PINK))
                .clicked()
            {
                action = ExpandedAction::TogglePillStyle;
            }

            let sound_label = if config.sound_enabled {
                "🔔 Sound On"
            } else {
                "🔕 Muted"
            };
            if ui
                .small_button(RichText::new(sound_label).size(11.0).color(TEXT_MUTED))
                .clicked()
            {
                action = ExpandedAction::ToggleSound;
            }

            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui
                    .small_button(RichText::new("Test H-1m").size(10.5).color(ACCENT_AMBER))
                    .on_hover_text("Preview H-1m auto-popup & chime sound")
                    .clicked()
                {
                    action = ExpandedAction::TestAutoPopup;
                }
            });
        });
    }

    action
}
