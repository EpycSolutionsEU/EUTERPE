//! Account, cloud-sync and billing commands.
//!
//! These commands are the only place the frontend can reach the central EUTERPE
//! backend. They never invent state: every value returned either comes from the
//! backend or from the locally persisted configuration. When the deployment has
//! no payment provider, the backend's `not_configured` reply is passed through
//! unchanged and the UI presents it as a configuration status.
//!
//! The commands are grouped by concern into one submodule each. Every public
//! item is re-exported here, so call sites (and `generate_handler!`) keep using
//! the same `cloud::<name>` paths as before.

mod account;
mod billing;
mod links;
mod profile;
mod sync;

pub use self::account::*;
pub use self::billing::*;
pub use self::links::*;
pub use self::profile::*;
pub use self::sync::*;

use euterpe_core::net::cloud::{
    self, CloudAccount, CloudAuthResponse, CloudError, CloudUser, DeviceContext, EmailTicket,
};
use serde::Serialize;

use crate::state::AppState;

/// A snapshot of the account/cloud state for the UI.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CloudStatus {
    /// Base URL of the central backend (a build-time constant).
    pub server_url: String,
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

/// Wrap a local failure as a cloud error so a single error type reaches the UI.
pub(crate) fn internal(err: impl std::fmt::Display) -> CloudError {
    CloudError::Internal(err.to_string())
}

/// Device context sent to the backend on registration and login.
pub(crate) fn device_context(state: &AppState) -> DeviceContext {
    let identity = state.host.identity();
    DeviceContext {
        device_id: identity.device_id,
        device_name: identity.device_name,
        platform: identity.platform,
    }
}

/// Build the current status from live state.
pub(crate) fn status(state: &AppState) -> CloudStatus {
    let config = state.host.config();
    let client = state.cloud.lock();
    CloudStatus {
        server_url: client.base_url().to_string(),
        signed_in: client.is_signed_in(),
        sync_enabled: config.cloud.sync_enabled,
        account: config.cloud.account.clone(),
        pending: config.cloud.pending.len(),
        conflicts: config.cloud.conflicts.len(),
        revision: config.cloud.revision,
    }
}

/// Persist a session token and account summary after a successful auth call.
pub(crate) fn apply_auth(state: &AppState, response: &CloudAuthResponse) -> Result<(), CloudError> {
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
pub(crate) fn clear_session(state: &AppState) -> Result<(), CloudError> {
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
pub(crate) fn store_user(state: &AppState, user: &CloudUser) -> Result<(), CloudError> {
    state
        .host
        .update_config(|config| cloud::store_account(config, user))
        .map_err(internal)
}
