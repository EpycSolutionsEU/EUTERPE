//! Account, cloud-sync and billing commands.
//!
//! These commands are the only place the frontend can reach the self-hostable
//! backend. They never invent state: every value returned either comes from the
//! backend or from the locally persisted configuration. When the deployment has
//! no payment provider, the backend's `not_configured` reply is passed through
//! unchanged and the UI presents it as a configuration status.

use euterpe_core::net::cloud::{
    self, BillingStatus, CheckoutResponse, CloudAccount, CloudAuthResponse, CloudConflict,
    CloudDevice, CloudError, CloudPlan, CloudUser, DeviceContext, EmailTicket, Entitlements,
    InvoiceView, ResetRequested, SessionList, SubscriptionView, SyncRecordInput,
};
use serde::Serialize;
use tauri::State;

use crate::state::AppState;

/// Wrap a local failure as a cloud error so a single error type reaches the UI.
fn internal(err: impl std::fmt::Display) -> CloudError {
    CloudError::Internal(err.to_string())
}

/// Device context sent to the backend on registration and login.
fn device_context(state: &AppState) -> DeviceContext {
    let identity = state.host.identity();
    DeviceContext {
        device_id: identity.device_id,
        device_name: identity.device_name,
        platform: identity.platform,
    }
}

/// A snapshot of the account/cloud state for the UI.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CloudStatus {
    /// Base URL of the configured backend (empty when unconfigured).
    pub server_url: String,
    /// Whether a backend URL is configured.
    pub configured: bool,
    /// Whether a session token is held.
    pub signed_in: bool,
    /// Whether this device takes part in cloud sync.
    pub sync_enabled: bool,
    /// Cached account summary.
    pub account: Option<CloudAccount>,
    /// Number of local changes waiting to be uploaded.
    pub pending: usize,
    /// Number of unresolved conflicts.
    pub conflicts: usize,
    /// Last reconciled server revision.
    pub revision: i64,
}

/// The result of a registration/login, including any e-mail ticket.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CloudAuthView {
    /// The new account/cloud state.
    pub status: CloudStatus,
    /// Present only when the backend could not deliver a verification mail.
    pub ticket: Option<EmailTicket>,
}

/// Summary of a completed synchronisation.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CloudSyncSummary {
    /// Records adopted from the backend.
    pub pulled: usize,
    /// Records accepted by the backend.
    pub pushed: usize,
    /// Records the backend rejected as conflicting.
    pub conflicts: usize,
    /// Store revision after the sync.
    pub revision: i64,
}

/// Build the current status from live state.
fn status(state: &AppState) -> CloudStatus {
    let config = state.host.config();
    let client = state.cloud.lock();
    CloudStatus {
        server_url: config.cloud.server_url.clone(),
        configured: client.is_configured(),
        signed_in: client.is_signed_in(),
        sync_enabled: config.cloud.sync_enabled,
        account: config.cloud.account.clone(),
        pending: config.cloud.pending.len(),
        conflicts: config.cloud.conflicts.len(),
        revision: config.cloud.revision,
    }
}

/// Persist a session token and account summary after a successful auth call.
fn apply_auth(state: &AppState, response: &CloudAuthResponse) -> Result<(), CloudError> {
    state.cloud.lock().set_token(Some(response.token.clone()));
    state
        .host
        .update_config(|config| {
            config.cloud.token = Some(response.token.clone());
            config.cloud.token_expires_at = response.expires_at;
            cloud::store_account(config, &response.user);
        })
        .map_err(internal)
}

/// Drop the session token, the cached account and any synchronisation state.
fn clear_session(state: &AppState) -> Result<(), CloudError> {
    state.cloud.lock().set_token(None);
    state
        .host
        .update_config(|config| {
            config.cloud.token = None;
            config.cloud.token_expires_at = 0;
            config.cloud.account = None;
            config.cloud.synced.clear();
            config.cloud.pending.clear();
            config.cloud.conflicts.clear();
            config.cloud.revision = 0;
        })
        .map_err(internal)
}

/// Store a refreshed account summary.
fn store_user(state: &AppState, user: &CloudUser) -> Result<(), CloudError> {
    state
        .host
        .update_config(|config| cloud::store_account(config, user))
        .map_err(internal)
}

// ---------------------------------------------------------------------------
// Connection and session
// ---------------------------------------------------------------------------

/// The current account/cloud state.
#[tauri::command]
pub fn cloud_status(state: State<'_, AppState>) -> CloudStatus {
    status(&state)
}

/// Point the client at a backend URL. Switching backends signs out.
#[tauri::command]
pub fn cloud_set_server(state: State<'_, AppState>, url: String) -> Result<CloudStatus, CloudError> {
    let trimmed = url.trim().to_string();
    state
        .host
        .update_config(|config| {
            config.cloud.server_url = trimmed.clone();
            config.cloud.token = None;
            config.cloud.token_expires_at = 0;
            config.cloud.account = None;
            config.cloud.synced.clear();
            config.cloud.pending.clear();
            config.cloud.conflicts.clear();
            config.cloud.revision = 0;
        })
        .map_err(internal)?;
    state.cloud.lock().set_base_url(trimmed);
    Ok(status(&state))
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

// ---------------------------------------------------------------------------
// Profile, password, sessions and devices
// ---------------------------------------------------------------------------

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

// ---------------------------------------------------------------------------
// Cloud sync
// ---------------------------------------------------------------------------

/// Enable or disable cloud sync for this device.
#[tauri::command]
pub fn cloud_set_sync_enabled(
    state: State<'_, AppState>,
    enabled: bool,
) -> Result<CloudStatus, CloudError> {
    state
        .host
        .update_config(|config| config.cloud.sync_enabled = enabled)
        .map_err(internal)?;
    Ok(status(&state))
}

/// Reconcile with the backend: pull remote changes, then push local ones.
#[tauri::command]
pub async fn cloud_sync_now(state: State<'_, AppState>) -> Result<CloudSyncSummary, CloudError> {
    let client = state.cloud.lock().clone();
    if !client.is_configured() {
        return Err(CloudError::NotConfigured);
    }
    if !client.is_signed_in() {
        return Err(CloudError::NotSignedIn);
    }

    // 1. Pull everything changed since the revision we last reconciled.
    let revision = state.host.config().cloud.revision;
    let pull = client.sync_pull(revision).await?;
    let pulled = pull.records.len();
    state
        .host
        .update_config(|config| cloud::apply_pull(config, &pull))
        .map_err(internal)?;

    // 2. Recompute the local changes still to upload. Storing them makes the
    //    queue visible in the UI even when the push below cannot complete.
    let changes = cloud::local_changes(&state.host.config());
    state
        .host
        .update_config(|config| config.cloud.pending = changes.clone())
        .map_err(internal)?;

    // 3. Push, then fold the outcome back in. Rejected keys become explicit
    //    conflicts rather than being silently overwritten.
    let mut conflicts = 0usize;
    if !changes.is_empty() {
        let inputs: Vec<SyncRecordInput> = changes.iter().map(|change| change.to_input()).collect();
        let response = client.sync_push(&inputs).await?;
        conflicts = response.conflicts.len();
        state
            .host
            .update_config(|config| cloud::apply_push(config, &changes, &response))
            .map_err(internal)?;
    }

    Ok(CloudSyncSummary {
        pulled,
        pushed: changes.len(),
        conflicts,
        revision: state.host.config().cloud.revision,
    })
}

/// Keys with an unresolved conflict.
#[tauri::command]
pub fn cloud_conflicts(state: State<'_, AppState>) -> Vec<CloudConflict> {
    state.host.config().cloud.conflicts
}

/// Resolve a conflict, either by adopting the server copy or by keeping the
/// local one (which is then pushed on the next sync).
#[tauri::command]
pub fn cloud_resolve_conflict(
    state: State<'_, AppState>,
    key: String,
    use_server: bool,
) -> Result<CloudStatus, CloudError> {
    let mut resolved = false;
    state
        .host
        .update_config(|config| {
            resolved = if use_server {
                cloud::resolve_conflict_use_server(config, &key)
            } else {
                cloud::resolve_conflict_keep_local(config, &key)
            };
        })
        .map_err(internal)?;
    if !resolved {
        return Err(CloudError::Internal(format!("no conflict for key '{key}'")));
    }
    Ok(status(&state))
}

// ---------------------------------------------------------------------------
// Plans, entitlements, billing
// ---------------------------------------------------------------------------

/// Every plan on offer (no authentication required).
#[tauri::command]
pub async fn cloud_plans(state: State<'_, AppState>) -> Result<Vec<CloudPlan>, CloudError> {
    let client = state.cloud.lock().clone();
    client.plans().await
}

/// Whether this deployment can take payments at all (no authentication required).
#[tauri::command]
pub async fn cloud_billing_status(
    state: State<'_, AppState>,
) -> Result<BillingStatus, CloudError> {
    let client = state.cloud.lock().clone();
    client.billing_status().await
}

/// This account's effective entitlements.
#[tauri::command]
pub async fn cloud_entitlements(state: State<'_, AppState>) -> Result<Entitlements, CloudError> {
    let client = state.cloud.lock().clone();
    client.entitlements().await
}

/// This account's subscription, or `null`.
#[tauri::command]
pub async fn cloud_subscription(
    state: State<'_, AppState>,
) -> Result<Option<SubscriptionView>, CloudError> {
    let client = state.cloud.lock().clone();
    client.subscription().await
}

/// This account's invoices, newest first.
#[tauri::command]
pub async fn cloud_invoices(state: State<'_, AppState>) -> Result<Vec<InvoiceView>, CloudError> {
    let client = state.cloud.lock().clone();
    client.invoices().await
}

/// Start a checkout for a paid plan.
#[tauri::command]
pub async fn cloud_checkout(
    state: State<'_, AppState>,
    plan_id: String,
    success_url: String,
    cancel_url: String,
) -> Result<CheckoutResponse, CloudError> {
    let client = state.cloud.lock().clone();
    client
        .checkout(&plan_id, &success_url, &cancel_url)
        .await
}

/// Cancel the account's subscription at the provider.
#[tauri::command]
pub async fn cloud_cancel_subscription(state: State<'_, AppState>) -> Result<(), CloudError> {
    let client = state.cloud.lock().clone();
    client.cancel_subscription().await
}

// ---------------------------------------------------------------------------
// External links
// ---------------------------------------------------------------------------

/// Open an `http(s)` URL in the user's default browser.
///
/// The only URL EUTERPE hands to the OS is the payment-provider checkout page
/// returned by [`cloud_checkout`]. This is a system boundary, so anything that
/// is not `http(s)` is rejected rather than passed on.
#[tauri::command]
pub fn cloud_open_url(url: String) -> Result<(), CloudError> {
    let trimmed = url.trim();
    if !(trimmed.starts_with("https://") || trimmed.starts_with("http://")) {
        return Err(CloudError::Internal(
            "refusing to open a URL that is not http(s)".to_string(),
        ));
    }

    #[cfg(target_os = "macos")]
    let spawned = std::process::Command::new("open").arg(trimmed).spawn();
    #[cfg(target_os = "windows")]
    let spawned = std::process::Command::new("cmd")
        .args(["/C", "start", "", trimmed])
        .spawn();
    #[cfg(all(unix, not(target_os = "macos")))]
    let spawned = std::process::Command::new("xdg-open").arg(trimmed).spawn();

    spawned
        .map(|_| ())
        .map_err(|err| CloudError::Internal(format!("cannot open the browser: {err}")))
}
