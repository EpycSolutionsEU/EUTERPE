//! macOS audio control backend built on the CoreAudio HAL.
//!
//! What this backend does for real on macOS:
//! * enumerate every audio endpoint (physical + virtual/aggregate),
//! * read/write system output master volume and mute,
//! * read/write per-endpoint volume and mute,
//! * switch the system default input/output device,
//! * enumerate CoreAudio Process objects (macOS 14.2+) with pid, bundle id and
//!   output activity,
//! * control per-application volume and mute through a Core Audio Process Tap
//!   (`CATapMuteBehavior`) plus a private aggregate device that re-renders the
//!   tapped audio with a per-process gain (see [`tap`]),
//! * produce live input level meters from real capture.
//!
//! The HAL exposes no per-process volume or mute property of its own, so the tap
//! and the aggregate device described in [`tap`] are what actually apply the
//! gain. They are built lazily, only for the processes the user adjusts.

pub mod apps;
pub mod coreaudio;
pub mod menubar;
pub mod meter;
pub mod tap;
pub mod watch;

use parking_lot::Mutex;

use crate::audio::backend::{AudioBackend, checked_volume};
use crate::audio::grouping::{self, GroupingProfile, RecordClass, SourceRecord, to_audio_process};
use crate::audio::mixer::ChannelId;
use crate::audio::types::{
    AudioDevice, AudioProcess, Capabilities, DeviceId, Direction, MeterReading, MeterStatus,
    Platform, VirtualDeviceState, VirtualDeviceStatus,
};
use crate::error::{EuterpeError, Result};

use coreaudio::{
    kAudioDeviceTransportTypeAggregate, kAudioDeviceTransportTypeVirtual, kAudioObjectPropertyScopeInput,
    kAudioObjectPropertyScopeOutput,
};
use meter::MeterManager;

/// UID prefix the EUTERPE virtual audio device driver registers its endpoints
/// under. Detection scans the real HAL device list for this prefix, so nothing
/// is treated as installed unless the operating system actually lists it.
pub const VIRTUAL_DEVICE_UID_PREFIX: &str = "com.euterpe.virtual.";

/// File name of the signed driver bundle a shipping build would embed.
const VIRTUAL_DEVICE_BUNDLE: &str = "EUTERPEVirtualAudioDevice.driver";

/// Locate a bundled virtual-device installer, if this build ships one.
///
/// A shipping build embeds the signed `.driver` in its application bundle; a
/// development build has it beside the binary. When it is absent the device is
/// simply not installable from this build — reported honestly, never faked.
fn bundled_driver() -> Option<std::path::PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let dir = exe.parent()?;
    let candidates = [
        // Shipped layout: .../EUTERPE.app/Contents/Resources/<bundle>
        dir.join("../Resources").join(VIRTUAL_DEVICE_BUNDLE),
        // Development layout: next to the running binary.
        dir.join(VIRTUAL_DEVICE_BUNDLE),
    ];
    candidates.into_iter().find(|path| path.exists())
}

/// Scope constant for a direction.
fn scope_of(direction: Direction) -> u32 {
    match direction {
        Direction::Input => kAudioObjectPropertyScopeInput,
        Direction::Output => kAudioObjectPropertyScopeOutput,
    }
}

/// The macOS CoreAudio backend.
pub struct MacOsBackend {
    meters: MeterManager,
    taps: tap::TapManager,
    has_process_objects: bool,
    /// The installed change watcher, when one has been registered.
    watcher: Mutex<Option<watch::ChangeWatcher>>,
}

impl MacOsBackend {
    /// Create the backend and probe feature availability once.
    pub fn new() -> Result<Self> {
        let has_process_objects = coreaudio::process_object_list().is_ok();
        if !has_process_objects {
            tracing::info!(
                "CoreAudio Process objects unavailable; per-application control needs macOS 14.2+"
            );
        }
        Ok(MacOsBackend {
            meters: MeterManager::new(),
            taps: tap::TapManager::new(),
            has_process_objects,
            watcher: Mutex::new(None),
        })
    }

    fn resolve_device(&self, id: &DeviceId) -> Result<(u32, String)> {
        for object in coreaudio::device_list().map_err(|s| hal_err("list devices", s))? {
            if let Ok(uid) = coreaudio::device_uid(object) {
                if &uid == id {
                    let name = coreaudio::device_name(object).unwrap_or_else(|_| uid.clone());
                    return Ok((object, name));
                }
            }
        }
        Err(EuterpeError::NotFound(format!("device {id}")))
    }

    /// Read every CoreAudio Process object once and normalize it for the shared
    /// grouping engine.
    ///
    /// The returned CoreAudio object ids are *parallel* to the records: the
    /// grouping engine works on the records, and the object ids are what the tap
    /// manager needs to actually control a source.
    fn read_processes(&self) -> Result<(Vec<SourceRecord>, Vec<u32>)> {
        let objects = coreaudio::process_object_list().map_err(|s| hal_err("list processes", s))?;
        let own = std::process::id();
        let mut records = Vec::new();
        let mut handles = Vec::new();

        for object in objects {
            let Ok(pid) = coreaudio::process_pid(object) else {
                continue;
            };
            if pid == own {
                // Skip EUTERPE's own audio I/O.
                continue;
            }
            let bundle_id = coreaudio::process_bundle_id(object)
                .ok()
                .filter(|bundle| !bundle.is_empty());
            let meta = apps::meta(pid);
            let class = classify(meta.as_ref(), bundle_id.as_deref());

            // The responsible pid is the platform-verified owner: it binds a
            // WebKit helper that has been re-parented to `launchd` back to its
            // application, something the parent chain cannot express.
            let owner_pid = coreaudio::responsible_pid(pid).filter(|owner| *owner != pid && *owner != own);

            records.push(SourceRecord {
                pid,
                // macOS re-parents helpers, so a parent pid would be `launchd`;
                // the responsible pid above is the verified relationship.
                parent_pid: None,
                owner_pid,
                app_identity: bundle_id,
                install_root: meta.as_ref().and_then(|meta| meta.bundle_path.clone()),
                executable: meta.as_ref().and_then(|meta| meta.executable.clone()),
                process_name: coreaudio::process_name(object).ok().filter(|name| !name.is_empty()),
                session_id: None,
                display_name: meta
                    .as_ref()
                    .and_then(|meta| meta.localized_name.clone())
                    .filter(|name| !name.is_empty()),
                icon: meta.as_ref().and_then(|meta| meta.icon.clone()),
                is_outputting: coreaudio::process_is_running_output(object),
                class,
            });
            handles.push(object);
        }

        Ok((records, handles))
    }

    /// Group the current CoreAudio processes into logical applications.
    fn groups(&self) -> Result<(Vec<SourceRecord>, Vec<u32>, Vec<grouping::ApplicationGroup>)> {
        let (records, handles) = self.read_processes()?;
        let groups = grouping::group(&records, &GroupingProfile::MACOS);
        Ok((records, handles, groups))
    }

    /// Resolve a channel id to the CoreAudio process objects of its application.
    ///
    /// A channel addresses an *application*, so control and metering must cover
    /// the main process and every helper together. Re-running the shared engine
    /// keeps this resolution identical to the one that produced the channel id,
    /// so a browser whose audio moves between helpers keeps working.
    fn resolve_objects(&self, id: &str) -> Result<Vec<u32>> {
        let (_records, handles, groups) = self.groups()?;
        groups
            .iter()
            .find(|group| group.channel_id(Platform::MacOs) == id)
            .map(|group| group.members.iter().map(|&index| handles[index]).collect())
            .ok_or_else(|| EuterpeError::NotFound(format!("process {id}")))
    }

    /// Average the per-element volumes of a device in a scope.
    fn average_element_volume(&self, object: u32, direction: Direction) -> Option<f32> {
        let scope = scope_of(direction);
        let channels = coreaudio::channel_count(object, scope).min(32);
        let mut sum = 0.0;
        let mut count = 0u32;
        for element in 1..=channels {
            if let Ok(v) = coreaudio::element_volume(object, scope, element) {
                sum += v;
                count += 1;
            }
        }
        if count == 0 {
            coreaudio::element_volume(object, scope, 0).ok()
        } else {
            Some(sum / count as f32)
        }
    }

    fn default_output_object(&self) -> Result<u32> {
        coreaudio::default_device(kAudioObjectPropertyScopeOutput)
            .map_err(|s| hal_err("read default output", s))
    }

    /// Master volume: prefer the virtual main volume, then element average.
    fn read_master_volume(&self) -> Option<f32> {
        let object = self.default_output_object().ok()?;
        if let Ok(v) = coreaudio::virtual_main_volume(object) {
            return Some(v);
        }
        self.average_element_volume(object, Direction::Output)
    }

    fn write_master_volume(&self, volume: f32) -> Result<()> {
        let object = self.default_output_object()?;
        if coreaudio::set_virtual_main_volume(object, volume).is_ok() {
            return Ok(());
        }
        let scope = kAudioObjectPropertyScopeOutput;
        let channels = coreaudio::channel_count(object, scope).min(32).max(1);
        let mut any = false;
        for element in 1..=channels {
            if coreaudio::set_element_volume(object, scope, element, volume).is_ok() {
                any = true;
            }
        }
        if coreaudio::set_element_volume(object, scope, 0, volume).is_ok() {
            any = true;
        }
        if any {
            Ok(())
        } else {
            Err(EuterpeError::Backend(
                "default output device exposes no writable volume".into(),
            ))
        }
    }
}

fn hal_err(context: &str, status: i32) -> EuterpeError {
    EuterpeError::Backend(format!("{context} failed (OSStatus {status})"))
}

impl AudioBackend for MacOsBackend {
    fn capabilities(&self) -> Capabilities {
        let mut notes = Vec::new();
        if self.has_process_objects {
            notes.push(
                "CoreAudio Process objects are available (macOS 14.2+); per-application sessions are listed with their output activity.".into(),
            );
            notes.push(
                "Per-application volume and mute are applied by a Core Audio Process Tap plus a private aggregate device that re-renders the tapped audio with a per-process gain.".into(),
            );
            notes.push(
                "Live output levels for the system mix and for individual applications are read from passive Process Taps that leave the audible signal untouched.".into(),
            );
        } else {
            notes.push(
                "Per-application enumeration and control require macOS 14.2 or newer (CoreAudio Process objects).".into(),
            );
        }
        notes.push(
            "CoreAudio reports default-device switches and external volume or mute changes; the app forwards them so the interface follows the system instead of showing stale values.".into(),
        );
        Capabilities {
            backend: "macos-coreaudio".into(),
            version: env!("CARGO_PKG_VERSION").into(),
            master_volume: true,
            device_volume: true,
            device_mute: true,
            default_device_switch: true,
            process_enumeration: self.has_process_objects,
            per_process_volume: self.has_process_objects,
            per_process_mute: self.has_process_objects,
            input_metering: true,
            output_metering: self.has_process_objects,
            notes,
        }
    }

    fn refresh(&self) -> Result<()> {
        // The HAL is queried live on every call, so nothing to invalidate.
        Ok(())
    }

    fn devices(&self) -> Result<Vec<AudioDevice>> {
        let default_in = coreaudio::default_device(kAudioObjectPropertyScopeInput).unwrap_or(0);
        let default_out = coreaudio::default_device(kAudioObjectPropertyScopeOutput).unwrap_or(0);
        let mut out = Vec::new();
        for object in coreaudio::device_list().map_err(|s| hal_err("list devices", s))? {
            if !coreaudio::device_is_alive(object) {
                continue;
            }
            let uid = match coreaudio::device_uid(object) {
                Ok(uid) => uid,
                Err(_) => continue,
            };
            // EUTERPE's own private tap aggregates are internal plumbing for
            // metering and per-process gain. They are never a real user-facing
            // endpoint, so they must not appear in the device list or the mixer.
            if uid.starts_with(tap::AGGREGATE_UID_PREFIX) {
                continue;
            }
            let name = coreaudio::device_name(object).unwrap_or_else(|_| uid.clone());
            let transport = coreaudio::transport_type(object).unwrap_or(0);
            let is_virtual =
                transport == kAudioDeviceTransportTypeVirtual || transport == kAudioDeviceTransportTypeAggregate;
            let sample_rate = coreaudio::nominal_sample_rate(object).unwrap_or(0.0) as u32;

            for direction in [Direction::Input, Direction::Output] {
                let scope = scope_of(direction);
                let channels = coreaudio::channel_count(object, scope);
                if channels == 0 {
                    continue;
                }
                let is_default = match direction {
                    Direction::Input => object == default_in,
                    Direction::Output => object == default_out,
                };
                let (volume, muted) = match direction {
                    Direction::Output => (
                        coreaudio::virtual_main_volume(object)
                            .ok()
                            .or_else(|| self.average_element_volume(object, direction)),
                        coreaudio::element_mute(object, scope, 0)
                            .ok()
                            .or_else(|| coreaudio::element_mute(object, scope, 1).ok()),
                    ),
                    Direction::Input => (
                        self.average_element_volume(object, direction),
                        coreaudio::element_mute(object, scope, 0)
                            .ok()
                            .or_else(|| coreaudio::element_mute(object, scope, 1).ok()),
                    ),
                };
                out.push(AudioDevice {
                    id: uid.clone(),
                    name: name.clone(),
                    direction,
                    is_default,
                    is_virtual,
                    channels: channels.min(u16::MAX as u32) as u16,
                    sample_rate,
                    volume,
                    muted,
                });
            }
        }
        Ok(out)
    }

    fn default_device(&self, direction: Direction) -> Result<Option<DeviceId>> {
        let object =
            coreaudio::default_device(scope_of(direction)).map_err(|s| hal_err("read default device", s))?;
        if object == 0 {
            return Ok(None);
        }
        Ok(coreaudio::device_uid(object).ok())
    }

    fn set_default_device(&self, direction: Direction, id: &DeviceId) -> Result<()> {
        let (object, _) = self.resolve_device(id)?;
        coreaudio::set_default_device(scope_of(direction), object)
            .map_err(|s| hal_err("set default device", s))
    }

    fn master_volume(&self) -> Result<Option<f32>> {
        Ok(self.read_master_volume())
    }

    fn set_master_volume(&self, volume: f32) -> Result<()> {
        self.write_master_volume(checked_volume(volume)?)
    }

    fn master_mute(&self) -> Result<Option<bool>> {
        let object = self.default_output_object()?;
        Ok(coreaudio::element_mute(object, kAudioObjectPropertyScopeOutput, 0)
            .ok()
            .or_else(|| coreaudio::element_mute(object, kAudioObjectPropertyScopeOutput, 1).ok()))
    }

    fn set_master_mute(&self, muted: bool) -> Result<()> {
        let object = self.default_output_object()?;
        let scope = kAudioObjectPropertyScopeOutput;
        if coreaudio::set_element_mute(object, scope, 0, muted).is_ok() {
            return Ok(());
        }
        let channels = coreaudio::channel_count(object, scope).min(32).max(1);
        let mut any = false;
        for element in 1..=channels {
            if coreaudio::set_element_mute(object, scope, element, muted).is_ok() {
                any = true;
            }
        }
        if any {
            Ok(())
        } else {
            Err(EuterpeError::Backend(
                "default output device exposes no writable mute".into(),
            ))
        }
    }

    fn set_device_volume(&self, id: &DeviceId, direction: Direction, volume: f32) -> Result<()> {
        let volume = checked_volume(volume)?;
        let (object, _) = self.resolve_device(id)?;
        let scope = scope_of(direction);
        if coreaudio::set_element_volume(object, scope, 0, volume).is_ok() {
            return Ok(());
        }
        let channels = coreaudio::channel_count(object, scope).min(32).max(1);
        let mut any = false;
        for element in 1..=channels {
            if coreaudio::set_element_volume(object, scope, element, volume).is_ok() {
                any = true;
            }
        }
        if any {
            Ok(())
        } else {
            Err(EuterpeError::Backend(format!(
                "device {id} exposes no writable volume"
            )))
        }
    }

    fn set_device_mute(&self, id: &DeviceId, direction: Direction, muted: bool) -> Result<()> {
        let (object, _) = self.resolve_device(id)?;
        let scope = scope_of(direction);
        if coreaudio::set_element_mute(object, scope, 0, muted).is_ok() {
            return Ok(());
        }
        let channels = coreaudio::channel_count(object, scope).min(32).max(1);
        let mut any = false;
        for element in 1..=channels {
            if coreaudio::set_element_mute(object, scope, element, muted).is_ok() {
                any = true;
            }
        }
        if any {
            Ok(())
        } else {
            Err(EuterpeError::Backend(format!(
                "device {id} exposes no writable mute"
            )))
        }
    }

    fn processes(&self) -> Result<Vec<AudioProcess>> {
        if !self.has_process_objects {
            return Ok(Vec::new());
        }
        let (records, _handles, groups) = self.groups()?;
        let mut out = Vec::with_capacity(groups.len());

        for group in &groups {
            // The shared engine already decided which CoreAudio processes are
            // one application; the adapter only adds the macOS-specific metadata
            // and live control state.
            let mut process = to_audio_process(group, &records, Platform::MacOs);

            // A helper-only group still deserves the real application name and
            // icon, so resolve the owning bundle through AppKit.
            if let Some(bundle) = group.native_app_id.as_deref() {
                if let Some(meta) = apps::meta_for_bundle(bundle) {
                    if let Some(name) = meta.localized_name.filter(|name| !name.is_empty()) {
                        process.name = name;
                    }
                    if meta.icon.is_some() {
                        process.icon = meta.icon;
                    }
                    if meta.executable.is_some() {
                        process.executable = meta.executable;
                    }
                }
            }

            // Without a live render session EUTERPE applies unity gain and no
            // mute, so the honest per-application state is full volume, unmuted.
            let (volume, muted) = self
                .taps
                .state(&process.id)
                .map(|(volume, muted)| (Some(volume), Some(muted)))
                .unwrap_or((Some(1.0), Some(false)));
            process.volume = volume;
            process.muted = muted;

            out.push(process);
        }

        Ok(out)
    }

    fn set_process_volume(&self, id: &str, volume: f32) -> Result<()> {
        let objects = self.resolve_objects(id)?;
        self.taps
            .set_volume(id, tap::TapSource::Processes(objects), volume)
    }

    fn set_process_mute(&self, id: &str, muted: bool) -> Result<()> {
        let objects = self.resolve_objects(id)?;
        self.taps
            .set_muted(id, tap::TapSource::Processes(objects), muted)
    }

    fn meter(&self, id: &DeviceId, direction: Direction) -> Result<MeterReading> {
        let (object, name) = match self.resolve_device(id) {
            Ok(resolved) => resolved,
            Err(_) => return Ok(MeterReading::status(MeterStatus::Unavailable)),
        };
        let scope = scope_of(direction);
        if coreaudio::channel_count(object, scope) == 0 {
            return Ok(MeterReading::status(MeterStatus::Unavailable));
        }
        if direction == Direction::Output {
            // A physical output endpoint's own signal cannot be captured without
            // a process tap; measuring it by rendering silence would fabricate a
            // level, so report honestly that this endpoint is not meterable.
            // System and per-application output levels come from real taps
            // through `meter_source` instead.
            return Ok(MeterReading::status(MeterStatus::Unsupported));
        }
        let cell = self.meters.ensure(id, &name, direction);
        let level = *cell.lock();
        Ok(MeterReading::ok(level))
    }

    fn meter_source(&self, source: &ChannelId) -> Result<MeterReading> {
        match source {
            // The whole-system mix is measured by a global tap that excludes
            // EUTERPE itself, so the meter reflects what the user actually hears.
            ChannelId::LocalSystem => {
                if !self.has_process_objects {
                    return Ok(MeterReading::status(MeterStatus::Unsupported));
                }
                if self
                    .taps
                    .ensure_monitor(tap::SYSTEM_KEY, tap::TapSource::System)
                    .is_err()
                {
                    // A tap needs the audio-recording permission; report that
                    // rather than fake silence.
                    return Ok(MeterReading::status(MeterStatus::NoPermission));
                }
                Ok(match self.taps.level(tap::SYSTEM_KEY) {
                    Some(level) => MeterReading::ok(level),
                    None => MeterReading::status(MeterStatus::Unavailable),
                })
            }
            // A single application is measured through all of its process
            // objects, so a browser's helper audio is captured as well.
            ChannelId::LocalApplication(id) => {
                if !self.has_process_objects {
                    return Ok(MeterReading::status(MeterStatus::Unsupported));
                }
                let Ok(objects) = self.resolve_objects(id) else {
                    return Ok(MeterReading::status(MeterStatus::Unavailable));
                };
                if self
                    .taps
                    .ensure_monitor(id, tap::TapSource::Processes(objects))
                    .is_err()
                {
                    return Ok(MeterReading::status(MeterStatus::NoPermission));
                }
                Ok(match self.taps.level(id) {
                    Some(level) => MeterReading::ok(level),
                    None => MeterReading::status(MeterStatus::Unavailable),
                })
            }
            // Endpoints keep using the capture-based meter.
            ChannelId::LocalDevice(device) => self.meter(&device.id, device.direction),
            _ => Ok(MeterReading::status(MeterStatus::Unsupported)),
        }
    }

    fn watch_changes(&self, callback: crate::audio::backend::ChangeListener) -> bool {
        let mut slot = self.watcher.lock();
        if slot.is_some() {
            // One watcher per backend; installing a second would double-report.
            return true;
        }
        *slot = Some(watch::ChangeWatcher::install(callback));
        true
    }

    fn virtual_device(&self) -> VirtualDeviceStatus {
        // Detection is a real HAL enumeration: a device counts as installed
        // only when the operating system actually lists an endpoint whose UID
        // carries the driver's prefix.
        let mut device_ids = Vec::new();
        let mut any_alive = false;
        if let Ok(objects) = coreaudio::device_list() {
            for object in objects {
                let Ok(uid) = coreaudio::device_uid(object) else {
                    continue;
                };
                if !uid.starts_with(VIRTUAL_DEVICE_UID_PREFIX) {
                    continue;
                }
                if coreaudio::device_is_alive(object) {
                    any_alive = true;
                }
                device_ids.push(uid);
            }
        }

        if device_ids.is_empty() {
            // Nothing is installed. Offer installation only when this build
            // really ships the signed driver; otherwise state that plainly.
            return match bundled_driver() {
                Some(_) => VirtualDeviceStatus {
                    state: VirtualDeviceState::InstallAvailable,
                    device_ids: Vec::new(),
                    install_supported: true,
                    detail: "The EUTERPE virtual audio device is not installed. It can be \
                             installed from this build on request; EUTERPE never installs it \
                             on its own."
                        .into(),
                },
                None => VirtualDeviceStatus {
                    state: VirtualDeviceState::NotInstalled,
                    device_ids: Vec::new(),
                    install_supported: false,
                    detail: "The optional EUTERPE virtual audio device is not installed. It is a \
                             separate, signed CoreAudio driver and is never installed \
                             automatically."
                        .into(),
                },
            };
        }

        let detail = if any_alive {
            "The EUTERPE virtual audio device is installed and recognised by the system."
        } else {
            "The EUTERPE virtual audio device is installed but the system does not currently \
             list it as available."
        };
        VirtualDeviceStatus {
            state: if any_alive {
                VirtualDeviceState::InstalledAvailable
            } else {
                VirtualDeviceState::InstalledDisabled
            },
            device_ids,
            install_supported: true,
            detail: detail.into(),
        }
    }
}

/// Classify a process for the shared grouping engine.
///
/// AppKit tracks user-facing applications: a process it reports as a regular or
/// accessory application is a *primary* source and must never be folded into a
/// different application. Everything else — daemons, XPC services and the
/// GPU/WebContent helpers AppKit does report — is a helper that the engine folds
/// into its owning application when the responsible pid or the installation root
/// identifies one.
fn classify(meta: Option<&apps::AppMeta>, bundle_id: Option<&str>) -> RecordClass {
    if is_helper_name(bundle_id, meta.and_then(|m| m.executable.as_deref())) {
        return RecordClass::Helper;
    }
    match meta.and_then(|m| m.activation) {
        Some(apps::Activation::Regular) | Some(apps::Activation::Accessory) => RecordClass::Primary,
        // Background-only processes and everything AppKit does not know.
        _ => RecordClass::Helper,
    }
}

/// True when a bundle id or executable path marks a background helper.
fn is_helper_name(bundle_id: Option<&str>, executable: Option<&str>) -> bool {
    let haystack = format!(
        "{} {}",
        bundle_id.unwrap_or_default(),
        executable.unwrap_or_default()
    )
    .to_ascii_lowercase();
    const MARKERS: [&str; 6] = [".helper", "helper", "webcontent", "xpc", "gpu", "renderer"];
    MARKERS.iter().any(|marker| haystack.contains(marker))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn meta_with(activation: apps::Activation, executable: &str) -> apps::AppMeta {
        apps::AppMeta {
            localized_name: Some("Example".into()),
            bundle_id: Some("com.vendor.Example".into()),
            executable: Some(executable.into()),
            bundle_path: Some("/Applications/Example.app".into()),
            icon: None,
            activation: Some(activation),
        }
    }

    #[test]
    fn regular_applications_are_primary_sources() {
        let meta = meta_with(apps::Activation::Regular, "/Applications/Example.app/Contents/MacOS/Example");
        assert_eq!(
            classify(Some(&meta), Some("com.vendor.Example")),
            RecordClass::Primary
        );
    }

    #[test]
    fn name_marked_helpers_stay_helpers_even_when_appkit_reports_them() {
        // A WebKit GPU helper is tracked by AppKit as an accessory application,
        // but it must still be folded into Safari, never shown as its own app.
        let meta = meta_with(
            apps::Activation::Accessory,
            "/Applications/Safari.app/Contents/XPCServices/com.apple.WebKit.GPU.xpc/Contents/MacOS/com.apple.WebKit.GPU",
        );
        assert_eq!(classify(Some(&meta), Some("com.apple.WebKit.GPU")), RecordClass::Helper);
    }

    #[test]
    fn untracked_processes_are_helpers() {
        // AppKit does not know about most daemons and XPC services.
        assert_eq!(classify(None, Some("com.apple.WebKit.WebContent")), RecordClass::Helper);
        assert_eq!(classify(None, None), RecordClass::Helper);
    }

    #[test]
    fn helper_classification_markers() {
        assert!(is_helper_name(Some("com.apple.WebKit.GPU"), None));
        assert!(is_helper_name(None, Some("/usr/libexec/webcontent")));
        assert!(!is_helper_name(Some("com.spotify.client"), Some("/Applications/Spotify.app")));
    }
}
