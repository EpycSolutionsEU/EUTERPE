//! Windows system-tray mixer surface.
//!
//! Windows has no menu bar status item, so the always-reachable mixer is a
//! system-tray icon whose left click opens a compact popup window. That popup
//! is the regular React frontend rendered on its own `tray` surface, so it is
//! built from the same design system as the main window rather than being a
//! second, native implementation. Every value it shows comes from the same
//! Tauri commands the main window uses, so the two can never disagree.
//!
//! The popup is created lazily on the first click: creating a second webview
//! during startup would slow down the main window, which is exactly what must
//! not happen.

use std::time::{Duration, Instant};

use parking_lot::Mutex;
use tauri::image::Image;
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{
    AppHandle, Manager, PhysicalPosition, WebviewUrl, WebviewWindow, WebviewWindowBuilder,
};

/// Window label of the popup. The `tray` capability is scoped to this label.
const POPUP_LABEL: &str = "tray";
/// Window label of the main application window.
const MAIN_LABEL: &str = "main";
/// Popup size in logical pixels; kept in step with the panel's own layout.
const POPUP_WIDTH: f64 = 340.0;
const POPUP_HEIGHT: f64 = 520.0;
/// Gap between the tray icon and the popup, in physical pixels.
const POPUP_GAP: f64 = 8.0;
/// When a blur and a tray click land this close together they are one action.
const BLUR_GRACE: Duration = Duration::from_millis(250);

/// Instant the popup was last hidden because it lost focus.
///
/// Clicking the tray icon removes focus from an open popup, and the blur
/// handler reacts by hiding it. Without this marker the click handler that runs
/// right after would read "not visible" and reopen the popup instead of closing
/// it.
static LAST_BLUR_HIDE: Mutex<Option<Instant>> = Mutex::new(None);

/// Install the tray icon and its context menu.
///
/// Called from Tauri's `setup` hook. A failure is not fatal: local mixing keeps
/// working without the tray surface.
pub fn install(app: &AppHandle) -> tauri::Result<()> {
    let icon = Image::from_bytes(include_bytes!("../icons/32x32.png"))?;

    let open = MenuItem::with_id(app, "open", "Open EUTERPE", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Quit EUTERPE", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&open, &quit])?;

    TrayIconBuilder::new()
        .icon(icon)
        .tooltip("EUTERPE Mixer")
        .menu(&menu)
        // Left click opens the mixer; the context menu stays on the right button.
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id.as_ref() {
            "open" => show_main(app),
            "quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                position,
                ..
            } = event
            {
                toggle_popup(tray.app_handle(), position);
            }
        })
        .build(app)?;

    Ok(())
}

/// Bring the main window back to the foreground.
fn show_main(app: &AppHandle) {
    if let Some(window) = app.get_webview_window(MAIN_LABEL) {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
}

/// Open the popup, or close it when it is already visible.
fn toggle_popup(app: &AppHandle, anchor: PhysicalPosition<f64>) {
    let Ok(window) = ensure_popup(app) else {
        return;
    };
    if window.is_visible().unwrap_or(false) {
        let _ = window.hide();
        return;
    }
    let just_hidden = LAST_BLUR_HIDE
        .lock()
        .is_some_and(|at| at.elapsed() < BLUR_GRACE);
    if just_hidden {
        return;
    }
    position_popup(&window, anchor);
    let _ = window.show();
    let _ = window.set_focus();
}

/// Create the popup on first use and dismiss it like a menu afterwards.
fn ensure_popup(app: &AppHandle) -> tauri::Result<WebviewWindow> {
    if let Some(window) = app.get_webview_window(POPUP_LABEL) {
        return Ok(window);
    }

    let window = WebviewWindowBuilder::new(
        app,
        POPUP_LABEL,
        WebviewUrl::App("index.html?surface=tray".into()),
    )
    .title("EUTERPE Mixer")
    .inner_size(POPUP_WIDTH, POPUP_HEIGHT)
    .decorations(false)
    .resizable(false)
    .maximizable(false)
    .minimizable(false)
    .skip_taskbar(true)
    .always_on_top(true)
    .visible(false)
    .build()?;

    // Closing hides instead of destroying, so the surface is reused. Losing
    // focus hides as well, which is how a click anywhere else dismisses it.
    let handle = app.clone();
    window.on_window_event(move |event| match event {
        tauri::WindowEvent::Focused(false) => {
            if let Some(popup) = handle.get_webview_window(POPUP_LABEL) {
                if popup.is_visible().unwrap_or(false) {
                    *LAST_BLUR_HIDE.lock() = Some(Instant::now());
                    let _ = popup.hide();
                }
            }
        }
        tauri::WindowEvent::CloseRequested { api, .. } => {
            api.prevent_close();
            if let Some(popup) = handle.get_webview_window(POPUP_LABEL) {
                let _ = popup.hide();
            }
        }
        _ => {}
    });

    Ok(window)
}

/// Place the popup next to the tray icon, inside the monitor's work area.
fn position_popup(window: &WebviewWindow, anchor: PhysicalPosition<f64>) {
    let Ok(size) = window.outer_size() else {
        return;
    };
    let width = if size.width > 0 {
        f64::from(size.width)
    } else {
        POPUP_WIDTH
    };
    let height = if size.height > 0 {
        f64::from(size.height)
    } else {
        POPUP_HEIGHT
    };

    let monitor = window
        .monitor_from_point(anchor.x, anchor.y)
        .ok()
        .flatten()
        .or_else(|| window.primary_monitor().ok().flatten());
    let Some(monitor) = monitor else {
        return;
    };
    let area = monitor.work_area();
    let left = f64::from(area.position.x);
    let top = f64::from(area.position.y);
    let right = left + f64::from(area.size.width);
    let bottom = top + f64::from(area.size.height);

    // The taskbar normally sits at the bottom of the screen, so the popup opens
    // upwards whenever the icon is in the lower half of the work area.
    let opens_up = anchor.y > top + (bottom - top) / 2.0;
    let min_x = left;
    let max_x = (right - width).max(left);
    let min_y = top;
    let max_y = (bottom - height).max(top);
    let x = (anchor.x - width / 2.0).clamp(min_x, max_x);
    let y = if opens_up {
        (anchor.y - height - POPUP_GAP).clamp(min_y, max_y)
    } else {
        (anchor.y + POPUP_GAP).clamp(min_y, max_y)
    };

    let _ = window.set_position(PhysicalPosition::new(x.round() as i32, y.round() as i32));
}
