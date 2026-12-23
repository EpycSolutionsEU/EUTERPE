//! Profile, password, session and device commands.

use euterpe_core::net::cloud::{CloudDevice, CloudError, SessionList};
use tauri::State;

use crate::state::AppState;

use super::{status, store_user, CloudStatus};

/// Update the display name and/or e-mail address.
#[tauri::command]
pub async fn cloud_update_profile(
    state: State<'_, AppState>,
    display_name: Option<String>,
    email: Option<String>,
) -> Result<CloudStatus, CloudError> {
    let client = state.cloud.lock().clone();
    let user = client
        .update_profile(display_name.as_deref(), email.as_deref())
        .await?;
    store_user(&state, &user)?;
    Ok(status(&state))
}

/// Change the account password.
#[tauri::command]
pub async fn cloud_change_password(
    state: State<'_, AppState>,
    current_password: String,
    new_password: String,
) -> Result<(), CloudError> {
    let client = state.cloud.lock().clone();
    client.change_password(&current_password, &new_password).await
}

/// Active sessions for the account.
#[tauri::command]
pub async fn cloud_sessions(state: State<'_, AppState>) -> Result<SessionList, CloudError> {
    let client = state.cloud.lock().clone();
    client.sessions().await
}

/// Revoke one session.
#[tauri::command]
pub async fn cloud_revoke_session(
    state: State<'_, AppState>,
    id: String,
) -> Result<SessionList, CloudError> {
    let client = state.cloud.lock().clone();
    client.revoke_session(&id).await?;
    client.sessions().await
}

/// Revoke every session but the current one.
#[tauri::command]
pub async fn cloud_revoke_other_sessions(
    state: State<'_, AppState>,
) -> Result<SessionList, CloudError> {
    let client = state.cloud.lock().clone();
    client.revoke_other_sessions().await?;
    client.sessions().await
}

/// Devices registered to the account.
#[tauri::command]
pub async fn cloud_devices(state: State<'_, AppState>) -> Result<Vec<CloudDevice>, CloudError> {
    let client = state.cloud.lock().clone();
    client.devices().await
}

/// Revoke a device.
#[tauri::command]
pub async fn cloud_revoke_device(
    state: State<'_, AppState>,
    id: String,
) -> Result<Vec<CloudDevice>, CloudError> {
    let client = state.cloud.lock().clone();
    client.revoke_device(&id).await?;
    client.devices().await
}
