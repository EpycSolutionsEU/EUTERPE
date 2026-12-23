//! EUTERPE desktop application (Tauri v2).
//!
//! The Rust side owns one [`euterpe_core::Host`] and exposes it to the React
//! frontend through the commands in [`commands`]. The frontend contains no
//! business logic of its own and no mock data: every value it renders comes
//! from a command that reads live host state.

mod cloud;
mod commands;
mod state;
// The always-available mixer surface: a system-tray icon plus a popup window.
// It is shared by macOS, Windows and Linux instead of a separate native
// implementation per platform.
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
mod tray;

use std::sync::Arc;

use state::AppState;
use tauri::{Emitter, Manager};
use tracing_subscriber::EnvFilter;

/// The Tauri entry point, shared by the desktop binary and (later) mobile.
#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .init();

    let app_state = match AppState::new() {
        Ok(state) => state,
        Err(err) => {
            tracing::error!("cannot initialise the audio host: {err}");
            eprintln!("EUTERPE could not initialise the audio backend: {err}");
            std::process::exit(1);
        }
    };

    let builder = tauri::Builder::default()
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_process::init())
        // General key-value store for frontend preferences.
        .plugin(tauri_plugin_store::Builder::new().build());

    // The tray popup only becomes reachable over another application's
    // full-screen Space as an `NSPanel`, which this plugin provides. It is
    // registered on macOS only; the other platforms keep the plain window.
    #[cfg(target_os = "macos")]
    let builder = builder.plugin(tauri_nspanel::init::<tauri::Wry>());

    let app = builder
        .manage(app_state)
        .setup(|app| {
            // Forward platform audio changes (default-device switch, external
            // volume or mute) to the frontend so it re-reads the live system
            // state. The callback runs on a CoreAudio thread and only emits.
            let listen_handle = app.handle().clone();
            let host = app.state::<AppState>().host.clone();
            let observed = host.backend().watch_changes(Arc::new(move || {
                let _ = listen_handle.emit("euterpe://audio-changed", ());
            }));
            if !observed {
                tracing::info!("this platform does not report audio configuration changes");
            }

            // The always-reachable mixer is a system-tray icon whose left click
            // opens a compact popup window. That popup is the regular React
            // frontend rendered on its own `tray` surface, so macOS, Windows and
            // Linux share one implementation instead of a native menu bar per
            // platform. A failure here is not fatal: the local audio controls
            // keep working without the tray icon.
            #[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
            if let Err(err) = tray::install(app.handle()) {
                tracing::warn!("could not install the tray mixer: {err}");
            }

            // Make this machine discoverable as soon as the app is running. A
            // failure here is not fatal: local mixing keeps working.
            let handle = app.handle().clone();
            tauri::async_runtime::spawn(async move {
                let state = handle.state::<AppState>();
                if let Err(err) = commands::start_hosting(state).await {
                    tracing::warn!("could not start hosting automatically: {err}");
                }
            });
            Ok(())
        })
        .on_window_event(|window, event| {
            // The mixer also lives outside the main window on every desktop
            // platform: the tray icon brings it back. Closing the main window
            // must therefore not quit the application — hiding it keeps the
            // audio host and the always-available mixer alive. macOS also brings
            // the window back from the Dock icon; Windows and Linux from the tray
            // menu. On targets with no such surface, closing the window quits.
            #[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
            if window.label() == "main" {
                if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                    api.prevent_close();
                    let _ = window.hide();
                }
            }
            #[cfg(not(any(target_os = "macos", target_os = "windows", target_os = "linux")))]
            let _ = (window, event);
        })
        .invoke_handler(tauri::generate_handler![
            commands::app_info,
            commands::get_capabilities,
            commands::get_virtual_device,
            commands::download_virtual_device,
            commands::install_virtual_device,
            commands::uninstall_virtual_device,
            commands::get_snapshot,
            commands::refresh_snapshot,
            commands::get_channels,
            commands::get_meter,
            commands::get_channel_meters,
            commands::set_master_volume,
            commands::set_master_mute,
            commands::set_device_volume,
            commands::set_device_mute,
            commands::set_process_volume,
            commands::set_process_mute,
            commands::activate_process,
            commands::set_process_route,
            commands::set_default_device,
            commands::connect_device,
            commands::apply_channel_command,
            commands::get_config,
            commands::update_settings,
            commands::get_tray_config,
            commands::set_tray_config,
            commands::get_ducking,
            commands::get_ducking_status,
            commands::set_ducking,
            commands::get_pairing,
            commands::regenerate_pin,
            commands::revoke_device,
            commands::get_trusted_peers,
            commands::remove_trusted_peer,
            commands::get_profiles,
            commands::save_profile,
            commands::apply_profile,
            commands::delete_profile,
            commands::get_hosting,
            commands::start_hosting,
            commands::stop_hosting,
            commands::discover_peers,
            commands::get_peer,
            commands::connect_peer,
            commands::disconnect_peer,
            commands::remote_snapshot,
            commands::remote_command,
            commands::get_streams,
            commands::get_diagnostics,
            cloud::cloud_status,
            cloud::cloud_register,
            cloud::cloud_login,
            cloud::cloud_logout,
            cloud::cloud_refresh_account,
            cloud::cloud_verify_email,
            cloud::cloud_request_verification,
            cloud::cloud_request_password_reset,
            cloud::cloud_confirm_password_reset,
            cloud::cloud_update_profile,
            cloud::cloud_change_password,
            cloud::cloud_sessions,
            cloud::cloud_revoke_session,
            cloud::cloud_revoke_other_sessions,
            cloud::cloud_devices,
            cloud::cloud_revoke_device,
            cloud::cloud_set_sync_enabled,
            cloud::cloud_sync_now,
            cloud::cloud_conflicts,
            cloud::cloud_resolve_conflict,
            cloud::cloud_plans,
            cloud::cloud_billing_status,
            cloud::cloud_entitlements,
            cloud::cloud_subscription,
            cloud::cloud_invoices,
            cloud::cloud_checkout,
            cloud::cloud_cancel_subscription,
            cloud::cloud_open_url,
        ])
        .build(tauri::generate_context!())
        .expect("error while building EUTERPE");

    app.run(|app_handle, event| {
        #[cfg(target_os = "macos")]
        {
            // Clicking the Dock icon after the main window was hidden brings it
            // back. macOS is the only platform with a Dock and a menu bar mixer.
            if let tauri::RunEvent::Reopen { .. } = event {
                if let Some(window) = app_handle.get_webview_window("main") {
                    let _ = window.show();
                    let _ = window.set_focus();
                }
            }
        }
        #[cfg(not(target_os = "macos"))]
        {
            let _ = (app_handle, event);
        }
    });
}
