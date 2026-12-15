#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod calendar;
mod config;
mod models;
mod platform;
mod secrets;
mod sound;
mod ui;

use egui::ViewportBuilder;
use tracing_subscriber::EnvFilter;

use crate::calendar::spawn_sync_worker;
use crate::config::AppConfig;
use crate::ui::{NekoIslandApp, WINDOW_HEIGHT, WINDOW_WIDTH};

fn main() -> eframe::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .init();

    let rt = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .expect("failed to start tokio runtime");

    let config = AppConfig::load();
    let (cmd_tx, ev_rx) = spawn_sync_worker(rt.handle(), config.clone());

    platform::init_tray();

    let native_options = eframe::NativeOptions {
        viewport: ViewportBuilder::default()
            .with_title("Momoland")
            .with_inner_size([WINDOW_WIDTH, WINDOW_HEIGHT])
            .with_decorations(false)
            .with_transparent(true)
            .with_always_on_top()
            .with_resizable(false)
            .with_taskbar(false),
        ..Default::default()
    };

    eframe::run_native(
        "Momoland",
        native_options,
        Box::new(move |cc| Ok(Box::new(NekoIslandApp::new(cc, config, cmd_tx, ev_rx)))),
    )
}
