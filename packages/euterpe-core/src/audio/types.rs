//! Platform independent audio data types.
//!
//! These types are the shared vocabulary between the platform backends, the
//! mixer, the streaming engine and the user interface. They intentionally avoid
//! platform specific details so the same structures can be produced from
//! CoreAudio (macOS), WASAPI (Windows) or a remote host over the network.

use serde::{Deserialize, Serialize};

/// Stable identifier for an audio device within a backend.
pub type DeviceId = String;

/// The operating system an audio source was discovered on.
///
/// Every source carries its platform so a mixer entry can never be mistaken for
/// a source of another host, and so the same normalized model can describe
/// CoreAudio, WASAPI and PipeWire sources alike.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Platform {
    /// macOS (CoreAudio).
    MacOs,
    /// Windows (WASAPI).
    Windows,
    /// Linux (PipeWire / PulseAudio).
    Linux,
    /// A host the running process cannot identify (e.g. a remote snapshot from
    /// a future build).
    #[default]
    Unknown,
}

impl Platform {
    /// Lower-case platform tag used inside stable source identifiers.
    pub const fn as_str(self) -> &'static str {
        match self {
            Platform::MacOs => "macos",
            Platform::Windows => "windows",
            Platform::Linux => "linux",
            Platform::Unknown => "unknown",
        }
    }

    /// The platform this build is compiled for.
    pub const fn current() -> Platform {
        if cfg!(target_os = "macos") {
            Platform::MacOs
        } else if cfg!(target_os = "windows") {
            Platform::Windows
        } else if cfg!(target_os = "linux") {
            Platform::Linux
        } else {
            Platform::Unknown
        }
    }
}

/// Whether a device/stream is used for capture (input) or rendering (output).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Direction {
    /// Capture path (microphone, line-in, process tap).
    Input,
    /// Render path (speakers, headphones, virtual output).
    Output,
}

impl Direction {
    /// Short human readable label.
    pub fn label(self) -> &'static str {
        match self {
            Direction::Input => "input",
            Direction::Output => "output",
        }
    }
}

/// A physical or virtual audio endpoint exposed by the host.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AudioDevice {
    /// Backend specific stable id (CoreAudio device UID or WASAPI endpoint id).
    pub id: DeviceId,
    /// Human readable device name.
    pub name: String,
    /// Capture or render direction.
    pub direction: Direction,
    /// True when this endpoint is the system default for its direction.
    pub is_default: bool,
    /// True for virtual/driver-backed endpoints (e.g. loopback, VB-Cable).
    pub is_virtual: bool,
    /// True for wireless Bluetooth audio endpoints (headsets, speakers,
    /// AirPods). The mixer groups these under "Connected devices" instead of
    /// the regular external device list.
    pub is_bluetooth: bool,
    /// Number of channels advertised by the device.
    pub channels: u16,
    /// Nominal sample rate in Hz.
    pub sample_rate: u32,
    /// Master volume in the range 0.0..=1.0 when the backend can read it.
    pub volume: Option<f32>,
    /// Mute state when the backend can read it.
    pub muted: Option<bool>,
}

/// How an enumerated process relates to the user's audio workflow.
///
/// The mixer uses this to keep the default view focused on genuine sources:
/// user applications are shown, operating-system channels are kept as dedicated
/// system strips, and helpers/daemons are hidden unless the user opts in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProcessKind {
    /// A user-facing application with its own audio session.
    #[default]
    Application,
    /// An operating-system audio channel (system output/input mix).
    System,
    /// A helper, daemon or background service that is not a first-class source.
    Helper,
}

/// One logical audio source: an *application*, not an operating-system process.
///
/// On Windows a session list item used to map 1:1 to an
/// `IAudioSessionControl2` session and on macOS to a single CoreAudio Process
/// object. Both were wrong: one user-facing application is routinely rendered
/// by several processes and several audio sessions. Every backend now runs its
/// normalized discovery facts through the shared grouping engine
/// ([`crate::audio::grouping`]) and emits exactly one `AudioProcess` per logical
/// application, with the underlying processes and sessions listed alongside.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AudioProcess {
    /// Stable application id. Never derived from a pid alone, because pids are
    /// reused after a process exits; it is built from a verified application
    /// identity, an installation root or an executable path.
    pub id: String,
    /// Display name of the application (localised application name when known).
    pub name: String,
    /// Representative process id, kept for the detail view.
    pub pid: Option<u32>,
    /// Bundle id (macOS) or executable path (Windows) when known.
    pub bundle_id: Option<String>,
    /// True when any of the application's processes currently renders audio.
    pub is_outputting: bool,
    /// Per-application volume 0.0..=1.0 when controllable.
    pub volume: Option<f32>,
    /// Per-application mute state when controllable.
    pub muted: Option<bool>,
    /// Classification used to keep the mixer focused on real sources.
    #[serde(default)]
    pub kind: ProcessKind,
    /// Raw executable/process name, shown only in the secondary detail view.
    #[serde(default)]
    pub executable: Option<String>,
    /// Application icon as a `data:` URI, when the platform can provide one.
    #[serde(default)]
    pub icon: Option<String>,
    /// Platform this source was discovered on.
    #[serde(default)]
    pub platform: Platform,
    /// Verified native application identity the grouping was based on: a macOS
    /// bundle id, a Windows `AppUserModelID` or package family name, or a Linux
    /// desktop application id. `None` when the application exposes none.
    #[serde(default)]
    pub native_app_id: Option<String>,
    /// Every operating-system process id currently folded into this
    /// application; the detail view lists them, the mixer does not.
    #[serde(default)]
    pub process_ids: Vec<u32>,
    /// Every operating-system audio session id currently folded into this
    /// application, kept separately controllable where the OS allows it.
    #[serde(default)]
    pub session_ids: Vec<String>,
}

/// A live level reading for a source.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct MeterLevel {
    /// Peak amplitude in the range 0.0..=1.0.
    pub peak: f32,
    /// RMS amplitude in the range 0.0..=1.0.
    pub rms: f32,
}

impl MeterLevel {
    /// Silence.
    pub const SILENT: MeterLevel = MeterLevel { peak: 0.0, rms: 0.0 };

    /// Convert a linear amplitude to decibels, flooring at -60 dB.
    pub fn to_db(amplitude: f32) -> f32 {
        if amplitude <= 0.0 {
            -60.0
        } else {
            (20.0 * amplitude.log10()).max(-60.0)
        }
    }
}

/// Why a metering request did or did not produce a reading.
///
/// The interface uses this to tell a genuine silence apart from "no meter
/// available", so a missing reading is never drawn as a flat level.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MeterStatus {
    /// A real reading is present; the level may still be silence.
    Ok,
    /// This backend cannot meter this kind of source on this host.
    Unsupported,
    /// The source exists but cannot be reached right now.
    Unavailable,
    /// The operating system denied the permission metering requires.
    NoPermission,
    /// Metering failed for an unexpected reason.
    Error,
}

/// The outcome of a metering request: a status plus a level when there is one.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct MeterReading {
    /// Why a reading is or is not available.
    pub status: MeterStatus,
    /// The measured level, present only when `status` is [`MeterStatus::Ok`].
    pub level: Option<MeterLevel>,
}

impl MeterReading {
    /// A successful reading.
    pub const fn ok(level: MeterLevel) -> Self {
        MeterReading { status: MeterStatus::Ok, level: Some(level) }
    }

    /// A non-`ok` outcome that carries no level.
    pub const fn status(status: MeterStatus) -> Self {
        MeterReading { status, level: None }
    }
}

/// Lifecycle state of the optional EUTERPE virtual audio device.
///
/// The device is a real, separately installable CoreAudio driver. This enum
/// lets the interface tell the user exactly which situation applies, so a
/// missing installation is never drawn as an installed device.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VirtualDeviceState {
    /// No EUTERPE virtual device is installed on this host.
    NotInstalled,
    /// No device is installed, but this build ships an installer that can be
    /// run on request.
    InstallAvailable,
    /// An installation is currently running.
    Installing,
    /// Installed and recognised by the operating system.
    InstalledAvailable,
    /// Installed but currently not usable (e.g. disabled or not running).
    InstalledDisabled,
    /// Installed, but the driver/HAL reports it as faulty.
    Error,
}

/// A point-in-time report on the optional EUTERPE virtual audio device.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VirtualDeviceStatus {
    /// Current lifecycle state.
    pub state: VirtualDeviceState,
    /// Device ids the HAL reports for the virtual device, when it is installed.
    pub device_ids: Vec<DeviceId>,
    /// True when this host can actually install and uninstall the driver.
    pub install_supported: bool,
    /// Installation scopes this platform really supports, as stable wire strings
    /// (`"system"`, `"user"`). Empty when the platform ships no driver.
    #[serde(default)]
    pub supported_targets: Vec<String>,
    /// Human readable explanation of the state, shown verbatim in the UI.
    pub detail: String,
}

impl VirtualDeviceStatus {
    /// The honest answer for a backend that ships no driver at all.
    pub fn unsupported(detail: impl Into<String>) -> Self {
        VirtualDeviceStatus {
            state: VirtualDeviceState::NotInstalled,
            device_ids: Vec::new(),
            install_supported: false,
            supported_targets: Vec::new(),
            detail: detail.into(),
        }
    }

    /// True when the virtual device is installed and the system lists it.
    pub fn is_installed(&self) -> bool {
        matches!(
            self.state,
            VirtualDeviceState::InstalledAvailable | VirtualDeviceState::InstalledDisabled
        )
    }
}

/// Which capabilities a backend actually supports on the current host.
///
/// The user interface renders controls only when the corresponding flag is set,
/// so unsupported operations are never presented as functional.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Capabilities {
    /// Backend name (e.g. "macos-coreaudio", "windows-wasapi").
    pub backend: String,
    /// Backend implementation version string.
    pub version: String,
    /// Can read/write the system output master volume.
    pub master_volume: bool,
    /// Can read/write per-endpoint volume.
    pub device_volume: bool,
    /// Can read/write per-endpoint mute.
    pub device_mute: bool,
    /// Can switch the system default input/output device.
    pub default_device_switch: bool,
    /// Can actively connect a wireless endpoint (Bluetooth or Apple
    /// Continuity) and make it the system default on an explicit user action.
    ///
    /// Only a backend that can drive the connection itself sets this; elsewhere
    /// it stays `false`, so the interface never offers a connect control that
    /// the operating system actually owns.
    pub wireless_connect: bool,
    /// Can enumerate per-application audio sessions.
    pub process_enumeration: bool,
    /// Can control per-application volume.
    pub per_process_volume: bool,
    /// Can control per-application mute.
    pub per_process_mute: bool,
    /// Can raise a per-application volume above 100% (boost).
    ///
    /// Boost is a genuine gain applied to a single application, not a
    /// normalized level: the mixer only shows the extended range where the
    /// backend actually applies it.
    pub volume_boost: bool,
    /// Can route a single application's output to a chosen output endpoint.
    ///
    /// Only a backend whose sound server or mixer exposes a real per-stream
    /// routing operation sets this; elsewhere it stays `false` so the mixer
    /// never offers a control that would silently do nothing.
    pub per_process_routing: bool,
    /// Can bring an application's window to the foreground.
    ///
    /// Only a backend whose window system really exposes an activation call
    /// sets this; elsewhere it stays `false` so the interface never offers a
    /// "show it" affordance that would silently do nothing.
    pub process_activation: bool,
    /// Can produce live input level meters.
    pub input_metering: bool,
    /// Can produce live output level meters from a process tap or loopback.
    pub output_metering: bool,
    /// Human readable notes about limitations of this backend.
    pub notes: Vec<String>,
}

/// A complete point-in-time view of the host audio state.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AudioSnapshot {
    /// All known endpoints.
    pub devices: Vec<AudioDevice>,
    /// All known audio processes/sessions.
    pub processes: Vec<AudioProcess>,
    /// System default input device id.
    pub default_input: Option<DeviceId>,
    /// System default output device id.
    pub default_output: Option<DeviceId>,
    /// System output master volume, when available.
    pub master_volume: Option<f32>,
    /// System output master mute, when available.
    pub master_muted: Option<bool>,
    /// Backend capabilities.
    pub capabilities: Capabilities,
    /// Unix epoch milliseconds when the snapshot was taken.
    pub taken_at_ms: u128,
}

/// Current wall clock in epoch milliseconds.
pub fn now_ms() -> u128 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0)
}
