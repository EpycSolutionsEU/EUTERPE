//! Native bridge for the mobile companions (iOS / Android).
//!
//! The desktop application talks to the core through Tauri commands. The mobile
//! apps link the same core as a native library instead, and both consume the C
//! ABI below:
//!
//! * iOS imports it directly through a Swift module map.
//! * Android reaches it through a thin JNI shim ([`crate::jni_bridge`]), which
//!   forwards the same `euterpe_*` calls into Kotlin
//!   (`apps/mobile/android`).
//!
//! Only JSON strings cross the boundary. Every returned pointer is owned by the
//! caller and must be released with [`euterpe_string_free`].
//!
//! The bridge is deliberately split in two halves:
//!
//! * **local** control ([`euterpe_snapshot_json`], [`euterpe_channels_json`],
//!   [`euterpe_apply_command`]) reads and drives the audio of the device the app
//!   runs on;
//! * **remote** control ([`euterpe_connect`], [`euterpe_remote_snapshot_json`],
//!   [`euterpe_remote_command`]) drives another EUTERPE machine over ECP/1.
//!
//! Both use the same [`Host`], so a companion can mix its own audio while
//! controlling a desktop at the same time — the central EUTERPE use case.

use std::ffi::{CStr, CString};
use std::net::SocketAddr;
use std::os::raw::c_char;
use std::path::PathBuf;
use std::sync::{Arc, Mutex as StdMutex, OnceLock};
use std::time::Duration;

use parking_lot::Mutex as PlMutex;
use tokio::runtime::Runtime;

use crate::host::Host;
use crate::net::protocol::DEFAULT_CONTROL_PORT;
use crate::net::{ChannelCommand, ControlClient, DiscoveredPeer, Discovery, PeerIdentity};

/// Configuration directory passed in by the mobile app before first use.
static DATA_DIR: OnceLock<PathBuf> = OnceLock::new();

/// The lazily created host shared by every bridge call.
static HOST: OnceLock<Option<Arc<Host>>> = OnceLock::new();

/// Async runtime backing the control-plane client.
static RUNTIME: OnceLock<Option<Runtime>> = OnceLock::new();

/// The outbound peer session, when one is connected.
static SESSION: OnceLock<PlMutex<Option<ControlClient>>> = OnceLock::new();

/// The mDNS browser, created on first discovery request.
static DISCOVERY: OnceLock<StdMutex<Option<Discovery>>> = OnceLock::new();

/// Boot the host once, honouring [`DATA_DIR`] when the app supplied one.
fn boot_host() -> Option<Arc<Host>> {
    let result = match DATA_DIR.get() {
        Some(dir) => Host::boot_in(dir.clone()),
        None => Host::boot(),
    };
    result.ok().map(Arc::new)
}

/// Return the process-wide host, booting it on first use.
///
/// Booting can fail (for example when the audio backend cannot initialise); the
/// outcome is cached either way so each call does not retry the backend.
fn host() -> Option<&'static Host> {
    HOST.get_or_init(boot_host).as_deref()
}

/// The host as a shared handle, for the control-plane client.
fn host_arc() -> Option<Arc<Host>> {
    HOST.get_or_init(boot_host).clone()
}

/// The async runtime, created on first use.
fn runtime() -> Option<&'static Runtime> {
    RUNTIME
        .get_or_init(|| Runtime::new().ok())
        .as_ref()
}

fn session() -> &'static PlMutex<Option<ControlClient>> {
    SESSION.get_or_init(|| PlMutex::new(None))
}

fn discovery_slot() -> &'static StdMutex<Option<Discovery>> {
    DISCOVERY.get_or_init(|| StdMutex::new(None))
}

// ---------------------------------------------------------------------------
// Shared implementation (platform independent)
// ---------------------------------------------------------------------------

/// Local identity as JSON.
pub(crate) fn identity_json() -> Option<String> {
    host().and_then(|host| serde_json::to_string(&host.identity()).ok())
}

/// Backend capabilities as JSON.
pub(crate) fn capabilities_json() -> Option<String> {
    host().and_then(|host| serde_json::to_string(&host.capabilities()).ok())
}

/// Local audio snapshot as JSON.
pub(crate) fn snapshot_json() -> Option<String> {
    host()
        .and_then(|host| host.snapshot().ok())
        .and_then(|snapshot| serde_json::to_string(&snapshot).ok())
}

/// Mixer channels as JSON.
pub(crate) fn channels_json() -> Option<String> {
    host()
        .and_then(|host| host.refresh().ok())
        .and_then(|channels| serde_json::to_string(&channels).ok())
}

/// Apply a local command addressed by channel/command JSON strings.
///
/// Returns 0 on success and a negative code on failure:
/// `-1` a null argument, `-2` invalid UTF-8, `-3` invalid command JSON,
/// `-4` the command was rejected, `-5` no host.
pub(crate) fn apply_command(channel: &str, command: &str) -> i32 {
    let command: ChannelCommand = match serde_json::from_str(command) {
        Ok(value) => value,
        Err(_) => return -3,
    };
    match host() {
        Some(host) => match host.apply_remote_command(channel, &command) {
            Ok(()) => 0,
            Err(_) => -4,
        },
        None => -5,
    }
}

/// Remember the directory the app wants its configuration in.
///
/// Must be called before the first snapshot/channel call. Returns 0 on success,
/// `-1` for a null argument, `-2` for invalid UTF-8 and `-6` when the host was
/// already created.
pub(crate) fn set_data_dir(path: &str) -> i32 {
    if HOST.get().is_some() {
        return -6;
    }
    match DATA_DIR.set(PathBuf::from(path)) {
        Ok(()) => 0,
        Err(_) => -6,
    }
}

/// Peers currently visible via mDNS, as a JSON array.
///
/// The first call starts the browser; `timeout_ms` is how long to wait for
/// answers before reporting what was found so far.
pub(crate) fn discover_json(timeout_ms: u64) -> Option<String> {
    let slot = discovery_slot();
    let mut guard = slot.lock().ok()?;
    if guard.is_none() {
        *guard = Discovery::new().ok();
    }
    if guard.is_none() {
        return None;
    }
    drop(guard);

    std::thread::sleep(Duration::from_millis(timeout_ms.min(10_000)));

    let peers: Vec<DiscoveredPeer> = slot
        .lock()
        .ok()
        .and_then(|guard| guard.as_ref().map(Discovery::peers))
        .unwrap_or_default();
    serde_json::to_string(&peers).ok()
}

/// Resolve a user typed address into a socket address.
async fn resolve(address: &str) -> Result<SocketAddr, String> {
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

/// Connect to and authenticate with another EUTERPE device.
///
/// Returns 0 on success, `-5` without a host, `-6` when the address cannot be
/// reached and `-7` when pairing/authentication fails.
pub(crate) fn connect(address: &str, pin: Option<&str>) -> i32 {
    let (Some(runtime), Some(host)) = (runtime(), host_arc()) else {
        return -5;
    };
    let identity = host.identity();
    let capabilities = host.capabilities();
    let known_token = host
        .config()
        .trusted_peers
        .iter()
        .find(|peer| peer.last_address.as_deref() == Some(address.trim()))
        .map(|peer| peer.token.clone());

    let outcome = runtime.block_on(async {
        let addr = resolve(address).await?;
        let mut client = ControlClient::connect(
            addr,
            identity,
            capabilities,
            known_token.clone(),
            Duration::from_secs(6),
        )
        .await
        .map_err(|err| err.to_string())?;

        if known_token.is_none() {
            let pin = pin.ok_or_else(|| "this device requires a pairing PIN".to_string())?;
            let token = client.pair(pin).await.map_err(|err| err.to_string())?;
            let remote = client.host_identity().clone();
            return Ok::<_, String>((client, Some((remote, token))));
        }
        let remote = client.host_identity().clone();
        Ok((client, Some((remote, known_token.unwrap_or_default()))))
    });

    match outcome {
        Ok((client, pair)) => {
            if let Some((remote, token)) = pair {
                let _ = host.update_config(|config| {
                    config.upsert_trusted_peer(crate::config::TrustedPeer {
                        device_id: remote.device_id.clone(),
                        device_name: remote.device_name.clone(),
                        platform: remote.platform.clone(),
                        token,
                        last_address: Some(address.trim().to_string()),
                    });
                });
            }
            *session().lock() = Some(client);
            0
        }
        Err(message) => {
            tracing::warn!("mobile connect failed: {message}");
            if message.contains("PIN") || message.contains("pairing") || message.contains("token") {
                -7
            } else {
                -6
            }
        }
    }
}

/// Drop the outbound session.
pub(crate) fn disconnect() -> i32 {
    *session().lock() = None;
    0
}

/// The connected peer's identity as JSON, or `null`.
pub(crate) fn peer_json() -> Option<String> {
    let guard = session().lock();
    guard.as_ref().and_then(|client| {
        let identity: &PeerIdentity = client.host_identity();
        serde_json::to_string(identity).ok()
    })
}

/// Fetch the connected peer's audio snapshot as JSON.
pub(crate) fn remote_snapshot_json() -> Option<String> {
    let runtime = runtime()?;
    // Move the client out so no lock guard is held across the await point.
    let mut client = session().lock().take()?;
    let result = runtime.block_on(client.snapshot());
    *session().lock() = Some(client);
    result.ok().and_then(|snapshot| serde_json::to_string(&snapshot).ok())
}

/// Apply a command on the connected peer.
///
/// Returns 0 on success, `-3` for invalid command JSON, `-4` when rejected and
/// `-8` when no peer is connected.
pub(crate) fn remote_command(channel: &str, command: &str) -> i32 {
    let Some(runtime) = runtime() else {
        return -5;
    };
    let command: ChannelCommand = match serde_json::from_str(command) {
        Ok(value) => value,
        Err(_) => return -3,
    };
    let Some(mut client) = session().lock().take() else {
        return -8;
    };
    let result = runtime.block_on(client.send_command(channel, command));
    *session().lock() = Some(client);
    match result {
        Ok(()) => 0,
        Err(_) => -4,
    }
}

// ---------------------------------------------------------------------------
// C ABI (iOS)
// ---------------------------------------------------------------------------

/// Convert a Rust string into an owned C string, or null on failure.
fn to_c_string(value: String) -> *mut c_char {
    match CString::new(value) {
        Ok(cstring) => cstring.into_raw(),
        Err(_) => std::ptr::null_mut(),
    }
}

fn optional_c_string(value: Option<String>) -> *mut c_char {
    match value {
        Some(text) => to_c_string(text),
        None => std::ptr::null_mut(),
    }
}

/// Read a C string argument; `Err(())` means null or invalid UTF-8.
unsafe fn read_str<'a>(value: *const c_char) -> Result<&'a str, ()> {
    if value.is_null() {
        return Err(());
    }
    CStr::from_ptr(value).to_str().map_err(|_| ())
}

/// EUTERPE core version.
#[no_mangle]
pub extern "C" fn euterpe_version() -> *mut c_char {
    to_c_string(crate::host::APP_VERSION.to_string())
}

/// The platform string of the running core (e.g. `ios`, `android`).
#[no_mangle]
pub extern "C" fn euterpe_platform() -> *mut c_char {
    to_c_string(crate::host::platform_name().to_string())
}

/// Point the core at the app's writable directory. Call before anything else.
#[no_mangle]
pub extern "C" fn euterpe_set_data_dir(path: *const c_char) -> i32 {
    match unsafe { read_str(path) } {
        Ok(path) => set_data_dir(path),
        Err(()) => -1,
    }
}

/// The local identity advertised to peers, as JSON.
#[no_mangle]
pub extern "C" fn euterpe_identity_json() -> *mut c_char {
    optional_c_string(identity_json())
}

/// What the active backend can do, as JSON.
#[no_mangle]
pub extern "C" fn euterpe_capabilities_json() -> *mut c_char {
    optional_c_string(capabilities_json())
}

/// A full snapshot of the local audio state, as JSON.
#[no_mangle]
pub extern "C" fn euterpe_snapshot_json() -> *mut c_char {
    optional_c_string(snapshot_json())
}

/// The mixer channel list, as JSON.
#[no_mangle]
pub extern "C" fn euterpe_channels_json() -> *mut c_char {
    optional_c_string(channels_json())
}

/// Apply a local mixer command; see [`apply_command`] for the return codes.
#[no_mangle]
pub extern "C" fn euterpe_apply_command(channel: *const c_char, command: *const c_char) -> i32 {
    let (Ok(channel), Ok(command)) = (unsafe { read_str(channel) }, unsafe { read_str(command) })
    else {
        return -1;
    };
    apply_command(channel, command)
}

/// Peers visible on the local network, as a JSON array.
#[no_mangle]
pub extern "C" fn euterpe_discover_json(timeout_ms: u32) -> *mut c_char {
    optional_c_string(discover_json(u64::from(timeout_ms)))
}

/// Connect to another device; `pin` may be null when a token is already stored.
#[no_mangle]
pub extern "C" fn euterpe_connect(address: *const c_char, pin: *const c_char) -> i32 {
    let Ok(address) = (unsafe { read_str(address) }) else {
        return -1;
    };
    let pin = unsafe { read_str(pin) }.ok();
    connect(address, pin)
}

/// End the current outbound session.
#[no_mangle]
pub extern "C" fn euterpe_disconnect() -> i32 {
    disconnect()
}

/// The connected peer's identity, as JSON, or null.
#[no_mangle]
pub extern "C" fn euterpe_peer_json() -> *mut c_char {
    optional_c_string(peer_json())
}

/// The connected peer's audio snapshot, as JSON.
#[no_mangle]
pub extern "C" fn euterpe_remote_snapshot_json() -> *mut c_char {
    optional_c_string(remote_snapshot_json())
}

/// Apply a command on the connected peer; see [`remote_command`].
#[no_mangle]
pub extern "C" fn euterpe_remote_command(channel: *const c_char, command: *const c_char) -> i32 {
    let (Ok(channel), Ok(command)) = (unsafe { read_str(channel) }, unsafe { read_str(command) })
    else {
        return -1;
    };
    remote_command(channel, command)
}

/// Release a string previously returned by this module.
///
/// Passing null is allowed and does nothing.
#[no_mangle]
pub unsafe extern "C" fn euterpe_string_free(value: *mut c_char) {
    if value.is_null() {
        return;
    }
    drop(CString::from_raw(value));
}
