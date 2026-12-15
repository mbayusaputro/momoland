pub mod google;
pub mod ics;
pub mod mock;
pub mod oauth;
pub mod teams;

use chrono::{DateTime, Utc};
use tokio::sync::mpsc;

use crate::config::AppConfig;
use crate::models::{Meeting, merge_and_deduplicate};

/// Commands sent from the UI thread to the background calendar sync worker.
#[derive(Debug, Clone)]
pub enum SyncCommand {
    RefreshNow(AppConfig),
    ConnectGoogle(AppConfig),
    ConnectTeams(AppConfig),
}

/// Events sent back from the background worker to the egui UI.
#[derive(Debug, Clone)]
pub enum SyncEvent {
    MeetingsUpdated {
        meetings: Vec<Meeting>,
        synced_at: DateTime<Utc>,
        warnings: Vec<String>,
    },
    GoogleConnected {
        email: Option<String>,
    },
    TeamsConnected {
        email: Option<String>,
    },
    Error(String),
}

/// Spawn the background Tokio task that handles periodic sync + on-demand OAuth login.
pub fn spawn_sync_worker(
    rt: &tokio::runtime::Handle,
    initial_config: AppConfig,
) -> (mpsc::UnboundedSender<SyncCommand>, mpsc::UnboundedReceiver<SyncEvent>) {
    let (cmd_tx, mut cmd_rx) = mpsc::unbounded_channel::<SyncCommand>();
    let (ev_tx, ev_rx) = mpsc::unbounded_channel::<SyncEvent>();

    rt.spawn(async move {
        let http = reqwest::Client::builder()
            .timeout(std::time::Duration::from_secs(20))
            .build()
            .expect("reqwest client");

        let mut cfg = initial_config;
        // Initial sync right away
        run_sync(&http, &cfg, &ev_tx).await;

        let mut interval =
            tokio::time::interval(std::time::Duration::from_secs(cfg.sync_interval_secs.max(15)));
        interval.tick().await; // consume immediate tick

        loop {
            tokio::select! {
                _ = interval.tick() => {
                    run_sync(&http, &cfg, &ev_tx).await;
                }
                Some(cmd) = cmd_rx.recv() => {
                    match cmd {
                        SyncCommand::RefreshNow(new_cfg) => {
                            let interval_changed = new_cfg.sync_interval_secs != cfg.sync_interval_secs;
                            cfg = new_cfg;
                            if interval_changed {
                                interval = tokio::time::interval(std::time::Duration::from_secs(cfg.sync_interval_secs.max(15)));
                                interval.tick().await;
                            }
                            run_sync(&http, &cfg, &ev_tx).await;
                        }
                        SyncCommand::ConnectGoogle(new_cfg) => {
                            cfg = new_cfg;
                            match google::connect_google(&http, &cfg.google).await {
                                Ok(tok) => {
                                    cfg.google.connected = true;
                                    if let Some(ref email) = tok.account_email {
                                        cfg.google.label = email.clone();
                                    }
                                    let _ = ev_tx.send(SyncEvent::GoogleConnected { email: tok.account_email });
                                    run_sync(&http, &cfg, &ev_tx).await;
                                }
                                Err(e) => {
                                    let _ = ev_tx.send(SyncEvent::Error(format!("Google login failed: {e}")));
                                }
                            }
                        }
                        SyncCommand::ConnectTeams(new_cfg) => {
                            cfg = new_cfg;
                            match teams::connect_teams(&http, &cfg.teams).await {
                                Ok(tok) => {
                                    cfg.teams.connected = true;
                                    if let Some(ref email) = tok.account_email {
                                        cfg.teams.label = email.clone();
                                    }
                                    let _ = ev_tx.send(SyncEvent::TeamsConnected { email: tok.account_email });
                                    run_sync(&http, &cfg, &ev_tx).await;
                                }
                                Err(e) => {
                                    let _ = ev_tx.send(SyncEvent::Error(format!("Teams login failed: {e}")));
                                }
                            }
                        }
                    }
                }
            }
        }
    });

    (cmd_tx, ev_rx)
}

async fn run_sync(
    http: &reqwest::Client,
    cfg: &AppConfig,
    ev_tx: &mpsc::UnboundedSender<SyncEvent>,
) {
    let mut all_meetings = Vec::new();
    let mut warnings = Vec::new();

    // Fetch Google Calendar & Microsoft Teams concurrently
    let (google_res, teams_res) = tokio::join!(
        google::fetch_google_meetings(http, &cfg.google),
        teams::fetch_teams_meetings(http, &cfg.teams),
    );

    match google_res {
        Ok(list) => all_meetings.extend(list),
        Err(e) => warnings.push(format!("Google: {e}")),
    }
    match teams_res {
        Ok(list) => all_meetings.extend(list),
        Err(e) => warnings.push(format!("Teams: {e}")),
    }

    // Fetch enabled ICS feeds
    for feed in &cfg.ics_feeds {
        if !feed.enabled || feed.url.trim().is_empty() {
            continue;
        }
        match ics::fetch_ics_meetings(http, feed).await {
            Ok(list) => all_meetings.extend(list),
            Err(e) => warnings.push(format!("ICS ({}): {e}", feed.name)),
        }
    }

    // If demo mode is enabled and no real sources returned meetings (or demo explicitly on without real sources)
    if cfg.demo_mode && !cfg.has_any_real_source() {
        all_meetings.extend(mock::generate_demo_meetings());
    }

    let merged = merge_and_deduplicate(all_meetings);
    let _ = ev_tx.send(SyncEvent::MeetingsUpdated {
        meetings: merged,
        synced_at: Utc::now(),
        warnings,
    });
}
