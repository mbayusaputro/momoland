use std::cell::RefCell;

use objc2_app_kit::{
    NSColor, NSEvent, NSScreen, NSStatusWindowLevel, NSView, NSWindowCollectionBehavior,
};
use objc2_foundation::{NSPoint, NSRect, NSSize};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use tray_icon::menu::{Menu, MenuEvent, MenuId, MenuItem};
use tray_icon::{Icon, TrayIcon, TrayIconBuilder};

use crate::platform::{TrayAction, build_cat_tray_rgba};

struct TrayState {
    _tray: TrayIcon,
    id_toggle: MenuId,
    id_sync: MenuId,
    id_settings: MenuId,
    id_quit: MenuId,
}

thread_local! {
    static TRAY_STATE: RefCell<Option<TrayState>> = const { RefCell::new(None) };
}

pub fn configure_island_window(frame: &eframe::Frame, width: f32, height: f32) {
    let Ok(handle) = frame.window_handle() else {
        return;
    };
    let RawWindowHandle::AppKit(appkit) = handle.as_raw() else {
        return;
    };

    unsafe {
        let ns_view_ptr = appkit.ns_view.as_ptr() as *mut NSView;
        let Some(ns_view) = ns_view_ptr.as_ref() else {
            return;
        };
        let Some(ns_window) = ns_view.window() else {
            return;
        };

        // Float above the macOS Menu Bar & Notch area
        ns_window.setLevel(NSStatusWindowLevel + 3);
        ns_window.setOpaque(false);
        ns_window.setHasShadow(false);
        ns_window.setBackgroundColor(Some(&NSColor::clearColor()));
        ns_window.setCollectionBehavior(
            NSWindowCollectionBehavior::CanJoinAllSpaces
                | NSWindowCollectionBehavior::Stationary
                | NSWindowCollectionBehavior::FullScreenAuxiliary,
        );

        // Position centered at the bottom of the main screen (above the Dock)
        if let Some(screen) = ns_window.screen().or_else(|| NSScreen::mainScreen(objc2::MainThreadMarker::new_unchecked())) {
            let visible = screen.visibleFrame();
            let x = visible.origin.x + (visible.size.width - width as f64) * 0.5;
            let y = visible.origin.y + 4.0;
            let target = NSRect::new(
                NSPoint::new(x, y),
                NSSize::new(width as f64, height as f64),
            );
            ns_window.setFrame_display(target, true);
        }
    }
}

pub fn update_click_through(
    frame: &eframe::Frame,
    interactive_rect: egui::Rect,
    _pixels_per_point: f32,
) -> Option<bool> {
    let handle = frame.window_handle().ok()?;
    let RawWindowHandle::AppKit(appkit) = handle.as_raw() else {
        return None;
    };

    unsafe {
        let ns_view_ptr = appkit.ns_view.as_ptr() as *mut NSView;
        let ns_view = ns_view_ptr.as_ref()?;
        let ns_window = ns_view.window()?;

        let win_frame = ns_window.frame();
        let mouse = NSEvent::mouseLocation();
        let local_x = (mouse.x - win_frame.origin.x) as f32;
        let local_y = (win_frame.origin.y + win_frame.size.height - mouse.y) as f32;

        let inside = interactive_rect.contains(egui::Pos2::new(local_x, local_y));
        ns_window.setIgnoresMouseEvents(!inside);
        Some(inside)
    }
}

pub fn init_tray() {
    let menu = Menu::new();
    let item_toggle = MenuItem::new("Toggle Momoland", true, None);
    let item_sync = MenuItem::new("Sync Calendars Now", true, None);
    let item_settings = MenuItem::new("Settings & Accounts...", true, None);
    let item_quit = MenuItem::new("Quit Momoland", true, None);

    let id_toggle = item_toggle.id().clone();
    let id_sync = item_sync.id().clone();
    let id_settings = item_settings.id().clone();
    let id_quit = item_quit.id().clone();

    let _ = menu.append(&item_toggle);
    let _ = menu.append(&item_sync);
    let _ = menu.append(&item_settings);
    let _ = menu.append(&item_quit);

    let (rgba, w, h) = build_cat_tray_rgba();
    let Ok(icon) = Icon::from_rgba(rgba, w, h) else {
        return;
    };

    if let Ok(tray) = TrayIconBuilder::new()
        .with_menu(Box::new(menu))
        .with_tooltip("Momoland — Meeting Reminders")
        .with_icon(icon)
        .build()
    {
        TRAY_STATE.with(|cell| {
            *cell.borrow_mut() = Some(TrayState {
                _tray: tray,
                id_toggle,
                id_sync,
                id_settings,
                id_quit,
            });
        });
    }
}

pub fn poll_tray_action() -> Option<TrayAction> {
    let event = MenuEvent::receiver().try_recv().ok()?;
    TRAY_STATE.with(|cell| {
        let borrow = cell.borrow();
        let state = borrow.as_ref()?;

        if event.id == state.id_toggle {
            Some(TrayAction::ToggleExpand)
        } else if event.id == state.id_sync {
            Some(TrayAction::RefreshNow)
        } else if event.id == state.id_settings {
            Some(TrayAction::OpenSettings)
        } else if event.id == state.id_quit {
            Some(TrayAction::Quit)
        } else {
            None
        }
    })
}
