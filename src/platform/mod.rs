#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "windows")]
mod windows;
#[cfg(not(any(target_os = "macos", target_os = "windows")))]
mod fallback;

#[allow(dead_code)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayAction {
    ToggleExpand,
    OpenSettings,
    RefreshNow,
    Quit,
}

/// Configure native OS floating Dynamic Island behavior (above menu bar on macOS,
/// WS_EX_TOOLWINDOW + top-center on Windows).
pub fn configure_island_window(frame: &eframe::Frame, width: f32, height: f32) {
    #[cfg(target_os = "macos")]
    macos::configure_island_window(frame, width, height);

    #[cfg(target_os = "windows")]
    windows::configure_island_window(frame, width, height);

    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    fallback::configure_island_window(frame, width, height);
}

/// Make the transparent area outside `interactive_rect` click-through so underlying apps
/// remain clickable, while returning whether the OS cursor is currently inside `interactive_rect`.
pub fn update_click_through(
    frame: &eframe::Frame,
    interactive_rect: egui::Rect,
    pixels_per_point: f32,
) -> Option<bool> {
    #[cfg(target_os = "macos")]
    return macos::update_click_through(frame, interactive_rect, pixels_per_point);

    #[cfg(target_os = "windows")]
    return windows::update_click_through(frame, interactive_rect, pixels_per_point);

    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    return fallback::update_click_through(frame, interactive_rect, pixels_per_point);
}

/// Initialize the OS system tray icon & context menu (macOS menu bar / Windows tray).
pub fn init_tray() {
    #[cfg(target_os = "macos")]
    macos::init_tray();

    #[cfg(target_os = "windows")]
    windows::init_tray();

    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    fallback::init_tray();
}

/// Non-blocking poll for tray menu actions triggered by the user.
pub fn poll_tray_action() -> Option<TrayAction> {
    #[cfg(target_os = "macos")]
    return macos::poll_tray_action();

    #[cfg(target_os = "windows")]
    return windows::poll_tray_action();

    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    return fallback::poll_tray_action();
}

/// Generate a crisp 16x16 RGBA cat silhouette icon in memory for the OS system tray.
#[cfg(any(target_os = "macos", target_os = "windows"))]
pub(crate) fn build_cat_tray_rgba() -> (Vec<u8>, u32, u32) {
    let size = 16u32;
    let mut rgba = vec![0u8; (size * size * 4) as usize];

    let set_px = |buf: &mut [u8], x: u32, y: u32, r: u8, g: u8, b: u8, a: u8| {
        if x < size && y < size {
            let idx = ((y * size + x) * 4) as usize;
            buf[idx] = r;
            buf[idx + 1] = g;
            buf[idx + 2] = b;
            buf[idx + 3] = a;
        }
    };

    // Draw a minimalist dark cat-head with pink eyes
    for y in 4..14 {
        for x in 2..14 {
            // Rounded pill head
            let corner = (x == 2 || x == 13) && (y == 4 || y == 13);
            if !corner {
                set_px(&mut rgba, x, y, 242, 162, 184, 255);
            }
        }
    }
    // Left & right ears
    for &(ex, ey) in &[(3, 3), (4, 3), (3, 2), (11, 3), (12, 3), (12, 2)] {
        set_px(&mut rgba, ex, ey, 242, 162, 184, 255);
    }
    // Eyes
    for &(ex, ey) in &[(5, 8), (6, 8), (9, 8), (10, 8)] {
        set_px(&mut rgba, ex, ey, 16, 18, 26, 255);
    }

    (rgba, size, size)
}
