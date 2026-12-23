//! System-tray mixer surface, shared by macOS, Windows and Linux.
//!
//! Not every desktop platform has an equivalent of a menu bar status item, so
//! the always-reachable mixer is a system-tray icon whose left click opens a
//! compact popup window. That popup is the regular React frontend rendered on
//! its own `tray` surface, so it is built from the same design system as the
//! main window rather than being a second, native implementation. Every value it
//! shows comes from the same Tauri commands the main window uses, so the two can
//! never disagree.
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
const POPUP_WIDTH: f64 = 560.0;
const POPUP_HEIGHT: f64 = 360.0;
/// Corner radius of the popup, in logical pixels.
#[cfg(target_os = "macos")]
const POPUP_CORNER_RADIUS: f64 = 20.0;
/// Gap between the tray icon and the popup, in physical pixels.
const POPUP_GAP: f64 = 8.0;
/// When a blur and a tray click land this close together they are one action.
const BLUR_GRACE: Duration = Duration::from_millis(250);

/// JavaScript installed into the popup before the page itself runs.
///
/// The popup shows the React mixer on its own surface, not a browsable
/// document, so the browser affordances behind it are switched off: a right
/// click must not open a context menu (which carries "Reload" and "Inspect
/// Element"), and the reload and inspector shortcuts must do nothing. The
/// inspector itself is already unavailable through `devtools(false)` below;
/// blocking the shortcuts keeps the popup from reacting to them at all.
const POPUP_GUARD_SCRIPT: &str = r#"
(() => {
  const stop = (event) => {
    event.preventDefault();
    event.stopPropagation();
  };

  window.addEventListener("contextmenu", stop, true);

  window.addEventListener(
    "keydown",
    (event) => {
      const key = event.key.toLowerCase();
      const accel = event.metaKey || event.ctrlKey;
      const reload = key === "f5" || (accel && key === "r");
      const inspector = key === "f12" || (accel && event.shiftKey && ["i", "j", "c"].includes(key));

      if (reload || inspector) stop(event);
    },
    true,
  );
})();
"#;

/// Instant the popup was last hidden because it lost focus.
///
/// Clicking the tray icon removes focus from an open popup, and the blur
/// handler reacts by hiding it. Without this marker the click handler that runs
/// right after would read "not visible" and reopen the popup instead of closing
/// it.
static LAST_BLUR_HIDE: Mutex<Option<Instant>> = Mutex::new(None);

// The tray popup as a non-activating `NSPanel`.
//
// macOS never admits a regular `NSWindow` into another application's
// full-screen Space, so the popup stayed invisible whenever a full-screen
// application was in front. Only an `NSPanel` carrying the non-activating
// style mask can be shown there without activating EUTERPE and thereby leaving
// that Space again. The panel also has to become key so the mixer stays
// interactive.
#[cfg(target_os = "macos")]
tauri_nspanel::tauri_panel! {
    panel!(TrayPopupPanel {
        config: {
            can_become_key_window: true
        }
    })
}

/// Install the tray icon and its context menu.
///
/// Called from Tauri's `setup` hook. A failure is not fatal: local mixing keeps
/// working without the tray surface.
pub fn install(app: &AppHandle) -> tauri::Result<()> {
    let open = MenuItem::with_id(app, "open", "Open EUTERPE", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Quit EUTERPE", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&open, &quit])?;

    // Every platform except macOS takes the bundled application icon here.
    #[cfg(not(target_os = "macos"))]
    let builder = TrayIconBuilder::new().icon(Image::from_bytes(include_bytes!("../icons/32x32.png"))?);
    // macOS gets its icon after the tray is built: its menu bar icon needs a
    // Retina bitmap, which the shared builder cannot express (see
    // `apply_macos_icon`).
    #[cfg(target_os = "macos")]
    let builder = TrayIconBuilder::new();

    let tray = builder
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

    #[cfg(target_os = "macos")]
    apply_macos_icon(&tray)?;

    Ok(())
}

/// Give the macOS tray its menu bar symbol.
///
/// This restores the `slider.horizontal.3` status item symbol this application
/// showed before the tray surface was unified across platforms. The menu bar is
/// a Retina surface: the tray draws a bitmap at one point per pixel unless the
/// icon carries a scale, so a symbol rendered at its own point size would be
/// upscaled and look soft. The shared tray builder always uses a scale of 1, so
/// the icon is built directly here with the symbol's own pixel scale instead.
///
/// When macOS cannot provide the symbol, the bundled application icon is used
/// at its natural scale.
#[cfg(target_os = "macos")]
fn apply_macos_icon(tray: &tauri::tray::TrayIcon<tauri::Wry>) -> tauri::Result<()> {
    use euterpe_core::platform::macos::{STATUS_ICON_PIXEL_SCALE, status_icon_png};

    let (image, scale) = match status_icon_png() {
        Some(png) => (Image::from_bytes(&png)?, STATUS_ICON_PIXEL_SCALE),
        None => (Image::from_bytes(include_bytes!("../icons/32x32.png"))?, 1.0),
    };
    let rgba = image.rgba().to_vec();
    let (width, height) = (image.width(), image.height());

    tray.with_inner_tray_icon(move |inner| {
        let icon = match tray_icon::Icon::from_rgba_with_scale(rgba, width, height, scale) {
            Ok(icon) => icon,
            Err(err) => {
                tracing::warn!("cannot build the tray icon: {err}");
                return;
            }
        };
        // Set as a template: macOS draws the icon from its alpha channel only
        // and recolours it for the menu bar, exactly as the status item did
        // before the tray was unified.
        if let Err(err) = inner.set_icon_templated(Some(icon)) {
            tracing::warn!("cannot set the tray icon: {err}");
        }
    })?;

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
    if let Err(err) = ensure_popup(app) {
        tracing::warn!("cannot create the tray popup: {err}");
        return;
    }
    if popup_visible(app) {
        hide_popup(app);
        return;
    }
    let just_hidden = LAST_BLUR_HIDE
        .lock()
        .is_some_and(|at| at.elapsed() < BLUR_GRACE);
    if just_hidden {
        return;
    }
    show_popup(app, anchor);
}

/// Create the popup on first use.
///
/// Windows and Linux keep a plain always-on-top window; macOS uses the
/// non-activating panel below so the popup is reachable over a full-screen
/// application.
///
/// On Windows the topmost flag is enough over a borderless full-screen window,
/// which is what Windows uses for most full-screen applications; no window can
/// be drawn over a true exclusive-full-screen application. On Linux the flag
/// maps to the window manager's above state and works on X11, while a Wayland
/// compositor gives a regular window neither positioning nor a way to stay
/// above a full-screen window.
#[cfg(not(target_os = "macos"))]
fn ensure_popup(app: &AppHandle) -> tauri::Result<()> {
    if app.get_webview_window(POPUP_LABEL).is_some() {
        return Ok(());
    }
    let window = build_popup_window(app)?;
    register_popup_events(app, &window);
    Ok(())
}

/// Create the popup on first use as a non-activating `NSPanel`.
#[cfg(target_os = "macos")]
fn ensure_popup(app: &AppHandle) -> tauri::Result<()> {
    use tauri_nspanel::{
        CollectionBehavior, ManagerExt, PanelLevel, StyleMask, WebviewWindowExt,
    };

    if app.get_webview_panel(POPUP_LABEL).is_ok() {
        return Ok(());
    }

    let window = build_popup_window(app)?;
    register_popup_events(app, &window);

    // Convert the freshly built window into the panel; the conversion also
    // applies the panel class configuration.
    let panel = window.to_panel::<TrayPopupPanel>()?;

    // `FullScreenAuxiliary` is what lets the panel share a Space with a
    // full-screen application, and `CanJoinAllSpaces` keeps it reachable from
    // every Space. The floating level keeps it above that application's own
    // windows.
    panel.set_collection_behavior(
        CollectionBehavior::new()
            .can_join_all_spaces()
            .full_screen_auxiliary()
            .value(),
    );
    panel.set_level(PanelLevel::Floating.value());
    panel.set_floating_panel(true);
    panel.set_hides_on_deactivate(false);

    // The non-activating style mask is what keeps showing the popup from
    // activating EUTERPE and therefore from pulling the user out of the
    // full-screen Space. AppKit can reject a style change on a live window; the
    // popup then falls back to normal activation instead of failing outright.
    if let Err(err) = panel.add_style_mask(StyleMask::empty().nonactivating_panel().value()) {
        tracing::warn!("cannot make the tray popup non-activating: {err}");
    }

    // Rounded, floating mixer: the panel drops its own background so the
    // webview shows through, and the native corner radius and shadow describe
    // the same shape the panel draws.
    panel.set_transparent(true);
    panel.set_corner_radius(POPUP_CORNER_RADIUS);
    panel.set_has_shadow(true);

    Ok(())
}

/// Build the popup window with the shared compact layout.
fn build_popup_window(app: &AppHandle) -> tauri::Result<WebviewWindow> {
    WebviewWindowBuilder::new(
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
    // The popup is a rounded, floating surface: the window must paint no
    // background of its own, or the corners the panel rounds would fill in with
    // the OS window colour.
    .transparent(true)
    // No inspector and no browser affordances on this surface; see
    // `POPUP_GUARD_SCRIPT`.
    .devtools(false)
    .initialization_script(POPUP_GUARD_SCRIPT)
    .visible(false)
    .build()
}

/// Dismiss the popup like a menu: on blur and on a close request it only hides,
/// so the surface is reused instead of being destroyed.
fn register_popup_events(app: &AppHandle, window: &WebviewWindow) {
    let handle = app.clone();
    window.on_window_event(move |event| match event {
        tauri::WindowEvent::Focused(false) => {
            if popup_visible(&handle) {
                *LAST_BLUR_HIDE.lock() = Some(Instant::now());
                hide_popup(&handle);
            }
        }
        tauri::WindowEvent::CloseRequested { api, .. } => {
            api.prevent_close();
            hide_popup(&handle);
        }
        _ => {}
    });
}

/// True while the popup is on screen.
#[cfg(not(target_os = "macos"))]
fn popup_visible(app: &AppHandle) -> bool {
    app.get_webview_window(POPUP_LABEL)
        .and_then(|window| window.is_visible().ok())
        .unwrap_or(false)
}

/// True while the popup panel is on screen.
#[cfg(target_os = "macos")]
fn popup_visible(app: &AppHandle) -> bool {
    use tauri_nspanel::ManagerExt;
    app.get_webview_panel(POPUP_LABEL)
        .map(|panel| panel.is_visible())
        .unwrap_or(false)
}

/// Show the popup next to the tray icon.
#[cfg(not(target_os = "macos"))]
fn show_popup(app: &AppHandle, anchor: PhysicalPosition<f64>) {
    if let Some(window) = app.get_webview_window(POPUP_LABEL) {
        position_popup(&window, anchor);
        let _ = window.show();
        let _ = window.set_focus();
    }
}

/// Show the popup panel next to the tray icon.
#[cfg(target_os = "macos")]
fn show_popup(app: &AppHandle, anchor: PhysicalPosition<f64>) {
    use tauri_nspanel::ManagerExt;

    if let Some(window) = app.get_webview_window(POPUP_LABEL) {
        position_popup(&window, anchor);
    }
    if let Ok(panel) = app.get_webview_panel(POPUP_LABEL) {
        // Ordering the panel front and making it key does not activate the
        // application, so the full-screen Space of the front application stays
        // in place while the mixer remains usable.
        panel.make_key_and_order_front();
    }
}

/// Hide the popup.
#[cfg(not(target_os = "macos"))]
fn hide_popup(app: &AppHandle) {
    if let Some(window) = app.get_webview_window(POPUP_LABEL) {
        let _ = window.hide();
    }
}

/// Hide the popup panel.
#[cfg(target_os = "macos")]
fn hide_popup(app: &AppHandle) {
    use tauri_nspanel::ManagerExt;
    if let Ok(panel) = app.get_webview_panel(POPUP_LABEL) {
        panel.hide();
    }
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
