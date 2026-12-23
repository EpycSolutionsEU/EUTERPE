//! Application information commands.

use euterpe_core::host::APP_VERSION;
use euterpe_core::Capabilities;
use serde::Serialize;
use tauri::State;

use crate::state::AppState;

/// Static information about the running application.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppInfo {
    /// EUTERPE version.
    pub version: String,
    /// Operating system string.
    pub platform: String,
    /// Active audio backend name.
    pub backend: String,
    /// This device's stable id.
    pub device_id: String,
    /// This device's display name.
    pub device_name: String,
}

/// Version, platform and backend of the running host.
#[tauri::command]
pub fn app_info(state: State<'_, AppState>) -> AppInfo {
    let identity = state.host.identity();
    AppInfo {
        version: APP_VERSION.to_string(),
        platform: identity.platform,
        backend: state.host.capabilities().backend,
        device_id: identity.device_id,
        device_name: identity.device_name,
    }
}

/// What the platform backend can actually do.
#[tauri::command]
pub fn get_capabilities(state: State<'_, AppState>) -> Capabilities {
    state.host.capabilities()
}
