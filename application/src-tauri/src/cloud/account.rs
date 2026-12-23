//! Account connection, authentication and session commands.

use euterpe_core::net::cloud::{CloudError, ResetRequested};
use tauri::State;

use crate::state::AppState;

use super::{
    apply_auth, clear_session, device_context, status, store_user, CloudAuthView, CloudStatus,
};

/// The current account/cloud state.
#[tauri::command]
pub fn cloud_status(state: State<'_, AppState>) -> CloudStatus {
    status(&state)
}

/// Create an account and sign in.
#[tauri::command]
pub async fn cloud_register(
    state: State<'_, AppState>,
    email: String,
    password: String,
    display_name: Option<String>,
) -> Result<CloudAuthView, CloudError> {
    let client = state.cloud.lock().clone();
    let device = device_context(&state);
    let response = client
        .register(
            &email,
            &password,
            display_name.as_deref().unwrap_or(""),
            &device,
        )
        .await?;
    apply_auth(&state, &response)?;
    Ok(CloudAuthView {
        status: status(&state),
        ticket: response.email_ticket,
    })
}

/// Sign in with e-mail and password.
#[tauri::command]
pub async fn cloud_login(
    state: State<'_, AppState>,
    email: String,
    password: String,
) -> Result<CloudAuthView, CloudError> {
    let client = state.cloud.lock().clone();
    let device = device_context(&state);
    let response = client.login(&email, &password, &device).await?;
    apply_auth(&state, &response)?;
    Ok(CloudAuthView {
        status: status(&state),
        ticket: response.email_ticket,
    })
}

/// Sign out. The local session is always cleared, even when offline.
#[tauri::command]
pub async fn cloud_logout(state: State<'_, AppState>) -> Result<CloudStatus, CloudError> {
    let client = state.cloud.lock().clone();
    let _ = client.logout().await;
    clear_session(&state)?;
    Ok(status(&state))
}

/// Reload the account summary from the backend.
#[tauri::command]
pub async fn cloud_refresh_account(
    state: State<'_, AppState>,
) -> Result<CloudStatus, CloudError> {
    let client = state.cloud.lock().clone();
    let user = client.me().await?;
    store_user(&state, &user)?;
    Ok(status(&state))
}

/// Confirm an e-mail address with a one-time token.
#[tauri::command]
pub async fn cloud_verify_email(
    state: State<'_, AppState>,
    token: String,
) -> Result<CloudStatus, CloudError> {
    let client = state.cloud.lock().clone();
    let user = client.verify_email(&token).await?;
    store_user(&state, &user)?;
    Ok(status(&state))
}

/// Ask the backend to resend the verification message.
#[tauri::command]
pub async fn cloud_request_verification(
    state: State<'_, AppState>,
) -> Result<ResetRequested, CloudError> {
    let client = state.cloud.lock().clone();
    client.request_verification().await
}

/// Request a password-reset token.
#[tauri::command]
pub async fn cloud_request_password_reset(
    state: State<'_, AppState>,
    email: String,
) -> Result<ResetRequested, CloudError> {
    let client = state.cloud.lock().clone();
    client.request_reset(&email).await
}

/// Complete a password reset. Every session is invalidated, so this also signs
/// the local client out.
#[tauri::command]
pub async fn cloud_confirm_password_reset(
    state: State<'_, AppState>,
    token: String,
    password: String,
) -> Result<CloudStatus, CloudError> {
    let client = state.cloud.lock().clone();
    client.confirm_reset(&token, &password).await?;
    clear_session(&state)?;
    Ok(status(&state))
}
