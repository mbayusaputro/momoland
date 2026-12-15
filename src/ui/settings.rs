use egui::{Align, Color32, CornerRadius, Layout, RichText, Stroke, Ui};

use crate::config::{AppConfig, IcsFeedConfig, PillStyle};
use crate::ui::island::{
    ACCENT_AMBER, ACCENT_CAT_PINK, ACCENT_CORAL, ACCENT_GREEN, BG_CARD, BORDER_SUBTLE, TEXT_MUTED,
    TEXT_PRIMARY,
};

#[derive(Debug, Clone)]
pub enum SettingsAction {
    None,
    Close,
    SaveAndRefresh,
    ConnectGoogle,
    DisconnectGoogle,
    ConnectTeams,
    DisconnectTeams,
    TestSound,
}

#[derive(Default)]
pub struct SettingsDraft {
    pub new_ics_name: String,
    pub new_ics_url: String,
}

pub fn render_settings_view(
    ui: &mut Ui,
    config: &mut AppConfig,
    draft: &mut SettingsDraft,
    status_banner: Option<&str>,
) -> SettingsAction {
    let mut action = SettingsAction::None;

    ui.horizontal(|ui| {
        ui.label(
            RichText::new("Settings & Accounts")
                .size(14.0)
                .strong()
                .color(TEXT_PRIMARY),
        );
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if ui
                .small_button(RichText::new("Done").color(ACCENT_GREEN))
                .clicked()
            {
                action = SettingsAction::Close;
            }
        });
    });

    if let Some(banner) = status_banner {
        ui.add_space(4.0);
        ui.label(RichText::new(banner).size(11.0).color(ACCENT_AMBER));
    }

    ui.add_space(6.0);

    egui::ScrollArea::vertical()
        .max_height(370.0)
        .show(ui, |ui| {
            // 1. Microsoft Teams Account
            egui::Frame::NONE
                .fill(BG_CARD)
                .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE))
                .corner_radius(CornerRadius::same(12))
                .inner_margin(10.0)
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new("Microsoft Teams (Graph API)")
                                .size(12.5)
                                .strong()
                                .color(Color32::from_rgb(124, 132, 240)),
                        );
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if config.teams.connected {
                                ui.label(
                                    RichText::new(format!("● {}", config.teams.label))
                                        .size(10.5)
                                        .color(ACCENT_GREEN),
                                );
                            } else {
                                ui.label(
                                    RichText::new("○ Not connected")
                                        .size(10.5)
                                        .color(TEXT_MUTED),
                                );
                            }
                        });
                    });
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("Client ID:").size(11.0).color(TEXT_MUTED));
                        ui.text_edit_singleline(&mut config.teams.client_id);
                    });
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("Tenant ID:").size(11.0).color(TEXT_MUTED));
                        ui.text_edit_singleline(&mut config.teams.tenant_id);
                    });
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        if config.teams.connected {
                            if ui
                                .small_button(RichText::new("Disconnect Teams").color(ACCENT_CORAL))
                                .clicked()
                            {
                                action = SettingsAction::DisconnectTeams;
                            }
                        } else if ui
                            .small_button(
                                RichText::new("Sign in Microsoft Teams").color(Color32::WHITE),
                            )
                            .clicked()
                        {
                            action = SettingsAction::ConnectTeams;
                        }
                        ui.checkbox(&mut config.teams.enabled, "Enabled");
                    });
                });

            ui.add_space(8.0);

            // 2. Google Calendar Account (separate email supported!)
            egui::Frame::NONE
                .fill(BG_CARD)
                .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE))
                .corner_radius(CornerRadius::same(12))
                .inner_margin(10.0)
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new("Google Calendar (Separate Email OK)")
                                .size(12.5)
                                .strong()
                                .color(Color32::from_rgb(52, 211, 153)),
                        );
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if config.google.connected {
                                ui.label(
                                    RichText::new(format!("● {}", config.google.label))
                                        .size(10.5)
                                        .color(ACCENT_GREEN),
                                );
                            } else {
                                ui.label(
                                    RichText::new("○ Not connected")
                                        .size(10.5)
                                        .color(TEXT_MUTED),
                                );
                            }
                        });
                    });
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("Client ID:").size(11.0).color(TEXT_MUTED));
                        ui.text_edit_singleline(&mut config.google.client_id);
                    });
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("Secret:   ").size(11.0).color(TEXT_MUTED));
                        ui.add(
                            egui::TextEdit::singleline(&mut config.google.client_secret)
                                .password(true),
                        );
                    });
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        if config.google.connected {
                            if ui
                                .small_button(
                                    RichText::new("Disconnect Google").color(ACCENT_CORAL),
                                )
                                .clicked()
                            {
                                action = SettingsAction::DisconnectGoogle;
                            }
                        } else if ui
                            .small_button(
                                RichText::new("Sign in Google Calendar").color(Color32::WHITE),
                            )
                            .clicked()
                        {
                            action = SettingsAction::ConnectGoogle;
                        }
                        ui.checkbox(&mut config.google.enabled, "Enabled");
                    });
                });

            ui.add_space(8.0);

            // 3. ICS Feed Fallback (zero OAuth / bypass IT Admin Consent)
            egui::Frame::NONE
                .fill(BG_CARD)
                .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE))
                .corner_radius(CornerRadius::same(12))
                .inner_margin(10.0)
                .show(ui, |ui| {
                    ui.label(
                        RichText::new("ICS Calendar Feeds (No OAuth Fallback)")
                            .size(12.5)
                            .strong()
                            .color(ACCENT_AMBER),
                    );
                    ui.label(
                        RichText::new("Paste Outlook/Teams published .ics or Google secret .ics URL")
                            .size(10.5)
                            .color(TEXT_MUTED),
                    );
                    ui.add_space(4.0);

                    let mut remove_idx: Option<usize> = None;
                    for (idx, feed) in config.ics_feeds.iter_mut().enumerate() {
                        ui.horizontal(|ui| {
                            ui.checkbox(&mut feed.enabled, "");
                            ui.label(RichText::new(&feed.name).size(11.5).color(TEXT_PRIMARY));
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if ui
                                    .small_button(RichText::new("✕").color(ACCENT_CORAL))
                                    .clicked()
                                {
                                    remove_idx = Some(idx);
                                }
                            });
                        });
                    }
                    if let Some(idx) = remove_idx {
                        config.ics_feeds.remove(idx);
                        action = SettingsAction::SaveAndRefresh;
                    }

                    ui.horizontal(|ui| {
                        ui.add(
                            egui::TextEdit::singleline(&mut draft.new_ics_name)
                                .desired_width(90.0)
                                .hint_text("Label"),
                        );
                        ui.add(
                            egui::TextEdit::singleline(&mut draft.new_ics_url)
                                .desired_width(190.0)
                                .hint_text("https://.../calendar.ics"),
                        );
                        if ui.small_button("+ Add").clicked()
                            && !draft.new_ics_url.trim().is_empty()
                        {
                            let name = if draft.new_ics_name.trim().is_empty() {
                                "ICS Calendar".to_string()
                            } else {
                                draft.new_ics_name.trim().to_string()
                            };
                            config.ics_feeds.push(IcsFeedConfig {
                                id: format!("ics_{}", config.ics_feeds.len() + 1),
                                name,
                                url: draft.new_ics_url.trim().to_string(),
                                enabled: true,
                            });
                            draft.new_ics_name.clear();
                            draft.new_ics_url.clear();
                            action = SettingsAction::SaveAndRefresh;
                        }
                    });
                });

            ui.add_space(8.0);

            // 4. Preferences
            egui::Frame::NONE
                .fill(BG_CARD)
                .stroke(Stroke::new(1.0_f32, BORDER_SUBTLE))
                .corner_radius(CornerRadius::same(12))
                .inner_margin(10.0)
                .show(ui, |ui| {
                    ui.label(
                        RichText::new("Island & Reminder Preferences")
                            .size(12.5)
                            .strong()
                            .color(ACCENT_CAT_PINK),
                    );
                    ui.add_space(4.0);

                    ui.horizontal(|ui| {
                        ui.label(RichText::new("Pill Style:").size(11.5).color(TEXT_MUTED));
                        ui.selectable_value(&mut config.pill_style, PillStyle::Cat, "🐱 Cat Pill");
                        ui.selectable_value(
                            &mut config.pill_style,
                            PillStyle::Slim,
                            "▬ Slim Pill",
                        );
                    });

                    ui.horizontal(|ui| {
                        ui.label(RichText::new("Compact Alert:").size(11.5).color(TEXT_MUTED));
                        ui.add(egui::DragValue::new(&mut config.compact_alert_minutes).range(1..=30).suffix(" min"));
                        ui.add_space(8.0);
                        ui.label(RichText::new("Auto-Popup:").size(11.5).color(TEXT_MUTED));
                        ui.add(egui::DragValue::new(&mut config.auto_popup_minutes).range(1..=10).suffix(" min"));
                    });

                    ui.horizontal(|ui| {
                        ui.checkbox(&mut config.sound_enabled, "Notification Sound");
                        if ui.small_button("🔊 Test Chime").clicked() {
                            action = SettingsAction::TestSound;
                        }
                    });

                    ui.checkbox(
                        &mut config.demo_mode,
                        "Demo Mode (show mock meetings when no calendar connected)",
                    );
                });
        });

    ui.add_space(6.0);
    ui.horizontal(|ui| {
        if ui
            .button(RichText::new("Save & Sync").strong().color(ACCENT_GREEN))
            .clicked()
        {
            action = SettingsAction::SaveAndRefresh;
        }
    });

    action
}
