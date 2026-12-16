use std::cell::RefCell;

use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use tray_icon::menu::{Menu, MenuEvent, MenuId, MenuItem};
use tray_icon::{Icon, TrayIcon, TrayIconBuilder};
use windows_sys::Win32::Foundation::{HWND, POINT, RECT};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GWL_EXSTYLE, GetCursorPos, GetSystemMetrics, GetWindowLongPtrW, GetWindowRect, HWND_TOPMOST,
    SM_CXSCREEN, SM_CYSCREEN, SWP_NOACTIVATE, SWP_NOSIZE, SetWindowLongPtrW, SetWindowPos,
    WS_EX_APPWINDOW, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT,
};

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
    let RawWindowHandle::Win32(win32) = handle.as_raw() else {
        return;
    };

    unsafe {
        let hwnd = win32.hwnd.get() as HWND;
        // Hide from Taskbar & Alt+Tab, keep always on top
        let ex_style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        let new_style = (ex_style | WS_EX_TOOLWINDOW as isize | WS_EX_TOPMOST as isize)
            & !(WS_EX_APPWINDOW as isize);
        SetWindowLongPtrW(hwnd, GWL_EXSTYLE, new_style);

        // Center horizontally at the bottom of the primary monitor (above taskbar)
        let screen_w = GetSystemMetrics(SM_CXSCREEN);
        let screen_h = GetSystemMetrics(SM_CYSCREEN);
        let x = ((screen_w as f32 - width) * 0.5).max(0.0) as i32;
        let y = ((screen_h as f32 - height) - 48.0).max(0.0) as i32;
        SetWindowPos(
            hwnd,
            HWND_TOPMOST,
            x,
            y,
            0,
            0,
            SWP_NOSIZE | SWP_NOACTIVATE,
        );
    }
}

pub fn update_click_through(
    frame: &eframe::Frame,
    interactive_rect: egui::Rect,
    pixels_per_point: f32,
) -> Option<bool> {
    let handle = frame.window_handle().ok()?;
    let RawWindowHandle::Win32(win32) = handle.as_raw() else {
        return None;
    };

    unsafe {
        let hwnd = win32.hwnd.get() as HWND;
        let mut pt = POINT { x: 0, y: 0 };
        let mut rect = RECT {
            left: 0,
            top: 0,
            right: 0,
            bottom: 0,
        };
        if GetCursorPos(&mut pt) == 0 || GetWindowRect(hwnd, &mut rect) == 0 {
            return None;
        }

        let local_x = (pt.x - rect.left) as f32 / pixels_per_point;
        let local_y = (pt.y - rect.top) as f32 / pixels_per_point;
        let inside = interactive_rect.contains(egui::Pos2::new(local_x, local_y));

        let ex_style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
        let has_transparent = (ex_style & WS_EX_TRANSPARENT as isize) != 0;
        if inside && has_transparent {
            SetWindowLongPtrW(hwnd, GWL_EXSTYLE, ex_style & !(WS_EX_TRANSPARENT as isize));
        } else if !inside && !has_transparent {
            SetWindowLongPtrW(hwnd, GWL_EXSTYLE, ex_style | WS_EX_TRANSPARENT as isize);
        }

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
