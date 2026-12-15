use anyhow::Result;
use directories::ProjectDirs;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

/// Visual style of the idle pill.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PillStyle {
    /// Cute minimalist cat-ear pill silhouette.
    Cat,
    /// Ultra-sleek thin rounded pill.
    Slim,
}

impl Default for PillStyle {
    fn default() -> Self {
        PillStyle::Cat
    }
}

/// ICS calendar feed configuration.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IcsFeedConfig {
    pub id: String,
    pub name: String,
    pub url: String,
    pub enabled: bool,
}

/// Top-level persisted application configuration.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppConfig {
    pub pill_style: PillStyle,
    /// Minutes before meeting to show compact H-5m reminder pill.
    pub compact_alert_minutes: i64,
    /// Minutes before meeting to auto-popup & play chime (H-1m).
    pub auto_popup_minutes: i64,
    /// Enable chime notification sound.
    pub sound_enabled: bool,
    /// Optional path to a custom MP3/WAV notification sound file.
    #[serde(default)]
    pub custom_sound_path: Option<String>,
    /// Sync interval in seconds.
    pub sync_interval_secs: u64,
    /// Enable built-in mock meetings when no ICS feeds are configured (or for testing).
    pub demo_mode: bool,
    /// Optional custom window position `[x, y]` saved when dragged by the user.
    #[serde(default)]
    pub window_pos: Option<[f32; 2]>,
    /// ICS calendar feeds (Outlook/Teams published calendar or Google secret ICS).
    pub ics_feeds: Vec<IcsFeedConfig>,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            pill_style: PillStyle::Cat,
            compact_alert_minutes: 5,
            auto_popup_minutes: 1,
            sound_enabled: true,
            custom_sound_path: None,
            sync_interval_secs: 60,
            demo_mode: true,
            window_pos: None,
            ics_feeds: Vec::new(),
        }
    }
}

impl AppConfig {
    pub fn config_path() -> PathBuf {
        if let Some(proj) = ProjectDirs::from("dev", "neko-island", "neko-island") {
            proj.config_dir().join("config.json")
        } else {
            PathBuf::from("neko-island-config.json")
        }
    }

    pub fn load() -> Self {
        let path = Self::config_path();
        if let Ok(content) = fs::read_to_string(&path) {
            if let Ok(cfg) = serde_json::from_str::<AppConfig>(&content) {
                return cfg;
            }
        }
        Self::default()
    }

    pub fn save(&self) -> Result<()> {
        let path = Self::config_path();
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let json = serde_json::to_string_pretty(self)?;
        fs::write(path, json)?;
        Ok(())
    }

    pub fn has_any_real_source(&self) -> bool {
        self.ics_feeds
            .iter()
            .any(|f| f.enabled && !f.url.trim().is_empty())
    }
}
