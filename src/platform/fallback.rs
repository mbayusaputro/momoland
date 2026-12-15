use crate::platform::TrayAction;

pub fn configure_island_window(_frame: &eframe::Frame, _width: f32, _height: f32) {
    tracing::info!("Running on non-Windows/macOS platform; using standard transparent viewport");
}

pub fn init_tray() {}

pub fn poll_tray_action() -> Option<TrayAction> {
    None
}
