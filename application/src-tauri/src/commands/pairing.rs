//! Pairing and trusted-peer commands.

use euterpe_core::config::TrustedPeer;
use serde::Serialize;
use tauri::State;

use crate::state::AppState;

use super::err_str;

/// Host-side pairing state, as shown in the UI.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PairingInfo {
    /// The PIN another device must type.
    pub pin: String,
    /// Device ids that already hold a token.
    pub paired_devices: Vec<String>,
}

/// The current pairing PIN and paired devices.
#[tauri::command]
pub fn get_pairing(state: State<'_, AppState>) -> PairingInfo {
    PairingInfo {
        pin: state.host.pin(),
        paired_devices: state.host.paired_devices(),
    }
}

/// Rotate the pairing PIN.
#[tauri::command]
pub fn regenerate_pin(state: State<'_, AppState>) -> PairingInfo {
    state.host.regenerate_pin();
    PairingInfo {
        pin: state.host.pin(),
        paired_devices: state.host.paired_devices(),
    }
}

/// Revoke a device's access.
#[tauri::command]
pub fn revoke_device(state: State<'_, AppState>, device_id: String) -> PairingInfo {
    state.host.pairing().revoke(&device_id);
    state.host.persist_pairing();
    PairingInfo {
        pin: state.host.pin(),
        paired_devices: state.host.paired_devices(),
    }
}

/// Devices this machine has paired with (client side).
#[tauri::command]
pub fn get_trusted_peers(state: State<'_, AppState>) -> Vec<TrustedPeer> {
    state.host.config().trusted_peers
}

/// Forget a trusted peer.
#[tauri::command]
pub fn remove_trusted_peer(state: State<'_, AppState>, device_id: String) -> Result<Vec<TrustedPeer>, String> {
    state
        .host
        .update_config(|config| config.trusted_peers.retain(|peer| peer.device_id != device_id))
        .map_err(err_str)?;
    Ok(state.host.config().trusted_peers)
}
