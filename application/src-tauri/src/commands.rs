//! Tauri commands: the only bridge between the React frontend and the Rust core.
//!
//! Every command returns live data from the [`Host`]. Nothing here fabricates
//! values: when the platform cannot provide something the corresponding field is
//! `None` and the UI renders it as unavailable.

use std::net::SocketAddr;
use std::time::Duration;

use euterpe_core::audio::types::MeterReading;
use euterpe_core::config::{ChannelSetting, Profile, TrustedPeer};
use euterpe_core::diagnostics::DiagnosticsReport;
use euterpe_core::host::{channel_from_wire, APP_VERSION};
use euterpe_core::net::protocol::DEFAULT_CONTROL_PORT;
use euterpe_core::net::{ChannelCommand, ControlClient, DiscoveredPeer, PeerIdentity};
use euterpe_core::{
    AudioSnapshot, Capabilities, ChannelId, Config, Direction, InstallTarget, MixerChannel,
    VirtualDeviceStatus,
};
use serde::{Deserialize, Serialize};
use tauri::State;

use crate::state::{AppState, HostingStatus, PeerInfo, PeerSession, PeerStatus};

/// Convert any displayable error into the string form Tauri expects.
fn err_str(err: impl std::fmt::Display) -> String {
    err.to_string()
}

// ---------------------------------------------------------------------------
// Application info
// ---------------------------------------------------------------------------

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

/// The state of the optional EUTERPE virtual audio device.
///
/// The device is a real, separately installed CoreAudio driver. This reports
/// exactly which situation applies — not installed, install available,
/// installing, installed and available, installed but disabled, or faulty — so
/// the interface never shows a device that is not actually installed.
#[tauri::command(async)]
pub fn get_virtual_device(state: State<'_, AppState>) -> VirtualDeviceStatus {
    state.host.virtual_device()
}

/// Download the virtual-device driver package from the EUTERPE release.
///
/// The archive is stored, and extracted, inside the application-support
/// directory. A failure (no asset for this platform, no network) is reported
/// verbatim and recorded, so the interface can show what actually happened.
#[tauri::command(async)]
pub async fn download_virtual_device(state: State<'_, AppState>) -> Result<VirtualDeviceStatus, String> {
    let host = state.host.clone();
    match euterpe_core::virtual_device::download_latest().await {
        Ok(downloaded) => {
            host.set_driver_stored_version(downloaded.version).map_err(err_str)?;
            Ok(host.virtual_device())
        }
        Err(err) => {
            let _ = host.set_driver_error(err.to_string());
            Err(err_str(err))
        }
    }
}

/// Install the virtual-device driver for the chosen scope.
///
/// When no package has been downloaded yet one is fetched first. Installing
/// system-wide asks the operating system for administrator rights; the user
/// scope never does. A cancelled prompt is reported, never treated as success.
#[tauri::command(async)]
pub async fn install_virtual_device(
    state: State<'_, AppState>,
    target: InstallTarget,
) -> Result<VirtualDeviceStatus, String> {
    let host = state.host.clone();
    if !euterpe_core::virtual_device::supports_target(target) {
        return Err(format!(
            "the virtual audio device cannot be installed for the {} scope on this platform",
            target.as_str()
        ));
    }
    let extracted = match ensure_driver_package(&host).await {
        Ok(path) => path,
        Err(err) => {
            let _ = host.set_driver_error(err.to_string());
            return Err(err_str(err));
        }
    };
    let version = host.virtual_device_config().stored_version;
    match euterpe_core::virtual_device::install(&extracted, target) {
        Ok(path) => {
            host.set_driver_installed(path, target, version).map_err(err_str)?;
            Ok(host.virtual_device())
        }
        Err(err) => {
            let _ = host.set_driver_error(err.to_string());
            Err(err_str(err))
        }
    }
}

/// Remove a previously installed virtual-device driver.
#[tauri::command(async)]
pub async fn uninstall_virtual_device(state: State<'_, AppState>) -> Result<VirtualDeviceStatus, String> {
    let host = state.host.clone();
    let target = host.virtual_device_config().install_target;
    match euterpe_core::virtual_device::uninstall(target) {
        Ok(()) => {
            host.clear_driver_installed().map_err(err_str)?;
            Ok(host.virtual_device())
        }
        Err(err) => {
            let _ = host.set_driver_error(err.to_string());
            Err(err_str(err))
        }
    }
}

/// Directory the driver package is extracted into, downloading it if needed.
async fn ensure_driver_package(
    host: &euterpe_core::Host,
) -> euterpe_core::Result<std::path::PathBuf> {
    let extracted = euterpe_core::virtual_device::extracted_dir();
    if extracted.exists() {
        return Ok(extracted);
    }
    let downloaded = euterpe_core::virtual_device::download_latest().await?;
    let _ = host.set_driver_stored_version(downloaded.version);
    Ok(downloaded.extracted)
}

// ---------------------------------------------------------------------------
// Local audio
// ---------------------------------------------------------------------------

// Every command below calls into the operating system's audio stack: the
// CoreAudio HAL, AppKit icon rendering (macOS) or WASAPI session enumeration
// (Windows). Those calls block, and on a cold cache (the first snapshot of a
// session, before application icons are rendered) they can take seconds. Tauri
// runs a synchronous command inline on the UI thread, so a blocking command
// freezes the window; `(async)` dispatches the work to the runtime's thread
// pool instead and leaves the UI thread free to paint.

/// A full snapshot of this machine's audio state.
#[tauri::command(async)]
pub fn get_snapshot(state: State<'_, AppState>) -> Result<AudioSnapshot, String> {
    state.host.snapshot().map_err(err_str)
}

/// Re-enumerate devices/processes and return a fresh snapshot.
#[tauri::command(async)]
pub fn refresh_snapshot(state: State<'_, AppState>) -> Result<AudioSnapshot, String> {
    state.host.refresh().map_err(err_str)?;
    state.host.snapshot().map_err(err_str)
}

/// The mixer channel list, rebuilt from live host state.
#[tauri::command(async)]
pub fn get_channels(state: State<'_, AppState>) -> Result<Vec<MixerChannel>, String> {
    state.host.refresh().map_err(err_str)
}

/// A live level reading for an endpoint, with a status that explains when no
/// level can be produced (unsupported, unavailable, permission or error).
#[tauri::command(async)]
pub fn get_meter(
    state: State<'_, AppState>,
    device_id: String,
    direction: Direction,
) -> Result<MeterReading, String> {
    state.host.backend().meter(&device_id, direction).map_err(err_str)
}

/// A live level reading for any mixer source (system mix, application or endpoint).
#[tauri::command(async)]
pub fn get_channel_meter(
    state: State<'_, AppState>,
    source: ChannelId,
) -> Result<MeterReading, String> {
    state.host.backend().meter_source(&source).map_err(err_str)
}

/// Set the system output master volume (0.0..=1.0).
#[tauri::command]
pub fn set_master_volume(state: State<'_, AppState>, volume: f32) -> Result<(), String> {
    state.host.set_master_volume(volume).map_err(err_str)
}

/// Set the system output master mute.
#[tauri::command]
pub fn set_master_mute(state: State<'_, AppState>, muted: bool) -> Result<(), String> {
    state.host.set_master_mute(muted).map_err(err_str)
}

/// Set the volume of a specific endpoint.
#[tauri::command]
pub fn set_device_volume(
    state: State<'_, AppState>,
    id: String,
    direction: Direction,
    volume: f32,
) -> Result<(), String> {
    state.host.set_device_volume(&id, direction, volume).map_err(err_str)
}

/// Set the mute state of a specific endpoint.
#[tauri::command]
pub fn set_device_mute(
    state: State<'_, AppState>,
    id: String,
    direction: Direction,
    muted: bool,
) -> Result<(), String> {
    state.host.set_device_mute(&id, direction, muted).map_err(err_str)
}

/// Set the volume of a single application.
#[tauri::command]
pub fn set_process_volume(state: State<'_, AppState>, id: String, volume: f32) -> Result<(), String> {
    state.host.set_process_volume(&id, volume).map_err(err_str)
}

/// Set the mute state of a single application.
#[tauri::command]
pub fn set_process_mute(state: State<'_, AppState>, id: String, muted: bool) -> Result<(), String> {
    state.host.set_process_mute(&id, muted).map_err(err_str)
}

/// Switch the system default endpoint for a direction.
#[tauri::command]
pub fn set_default_device(
    state: State<'_, AppState>,
    direction: Direction,
    id: String,
) -> Result<(), String> {
    state.host.set_default_device(direction, &id).map_err(err_str)
}

/// Apply a mixer-level command (gain, mute, solo, routing) to a channel.
#[tauri::command]
pub fn apply_channel_command(
    state: State<'_, AppState>,
    channel: String,
    command: ChannelCommand,
) -> Result<(), String> {
    let id = channel_from_wire(&channel).map_err(err_str)?;
    state.host.apply_channel_command(&id, &command).map_err(err_str)
}

// ---------------------------------------------------------------------------
// Configuration
// ---------------------------------------------------------------------------

/// A partial settings update; absent fields are left unchanged.
#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct SettingsPatch {
    /// Dark theme.
    pub dark_theme: Option<bool>,
    /// Display name advertised to peers.
    pub device_name: Option<String>,
    /// Language code or `system`.
    pub language: Option<String>,
    /// Control-plane port.
    pub control_port: Option<u16>,
    /// Audio-plane port.
    pub audio_port: Option<u16>,
    /// Launch on login.
    pub launch_at_startup: Option<bool>,
    /// Start minimised.
    pub start_minimized: Option<bool>,
    /// Minimise instead of quitting.
    pub minimize_to_tray: Option<bool>,
    /// Anonymous error reporting.
    pub error_reporting: Option<bool>,
    /// Show background helper processes in the local mixer by default.
    pub show_helpers: Option<bool>,
    /// Preferred input endpoint uid; an empty string follows the system default.
    pub preferred_input_device: Option<String>,
    /// Readable name for the preferred input.
    pub preferred_input_name: Option<String>,
}

/// The full configuration.
#[tauri::command]
pub fn get_config(state: State<'_, AppState>) -> Config {
    state.host.config()
}

/// Apply a settings patch and return the resulting configuration.
#[tauri::command]
pub fn update_settings(state: State<'_, AppState>, patch: SettingsPatch) -> Result<Config, String> {
    state
        .host
        .update_config(|config| {
            if let Some(value) = patch.dark_theme {
                config.dark_theme = value;
            }
            if let Some(value) = patch.device_name {
                if !value.trim().is_empty() {
                    config.device_name = value;
                }
            }
            if let Some(value) = patch.language {
                config.language = value;
            }
            if let Some(value) = patch.control_port {
                if value != 0 {
                    config.control_port = value;
                }
            }
            if let Some(value) = patch.audio_port {
                if value != 0 {
                    config.audio_port = value;
                }
            }
            if let Some(value) = patch.launch_at_startup {
                config.launch_at_startup = value;
            }
            if let Some(value) = patch.start_minimized {
                config.start_minimized = value;
            }
            if let Some(value) = patch.minimize_to_tray {
                config.minimize_to_tray = value;
            }
            if let Some(value) = patch.error_reporting {
                config.error_reporting = value;
            }
            if let Some(value) = patch.show_helpers {
                config.show_helpers = value;
            }
            if let Some(device) = patch.preferred_input_device {
                if device.trim().is_empty() {
                    // Empty means "follow the system default input" again. This
                    // only clears EUTERPE's own preference; the macOS default
                    // input is never touched.
                    config.preferred_input_device = None;
                    config.preferred_input_name = None;
                } else {
                    config.preferred_input_device = Some(device);
                    config.preferred_input_name = patch.preferred_input_name;
                }
            }
        })
        .map_err(err_str)?;
    Ok(state.host.config())
}

// ---------------------------------------------------------------------------
// Pairing
// ---------------------------------------------------------------------------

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

// ---------------------------------------------------------------------------
// Mixer profiles
// ---------------------------------------------------------------------------

/// Saved mixer profiles.
#[tauri::command]
pub fn get_profiles(state: State<'_, AppState>) -> Vec<Profile> {
    state.host.config().profiles
}

/// Capture the current mixer state as a named profile.
#[tauri::command]
pub fn save_profile(state: State<'_, AppState>, name: String) -> Result<Vec<Profile>, String> {
    state.host.refresh().map_err(err_str)?;
    let channels = state.host.channels();
    let settings: Vec<ChannelSetting> = channels
        .iter()
        .map(|channel| ChannelSetting {
            channel: channel.id.clone(),
            gain_db: channel.gain_db,
            muted: channel.muted,
            solo: channel.solo,
            routes: channel.routes.clone(),
        })
        .collect();
    let profile = Profile {
        name: name.clone(),
        channels: settings,
    };
    state
        .host
        .update_config(|config| match config.profiles.iter_mut().find(|p| p.name == name) {
            Some(existing) => *existing = profile,
            None => config.profiles.push(profile),
        })
        .map_err(err_str)?;
    Ok(state.host.config().profiles)
}

/// Apply a saved profile to the mixer.
#[tauri::command]
pub fn apply_profile(state: State<'_, AppState>, name: String) -> Result<(), String> {
    let profile = state
        .host
        .config()
        .profiles
        .into_iter()
        .find(|p| p.name == name)
        .ok_or_else(|| format!("no profile named {name}"))?;
    state.host.refresh().map_err(err_str)?;
    for setting in profile.channels {
        let _ = state
            .host
            .apply_channel_command(&setting.channel, &ChannelCommand::SetGainDb { gain_db: setting.gain_db });
        let _ = state
            .host
            .apply_channel_command(&setting.channel, &ChannelCommand::SetMute { muted: setting.muted });
        let _ = state
            .host
            .apply_channel_command(&setting.channel, &ChannelCommand::SetSolo { solo: setting.solo });
        if !setting.routes.is_empty() {
            let _ = state.host.apply_channel_command(
                &setting.channel,
                &ChannelCommand::SetRoutes { routes: setting.routes },
            );
        }
    }
    Ok(())
}

/// Delete a saved profile.
#[tauri::command]
pub fn delete_profile(state: State<'_, AppState>, name: String) -> Result<Vec<Profile>, String> {
    state
        .host
        .update_config(|config| config.profiles.retain(|p| p.name != name))
        .map_err(err_str)?;
    Ok(state.host.config().profiles)
}

// ---------------------------------------------------------------------------
// Hosting (exposing this machine) and discovery
// ---------------------------------------------------------------------------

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

// ---------------------------------------------------------------------------
// Outbound peer session
// ---------------------------------------------------------------------------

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

// ---------------------------------------------------------------------------
// Streams and diagnostics
// ---------------------------------------------------------------------------

/// One audio stream (populated once the UDP audio plane is enabled).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StreamInfo {
    /// Stream id.
    pub id: String,
    /// `incoming` or `outgoing`.
    pub direction: String,
    /// Peer device id.
    pub peer: String,
    /// Codec name.
    pub codec: String,
    /// Target bitrate in bits per second.
    pub bitrate: u32,
    /// Lifecycle state.
    pub state: String,
}

/// Streaming subsystem status.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StreamsStatus {
    /// Whether the audio plane is compiled in and enabled.
    pub plane_enabled: bool,
    /// Active streams.
    pub streams: Vec<StreamInfo>,
    /// Explanation shown when no streams exist.
    pub note: String,
}

/// Streams currently carrying audio.
///
/// The UDP audio plane is a separate milestone; until it is enabled this
/// honestly reports that no streams exist rather than showing fake ones.
#[tauri::command]
pub fn get_streams(_state: State<'_, AppState>) -> StreamsStatus {
    StreamsStatus {
        plane_enabled: false,
        streams: Vec::new(),
        note: "The UDP audio plane (Opus over RTP-style datagrams) is not enabled in this build. \
               Remote control and mixing work without it; see the roadmap for the streaming milestone."
            .to_string(),
    }
}

/// Runtime counters.
#[tauri::command]
pub fn get_diagnostics(state: State<'_, AppState>) -> DiagnosticsReport {
    state.host.diagnostics_report()
}
