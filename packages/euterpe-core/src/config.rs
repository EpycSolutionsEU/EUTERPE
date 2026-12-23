//! Persistent configuration and saved mixer profiles.
//!
//! Configuration is stored as pretty-printed JSON under the platform data
//! directory, so a user can inspect and back it up. Paired device tokens live
//! here as well, which is what makes pairing survive a restart.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::analytics::AnalyticsConfig;
use crate::audio::mixer::ChannelId;
use crate::error::{EuterpeError, Result};
use crate::net::cloud::CloudConfig;
use crate::net::pairing::PairingState;
use crate::net::protocol::{DEFAULT_AUDIO_PORT, DEFAULT_CONTROL_PORT};

/// A saved fader/mute state for one channel.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChannelSetting {
    /// Channel identity.
    pub channel: ChannelId,
    /// Fader gain in dB.
    pub gain_db: f32,
    /// Mute flag.
    pub muted: bool,
    /// Solo flag.
    pub solo: bool,
    /// Routing destinations.
    pub routes: Vec<String>,
}

/// A named mixer profile.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Profile {
    /// Profile name.
    pub name: String,
    /// Per-channel settings.
    pub channels: Vec<ChannelSetting>,
}

/// Scope a virtual-device driver can be installed for.
///
/// The optional EUTERPE virtual audio device is a real driver. Where a platform
/// offers both scopes the user chooses; where only one is possible (macOS loads
/// HAL plug-ins exclusively from `/Library/Audio/Plug-Ins/HAL`, which needs
/// administrator rights) the other scope is reported as unsupported instead of
/// being faked.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum InstallTarget {
    /// System-wide, shared by every user on the machine. Requires administrator
    /// rights, so installing asks for elevation.
    #[default]
    System,
    /// Only for the current user, where the platform supports it. Never asks for
    /// elevation.
    User,
}

impl InstallTarget {
    /// Stable wire string.
    pub const fn as_str(self) -> &'static str {
        match self {
            InstallTarget::System => "system",
            InstallTarget::User => "user",
        }
    }
}

/// Persisted state of the optional EUTERPE virtual audio device.
///
/// The download of the driver archive, its extracted bundle inside the
/// application-support directory and the outcome of the last install attempt are
/// all recorded here, so the interface can report exactly what happened instead
/// of guessing whether a device exists.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct VirtualDeviceConfig {
    /// Scope the driver is installed for.
    #[serde(default)]
    pub install_target: InstallTarget,
    /// Release version of the driver archive stored in the app data directory.
    #[serde(default)]
    pub stored_version: Option<String>,
    /// Absolute path the driver was installed to, when it is installed.
    #[serde(default)]
    pub installed_path: Option<String>,
    /// Release version that was installed.
    #[serde(default)]
    pub installed_version: Option<String>,
    /// Installation time (Unix milliseconds).
    #[serde(default)]
    pub installed_at_ms: Option<u64>,
    /// Message of the last failed download or install attempt, kept so a failure
    /// is reported honestly rather than looking like "not installed".
    #[serde(default)]
    pub last_error: Option<String>,
}

/// Row density of the tray surface and the mixer list.
///
/// The three steps trade vertical space against how much of each application is
/// visible at a glance; the choice is purely presentational and persisted so it
/// survives a restart.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RowDensity {
    /// Tight rows; the most applications fit on screen.
    Compact,
    /// Balanced default.
    #[default]
    Comfortable,
    /// Tall rows with generous spacing.
    Spacious,
}

/// Persisted layout of the tray surface.
///
/// Pinning, hiding and reordering are user decisions about how the mixer is
/// laid out. They are stored as opaque channel keys (the same key the interface
/// derives from a [`ChannelId`]), so a channel that is not currently present is
/// simply a no-op rather than an error.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct TrayConfig {
    /// Density of the application rows.
    #[serde(default)]
    pub density: RowDensity,
    /// Channel keys pinned to the top of the list.
    #[serde(default)]
    pub pinned: Vec<String>,
    /// Channel keys hidden from the list.
    #[serde(default)]
    pub ignored: Vec<String>,
    /// Explicit channel order, as channel keys. Keys absent from this list keep
    /// their natural order after the listed ones.
    #[serde(default)]
    pub order: Vec<String>,
}

/// Persistent "lower other apps in the background" configuration: the master
/// switch, the grace period, the application registry and the profiles.
///
/// The whole feature lives in [`crate::ducking`]; the configuration is only
/// stored here so it persists in the same file as the rest of the local audio
/// preferences. It stays a purely local feature and works without the backend.
pub use crate::ducking::DuckingConfig;

/// Default for binary preferences that are on until the user turns them off.
fn default_true() -> bool {
    true
}

/// A remote device the user has paired with, from the client's point of view.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TrustedPeer {
    /// Peer device id.
    pub device_id: String,
    /// Display name.
    pub device_name: String,
    /// Platform string.
    pub platform: String,
    /// Session token issued by the peer.
    pub token: String,
    /// Last known address (host:port).
    pub last_address: Option<String>,
}

/// The EUTERPE application configuration.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Config {
    /// Stable device id (UUID).
    pub device_id: String,
    /// Display name shown to other devices.
    pub device_name: String,
    /// Dark theme preference.
    pub dark_theme: bool,
    /// Language code, or `system` for the OS language.
    pub language: String,
    /// TCP control-plane port.
    pub control_port: u16,
    /// UDP audio-plane port.
    pub audio_port: u16,
    /// Launch on login.
    pub launch_at_startup: bool,
    /// Start minimised to the tray.
    pub start_minimized: bool,
    /// Minimise instead of quitting on window close.
    pub minimize_to_tray: bool,
    /// Send anonymous error reports.
    pub error_reporting: bool,
    /// Show background helper/daemon processes in the local mixer by default.
    #[serde(default)]
    pub show_helpers: bool,
    /// Animate the tray surface: eased transitions on hover and state changes
    /// plus a short entrance for rows that just appeared. On by default; turning
    /// it off leaves the tray completely static.
    #[serde(default = "default_true")]
    pub tray_animations: bool,
    /// User-selected audio input endpoint (device uid), or `null` to follow the
    /// operating system's default input. EUTERPE only ever uses this as its own
    /// capture preference: it never changes the macOS default input and never
    /// picks another device because one appeared.
    #[serde(default)]
    pub preferred_input_device: Option<String>,
    /// Display name of the selected input, kept so the interface can show a
    /// readable name while the device is temporarily unavailable.
    #[serde(default)]
    pub preferred_input_name: Option<String>,
    /// Host-side pairing state.
    pub pairing: PairingState,
    /// Client-side trusted peers.
    pub trusted_peers: Vec<TrustedPeer>,
    /// Saved mixer profiles.
    pub profiles: Vec<Profile>,
    /// Account/cloud settings. Account, cloud-sync and billing features run
    /// through the central backend; the local audio configuration below stays
    /// usable without it, so local audio keeps working while the backend is
    /// unreachable.
    #[serde(default)]
    pub cloud: CloudConfig,
    /// Opt-in, pseudonymous analytics settings and the outgoing event queue.
    /// Kept separate from both the local audio and the cloud configuration, so
    /// opting out never affects anything else.
    #[serde(default)]
    pub analytics: AnalyticsConfig,
    /// Optional virtual audio device: download/install target and outcome. This
    /// is a purely local feature (a real driver installed on this machine), so
    /// it never depends on the central backend.
    #[serde(default)]
    pub virtual_device: VirtualDeviceConfig,
    /// Layout of the tray surface: density, pinned, hidden and reordered
    /// channels. Purely presentational and local.
    #[serde(default)]
    pub tray: TrayConfig,
    /// "Lower other apps during calls": a purely local audio feature, so it
    /// needs no backend and keeps working while the backend is unreachable.
    #[serde(default)]
    pub ducking: DuckingConfig,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            device_id: uuid::Uuid::new_v4().to_string(),
            device_name: default_device_name(),
            dark_theme: true,
            language: "system".into(),
            control_port: DEFAULT_CONTROL_PORT,
            audio_port: DEFAULT_AUDIO_PORT,
            launch_at_startup: false,
            start_minimized: false,
            minimize_to_tray: true,
            error_reporting: false,
            show_helpers: false,
            tray_animations: true,
            preferred_input_device: None,
            preferred_input_name: None,
            pairing: PairingState::default(),
            trusted_peers: Vec::new(),
            profiles: Vec::new(),
            cloud: CloudConfig::default(),
            analytics: AnalyticsConfig::default(),
            virtual_device: VirtualDeviceConfig::default(),
            tray: TrayConfig::default(),
            ducking: DuckingConfig::default(),
        }
    }
}

impl Config {
    /// Pairing state as a map for the host pairing store.
    pub fn pairing_tokens(&self) -> HashMap<String, String> {
        self.pairing.tokens.clone()
    }

    /// Find a trusted peer by device id.
    pub fn trusted_peer(&self, device_id: &str) -> Option<&TrustedPeer> {
        self.trusted_peers.iter().find(|p| p.device_id == device_id)
    }

    /// Insert or update a trusted peer.
    pub fn upsert_trusted_peer(&mut self, peer: TrustedPeer) {
        match self
            .trusted_peers
            .iter_mut()
            .find(|p| p.device_id == peer.device_id)
        {
            Some(existing) => *existing = peer,
            None => self.trusted_peers.push(peer),
        }
    }
}

/// Loads and saves [`Config`] at a fixed path.
pub struct ConfigStore {
    path: PathBuf,
}

impl ConfigStore {
    /// Store at the platform default location.
    pub fn default_location() -> Self {
        ConfigStore {
            path: data_dir().join("config.json"),
        }
    }

    /// Store at an explicit path (used by the headless agent and tests).
    pub fn at(path: impl Into<PathBuf>) -> Self {
        ConfigStore { path: path.into() }
    }

    /// Path of the config file.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Load the configuration, creating defaults when absent or unreadable.
    pub fn load(&self) -> Config {
        match std::fs::read_to_string(&self.path) {
            Ok(text) => match serde_json::from_str::<Config>(&text) {
                Ok(mut config) => {
                    // Bring a file written before ducking profiles existed into
                    // the current shape.
                    config.ducking.migrate_legacy();
                    config
                }
                Err(err) => {
                    tracing::warn!("config at {} is invalid ({err}); using defaults", self.path.display());
                    Config::default()
                }
            },
            Err(_) => Config::default(),
        }
    }

    /// Persist the configuration, creating parent directories as needed.
    pub fn save(&self, config: &Config) -> Result<()> {
        if let Some(parent) = self.path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| {
                EuterpeError::Config(format!("create {}: {e}", parent.display()))
            })?;
        }
        let text = serde_json::to_string_pretty(config)
            .map_err(|e| EuterpeError::Config(format!("serialise: {e}")))?;
        std::fs::write(&self.path, text)
            .map_err(|e| EuterpeError::Config(format!("write {}: {e}", self.path.display())))?;
        Ok(())
    }
}

/// Platform data directory for EUTERPE.
pub fn data_dir() -> PathBuf {
    #[cfg(target_os = "macos")]
    {
        if let Some(home) = std::env::var_os("HOME") {
            return PathBuf::from(home)
                .join("Library")
                .join("Application Support")
                .join("EUTERPE");
        }
    }
    #[cfg(target_os = "windows")]
    {
        if let Some(appdata) = std::env::var_os("APPDATA") {
            return PathBuf::from(appdata).join("EUTERPE");
        }
    }
    if let Some(home) = std::env::var_os("HOME") {
        return PathBuf::from(home).join(".config").join("euterpe");
    }
    PathBuf::from(".euterpe")
}

fn default_device_name() -> String {
    std::env::var("HOSTNAME")
        .ok()
        .or_else(|| std::env::var("COMPUTERNAME").ok())
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| "EUTERPE Device".to_string())
}
