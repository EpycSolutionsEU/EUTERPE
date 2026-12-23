//! Outbound peer session commands.

use std::net::SocketAddr;
use std::time::Duration;

use euterpe_core::config::TrustedPeer;
use euterpe_core::net::protocol::DEFAULT_CONTROL_PORT;
use euterpe_core::net::{ChannelCommand, ControlClient, PeerIdentity};
use euterpe_core::AudioSnapshot;
use tauri::State;

use crate::state::{AppState, PeerInfo, PeerSession, PeerStatus};

use super::err_str;

fn peer_status(state: &AppState) -> PeerStatus {
    let peer = state.peer.lock();
    match peer.as_ref() {
        Some(session) => PeerStatus {
            connected: true,
            peer: Some(session.info.clone()),
        },
        None => PeerStatus {
            connected: false,
            peer: None,
        },
    }
}

/// The current outbound peer session.
#[tauri::command]
pub fn get_peer(state: State<'_, AppState>) -> PeerStatus {
    peer_status(&state)
}

async fn resolve_address(address: &str) -> Result<SocketAddr, String> {
    let trimmed = address.trim();
    if trimmed.is_empty() {
        return Err("enter an address".into());
    }
    if let Ok(addr) = trimmed.parse::<SocketAddr>() {
        return Ok(addr);
    }
    let target = if trimmed.contains(':') {
        trimmed.to_string()
    } else {
        format!("{trimmed}:{DEFAULT_CONTROL_PORT}")
    };
    let mut resolved = tokio::net::lookup_host(target.clone())
        .await
        .map_err(|e| format!("cannot resolve {target}: {e}"))?;
    resolved
        .next()
        .ok_or_else(|| format!("no address found for {target}"))
}

/// Connect to another EUTERPE device and, if needed, pair with a PIN.
#[tauri::command]
pub async fn connect_peer(
    state: State<'_, AppState>,
    address: String,
    pin: Option<String>,
    token: Option<String>,
) -> Result<PeerStatus, String> {
    let host = state.host.clone();
    let identity = host.identity();
    let capabilities = host.capabilities();
    let local_identity = PeerIdentity {
        device_id: identity.device_id.clone(),
        device_name: identity.device_name.clone(),
        platform: identity.platform.clone(),
        app_version: identity.app_version.clone(),
        roles: identity.roles,
    };

    let addr = resolve_address(&address).await?;

    let mut client = ControlClient::connect(
        addr,
        local_identity,
        capabilities,
        token.clone(),
        Duration::from_secs(6),
    )
    .await
    .map_err(err_str)?;

    // Refuse a self-connection: this instance advertises itself, so its own
    // device id can show up as a discovered peer.
    let remote = client.host_identity().clone();
    if remote.device_id == identity.device_id {
        return Err("that address is this device — choose another peer to control".into());
    }

    let effective_token = match token {
        Some(existing) => existing,
        None => {
            let pin = pin.ok_or_else(|| "this device requires a pairing PIN".to_string())?;
            client.pair(&pin).await.map_err(err_str)?
        }
    };

    let info = PeerInfo {
        device_id: remote.device_id,
        device_name: remote.device_name,
        platform: remote.platform,
        app_version: remote.app_version,
    };

    host.update_config(|config| {
        config.upsert_trusted_peer(TrustedPeer {
            device_id: info.device_id.clone(),
            device_name: info.device_name.clone(),
            platform: info.platform.clone(),
            token: effective_token.clone(),
            last_address: Some(address.clone()),
        });
    })
    .map_err(err_str)?;

    let status = PeerStatus {
        connected: true,
        peer: Some(info.clone()),
    };
    *state.peer.lock() = Some(PeerSession { client, info });
    Ok(status)
}

/// End the outbound peer session.
#[tauri::command]
pub fn disconnect_peer(state: State<'_, AppState>) -> PeerStatus {
    *state.peer.lock() = None;
    PeerStatus {
        connected: false,
        peer: None,
    }
}

/// Fetch a snapshot from the connected peer.
#[tauri::command]
pub async fn remote_snapshot(state: State<'_, AppState>) -> Result<AudioSnapshot, String> {
    // Move the session out so the (non-Send) lock guard is never held across an
    // await point.
    let mut session = state
        .peer
        .lock()
        .take()
        .ok_or_else(|| "no device connected".to_string())?;
    let result = session.client.snapshot().await;
    state.peer.lock().replace(session);
    result.map_err(err_str)
}

/// Apply a mixer command on the connected peer.
#[tauri::command]
pub async fn remote_command(
    state: State<'_, AppState>,
    channel: String,
    command: ChannelCommand,
) -> Result<(), String> {
    let mut session = state
        .peer
        .lock()
        .take()
        .ok_or_else(|| "no device connected".to_string())?;
    let result = session.client.send_command(&channel, command).await;
    state.peer.lock().replace(session);
    result.map_err(err_str)
}
