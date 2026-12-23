//! Hosting (exposing this machine) and discovery commands.

use euterpe_core::net::DiscoveredPeer;
use tauri::State;

use crate::state::{AppState, HostingStatus};

/// The LAN address that other devices should use to reach this host.
///
/// The control server deliberately binds `0.0.0.0` so it accepts connections on
/// every interface, but `0.0.0.0` is a wildcard, not a reachable endpoint: it
/// must never be shown to the user or handed to a peer as a connection target.
/// This resolves the machine's outbound IPv4 address through the routing table
/// (a connected UDP socket never sends a packet) and falls back to loopback when
/// no network interface is available.
fn reachable_address(port: u16) -> String {
    match std::net::UdpSocket::bind("0.0.0.0:0")
        .and_then(|socket| {
            socket.connect("1.1.1.1:80")?;
            socket.local_addr()
        })
        .map(|addr| addr.ip())
    {
        Ok(ip) if !ip.is_loopback() && !ip.is_unspecified() => format!("{ip}:{port}"),
        _ => format!("127.0.0.1:{port}"),
    }
}

fn hosting_status(state: &AppState) -> HostingStatus {
    let hosting = state.hosting.lock();
    let peers = hosting
        .discovery
        .as_ref()
        .map(|discovery| visible_peers(discovery, &state.host.identity().device_id))
        .unwrap_or_default();
    HostingStatus {
        enabled: hosting.is_active(),
        address: hosting.address.clone(),
        peers,
    }
}

/// Peers discovered on the LAN, excluding this machine's own advertisement.
///
/// The local instance both advertises and browses, so without this filter the
/// device would list (and could try to control) itself.
fn visible_peers(
    discovery: &euterpe_core::net::Discovery,
    own_device_id: &str,
) -> Vec<DiscoveredPeer> {
    discovery
        .peers()
        .into_iter()
        .filter(|peer| peer.device_id.as_deref() != Some(own_device_id))
        .collect()
}

/// Whether this machine is currently accepting remote control.
#[tauri::command]
pub fn get_hosting(state: State<'_, AppState>) -> HostingStatus {
    hosting_status(&state)
}

/// Start the control-plane server and mDNS advertisement.
#[tauri::command]
pub async fn start_hosting(state: State<'_, AppState>) -> Result<HostingStatus, String> {
    if state.hosting.lock().is_active() {
        return Ok(hosting_status(&state));
    }

    let host = state.host.clone();
    let config = host.config();
    let identity = host.identity();

    let listener = tokio::net::TcpListener::bind(("0.0.0.0", config.control_port))
        .await
        .map_err(|e| format!("cannot bind control port {}: {e}", config.control_port))?;
    // Bind on every interface, but report the LAN address a peer can actually
    // reach, never the `0.0.0.0` wildcard.
    let address = reachable_address(config.control_port);

    let serve_host = host.clone();
    let task = tokio::spawn(async move {
        if let Err(err) = euterpe_core::net::session::serve(serve_host, listener).await {
            tracing::error!("control server stopped: {err}");
        }
    });

    let discovery = match euterpe_core::net::Discovery::new() {
        Ok(discovery) => {
            if let Err(err) = discovery.advertise(
                &identity.device_id,
                &identity.device_name,
                &identity.platform,
                &identity.app_version,
                config.control_port,
            ) {
                tracing::warn!("mDNS advertise failed: {err}");
            }
            Some(discovery)
        }
        Err(err) => {
            tracing::warn!("mDNS discovery unavailable: {err}");
            None
        }
    };

    {
        let mut hosting = state.hosting.lock();
        if hosting.is_active() {
            task.abort();
        } else {
            hosting.task = Some(task);
            hosting.address = Some(address);
            hosting.discovery = discovery;
        }
    }

    Ok(hosting_status(&state))
}

/// Stop accepting remote control.
#[tauri::command]
pub fn stop_hosting(state: State<'_, AppState>) -> HostingStatus {
    {
        let mut hosting = state.hosting.lock();
        if let Some(task) = hosting.task.take() {
            task.abort();
        }
        if let Some(discovery) = hosting.discovery.take() {
            discovery.stop_advertising();
            discovery.shutdown();
        }
        hosting.address = None;
    }
    hosting_status(&state)
}

/// Peers found on the local network via mDNS.
#[tauri::command]
pub fn discover_peers(state: State<'_, AppState>) -> Vec<DiscoveredPeer> {
    let own = state.host.identity().device_id;
    state
        .hosting
        .lock()
        .discovery
        .as_ref()
        .map(|discovery| visible_peers(discovery, &own))
        .unwrap_or_default()
}
