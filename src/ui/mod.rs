pub mod expanded;
pub mod island;
pub mod settings;

use chrono::{DateTime, Local, Utc};
use egui::{Color32, Pos2, Rect, Vec2, ViewportCommand};
use std::collections::HashMap;
use std::time::Instant;
use tokio::sync::mpsc;

use crate::calendar::{SyncCommand, SyncEvent};
use crate::config::{AppConfig, PillStyle};
use crate::models::{IslandViewState, Meeting, ReminderState};
use crate::platform::{self, TrayAction};
use crate::sound::{self, ChimeKind};
use crate::ui::expanded::{ExpandedAction, render_expanded_content};
use crate::ui::island::{
    HoverPillAction, ear_headroom, paint_compact_alert_content, paint_idle_content,
    paint_island_shell, render_hover_pill_content,
};
use crate::ui::settings::{SettingsAction, SettingsDraft, render_settings_view};

/// Window outer canvas dimensions (transparent area around the morphing island).
pub const WINDOW_WIDTH: f32 = 540.0;
pub const WINDOW_HEIGHT: f32 = 500.0;

pub struct NekoIslandApp {
    config: AppConfig,
    meetings: Vec<Meeting>,
    reminders: HashMap<String, ReminderState>,

    cmd_tx: mpsc::UnboundedSender<SyncCommand>,
    ev_rx: mpsc::UnboundedReceiver<SyncEvent>,

    view_state: IslandViewState,
    manual_expanded: bool,
    hover_leave_at: Option<Instant>,
    forced_test_popup: bool,

    // Smooth animated island body size
    cur_width: f32,
    cur_height: f32,

    // Sync & status metadata
    last_synced: Option<DateTime<Utc>>,
    status_banner: Option<String>,
    settings_draft: SettingsDraft,

    // One-time native OS window setup flag
    platform_initialized: bool,
    drag_in_progress: bool,
}

impl NekoIslandApp {
    pub fn new(
        cc: &eframe::CreationContext<'_>,
        config: AppConfig,
        cmd_tx: mpsc::UnboundedSender<SyncCommand>,
        ev_rx: mpsc::UnboundedReceiver<SyncEvent>,
    ) -> Self {
        // Configure sleek dark visuals
        let mut visuals = egui::Visuals::dark();
        visuals.window_fill = Color32::TRANSPARENT;
        visuals.panel_fill = Color32::TRANSPARENT;
        visuals.override_text_color = Some(Color32::from_rgb(242, 244, 248));
        cc.egui_ctx.set_visuals(visuals);

        let (init_w, init_h) = match config.pill_style {
            PillStyle::Cat => (32.0, 32.0),
            PillStyle::Slim => (150.0, 24.0),
        };

        Self {
            config,
            meetings: Vec::new(),
            reminders: HashMap::new(),
            cmd_tx,
            ev_rx,
            view_state: IslandViewState::Idle,
            manual_expanded: false,
            hover_leave_at: None,
            forced_test_popup: false,
            cur_width: init_w,
            cur_height: init_h,
            last_synced: None,
            status_banner: None,
            settings_draft: SettingsDraft::default(),
            platform_initialized: false,
            drag_in_progress: false,
        }
    }

    fn drain_sync_events(&mut self) {
        while let Ok(ev) = self.ev_rx.try_recv() {
            match ev {
                SyncEvent::MeetingsUpdated {
                    meetings,
                    synced_at,
                    warnings,
                } => {
                    self.meetings = meetings;
                    self.last_synced = Some(synced_at);
                    if warnings.is_empty() {
                        self.status_banner = None;
                    } else {
                        self.status_banner = Some(warnings.join(" | "));
                    }
                }
            }
        }
    }

    fn poll_tray_events(&mut self, ctx: &egui::Context) {
        while let Some(action) = platform::poll_tray_action() {
            match action {
                TrayAction::ToggleExpand => {
                    self.manual_expanded = !self.manual_expanded;
                    self.forced_test_popup = false;
                    if self.manual_expanded {
                        self.view_state = IslandViewState::Expanded;
                    } else {
                        self.view_state = IslandViewState::Idle;
                    }
                }
                TrayAction::OpenSettings => {
                    self.view_state = IslandViewState::Settings;
                    self.manual_expanded = true;
                }
                TrayAction::RefreshNow => {
                    let _ = self.cmd_tx.send(SyncCommand::RefreshNow(self.config.clone()));
                }
                TrayAction::Quit => {
                    ctx.send_viewport_cmd(ViewportCommand::Close);
                }
            }
        }
    }

    /// Evaluate H-5m compact alert and H-1m auto-popup rules + trigger chimes.
    fn evaluate_reminders(&mut self, now: DateTime<Utc>) {
        if self.view_state == IslandViewState::Settings {
            return;
        }

        let next_meeting = self
            .meetings
            .iter()
            .find(|m| !m.is_past(now))
            .cloned();

        let Some(meeting) = next_meeting else {
            if !self.manual_expanded
                && !self.forced_test_popup
                && self.view_state != IslandViewState::HoverPill
            {
                self.view_state = IslandViewState::Idle;
            }
            return;
        };

        let secs = meeting.seconds_until_start(now);
        let h5_secs = self.config.compact_alert_minutes.max(1) * 60;
        let h1_secs = self.config.auto_popup_minutes.max(1) * 60;

        let rem = self.reminders.entry(meeting.id.clone()).or_default();

        if rem.dismissed || rem.is_snoozed(now) {
            if !self.manual_expanded
                && !self.forced_test_popup
                && self.view_state != IslandViewState::HoverPill
            {
                self.view_state = IslandViewState::Idle;
            }
            return;
        }

        // H-1m Auto-Popup trigger!
        if secs <= h1_secs && secs >= -60 {
            if !rem.played_h1_sound {
                rem.played_h1_sound = true;
                if self.config.sound_enabled {
                    sound::play_chime(
                        ChimeKind::UrgentPopup,
                        self.config.custom_sound_path.as_deref(),
                    );
                }
            }
            if !rem.auto_popped_h1 {
                rem.auto_popped_h1 = true;
                self.view_state = IslandViewState::AutoPopup;
                self.manual_expanded = false;
            } else if !self.manual_expanded && self.view_state != IslandViewState::AutoPopup {
                self.view_state = IslandViewState::CompactAlert;
            }
            return;
        }

        // H-5m Compact Alert trigger (or ongoing meeting)
        if secs <= h5_secs || meeting.is_ongoing(now) {
            if !rem.played_h5_sound && secs > h1_secs {
                rem.played_h5_sound = true;
                if self.config.sound_enabled {
                    sound::play_chime(
                        ChimeKind::SoftReminder,
                        self.config.custom_sound_path.as_deref(),
                    );
                }
            }
            if !self.manual_expanded
                && !self.forced_test_popup
                && self.view_state != IslandViewState::HoverPill
            {
                self.view_state = IslandViewState::CompactAlert;
            }
            return;
        }

        if !self.manual_expanded
            && !self.forced_test_popup
            && self.view_state != IslandViewState::HoverPill
        {
            self.view_state = IslandViewState::Idle;
        }
    }

    fn target_dimensions(&self) -> (f32, f32) {
        match self.view_state {
            IslandViewState::Idle => match self.config.pill_style {
                PillStyle::Cat => (32.0, 32.0),
                PillStyle::Slim => (150.0, 24.0),
            },
            IslandViewState::HoverPill => (320.0, 38.0),
            IslandViewState::CompactAlert => (310.0, 38.0),
            IslandViewState::AutoPopup => {
                let has_url = self
                    .meetings
                    .iter()
                    .find(|m| !m.is_past(Utc::now()))
                    .and_then(|m| m.launch_url())
                    .is_some();
                let w = if has_url { 440.0 } else { 390.0 };
                (w, 192.0)
            }
            IslandViewState::Expanded => {
                let now = Utc::now();
                let active: Vec<_> = self
                    .meetings
                    .iter()
                    .filter(|m| !m.is_past(now))
                    .collect();
                let w = match active.first() {
                    None => 340.0,
                    Some(hero) if hero.launch_url().is_some() => 410.0,
                    Some(_) => 360.0,
                };
                let extra_rows = active.len().saturating_sub(1).min(3);
                let h = if active.is_empty() {
                    188.0
                } else {
                    224.0 + (extra_rows as f32) * 46.0
                };
                (w, h.min(395.0))
            }
            IslandViewState::Settings => (430.0, 460.0),
        }
    }

    fn last_sync_label(&self) -> String {
        match self.last_synced {
            Some(dt) => dt.with_timezone(&Local).format("%H:%M:%S").to_string(),
            None => "never".to_string(),
        }
    }
}

impl eframe::App for NekoIslandApp {
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        // Fully transparent viewport background so only the Dynamic Island pill is visible
        [0.0, 0.0, 0.0, 0.0]
    }

    fn update(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        if !self.platform_initialized {
            self.platform_initialized = true;
            platform::configure_island_window(frame, WINDOW_WIDTH, WINDOW_HEIGHT);
            if let Some([x, y]) = self.config.window_pos {
                ctx.send_viewport_cmd(ViewportCommand::OuterPosition(Pos2::new(x, y)));
            }
        }

        let now = Utc::now();
        self.drain_sync_events();
        self.poll_tray_events(ctx);
        self.evaluate_reminders(now);

        // Smooth exponential interpolation toward target island dimensions
        let (target_w, target_h) = self.target_dimensions();
        let dt = ctx.input(|i| i.stable_dt).min(0.05);
        let speed = 16.0_f32;
        let alpha = 1.0 - (-speed * dt).exp();
        self.cur_width += (target_w - self.cur_width) * alpha;
        self.cur_height += (target_h - self.cur_height) * alpha;

        let animating = (self.cur_width - target_w).abs() > 0.4
            || (self.cur_height - target_h).abs() > 0.4;

        let headroom = ear_headroom(self.config.pill_style);
        let bottom_margin = 6.0;
        let screen_rect = ctx.screen_rect();
        let center_x = screen_rect.center().x;
        let bottom_y = screen_rect.bottom() - bottom_margin;

        let body_rect = Rect::from_min_size(
            Pos2::new(center_x - self.cur_width * 0.5, bottom_y - self.cur_height),
            Vec2::new(self.cur_width, self.cur_height),
        );

        // Hover / Click detection over the island + click-through outside the island
        let interactive_rect = body_rect.expand2(Vec2::new(6.0, headroom + 4.0));
        let os_hovered =
            platform::update_click_through(frame, interactive_rect, ctx.pixels_per_point());
        let pointer_pos = ctx.input(|i| i.pointer.hover_pos());
        let egui_hovered = pointer_pos.map(|p| interactive_rect.contains(p)).unwrap_or(false);
        let is_hovered = os_hovered.unwrap_or(egui_hovered);
        let clicked_inside =
            is_hovered && ctx.input(|i| i.pointer.primary_clicked());

        if matches!(
            self.view_state,
            IslandViewState::Idle | IslandViewState::CompactAlert
        ) {
            if clicked_inside {
                self.hover_leave_at = None;
                self.manual_expanded = true;
                self.view_state = IslandViewState::Expanded;
            } else if is_hovered {
                self.hover_leave_at = None;
                self.view_state = IslandViewState::HoverPill;
            }
        } else if self.view_state == IslandViewState::HoverPill {
            if is_hovered {
                self.hover_leave_at = None;
            } else {
                let leave_start = *self.hover_leave_at.get_or_insert_with(Instant::now);
                if leave_start.elapsed().as_millis() > 420 {
                    self.hover_leave_at = None;
                    self.view_state = IslandViewState::Idle;
                    self.evaluate_reminders(now);
                }
            }
        } else if self.view_state == IslandViewState::Expanded && !self.manual_expanded {
            if is_hovered {
                self.hover_leave_at = None;
            } else {
                let leave_start = *self.hover_leave_at.get_or_insert_with(Instant::now);
                if leave_start.elapsed().as_millis() > 420 {
                    self.hover_leave_at = None;
                    self.view_state = IslandViewState::Idle;
                    self.evaluate_reminders(now);
                }
            }
        }

        let time_secs = ctx.input(|i| i.time);
        let next_meeting = self.meetings.iter().find(|m| !m.is_past(now)).cloned();

        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(Color32::TRANSPARENT))
            .show(ctx, |ui| {
                // Paint the Dynamic Island matte-black pill + cat ears
                paint_island_shell(
                    ui,
                    body_rect,
                    self.config.pill_style,
                    self.view_state,
                    time_secs,
                );

                match self.view_state {
                    IslandViewState::Idle => {
                        paint_idle_content(
                            ui,
                            body_rect,
                            self.config.pill_style,
                            next_meeting.as_ref(),
                            now,
                            time_secs,
                        );
                    }
                    IslandViewState::HoverPill => {
                        match render_hover_pill_content(
                            ui,
                            body_rect,
                            next_meeting.as_ref(),
                            now,
                            self.config.sound_enabled,
                        ) {
                            HoverPillAction::None => {}
                            HoverPillAction::ExpandSchedule => {
                                self.manual_expanded = true;
                                self.view_state = IslandViewState::Expanded;
                            }
                            HoverPillAction::RefreshNow => {
                                self.status_banner = Some("Syncing calendars...".into());
                                let _ = self
                                    .cmd_tx
                                    .send(SyncCommand::RefreshNow(self.config.clone()));
                            }
                            HoverPillAction::OpenSettings => {
                                self.manual_expanded = true;
                                self.view_state = IslandViewState::Settings;
                            }
                            HoverPillAction::ToggleSound => {
                                self.config.sound_enabled = !self.config.sound_enabled;
                                let _ = self.config.save();
                            }
                        }
                    }
                    IslandViewState::CompactAlert => {
                        if let Some(ref m) = next_meeting {
                            paint_compact_alert_content(ui, body_rect, m, now);
                        } else {
                            paint_idle_content(
                                ui,
                                body_rect,
                                self.config.pill_style,
                                None,
                                now,
                                time_secs,
                            );
                        }
                    }
                    IslandViewState::AutoPopup | IslandViewState::Expanded => {
                        let target_rect = Rect::from_min_size(
                            Pos2::new(center_x - target_w * 0.5, bottom_y - target_h),
                            Vec2::new(target_w, target_h),
                        );
                        let content_rect = target_rect.shrink2(Vec2::new(16.0, 12.0));
                        let mut child_ui = ui.new_child(
                            egui::UiBuilder::new()
                                .max_rect(content_rect)
                                .layout(egui::Layout::top_down(egui::Align::LEFT)),
                        );
                        child_ui.set_clip_rect(body_rect.shrink2(Vec2::new(6.0, 6.0)));

                        let action = render_expanded_content(
                            &mut child_ui,
                            self.view_state,
                            &self.meetings,
                            now,
                            &self.config,
                            &self.last_sync_label(),
                            self.status_banner.as_deref(),
                        );

                        match action {
                            ExpandedAction::None => {}
                            ExpandedAction::JoinMeeting(url) => {
                                if let Err(e) = open::that(&url) {
                                    self.status_banner =
                                        Some(format!("Could not open link: {e}"));
                                } else {
                                    self.forced_test_popup = false;
                                    self.manual_expanded = false;
                                    if let Some(ref m) = next_meeting {
                                        self.reminders
                                            .entry(m.id.clone())
                                            .or_default()
                                            .dismissed = true;
                                    }
                                    self.view_state = IslandViewState::Idle;
                                }
                            }
                            ExpandedAction::Snooze {
                                meeting_id,
                                minutes,
                            } => {
                                self.reminders
                                    .entry(meeting_id)
                                    .or_default()
                                    .snooze_for(now, minutes);
                                self.forced_test_popup = false;
                                self.manual_expanded = false;
                                self.view_state = IslandViewState::Idle;
                            }
                            ExpandedAction::Dismiss { meeting_id } => {
                                self.reminders
                                    .entry(meeting_id)
                                    .or_default()
                                    .dismissed = true;
                                self.forced_test_popup = false;
                                self.manual_expanded = false;
                                self.view_state = IslandViewState::Idle;
                            }
                            ExpandedAction::RefreshNow => {
                                let _ = self
                                    .cmd_tx
                                    .send(SyncCommand::RefreshNow(self.config.clone()));
                            }
                            ExpandedAction::TogglePillStyle => {
                                self.config.pill_style = match self.config.pill_style {
                                    PillStyle::Cat => PillStyle::Slim,
                                    PillStyle::Slim => PillStyle::Cat,
                                };
                                let _ = self.config.save();
                            }
                            ExpandedAction::ToggleSound => {
                                self.config.sound_enabled = !self.config.sound_enabled;
                                let _ = self.config.save();
                            }
                            ExpandedAction::OpenSettings => {
                                self.view_state = IslandViewState::Settings;
                                self.manual_expanded = true;
                            }
                            ExpandedAction::Collapse => {
                                self.forced_test_popup = false;
                                self.manual_expanded = false;
                                self.view_state = IslandViewState::Idle;
                            }
                            ExpandedAction::TestAutoPopup => {
                                self.forced_test_popup = true;
                                self.manual_expanded = false;
                                self.view_state = IslandViewState::AutoPopup;
                                if self.config.sound_enabled {
                                    sound::play_chime(
                                        ChimeKind::UrgentPopup,
                                        self.config.custom_sound_path.as_deref(),
                                    );
                                }
                            }
                        }
                    }
                    IslandViewState::Settings => {
                        let target_rect = Rect::from_min_size(
                            Pos2::new(center_x - target_w * 0.5, bottom_y - target_h),
                            Vec2::new(target_w, target_h),
                        );
                        let content_rect = target_rect.shrink2(Vec2::new(16.0, 12.0));
                        let mut child_ui = ui.new_child(
                            egui::UiBuilder::new()
                                .max_rect(content_rect)
                                .layout(egui::Layout::top_down(egui::Align::LEFT)),
                        );
                        child_ui.set_clip_rect(body_rect.shrink2(Vec2::new(6.0, 6.0)));

                        let action = render_settings_view(
                            &mut child_ui,
                            &mut self.config,
                            &mut self.settings_draft,
                            self.status_banner.as_deref(),
                        );

                        match action {
                            SettingsAction::None => {}
                            SettingsAction::Close => {
                                let _ = self.config.save();
                                self.manual_expanded = false;
                                self.view_state = IslandViewState::Idle;
                            }
                            SettingsAction::SaveAndRefresh => {
                                let _ = self.config.save();
                                self.status_banner = Some("Saved! Syncing calendars...".into());
                                let _ = self
                                    .cmd_tx
                                    .send(SyncCommand::RefreshNow(self.config.clone()));
                            }
                            SettingsAction::BrowseSound => {
                                if let Some(path) = rfd::FileDialog::new()
                                    .add_filter("Audio", &["mp3", "wav"])
                                    .pick_file()
                                {
                                    self.config.custom_sound_path =
                                        Some(path.to_string_lossy().to_string());
                                    let _ = self.config.save();
                                }
                            }
                            SettingsAction::TestSound => {
                                sound::play_chime(
                                    ChimeKind::UrgentPopup,
                                    self.config.custom_sound_path.as_deref(),
                                );
                            }
                        }
                    }
                }
            });

        // Allow dragging the island window from any non-widget area (pill background, header, etc.)
        if is_hovered
            && ctx.dragged_id().is_none()
            && ctx.input(|i| i.pointer.primary_down() && i.pointer.delta().length_sq() > 2.0)
        {
            self.drag_in_progress = true;
            ctx.send_viewport_cmd(ViewportCommand::StartDrag);
        } else if self.drag_in_progress && !ctx.input(|i| i.pointer.primary_down()) {
            self.drag_in_progress = false;
            if let Some(outer) = ctx.input(|i| i.viewport().outer_rect) {
                self.config.window_pos = Some([outer.min.x, outer.min.y]);
                let _ = self.config.save();
            }
        }

        // Repaint smoothly during animation/urgent states, or poll at 60ms for responsive hover
        if animating || self.view_state == IslandViewState::AutoPopup || is_hovered {
            ctx.request_repaint();
        } else {
            ctx.request_repaint_after(std::time::Duration::from_millis(60));
        }
    }
}
