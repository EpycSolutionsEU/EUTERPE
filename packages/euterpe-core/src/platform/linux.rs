//! Linux audio control backend built on the PulseAudio / PipeWire command line
//! interface.
//!
//! Linux audio is served by a sound server, not by a single vendor framework:
//! PulseAudio is the classic daemon and PipeWire (through its `pipewire-pulse`
//! compatibility layer) is its successor. Both are driven with the exact same
//! tooling, so this backend speaks to whichever one is running:
//!
//! * `pactl list sink-inputs` enumerates every playback stream together with the
//!   process that owns it (`application.process.id`),
//! * `pactl list sinks` / `pactl list sources` enumerate endpoints,
//! * `pactl info` reports the default sink and source,
//! * `pactl set-sink-input-volume` / `set-sink-input-mute` control a single
//!   application,
//! * `pactl set-sink-volume` / `set-sink-mute` / `set-default-sink` control
//!   endpoints and the system default.
//!
//! Everything above is plain text, which is parsed here and nowhere else. The
//! parsers are pure functions with unit tests, so a wrong assumption about the
//! daemon's output shows up as a failing test rather than as a wrong mixer.
//!
//! # Identity, not process names
//!
//! A stream's process is identified from real evidence, never from its display
//! name: the Flatpak sandbox identity (`FLATPAK_ID`), the PipeWire
//! `application.id` when it is a reverse-DNS identifier, the Snap package a
//! binary lives in, or the XDG desktop entry that launched the binary. The
//! process tree (`/proc/<pid>/status` for the parent, `/proc/<pid>/exe` for the
//! executable) lets a helper/renderer process be folded into the application it
//! belongs to. All of that is normalized into a [`SourceRecord`] and handed to
//! the single shared grouping engine ([`crate::audio::grouping::group`]), so
//! Linux groups applications with exactly the same rules as macOS and Windows.
//!
//! # Honest limitations
//!
//! Neither `pactl` nor `wpctl` exposes a live peak level for a sink, a source or
//! a single stream, so no meter is fabricated: metering is reported as
//! [`MeterStatus::Unsupported`] instead of a flat zero. Only playback streams
//! (sink inputs) are listed as mixer sources — capture streams are not, exactly
//! as the Windows backend only enumerates the render side. Applications that
//! hand the sound server no process id cannot be attributed to a process and are
//! therefore not listed, because a process name is never treated as an identity.

use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;
use std::process::Command;
use std::sync::OnceLock;

use parking_lot::Mutex;

use crate::audio::backend::{AudioBackend, MAX_BOOST, checked_process_volume, checked_volume};
use crate::audio::grouping::{
    self, GroupingProfile, RecordClass, SourceRecord, to_audio_process,
};
use crate::audio::types::{
    AudioDevice, AudioProcess, Capabilities, DeviceId, Direction, MeterReading, MeterStatus,
    Platform, VirtualDeviceState, VirtualDeviceStatus,
};
use crate::error::{EuterpeError, Result};

/// Node-name prefix of the EUTERPE virtual endpoints (see the Linux driver
/// package). Used to detect a real, installed virtual device by name.
const VIRTUAL_DEVICE_NAME_PREFIX: &str = "euterpe_virtual_";

/// Linux PulseAudio / PipeWire backend.
pub struct LinuxBackend {
    /// Playback streams from the last refresh, tagged with the application the
    /// shared grouping engine folded them into.
    sessions: Mutex<Vec<SessionEntry>>,
}

/// One sound-server playback stream plus the normalized evidence the grouping
/// engine needs and the state needed to control it.
///
/// A process may own several sink inputs; each becomes its own entry, and the
/// engine folds them onto the same logical application. The stream therefore
/// stays individually identifiable and controllable even though the mixer only
/// ever shows the application.
struct SessionEntry {
    /// Normalized evidence for the grouping engine (pid, parent pid, executable,
    /// Flatpak/Snap/desktop identity, output activity) and the sink-input index
    /// the daemon knows the stream by (carried as `session_id`).
    record: SourceRecord,
    /// Channel id of the application this stream was folded into by the last
    /// [`refresh_sessions`]. Empty until then.
    app_id: String,
    /// Sink-input index used to address this stream in `pactl` commands.
    sink_input: u32,
    /// Last observed volume (0.0..=1.0), mirrored into the application entry.
    volume: Option<f32>,
    /// Last observed mute state, mirrored into the application entry.
    muted: Option<bool>,
}

// ---------------------------------------------------------------------------
// Text parsing (pure; covered by unit tests)
// ---------------------------------------------------------------------------

/// One `pactl list sink-inputs` entry.
#[derive(Debug, Clone, Default, PartialEq)]
struct SinkInput {
    /// `Sink Input #<index>`.
    index: u32,
    /// First channel volume as a percentage (0..=100).
    volume_percent: Option<f32>,
    /// `Mute: yes|no`.
    muted: Option<bool>,
    /// `Corked: yes|no` (true means the stream is paused).
    corked: Option<bool>,
    /// `State: RUNNING|IDLE|SUSPENDED` on the PipeWire compatibility layer.
    state: Option<String>,
    /// `Properties:` block, keyed without the surrounding quotes.
    properties: BTreeMap<String, String>,
}

/// One `pactl list sinks` / `pactl list sources` endpoint.
#[derive(Debug, Clone, Default, PartialEq)]
struct PulseNode {
    /// `Sink #<index>` / `Source #<index>`.
    index: u32,
    /// Stable endpoint name, e.g. `alsa_output.pci-0000_00_1f.3.analog-stereo`.
    name: String,
    /// Human readable description.
    description: String,
    /// First channel volume as a percentage (0..=100).
    volume_percent: Option<f32>,
    /// `Mute:` state.
    muted: Option<bool>,
    /// `State: RUNNING`.
    running: bool,
    /// Channel count, from the sample specification or the channel map.
    channels: u16,
    /// Nominal sample rate in Hz.
    sample_rate: u32,
    /// True for a monitor source (the loopback of a sink).
    is_monitor: bool,
    /// True for a wireless Bluetooth endpoint (`device.bus = "bluetooth"`).
    is_bluetooth: bool,
}

/// Parse `pactl list sink-inputs` output.
fn parse_sink_inputs(text: &str) -> Vec<SinkInput> {
    let mut inputs: Vec<SinkInput> = Vec::new();
    let mut current: Option<SinkInput> = None;
    let mut in_properties = false;

    for line in text.lines() {
        // A new entry starts a new block; the previous one is complete.
        if let Some(rest) = line.strip_prefix("Sink Input #") {
            if let Some(input) = current.take() {
                inputs.push(input);
            }
            current = Some(SinkInput {
                index: rest.trim().parse().unwrap_or(0),
                ..SinkInput::default()
            });
            in_properties = false;
            continue;
        }
        let Some(input) = current.as_mut() else {
            continue;
        };
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        if in_properties {
            // A property is `key = value`; anything else ends the block.
            match trimmed.split_once(" = ") {
                Some((key, value)) => {
                    input
                        .properties
                        .insert(key.trim().to_string(), unquote(value.trim()));
                    continue;
                }
                None => in_properties = false,
            }
        }
        let Some((key, value)) = trimmed.split_once(':') else {
            continue;
        };
        let value = value.trim();
        match key.trim() {
            "Volume" => input.volume_percent = percent_of(value),
            "Mute" => input.muted = parse_bool(value),
            "Corked" => input.corked = parse_bool(value),
            "State" => input.state = Some(value.to_string()),
            "Properties" => in_properties = true,
            _ => {}
        }
    }
    if let Some(input) = current {
        inputs.push(input);
    }
    inputs
}

/// Parse `pactl list sinks` or `pactl list sources` output.
fn parse_nodes(text: &str) -> Vec<PulseNode> {
    let mut nodes: Vec<PulseNode> = Vec::new();
    let mut current: Option<PulseNode> = None;
    let mut in_properties = false;

    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with("Sink #") || trimmed.starts_with("Source #") {
            if let Some(node) = current.take() {
                nodes.push(node);
            }
            let index = trimmed
                .split('#')
                .nth(1)
                .and_then(|rest| rest.trim().parse().ok())
                .unwrap_or(0);
            current = Some(PulseNode { index, ..PulseNode::default() });
            in_properties = false;
            continue;
        }
        let Some(node) = current.as_mut() else {
            continue;
        };
        // Properties are `key = value` lines. The fields above the block are the
        // ones the mixer renders, but the bus hint decides whether an endpoint
        // is a wireless Bluetooth device grouped under "Connected devices".
        if in_properties {
            if let Some((key, value)) = trimmed.split_once(" = ") {
                if key.trim() == "device.bus" && unquote(value.trim()).eq_ignore_ascii_case("bluetooth") {
                    node.is_bluetooth = true;
                }
                continue;
            }
            in_properties = false;
        }
        let Some((key, value)) = trimmed.split_once(':') else {
            continue;
        };
        let value = value.trim();
        match key.trim() {
            "Name" => node.name = value.to_string(),
            "Description" => node.description = value.to_string(),
            "Mute" => node.muted = parse_bool(value),
            "Volume" => node.volume_percent = percent_of(value),
            "State" => node.running = value.eq_ignore_ascii_case("RUNNING"),
            "Channel Map" => node.channels = count_channels(value),
            "Sample Specification" => {
                if let Some((channels, rate)) = parse_sample_spec(value) {
                    node.channels = channels;
                    node.sample_rate = rate;
                }
            }
            // A monitor *source* prints the sink it mirrors; a sink's own
            // `Monitor Source:` line merely names that sink's loopback, so only
            // `Monitor of Sink:` marks the node itself as a monitor.
            "Monitor of Sink" => node.is_monitor = true,
            "Properties" => in_properties = true,
            _ => {}
        }
    }
    if let Some(node) = current {
        nodes.push(node);
    }
    nodes
}

/// Read one `Default Sink:` / `Default Source:` line from `pactl info`.
fn parse_default(text: &str, field: &str) -> Option<String> {
    text.lines().find_map(|line| {
        line.strip_prefix(field)
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(str::to_string)
    })
}

/// The first channel's volume percentage from a `Volume:` line.
///
/// `pactl` prints one group per channel, e.g.
/// `front-left: 65536 /  99% / -0.16 dB,   front-right: …`; the first group is
/// the honest single value the mixer can show for the whole stream.
fn percent_of(value: &str) -> Option<f32> {
    let first = value.split('%').next()?;
    let number = first.rsplit('/').next()?.trim();
    number.parse::<f32>().ok()
}

/// Parse a PulseAudio boolean (`yes` / `no`, also tolerating `1` / `0`).
fn parse_bool(value: &str) -> Option<bool> {
    match value.trim().to_ascii_lowercase().as_str() {
        "yes" | "true" | "1" | "on" => Some(true),
        "no" | "false" | "0" | "off" => Some(false),
        _ => None,
    }
}

/// Strip the surrounding quotes `pactl` puts around string properties.
fn unquote(value: &str) -> String {
    let trimmed = value.trim();
    let inner = trimmed
        .strip_prefix('"')
        .and_then(|rest| rest.strip_suffix('"'))
        .unwrap_or(trimmed);
    inner.replace("\\\"", "\"").replace("\\\\", "\\")
}

/// Channel count from a `Channel Map:` line (`front-left,front-right`).
fn count_channels(value: &str) -> u16 {
    value.split(',').filter(|part| !part.trim().is_empty()).count() as u16
}

/// Channel count and sample rate from a `Sample Specification:` line
/// (`float32le 2ch 48000Hz`).
fn parse_sample_spec(value: &str) -> Option<(u16, u32)> {
    let mut channels = None;
    let mut rate = None;
    for token in value.split_whitespace() {
        if let Some(number) = token.strip_suffix("ch") {
            channels = number.parse::<u16>().ok();
        } else if let Some(number) = token.strip_suffix("Hz") {
            rate = number.parse::<u32>().ok();
        }
    }
    match (channels, rate) {
        (Some(channels), Some(rate)) => Some((channels, rate)),
        _ => None,
    }
}

/// Whether a stream is actively rendering audio.
///
/// The PipeWire compatibility layer reports a `State:`; classic PulseAudio only
/// reports `Corked:`. When neither is present the honest answer is "not known to
/// be playing", never a guess at activity.
fn is_playing(state: Option<&str>, corked: Option<bool>) -> bool {
    if let Some(state) = state {
        return state.eq_ignore_ascii_case("RUNNING");
    }
    matches!(corked, Some(false))
}

// ---------------------------------------------------------------------------
// Process and application identity (Linux specific evidence)
// ---------------------------------------------------------------------------

/// The parent process id from `/proc/<pid>/status`.
fn proc_parent(pid: u32) -> Option<u32> {
    let status = std::fs::read_to_string(format!("/proc/{pid}/status")).ok()?;
    status.lines().find_map(|line| {
        line.strip_prefix("PPid:")
            .and_then(|rest| rest.trim().parse::<u32>().ok())
            .filter(|&parent| parent != 0 && parent != pid)
    })
}

/// The executable path from `/proc/<pid>/exe`.
fn proc_executable(pid: u32) -> Option<String> {
    let path = std::fs::read_link(format!("/proc/{pid}/exe")).ok()?;
    Some(path.to_string_lossy().into_owned())
}

/// The environment of a process, read once from `/proc/<pid>/environ`.
fn proc_environ(pid: u32) -> BTreeMap<String, String> {
    let mut map = BTreeMap::new();
    let Ok(raw) = std::fs::read(format!("/proc/{pid}/environ")) else {
        return map;
    };
    for entry in raw.split(|&byte| byte == 0) {
        if entry.is_empty() {
            continue;
        }
        let text = String::from_utf8_lossy(entry);
        if let Some((key, value)) = text.split_once('=') {
            map.insert(key.to_string(), value.to_string());
        }
    }
    map
}

/// The Snap package a binary belongs to, from its `/snap/<name>/…` path.
fn snap_name(executable: Option<&str>) -> Option<String> {
    let normalized = grouping::normalize_path(executable?);
    let rest = normalized.strip_prefix("/snap/")?;
    let name = rest.split('/').next()?;
    if name.is_empty() {
        None
    } else {
        Some(name.to_string())
    }
}

/// The installation root shared by a Snap and all of its processes.
fn install_root(executable: Option<&str>) -> Option<String> {
    snap_name(executable).map(|name| format!("/snap/{name}"))
}

/// Verified application identity of one Linux process, if it has one.
///
/// Order of evidence: the Flatpak sandbox identity, the PipeWire
/// `application.id` when it is a reverse-DNS identifier, the Snap package, then
/// the XDG desktop entry that matches the binary. A process name is never
/// consulted.
fn resolve_identity(
    flatpak_id: Option<&str>,
    application_id: Option<&str>,
    executable: Option<&str>,
    binary: Option<&str>,
) -> Option<String> {
    if let Some(id) = flatpak_id.filter(|id| !id.is_empty()) {
        return Some(id.to_string());
    }
    if let Some(id) = application_id.filter(|id| id.contains('.')) {
        return Some(id.to_string());
    }
    if let Some(name) = snap_name(executable) {
        return Some(format!("snap.{name}"));
    }
    identity_from_desktop(desktop_index(), executable, binary)
}

/// The lookup keys a desktop entry is reachable by.
///
/// A desktop entry is named by its file stem (the application id, e.g.
/// `org.mozilla.firefox`). Processes refer to the application by the binary they
/// run, so the entry's `Exec=` program and its `Icon=` name are registered as
/// additional keys. `flatpak run <app-id>` is resolved to the Flatpak
/// application id rather than to the `flatpak` launcher.
fn desktop_lookup_keys(id: &str, exec: &str, icon: &str) -> Vec<String> {
    let mut keys = vec![id.to_string()];
    if let Some(program) = exec_program(exec) {
        let basename = program.rsplit('/').next().unwrap_or(&program).to_string();
        if !basename.is_empty() {
            keys.push(basename);
        }
    }
    if !icon.is_empty() {
        keys.push(icon.to_string());
    }
    keys
}

/// The program a desktop entry's `Exec=` line actually runs.
///
/// Leading `env` and `VAR=VALUE` tokens are skipped, and `flatpak run <app-id>`
/// yields the application id so a sandboxed application is keyed by its id
/// instead of by the launcher. Desktop entry field codes (`%U`, `%f`, …) are
/// discarded.
fn exec_program(exec: &str) -> Option<String> {
    let tokens: Vec<&str> = exec.split_whitespace().collect();
    let mut index = 0;
    while index < tokens.len() {
        let token = tokens[index];
        if token == "env" || token.contains('=') {
            index += 1;
            continue;
        }
        if token == "flatpak" {
            let mut rest = index + 1;
            while rest < tokens.len() && (tokens[rest] == "run" || tokens[rest].starts_with('-')) {
                rest += 1;
            }
            return tokens.get(rest).map(|token| token.to_string());
        }
        let cleaned = token.split('%').next().unwrap_or("");
        if cleaned.is_empty() {
            index += 1;
            continue;
        }
        return Some(cleaned.to_string());
    }
    None
}

/// A parsed XDG desktop entry.
#[derive(Debug, Clone, Default, PartialEq)]
struct DesktopEntry {
    /// `Name=` from the `[Desktop Entry]` group.
    name: String,
    /// `Exec=` from the `[Desktop Entry]` group.
    exec: String,
    /// `Icon=` from the `[Desktop Entry]` group.
    icon: String,
}

/// Read the `[Desktop Entry]` group of a `.desktop` file.
///
/// Entries that are hidden from menus are ignored, exactly as a menu would; a
/// hidden entry does not describe an application the user can see.
fn parse_desktop_entry(text: &str) -> Option<DesktopEntry> {
    let mut in_group = false;
    let mut seen_group = false;
    let mut entry = DesktopEntry::default();
    let mut hidden = false;
    let mut no_display = false;
    let mut entry_type = String::new();

    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with('[') {
            // Only the first `[Desktop Entry]` group is meaningful.
            if seen_group {
                break;
            }
            in_group = trimmed == "[Desktop Entry]";
            seen_group = in_group;
            continue;
        }
        if !in_group {
            continue;
        }
        let Some((key, value)) = trimmed.split_once('=') else {
            continue;
        };
        match key.trim() {
            "Name" if entry.name.is_empty() => entry.name = value.trim().to_string(),
            "Exec" => entry.exec = value.trim().to_string(),
            "Icon" => entry.icon = value.trim().to_string(),
            "Type" => entry_type = value.trim().to_string(),
            "NoDisplay" => no_display = value.trim().eq_ignore_ascii_case("true"),
            "Hidden" => hidden = value.trim().eq_ignore_ascii_case("true"),
            _ => {}
        }
    }

    if hidden || no_display {
        return None;
    }
    // A non-application entry (a link or a directory) is not an audio source.
    if !entry_type.is_empty() && entry_type != "Application" {
        return None;
    }
    if entry.name.is_empty() {
        return None;
    }
    Some(entry)
}

/// The index of installed XDG desktop entries.
#[derive(Debug, Default)]
struct DesktopIndex {
    /// Lookup key -> application id (desktop file stem).
    by_key: HashMap<String, String>,
    /// Application id -> display name.
    names: HashMap<String, String>,
}

/// Resolve an identity from a desktop index, given a process's binary and
/// executable path.
fn identity_from_desktop(
    index: &DesktopIndex,
    executable: Option<&str>,
    binary: Option<&str>,
) -> Option<String> {
    let mut candidates: Vec<String> = Vec::new();
    if let Some(binary) = binary.filter(|value| !value.is_empty()) {
        candidates.push(binary.to_string());
    }
    if let Some(executable) = executable {
        if let Some(basename) = executable.rsplit('/').next() {
            candidates.push(basename.to_string());
        }
    }
    candidates
        .iter()
        .find_map(|candidate| index.by_key.get(candidate).cloned())
}

/// The directories that hold XDG desktop entries, in precedence order.
fn desktop_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    match std::env::var_os("XDG_DATA_HOME").map(PathBuf::from) {
        Some(home) if home.is_absolute() => dirs.push(home.join("applications")),
        _ => {
            if let Some(home) = std::env::var_os("HOME").map(PathBuf::from) {
                dirs.push(home.join(".local/share/applications"));
            }
        }
    }
    let data_dirs = std::env::var("XDG_DATA_DIRS")
        .unwrap_or_else(|_| "/usr/local/share:/usr/share".to_string());
    for dir in data_dirs.split(':').filter(|dir| !dir.is_empty()) {
        dirs.push(PathBuf::from(dir).join("applications"));
    }
    // Sandboxed applications export their desktop entries here.
    if let Some(home) = std::env::var_os("HOME").map(PathBuf::from) {
        dirs.push(home.join(".local/share/flatpak/exports/share/applications"));
    }
    dirs.push(PathBuf::from("/var/lib/flatpak/exports/share/applications"));
    dirs.push(PathBuf::from("/var/lib/snapd/desktop/applications"));
    dirs
}

/// Build the desktop index from the filesystem, once per process.
fn desktop_index() -> &'static DesktopIndex {
    static INDEX: OnceLock<DesktopIndex> = OnceLock::new();
    INDEX.get_or_init(|| {
        let mut index = DesktopIndex::default();
        for dir in desktop_dirs() {
            let Ok(entries) = std::fs::read_dir(&dir) else {
                continue;
            };
            for entry in entries.flatten() {
                let path = entry.path();
                if path.extension().and_then(|ext| ext.to_str()) != Some("desktop") {
                    continue;
                }
                let Some(id) = path.file_stem().and_then(|stem| stem.to_str()) else {
                    continue;
                };
                let Ok(text) = std::fs::read_to_string(&path) else {
                    continue;
                };
                let Some(desktop) = parse_desktop_entry(&text) else {
                    continue;
                };
                index
                    .names
                    .entry(id.to_string())
                    .or_insert_with(|| desktop.name.clone());
                for key in desktop_lookup_keys(id, &desktop.exec, &desktop.icon) {
                    index.by_key.entry(key).or_insert_with(|| id.to_string());
                }
            }
        }
        index
    })
}

/// The display name a resolved application id carries, when it is known.
fn desktop_name(id: &str) -> Option<String> {
    desktop_index().names.get(id).cloned()
}

/// Normalized directory of an executable path (lower case, forward slashes).
fn executable_directory(path: &str) -> String {
    let normalized = grouping::normalize_path(path);
    match normalized.rfind('/') {
        Some(index) => normalized[..index].to_string(),
        None => String::new(),
    }
}

/// Directories every distribution shares between unrelated applications.
///
/// Two processes that merely live in one of these are *not* evidence of a
/// common owner: `/usr/bin/firefox` and `/usr/bin/game` are two different
/// applications. Only a directory that belongs to a single application — such
/// as `/usr/lib/firefox` or `/opt/google/chrome` — proves that two processes
/// belong together.
fn is_shared_binary_directory(path: &str) -> bool {
    matches!(
        path,
        "/bin" | "/sbin"
            | "/usr/bin" | "/usr/sbin"
            | "/usr/local/bin" | "/usr/local/sbin"
            | "/snap/bin" | "/usr/games"
    )
}

/// Classify a Linux process toward the user.
///
/// A process that exposes its own application identity (a Flatpak/Snap id or a
/// matching desktop entry) owns it and is never folded into another
/// application. A process without one is only treated as a helper — and is then
/// allowed to follow its parent — when its executable lives inside the parent
/// process's application-specific directory, which is how browsers, Electron
/// applications and similar multi-process programs arrange their renderers and
/// utilities. A directory shared by many unrelated applications (e.g.
/// `/usr/bin`) proves nothing, so such a process keeps its own identity instead
/// of being swallowed by a launcher.
fn classify(
    identity: Option<&str>,
    executable: Option<&str>,
    parent_executable: Option<&str>,
) -> RecordClass {
    if identity.is_some_and(|id| !id.is_empty()) {
        return RecordClass::Primary;
    }
    if let (Some(child), Some(parent)) = (executable, parent_executable) {
        let child_dir = executable_directory(child);
        let parent_dir = executable_directory(parent);
        if child_dir.is_empty() || parent_dir.is_empty() || is_shared_binary_directory(&parent_dir) {
            return RecordClass::Unknown;
        }
        if child_dir == parent_dir || child_dir.starts_with(&format!("{parent_dir}/")) {
            return RecordClass::Helper;
        }
    }
    RecordClass::Unknown
}

/// Normalize one sound-server playback stream into a [`SourceRecord`].
///
/// Returns `None` when the stream reports no process id: without a process there
/// is no verified identity to group by, and a process *name* is never used as
/// one.
fn source_record(input: &SinkInput) -> Option<SourceRecord> {
    let pid = input
        .properties
        .get("application.process.id")
        .and_then(|value| value.trim().parse::<u32>().ok())
        .filter(|&pid| pid != 0)?;

    let binary = input.properties.get("application.process.binary").cloned();
    let application_name = input.properties.get("application.name").cloned();
    let executable = proc_executable(pid);
    let parent_pid = proc_parent(pid);
    let parent_executable = parent_pid.and_then(proc_executable);
    let flatpak_id = proc_environ(pid).get("FLATPAK_ID").cloned();
    let application_id = input.properties.get("application.id").cloned();

    let identity = resolve_identity(
        flatpak_id.as_deref(),
        application_id.as_deref(),
        executable.as_deref(),
        binary.as_deref(),
    );
    // A process name is only ever a display fallback; it is never an identity.
    let display_name = identity
        .as_deref()
        .and_then(desktop_name)
        .or_else(|| application_name.clone())
        .or_else(|| binary.clone())
        .or_else(|| {
            executable
                .as_deref()
                .and_then(|path| path.rsplit('/').next())
                .map(str::to_string)
        });
    let process_name = binary.clone().or_else(|| {
        executable
            .as_deref()
            .and_then(|path| path.rsplit('/').next())
            .map(str::to_string)
    });
    let class = classify(
        identity.as_deref(),
        executable.as_deref(),
        parent_executable.as_deref(),
    );

    Some(SourceRecord {
        pid,
        parent_pid,
        owner_pid: None,
        app_identity: identity,
        install_root: install_root(executable.as_deref()),
        executable,
        process_name,
        session_id: Some(input.index.to_string()),
        display_name,
        icon: None,
        is_outputting: is_playing(input.state.as_deref(), input.corked),
        class,
    })
}

// ---------------------------------------------------------------------------
// Sound-server access
// ---------------------------------------------------------------------------

/// Run a `pactl` command and return its standard output.
///
/// Every failure is reported: a missing `pactl`, an unreachable sound server or
/// a rejected command must never look like "no audio".
fn pactl(args: &[&str]) -> Result<String> {
    let output = Command::new("pactl").args(args).output().map_err(|err| {
        EuterpeError::backend(format!(
            "cannot run `pactl {}`: {err}",
            args.join(" ")
        ))
    })?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(EuterpeError::backend(format!(
            "`pactl {}` failed: {}",
            args.join(" "),
            stderr.trim()
        )));
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

/// The `pactl list …` arguments for a direction.
fn list_args(direction: Direction) -> &'static [&'static str] {
    match direction {
        Direction::Output => &["list", "sinks"],
        Direction::Input => &["list", "sources"],
    }
}

/// Format a normalized volume as the percentage `pactl` expects.
///
/// The value is clamped to the mixer's boost ceiling rather than to 100%: a
/// per-application volume may legitimately exceed unity, and `pactl` applies
/// that as a real per-stream gain. Master and device volumes are already limited
/// to 1.0 by [`checked_volume`], so they never reach the extended range.
fn percent_argument(volume: f32) -> String {
    let max = MAX_BOOST * 100.0;
    format!("{}%", (volume * 100.0).round().clamp(0.0, max) as i32)
}

/// The default sink or source node, when the daemon reports one.
fn default_node(direction: Direction) -> Result<Option<PulseNode>> {
    let info = pactl(&["info"])?;
    let field = match direction {
        Direction::Output => "Default Sink:",
        Direction::Input => "Default Source:",
    };
    let Some(name) = parse_default(&info, field) else {
        return Ok(None);
    };
    let nodes = parse_nodes(&pactl(list_args(direction))?);
    Ok(nodes.into_iter().find(|node| node.name == name))
}

/// Enumerate every playback stream and its normalized record.
fn enumerate_sessions() -> Result<Vec<SessionEntry>> {
    let text = pactl(&["list", "sink-inputs"])?;
    let mut collected = Vec::new();
    for input in parse_sink_inputs(&text) {
        let Some(record) = source_record(&input) else {
            continue;
        };
        collected.push(SessionEntry {
            record,
            app_id: String::new(),
            sink_input: input.index,
            volume: input.volume_percent.map(|percent| percent / 100.0),
            muted: input.muted,
        });
    }
    Ok(collected)
}

/// Refresh the cached stream list and fold it into logical applications.
///
/// The shared grouping engine runs here, once per refresh, and every stream is
/// tagged with the application it belongs to. Volume/mute control and the mixer
/// entry then reach the streams through that tag, so a single application entry
/// can still drive all of its underlying streams.
fn refresh_sessions(sessions: &Mutex<Vec<SessionEntry>>) -> Result<()> {
    let mut collected = enumerate_sessions()?;
    let records: Vec<SourceRecord> = collected
        .iter()
        .map(|session| session.record.clone())
        .collect();
    let groups = grouping::group(&records, &GroupingProfile::LINUX);
    let mut app_of = vec![String::new(); records.len()];
    for group in &groups {
        let id = group.channel_id(Platform::Linux);
        for &member in &group.members {
            app_of[member] = id.clone();
        }
    }
    for (index, session) in collected.iter_mut().enumerate() {
        session.app_id = app_of[index].clone();
    }
    *sessions.lock() = collected;
    Ok(())
}

/// Enumerate all endpoints and their volume state.
fn collect_devices() -> Result<Vec<AudioDevice>> {
    let info = pactl(&["info"]).unwrap_or_default();
    let default_sink = parse_default(&info, "Default Sink:");
    let default_source = parse_default(&info, "Default Source:");
    let mut devices = Vec::new();
    for direction in [Direction::Output, Direction::Input] {
        for node in parse_nodes(&pactl(list_args(direction))?) {
            if node.name.is_empty() {
                continue;
            }
            let is_monitor = node.is_monitor || node.name.ends_with(".monitor");
            let is_default = match direction {
                Direction::Output => default_sink.as_deref() == Some(node.name.as_str()),
                Direction::Input => default_source.as_deref() == Some(node.name.as_str()),
            };
            devices.push(AudioDevice {
                id: node.name.clone(),
                name: if node.description.is_empty() {
                    node.name.clone()
                } else {
                    node.description.clone()
                },
                direction,
                is_default,
                is_virtual: is_monitor,
                is_bluetooth: node.is_bluetooth,
                channels: node.channels,
                sample_rate: node.sample_rate,
                volume: node.volume_percent.map(|percent| percent / 100.0),
                muted: node.muted,
            });
        }
    }
    Ok(devices)
}

/// Enumerate logical applications producing audio and their volume state.
///
/// Streams are normalized into records, folded by the shared grouping engine and
/// emitted as one [`AudioProcess`] per application — so a browser that opens a
/// dozen renderer streams still appears exactly once, while every stream keeps
/// its own volume control underneath.
fn collect_processes(sessions: &Mutex<Vec<SessionEntry>>) -> Result<Vec<AudioProcess>> {
    refresh_sessions(sessions)?;
    let guard = sessions.lock();
    let records: Vec<SourceRecord> = guard
        .iter()
        .map(|session| session.record.clone())
        .collect();
    let groups = grouping::group(&records, &GroupingProfile::LINUX);
    let mut out = Vec::with_capacity(groups.len());
    for group in &groups {
        let mut process = to_audio_process(group, &records, Platform::Linux);
        // Volume and mute are a *stream* property, so they are read from the
        // application's representative stream and written to all of them (see
        // `set_process_volume` / `set_process_mute`).
        let representative = group.representative(&records);
        process.volume = guard[representative].volume;
        process.muted = guard[representative].muted;
        out.push(process);
    }
    Ok(out)
}

impl LinuxBackend {
    /// Create the backend.
    pub fn new() -> Result<Self> {
        Ok(LinuxBackend { sessions: Mutex::new(Vec::new()) })
    }
}

impl AudioBackend for LinuxBackend {
    fn capabilities(&self) -> Capabilities {
        Capabilities {
            backend: "linux-pulse".into(),
            version: env!("CARGO_PKG_VERSION").into(),
            master_volume: true,
            device_volume: true,
            device_mute: true,
            // `pactl set-default-sink` / `set-default-source` are first-class.
            default_device_switch: true,
            // Bluetooth pairing and connection belong to the sound server and
            // BlueZ; a wireless endpoint is not driven by EUTERPE on Linux.
            wireless_connect: false,
            process_enumeration: true,
            per_process_volume: true,
            per_process_mute: true,
            // `pactl set-sink-input-volume` accepts values above 100%, which the
            // sound server applies as a real per-stream gain.
            volume_boost: true,
            // `pactl move-sink-input` moves one stream to another sink while it
            // keeps playing, so per-application routing is real here.
            per_process_routing: true,
            // Raising another application's window depends on the desktop
            // environment (X11/Wayland) this backend does not talk to, so the
            // control stays hidden on Linux.
            process_activation: false,
            // Neither pactl nor wpctl exposes a live peak value.
            input_metering: false,
            output_metering: false,
            notes: vec![
                "Introspection and control use the `pactl` CLI, provided by both the PulseAudio daemon and the pipewire-pulse compatibility layer.".into(),
                "Applications are identified through Flatpak/Snap identities and XDG desktop entries; process names are never used as identity.".into(),
                "Live level metering is not offered, because pactl/wpctl expose no per-stream or per-endpoint peak value.".into(),
                "Only playback streams (sink inputs) are listed as mixer sources.".into(),
                "Per-application volume can exceed 100% (boost); the sound server applies it as a per-stream gain.".into(),
                "A single application's stream can be moved to another output device while it keeps playing.".into(),
            ],
        }
    }

    fn refresh(&self) -> Result<()> {
        refresh_sessions(&self.sessions)
    }

    fn devices(&self) -> Result<Vec<AudioDevice>> {
        collect_devices()
    }

    fn virtual_device(&self) -> VirtualDeviceStatus {
        // Real detection: the EUTERPE virtual endpoints are sound-server nodes
        // whose name carries our prefix. Install support and the available
        // scopes come from the shared driver module, so the UI mirrors the
        // platform rules instead of duplicating them.
        let installable = crate::virtual_device::supported();
        let targets = crate::virtual_device::supported_targets();
        let mut device_ids = Vec::new();
        for direction in [Direction::Output, Direction::Input] {
            if let Ok(text) = pactl(list_args(direction)) {
                for node in parse_nodes(&text) {
                    if node.name.starts_with(VIRTUAL_DEVICE_NAME_PREFIX) {
                        device_ids.push(node.name);
                    }
                }
            }
        }

        if device_ids.is_empty() {
            return VirtualDeviceStatus {
                state: if installable {
                    VirtualDeviceState::InstallAvailable
                } else {
                    VirtualDeviceState::NotInstalled
                },
                device_ids: Vec::new(),
                install_supported: installable,
                supported_targets: targets,
                detail: if installable {
                    "The EUTERPE virtual audio device is not installed. It can be downloaded from \
                     the EUTERPE release and installed on request; EUTERPE never installs it on \
                     its own."
                        .into()
                } else {
                    "The optional EUTERPE virtual audio device is not installed and this build \
                     provides no installer for it."
                        .into()
                },
            };
        }

        VirtualDeviceStatus {
            state: VirtualDeviceState::InstalledAvailable,
            device_ids,
            install_supported: installable,
            supported_targets: targets,
            detail: "The EUTERPE virtual audio device is installed and the sound server lists it."
                .into(),
        }
    }

    fn default_device(&self, direction: Direction) -> Result<Option<DeviceId>> {
        Ok(default_node(direction)?.map(|node| node.name))
    }

    fn set_default_device(&self, direction: Direction, id: &DeviceId) -> Result<()> {
        let command = match direction {
            Direction::Output => "set-default-sink",
            Direction::Input => "set-default-source",
        };
        pactl(&[command, id.as_str()]).map(|_| ())
    }

    fn master_volume(&self) -> Result<Option<f32>> {
        Ok(default_node(Direction::Output)?
            .and_then(|node| node.volume_percent)
            .map(|percent| percent / 100.0))
    }

    fn set_master_volume(&self, volume: f32) -> Result<()> {
        let volume = checked_volume(volume)?;
        let argument = percent_argument(volume);
        pactl(&["set-sink-volume", "@DEFAULT_SINK@", &argument]).map(|_| ())
    }

    fn master_mute(&self) -> Result<Option<bool>> {
        Ok(default_node(Direction::Output)?.and_then(|node| node.muted))
    }

    fn set_master_mute(&self, muted: bool) -> Result<()> {
        let argument = if muted { "1" } else { "0" };
        pactl(&["set-sink-mute", "@DEFAULT_SINK@", argument]).map(|_| ())
    }

    fn set_device_volume(&self, id: &DeviceId, direction: Direction, volume: f32) -> Result<()> {
        let volume = checked_volume(volume)?;
        let argument = percent_argument(volume);
        let command = match direction {
            Direction::Output => "set-sink-volume",
            Direction::Input => "set-source-volume",
        };
        pactl(&[command, id.as_str(), &argument]).map(|_| ())
    }

    fn set_device_mute(&self, id: &DeviceId, direction: Direction, muted: bool) -> Result<()> {
        let argument = if muted { "1" } else { "0" };
        let command = match direction {
            Direction::Output => "set-sink-mute",
            Direction::Input => "set-source-mute",
        };
        pactl(&[command, id.as_str(), argument]).map(|_| ())
    }

    fn processes(&self) -> Result<Vec<AudioProcess>> {
        collect_processes(&self.sessions)
    }

    fn set_process_volume(&self, id: &str, volume: f32) -> Result<()> {
        let volume = checked_process_volume(volume, true)?;
        refresh_sessions(&self.sessions)?;
        let argument = percent_argument(volume);
        let guard = self.sessions.lock();
        // The sound server only changes volume per stream, so one application
        // entry updates every stream that was folded into it.
        let mut applied = false;
        for entry in guard.iter().filter(|entry| entry.app_id == id) {
            let index = entry.sink_input.to_string();
            if pactl(&["set-sink-input-volume", &index, &argument]).is_ok() {
                applied = true;
            }
        }
        if applied {
            Ok(())
        } else {
            Err(EuterpeError::NotFound(format!("application {id}")))
        }
    }

    fn set_process_mute(&self, id: &str, muted: bool) -> Result<()> {
        refresh_sessions(&self.sessions)?;
        let argument = if muted { "1" } else { "0" };
        let guard = self.sessions.lock();
        let mut applied = false;
        for entry in guard.iter().filter(|entry| entry.app_id == id) {
            let index = entry.sink_input.to_string();
            if pactl(&["set-sink-input-mute", &index, argument]).is_ok() {
                applied = true;
            }
        }
        if applied {
            Ok(())
        } else {
            Err(EuterpeError::NotFound(format!("application {id}")))
        }
    }

    fn meter(&self, _id: &DeviceId, _direction: Direction) -> Result<MeterReading> {
        // The sound server offers no peak value through its CLI, so the honest
        // answer is that this host cannot meter — never a fabricated zero.
        Ok(MeterReading::status(MeterStatus::Unsupported))
    }

    fn set_process_route(&self, id: &str, device: &DeviceId) -> Result<()> {
        refresh_sessions(&self.sessions)?;
        let sink = device.as_str();
        let guard = self.sessions.lock();
        // `pactl move-sink-input` re-routes a stream while it keeps playing, so
        // every stream folded into this application is moved to the target sink.
        let mut applied = false;
        for entry in guard.iter().filter(|entry| entry.app_id == id) {
            let index = entry.sink_input.to_string();
            if pactl(&["move-sink-input", &index, sink]).is_ok() {
                applied = true;
            }
        }
        if applied {
            Ok(())
        } else {
            Err(EuterpeError::NotFound(format!("application {id}")))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A realistic `pactl list sink-inputs` block from the pipewire-pulse layer.
    const SINK_INPUTS: &str = "Sink Input #123\n\
\tDriver: PipeWire\n\
\tClient: 45\n\
\tSink: 0\n\
\tSample Specification: float32le 2ch 48000Hz\n\
\tChannel Map: front-left,front-right\n\
\tCorked: no\n\
\tMute: no\n\
\tVolume: front-left: 65536 / 100% / 0.00 dB,   front-right: 65536 / 100% / 0.00 dB\n\
\t        balance 0.00\n\
\tBuffer Latency: 0 usec\n\
\tSink Latency: 17552 usec\n\
\tResample method: PipeWire\n\
\tProperties:\n\
\t\tapplication.name = \"Firefox\"\n\
\t\tapplication.process.id = \"4821\"\n\
\t\tapplication.process.binary = \"firefox\"\n\
\t\tapplication.icon_name = \"firefox\"\n\
\t\tmedia.name = \"Playback\"\n\
Sink Input #124\n\
\tSink: 0\n\
\tCorked: yes\n\
\tMute: yes\n\
\tVolume: front-left: 32768 /  50% / -18.06 dB\n\
\tProperties:\n\
\t\tapplication.name = \"Spotify\"\n\
\t\tapplication.process.id = \"5100\"\n\
\t\tapplication.process.binary = \"spotify\"\n";

    #[test]
    fn sink_inputs_are_parsed_with_properties_and_state() {
        let inputs = parse_sink_inputs(SINK_INPUTS);
        assert_eq!(inputs.len(), 2);

        let firefox = &inputs[0];
        assert_eq!(firefox.index, 123);
        assert_eq!(firefox.volume_percent, Some(100.0));
        assert_eq!(firefox.muted, Some(false));
        assert_eq!(firefox.corked, Some(false));
        assert_eq!(
            firefox.properties.get("application.process.id").map(String::as_str),
            Some("4821")
        );
        assert_eq!(firefox.properties.get("media.name").map(String::as_str), Some("Playback"));

        let spotify = &inputs[1];
        assert_eq!(spotify.index, 124);
        assert_eq!(spotify.volume_percent, Some(50.0));
        assert_eq!(spotify.muted, Some(true));
        assert_eq!(spotify.corked, Some(true));
        assert!(!spotify.properties.contains_key("media.name"));
    }

    /// A pipewire-pulse stream states `State:` instead of only `Corked:`.
    #[test]
    fn state_line_is_read_when_present() {
        let text = "Sink Input #7\n\tState: IDLE\n\tProperties:\n\t\tapplication.process.id = \"1\"\n";
        let inputs = parse_sink_inputs(text);
        assert_eq!(inputs[0].state.as_deref(), Some("IDLE"));
    }

    #[test]
    fn playing_state_prefers_the_reported_state() {
        assert!(is_playing(Some("RUNNING"), Some(true)));
        assert!(!is_playing(Some("SUSPENDED"), Some(false)));
        assert!(is_playing(None, Some(false)));
        assert!(!is_playing(None, Some(true)));
        // Neither field: do not claim the stream is playing.
        assert!(!is_playing(None, None));
    }

    #[test]
    fn sinks_are_parsed_with_volume_channels_and_rate() {
        let text = "Sink #0\n\
\tState: SUSPENDED\n\
\tName: alsa_output.pci-0000_00_1f.3.analog-stereo\n\
\tDescription: Built-in Audio Analog Stereo\n\
\tSample Specification: s16le 2ch 44100Hz\n\
\tChannel Map: front-left,front-right\n\
\tMute: no\n\
\tVolume: front-left: 65103 /  99% / -0.16 dB,   front-right: 65103 /  99% / -0.16 dB\n\
\t        balance 0.00\n\
\tMonitor Source: alsa_output.pci-0000_00_1f.3.analog-stereo.monitor\n\
\tProperties:\n\
\t\tdevice.description = \"Built-in Audio\"\n\
\t\tdevice.icon_name = \"audio-card\"\n";
        let nodes = parse_nodes(text);
        assert_eq!(nodes.len(), 1);
        let node = &nodes[0];
        assert_eq!(node.index, 0);
        assert_eq!(node.name, "alsa_output.pci-0000_00_1f.3.analog-stereo");
        assert_eq!(node.description, "Built-in Audio Analog Stereo");
        assert_eq!(node.volume_percent, Some(99.0));
        assert_eq!(node.muted, Some(false));
        assert_eq!(node.channels, 2);
        assert_eq!(node.sample_rate, 44100);
        assert!(!node.is_monitor);
    }

    #[test]
    fn monitor_sources_are_recognised() {
        let text = "Source #3\n\
\tName: alsa_output.pci-0000_00_1f.3.analog-stereo.monitor\n\
\tMonitor of Sink: alsa_output.pci-0000_00_1f.3.analog-stereo\n\
\tMute: no\n";
        let nodes = parse_nodes(text);
        assert_eq!(nodes.len(), 1);
        assert!(nodes[0].is_monitor);
    }

    #[test]
    fn default_endpoints_are_read_from_info() {
        let info = "Server Name: pulseaudio\n\
Default Sink: alsa_output.pci-0000_00_1f.3.analog-stereo\n\
Default Source: alsa_input.pci-0000_00_1f.3.analog-stereo\n";
        assert_eq!(
            parse_default(info, "Default Sink:").as_deref(),
            Some("alsa_output.pci-0000_00_1f.3.analog-stereo")
        );
        assert_eq!(
            parse_default(info, "Default Source:").as_deref(),
            Some("alsa_input.pci-0000_00_1f.3.analog-stereo")
        );
        assert_eq!(parse_default(info, "Default Sink Set By:"), None);
    }

    #[test]
    fn percent_and_boolean_helpers_are_tolerant() {
        assert_eq!(percent_of("front-left: 65536 / 100% / 0.00 dB"), Some(100.0));
        assert_eq!(percent_of("front-left: 32768 /  50% / -18.06 dB"), Some(50.0));
        assert_eq!(percent_of("no percentage here"), None);
        assert_eq!(parse_bool("yes"), Some(true));
        assert_eq!(parse_bool("no"), Some(false));
        assert_eq!(parse_bool("maybe"), None);
        assert_eq!(count_channels("front-left,front-right"), 2);
        assert_eq!(count_channels("mono"), 1);
        assert_eq!(parse_sample_spec("float32le 2ch 48000Hz"), Some((2, 48000)));
        assert_eq!(parse_sample_spec("nonsense"), None);
    }

    #[test]
    fn desktop_entries_are_parsed_and_hidden_ones_are_skipped() {
        let text = "[Desktop Entry]\n\
Type=Application\n\
Name=Firefox\n\
Exec=/usr/lib/firefox/firefox %u\n\
Icon=firefox\n";
        let entry = parse_desktop_entry(text).unwrap();
        assert_eq!(entry.name, "Firefox");
        assert_eq!(entry.exec, "/usr/lib/firefox/firefox %u");
        assert_eq!(entry.icon, "firefox");

        let hidden = "[Desktop Entry]\nType=Application\nName=Hidden\nHidden=true\nExec=/usr/bin/x\n";
        assert!(parse_desktop_entry(hidden).is_none());

        let link = "[Desktop Entry]\nType=Link\nName=A link\n";
        assert!(parse_desktop_entry(link).is_none());
    }

    #[test]
    fn exec_program_unwraps_env_and_flatpak() {
        assert_eq!(
            exec_program("/usr/lib/firefox/firefox %u").as_deref(),
            Some("/usr/lib/firefox/firefox")
        );
        assert_eq!(exec_program("env FOO=bar /opt/app/app").as_deref(), Some("/opt/app/app"));
        assert_eq!(
            exec_program("flatpak run --branch=stable org.mozilla.firefox").as_deref(),
            Some("org.mozilla.firefox")
        );
    }

    #[test]
    fn desktop_lookup_keys_cover_binary_and_flatpak_id() {
        let keys = desktop_lookup_keys("org.mozilla.firefox", "/usr/lib/firefox/firefox %u", "firefox");
        assert!(keys.contains(&"org.mozilla.firefox".to_string()));
        assert!(keys.contains(&"firefox".to_string()));

        let flatpak = desktop_lookup_keys("org.mozilla.firefox", "flatpak run org.mozilla.firefox", "");
        assert!(flatpak.contains(&"org.mozilla.firefox".to_string()));
    }

    #[test]
    fn identity_is_resolved_by_binary_through_the_index() {
        let mut index = DesktopIndex::default();
        index.by_key.insert("firefox".to_string(), "org.mozilla.firefox".to_string());
        index.by_key.insert("chrome".to_string(), "google-chrome".to_string());

        assert_eq!(
            identity_from_desktop(&index, None, Some("firefox")).as_deref(),
            Some("org.mozilla.firefox")
        );
        assert_eq!(
            identity_from_desktop(&index, Some("/usr/lib/chromium/chrome"), Some("chrome")).as_deref(),
            Some("google-chrome")
        );
        assert_eq!(identity_from_desktop(&index, None, Some("unknown-app")), None);
    }

    #[test]
    fn flatpak_and_snap_identities_win_over_desktop_lookup() {
        assert_eq!(
            resolve_identity(Some("org.mozilla.firefox"), None, None, None).as_deref(),
            Some("org.mozilla.firefox")
        );
        assert_eq!(
            resolve_identity(None, Some("com.spotify.Client"), None, None).as_deref(),
            Some("com.spotify.Client")
        );
        assert_eq!(
            resolve_identity(None, None, Some("/snap/firefox/4567/usr/lib/firefox/firefox"), None)
                .as_deref(),
            Some("snap.firefox")
        );
        // A plain name is not an identity.
        assert_eq!(resolve_identity(None, Some("firefox"), None, None), None);
    }

    #[test]
    fn snap_install_root_is_shared_by_the_whole_package() {
        assert_eq!(
            install_root(Some("/snap/firefox/4567/usr/lib/firefox/firefox")).as_deref(),
            Some("/snap/firefox")
        );
        assert_eq!(install_root(Some("/usr/bin/spotify")), None);
    }

    #[test]
    fn classify_only_folds_helpers_from_an_application_directory() {
        // A renderer next to its browser is a helper.
        assert_eq!(
            classify(None, Some("/usr/lib/firefox/firefox"), Some("/usr/lib/firefox/firefox-bin")),
            RecordClass::Helper
        );
        // A process below the application directory is a helper too.
        assert_eq!(
            classify(None, Some("/opt/google/chrome/chrome-sandbox"), Some("/opt/google/chrome/chrome")),
            RecordClass::Helper
        );
        // A process with its own identity always stays primary.
        assert_eq!(
            classify(Some("org.mozilla.firefox"), Some("/usr/lib/firefox/firefox"), Some("/usr/bin/x")),
            RecordClass::Primary
        );
        // A shared system directory proves nothing, so unrelated programs that
        // happen to share `/usr/bin` are never merged.
        assert_eq!(
            classify(None, Some("/usr/bin/game"), Some("/usr/bin/launcher")),
            RecordClass::Unknown
        );
        assert_eq!(
            classify(None, Some("/opt/game/game"), Some("/usr/bin/launcher")),
            RecordClass::Unknown
        );
    }

    #[test]
    fn shared_system_directories_are_recognised() {
        assert!(is_shared_binary_directory("/usr/bin"));
        assert!(is_shared_binary_directory("/usr/local/bin"));
        assert!(!is_shared_binary_directory("/usr/lib/firefox"));
        assert!(!is_shared_binary_directory("/opt/google/chrome"));
    }

    #[test]
    fn percent_argument_scales_and_clamps_to_boost_ceiling() {
        assert_eq!(percent_argument(1.0), "100%");
        assert_eq!(percent_argument(0.345), "35%");
        assert_eq!(percent_argument(0.0), "0%");
        // A boost above unity is passed through as a real gain ...
        assert_eq!(percent_argument(2.5), "250%");
        // ... and is clamped at the mixer's boost ceiling, not at 100%.
        assert_eq!(percent_argument(10.0), "400%");
    }

    #[test]
    fn session_without_a_process_id_is_skipped() {
        let input = SinkInput {
            index: 9,
            properties: BTreeMap::from([(
                "application.name".to_string(),
                "Mystery".to_string(),
            )]),
            ..SinkInput::default()
        };
        assert!(source_record(&input).is_none());
    }
}
