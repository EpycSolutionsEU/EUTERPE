//! Configuration and settings commands.

use euterpe_core::config::{DuckingConfig, TrayConfig};
use euterpe_core::ducking::DuckingStatus;
use euterpe_core::Config;
use serde::Deserialize;
use tauri::State;

use crate::state::AppState;

use super::err_str;

/// A partial settings update; absent fields are left unchanged.
#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct SettingsPatch {
    /// Dark theme.
    pub dark_theme: Option<bool>,
    /// Display name advertised to peers.
    pub device_name: Option<String>,
    /// Language code or `system`.
    pub language: Option<String>,
    /// Control-plane port.
    pub control_port: Option<u16>,
    /// Audio-plane port.
    pub audio_port: Option<u16>,
    /// Launch on login.
    pub launch_at_startup: Option<bool>,
    /// Start minimised.
    pub start_minimized: Option<bool>,
    /// Minimise instead of quitting.
    pub minimize_to_tray: Option<bool>,
    /// Anonymous error reporting.
    pub error_reporting: Option<bool>,
    /// Show background helper processes in the local mixer by default.
    pub show_helpers: Option<bool>,
    /// Animate the tray surface.
    pub tray_animations: Option<bool>,
    /// Preferred input endpoint uid; an empty string follows the system default.
    pub preferred_input_device: Option<String>,
    /// Readable name for the preferred input.
    pub preferred_input_name: Option<String>,
}

/// The full configuration.
#[tauri::command]
pub fn get_config(state: State<'_, AppState>) -> Config {
    state.host.config()
}

/// Apply a settings patch and return the resulting configuration.
#[tauri::command]
pub fn update_settings(state: State<'_, AppState>, patch: SettingsPatch) -> Result<Config, String> {
    state
        .host
        .update_config(|config| {
            if let Some(value) = patch.dark_theme {
                config.dark_theme = value;
            }
            if let Some(value) = patch.device_name {
                if !value.trim().is_empty() {
                    config.device_name = value;
                }
            }
            if let Some(value) = patch.language {
                config.language = value;
            }
            if let Some(value) = patch.control_port {
                if value != 0 {
                    config.control_port = value;
                }
            }
            if let Some(value) = patch.audio_port {
                if value != 0 {
                    config.audio_port = value;
                }
            }
            if let Some(value) = patch.launch_at_startup {
                config.launch_at_startup = value;
            }
            if let Some(value) = patch.start_minimized {
                config.start_minimized = value;
            }
            if let Some(value) = patch.minimize_to_tray {
                config.minimize_to_tray = value;
            }
            if let Some(value) = patch.error_reporting {
                config.error_reporting = value;
            }
            if let Some(value) = patch.show_helpers {
                config.show_helpers = value;
            }
            if let Some(value) = patch.tray_animations {
                config.tray_animations = value;
            }
            if let Some(device) = patch.preferred_input_device {
                if device.trim().is_empty() {
                    // Empty means "follow the system default input" again. This
                    // only clears EUTERPE's own preference; the macOS default
                    // input is never touched.
                    config.preferred_input_device = None;
                    config.preferred_input_name = None;
                } else {
                    config.preferred_input_device = Some(device);
                    config.preferred_input_name = patch.preferred_input_name;
                }
            }
        })
        .map_err(err_str)?;
    Ok(state.host.config())
}

/// The persisted tray layout (density, pinned, hidden and reordered channels).
#[tauri::command]
pub fn get_tray_config(state: State<'_, AppState>) -> TrayConfig {
    state.host.tray_config()
}

/// Replace the persisted tray layout and return the stored result.
#[tauri::command]
pub fn set_tray_config(state: State<'_, AppState>, tray: TrayConfig) -> Result<TrayConfig, String> {
    state.host.set_tray_config(tray).map_err(err_str)?;
    Ok(state.host.tray_config())
}

/// The persisted "lower other apps during calls" configuration.
#[tauri::command]
pub fn get_ducking(state: State<'_, AppState>) -> DuckingConfig {
    state.host.ducking_config()
}

/// The live ducking status: master switch, active profile and grace state.
#[tauri::command]
pub fn get_ducking_status(state: State<'_, AppState>) -> DuckingStatus {
    state.host.ducking_status()
}

/// Replace the ducking configuration and return the stored result.
///
/// A refresh is applied right away so a change is audible without waiting for
/// the next polling cycle; a backend failure there is not fatal, because the
/// same refresh runs again on the next cycle.
#[tauri::command]
pub fn set_ducking(
    state: State<'_, AppState>,
    ducking: DuckingConfig,
) -> Result<DuckingConfig, String> {
    state.host.set_ducking_config(ducking).map_err(err_str)?;
    let _ = state.host.refresh();
    Ok(state.host.ducking_config())
}
