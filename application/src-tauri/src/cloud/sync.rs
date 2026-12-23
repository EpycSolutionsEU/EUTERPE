//! Cloud synchronisation commands.

use euterpe_core::net::cloud::{self, CloudConflict, CloudError, SyncRecordInput};
use tauri::State;

use crate::state::AppState;

use super::{internal, status, CloudStatus, CloudSyncSummary};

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
