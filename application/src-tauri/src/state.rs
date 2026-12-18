//! Shared application state for the EUTERPE desktop application.
//!
//! A single [`Host`] owns this machine's audio state. On top of it the app adds
//! two things the headless agent does not need: a *hosting* manager (the control
//! plane server + mDNS advertiser we expose to other devices) and an *outbound*
//! peer session (the control-plane client we use to drive another machine).

use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use euterpe_core::host::Host;
use euterpe_core::net::{CloudClient, ControlClient, Discovery};
use parking_lot::Mutex;
use serde::Serialize;
use tokio::task::JoinHandle;

/// The control plane we expose to other devices.
pub struct Hosting {
    /// The server task, when hosting is active.
    pub task: Option<JoinHandle<()>>,
    /// The bound control-plane address.
    pub address: Option<String>,
    /// The mDNS advertiser/browser, when it could be started.
    pub discovery: Option<Discovery>,
}

impl Hosting {
    /// Not hosting.
    pub fn idle() -> Self {
        Hosting {
            task: None,
            address: None,
            discovery: None,
        }
    }

    /// Whether the control plane is currently listening.
    pub fn is_active(&self) -> bool {
        self.task.is_some()
    }
}

/// A live control-plane client session with another device.
pub struct PeerSession {
    /// The control client.
    pub client: ControlClient,
    /// Details of the peer, for display.
    pub info: PeerInfo,
}

/// Display details of a peer.
#[derive(Debug, Clone, Serialize)]
pub struct PeerInfo {
    /// Stable device id.
    pub device_id: String,
    /// Display name.
    pub device_name: String,
    /// Platform string.
    pub platform: String,
    /// EUTERPE version.
    pub app_version: String,
}

/// Everything the command layer needs.
pub struct AppState {
    /// This machine's audio host.
    pub host: Arc<Host>,
    /// Outbound hosting state.
    pub hosting: Mutex<Hosting>,
    /// Current inbound peer session, if any.
    pub peer: Mutex<Option<PeerSession>>,
    /// Client for the self-hostable account/cloud backend. The session token is
    /// mirrored into the configuration so a restart keeps the user signed in.
    pub cloud: Mutex<CloudClient>,
}

/// Current time in Unix milliseconds.
fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_millis() as i64)
        .unwrap_or(0)
}

impl AppState {
    /// Build the state, booting the platform audio backend.
    pub fn new() -> euterpe_core::Result<Self> {
        let host = Arc::new(Host::boot()?);

        // A stored token past its expiry is dropped rather than presented to the
        // backend, so the UI starts in a truthful "signed out" state.
        let cloud = host.config().cloud;
        let token = match cloud.token {
            Some(token) if cloud.token_expires_at > 0 && cloud.token_expires_at < now_ms() => {
                let stale = token;
                host.update_config(|config| {
                    if config.cloud.token.as_deref() == Some(stale.as_str()) {
                        config.cloud.token = None;
                        config.cloud.token_expires_at = 0;
                    }
                })?;
                None
            }
            other => other,
        };

        let client = CloudClient::new(cloud.server_url, token)
            .map_err(|err| euterpe_core::EuterpeError::Other(format!("cloud client: {err}")))?;

        Ok(AppState {
            host,
            hosting: Mutex::new(Hosting::idle()),
            peer: Mutex::new(None),
            cloud: Mutex::new(client),
        })
    }
}

/// Snapshot of the hosting state for the UI.
#[derive(Debug, Clone, Serialize)]
pub struct HostingStatus {
    /// Whether the control plane is listening.
    pub enabled: bool,
    /// The reachable LAN address, e.g. `192.168.1.20:47810`. Never the
    /// `0.0.0.0` wildcard the listener actually binds.
    pub address: Option<String>,
    /// Peers found on the LAN.
    pub peers: Vec<euterpe_core::net::DiscoveredPeer>,
}

/// Snapshot of the outbound peer session for the UI.
#[derive(Debug, Clone, Serialize)]
pub struct PeerStatus {
    /// Whether a peer is connected.
    pub connected: bool,
    /// The connected peer, when there is one.
    pub peer: Option<PeerInfo>,
}
