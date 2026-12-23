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
pub mod meter;
pub mod tap;
pub mod watch;

use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};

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
    kAudioDeviceTransportTypeAggregate, kAudioDeviceTransportTypeBluetooth,
    kAudioDeviceTransportTypeBluetoothLE, kAudioDeviceTransportTypeContinuityCapture,
    kAudioDeviceTransportTypeContinuityCaptureWireless, kAudioDeviceTransportTypeVirtual,
    kAudioObjectPropertyScopeInput, kAudioObjectPropertyScopeOutput,
};
use meter::MeterManager;
use objc2::AnyThread as _;
use objc2_app_kit::{
    NSBitmapImageFileType, NSBitmapImageRep, NSBitmapImageRepPropertyKey, NSCompositingOperation,
    NSDeviceRGBColorSpace, NSGraphicsContext, NSImage,
};
use objc2_foundation::{NSDictionary, NSInteger, NSPoint, NSRect, NSSize, NSString};

/// UID prefix the EUTERPE virtual audio device driver registers its endpoints
/// under. Detection scans the real HAL device list for this prefix, so nothing
/// is treated as installed unless the operating system actually lists it.
pub const VIRTUAL_DEVICE_UID_PREFIX: &str = "com.euterpe.virtual.";

/// Scope constant for a direction.
fn scope_of(direction: Direction) -> u32 {
    match direction {
        Direction::Input => kAudioObjectPropertyScopeInput,
        Direction::Output => kAudioObjectPropertyScopeOutput,
    }
}

/// Number of bitmap pixels the status icon carries per point.
///
/// The macOS menu bar is a Retina surface. The tray draws a bitmap at one point
/// per pixel unless the icon declares a scale, so a symbol rendered at its own
/// point size is upscaled and looks soft. Rendering at this factor and passing
/// the same factor to the tray keeps the icon sharp; see [`status_icon_png`].
pub const STATUS_ICON_PIXEL_SCALE: f64 = 2.0;

/// Render the menu bar symbol this application showed before the tray was
/// unified, as PNG bytes.
///
/// Every desktop platform now shares one system-tray icon, which replaced the
/// AppKit `NSStatusItem` macOS used to install. That status item drew the
/// `slider.horizontal.3` SF Symbol; this renders the same symbol so the shared
/// tray keeps the icon macOS had before. The caller draws it as a template
/// image, so the system still recolours it for the light and dark menu bar.
///
/// The symbol keeps its own point size: the status item let the menu bar place
/// it at that natural size, and stretching it into a fixed square made the tray
/// icon look too large next to a menu bar icon. The bitmap is emitted at
/// [`STATUS_ICON_PIXEL_SCALE`] pixels per point so it stays sharp on Retina.
///
/// Returns `None` when the running system does not provide the symbol, so the
/// caller can fall back to the bundled application icon.
pub fn status_icon_png() -> Option<Vec<u8>> {
    let image = NSImage::imageWithSystemSymbolName_accessibilityDescription(
        &NSString::from_str("slider.horizontal.3"),
        None,
    )?;
    let source = image.size();
    if source.width <= 0.0 || source.height <= 0.0 {
        return None;
    }
    // The bitmap holds one pixel per point at the current scale; rounding up
    // keeps the redraw from clipping the symbol's outer edge.
    let width = (source.width * STATUS_ICON_PIXEL_SCALE).ceil() as NSInteger;
    let height = (source.height * STATUS_ICON_PIXEL_SCALE).ceil() as NSInteger;

    // Redraw the symbol into a bitmap rep of that pixel size. A null `planes`
    // pointer lets AppKit allocate the backing store.
    // SAFETY: `planes` is null, the geometry is a positive pixel size and
    // `NSDeviceRGBColorSpace` is a valid colour space name.
    let target = unsafe {
        NSBitmapImageRep::initWithBitmapDataPlanes_pixelsWide_pixelsHigh_bitsPerSample_samplesPerPixel_hasAlpha_isPlanar_colorSpaceName_bytesPerRow_bitsPerPixel(
            NSBitmapImageRep::alloc(),
            std::ptr::null_mut(),
            width,
            height,
            8,
            4,
            true,
            false,
            NSDeviceRGBColorSpace,
            0,
            0,
        )
    }?;

    let context = NSGraphicsContext::graphicsContextWithBitmapImageRep(&target)?;
    NSGraphicsContext::setCurrentContext(Some(&context));
    // The symbol is drawn at its natural size into a bitmap that has scale
    // times as many pixels, so the extra pixels carry real detail rather than a
    // blurred upscale.
    let destination = NSRect::new(
        NSPoint::new(0.0, 0.0),
        NSSize::new(width as f64, height as f64),
    );
    let whole = NSRect::new(NSPoint::new(0.0, 0.0), source);
    image.drawInRect_fromRect_operation_fraction(
        destination,
        whole,
        NSCompositingOperation::SourceOver,
        1.0,
    );
    context.flushGraphics();
    NSGraphicsContext::setCurrentContext(None);

    let properties: objc2::rc::Retained<
        NSDictionary<NSBitmapImageRepPropertyKey, objc2::runtime::AnyObject>,
    > = NSDictionary::new();
    // SAFETY: `target` is a valid bitmap image representation and an empty
    // property dictionary is accepted by the encoder.
    let png =
        unsafe { target.representationUsingType_properties(NSBitmapImageFileType::PNG, &properties) }?;
    Some(png.to_vec())
}

/// The macOS CoreAudio backend.
pub struct MacOsBackend {
    meters: MeterManager,
    taps: tap::TapManager,
    has_process_objects: bool,
    /// The installed change watcher, when one has been registered.
    watcher: Mutex<Option<watch::ChangeWatcher>>,
    /// Resolved channel-id -> process-object map with the time it was taken.
    channel_cache: Mutex<Option<(Instant, HashMap<String, Vec<u32>>)>>,
}

/// How long the resolved channel -> process-object map is reused.
///
/// Resolving an application re-reads and regroups the whole CoreAudio process
/// list, which is by far the most expensive part of a meter tick. Reusing the
/// map for this window keeps fast polling cheap: it is rebuilt at most once per
/// window however many sources a tick carries and however often a tick runs. A
/// level meter tolerates a process mapping that is up to this old, and an
/// explicit [`AudioBackend::refresh`] drops the cache so a deliberate
/// re-enumeration always sees fresh data.
const CHANNEL_CACHE_TTL: Duration = Duration::from_millis(1000);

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
            channel_cache: Mutex::new(None),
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
    ///
    /// An application that renders its audio through a helper but is not an audio
    /// client itself — Safari plays through its WebKit GPU helper — is appended
    /// as its own record. See [`adopt_owner`]: without it the helper would form a
    /// helper-only group, which the user interface treats as a background
    /// process and hides, so the playing application would never appear.
    fn read_processes(&self) -> Result<(Vec<SourceRecord>, Vec<u32>)> {
        let objects = coreaudio::process_object_list().map_err(|s| hal_err("list processes", s))?;
        let own = std::process::id();

        // Pids of the enumerated audio clients. An owner that appears here has a
        // record of its own and must not be adopted a second time below.
        let present: HashSet<u32> = objects
            .iter()
            .filter_map(|&object| coreaudio::process_pid(object).ok())
            .collect();

        // Owners that render audio through a helper without being audio clients
        // themselves, keyed by pid so one application is adopted once.
        let mut adopted: HashMap<u32, apps::AppMeta> = HashMap::new();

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

            if let Some(owner) = owner_pid {
                if !present.contains(&owner) {
                    adopt_owner(&mut adopted, owner);
                }
            }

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

        // Append one record per adopted owner: the application's real identity,
        // name and icon, classified as a primary source so the helper that
        // follows its responsible pid lands in an application group. It has no
        // CoreAudio object of its own, so the sentinel handle keeps `handles`
        // parallel to `records` while resolving to no tap target.
        for (owner_pid, meta) in adopted {
            records.push(SourceRecord {
                pid: owner_pid,
                parent_pid: None,
                owner_pid: None,
                app_identity: meta.bundle_id.filter(|bundle| !bundle.is_empty()),
                install_root: meta.bundle_path,
                executable: meta.executable,
                process_name: None,
                session_id: None,
                display_name: meta.localized_name.filter(|name| !name.is_empty()),
                icon: meta.icon,
                is_outputting: false,
                class: RecordClass::Primary,
            });
            handles.push(coreaudio::kAudioObjectUnknown);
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
    ///
    /// The same mapping already backs metering, so a control write reuses the
    /// one a recent meter tick built instead of regrouping the whole process
    /// list on every click, which a per-application boost would otherwise pay on
    /// top of starting the render path.
    fn resolve_objects(&self, id: &str) -> Result<Vec<u32>> {
        self.channel_objects()?
            .get(id)
            .cloned()
            .ok_or_else(|| EuterpeError::NotFound(format!("process {id}")))
    }

    /// Every application channel id mapped to its CoreAudio process objects, as
    /// of at most [`CHANNEL_CACHE_TTL`] ago.
    ///
    /// One meter tick that covers many applications resolves them all from this
    /// single map instead of re-grouping the process list per application, and a
    /// tick that arrives inside the cache window pays nothing at all.
    fn channel_objects(&self) -> Result<HashMap<String, Vec<u32>>> {
        let mut slot = self.channel_cache.lock();
        if let Some((taken, map)) = slot.as_ref() {
            if taken.elapsed() < CHANNEL_CACHE_TTL {
                return Ok(map.clone());
            }
        }
        let (_records, handles, groups) = self.groups()?;
        let map: HashMap<String, Vec<u32>> = groups
            .iter()
            .map(|group| {
                let objects = group
                    .members
                    .iter()
                    .map(|&index| handles[index])
                    // An adopted owner has no CoreAudio object of its own; the
                    // sentinel is skipped so it never becomes a tap target.
                    .filter(|&object| object != coreaudio::kAudioObjectUnknown)
                    .collect();
                (group.channel_id(Platform::MacOs), objects)
            })
            .collect();
        *slot = Some((Instant::now(), map.clone()));
        Ok(map)
    }

    /// Level of one application, through its resolved CoreAudio process
    /// objects.
    ///
    /// `objects` is `None` when the process objects could not be resolved; that
    /// is reported as "unavailable" rather than as silence.
    fn application_level(&self, id: &str, objects: Option<&[u32]>) -> MeterReading {
        let Some(objects) = objects else {
            return MeterReading::status(MeterStatus::Unavailable);
        };
        if self
            .taps
            .ensure_monitor(id, tap::TapSource::Processes(objects.to_vec()))
            .is_err()
        {
            return MeterReading::status(MeterStatus::NoPermission);
        }
        match self.taps.level(id) {
            Some(level) => MeterReading::ok(level),
            None => MeterReading::status(MeterStatus::Unavailable),
        }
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
        notes.push(
            "A wireless endpoint (Bluetooth or Apple Continuity) is only brought up when the user asks for it: EUTERPE opens a real capture stream, which is what makes the operating system establish the link, and then selects the endpoint as the system default.".into(),
        );
        Capabilities {
            backend: "macos-coreaudio".into(),
            version: env!("CARGO_PKG_VERSION").into(),
            master_volume: true,
            device_volume: true,
            device_mute: true,
            default_device_switch: true,
            // The HAL lets EUTERPE open a wireless endpoint itself, which is
            // what makes macOS establish a Bluetooth or Continuity connection.
            wireless_connect: true,
            process_enumeration: self.has_process_objects,
            per_process_volume: self.has_process_objects,
            per_process_mute: self.has_process_objects,
            // The Process Tap render path applies an arbitrary per-process gain,
            // so it can boost above unity as well as attenuate.
            volume_boost: self.has_process_objects,
            // CoreAudio exposes no per-process output routing without
            // redirecting the whole system default, so it stays `false` here.
            per_process_routing: false,
            // AppKit's `NSRunningApplication` can raise another application's
            // window, which the panel offers as a click on the application icon.
            process_activation: true,
            input_metering: true,
            output_metering: self.has_process_objects,
            notes,
        }
    }

    fn refresh(&self) -> Result<()> {
        // The HAL is queried live on every call, so there is no cache to drop
        // but the one above: a caller that asks for a refresh wants the next
        // meter tick to see the re-enumerated processes too.
        *self.channel_cache.lock() = None;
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
            // Wireless endpoints (classic and LE Bluetooth plus Apple
            // Continuity capture, which is how a connected iPhone or iPad
            // exposes its microphone) are surfaced under "Connected devices"
            // rather than the external device list.
            let is_bluetooth = transport == kAudioDeviceTransportTypeBluetooth
                || transport == kAudioDeviceTransportTypeBluetoothLE
                || transport == kAudioDeviceTransportTypeContinuityCapture
                || transport == kAudioDeviceTransportTypeContinuityCaptureWireless;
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
                    is_bluetooth,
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

    fn connect_device(&self, direction: Direction, id: &DeviceId) -> Result<()> {
        let (object, name) = self.resolve_device(id)?;
        // Opening a real capture stream is what makes macOS bring a wireless
        // input endpoint up: the HAL starts the transport, which establishes
        // the Bluetooth or Apple Continuity connection. The stream stays open,
        // so the link the user asked for stays up. An output endpoint has no
        // capture path; there, selecting it as the system default is what
        // routes audio to it and triggers the connection.
        if direction == Direction::Input {
            let _ = self.meters.ensure(id, &name, direction);
        }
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

    /// Raise and focus an application's window through AppKit.
    ///
    /// The channel id addresses a logical application, so the group's members
    /// are tried until one activates: the representative member (a user-facing
    /// process whenever the group has one) first, so the main application is
    /// raised rather than a helper. A group AppKit refuses to activate — a
    /// background-only agent, or a group whose processes AppKit does not track —
    /// reports an honest error instead of pretending the window came forward.
    fn activate_process(&self, id: &str) -> Result<()> {
        let (records, _handles, groups) = self.groups()?;
        let group = groups
            .iter()
            .find(|group| group.channel_id(Platform::MacOs) == id)
            .ok_or_else(|| EuterpeError::NotFound(format!("process {id}")))?;

        let representative = group.representative(&records);
        let ordered = std::iter::once(representative).chain(
            group
                .members
                .iter()
                .copied()
                .filter(|&index| index != representative),
        );

        if ordered
            .into_iter()
            .any(|index| apps::activate(records[index].pid))
        {
            return Ok(());
        }

        Err(EuterpeError::backend(
            "AppKit declined to activate this application",
        ))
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
                // Resolve through the shared cache so a burst of per-source
                // calls stays as cheap as one batched call.
                let objects = self
                    .channel_objects()
                    .ok()
                    .and_then(|mut map| map.remove(id));
                Ok(self.application_level(id, objects.as_deref()))
            }
            // Endpoints keep using the capture-based meter.
            ChannelId::LocalDevice(device) => self.meter(&device.id, device.direction),
            _ => Ok(MeterReading::status(MeterStatus::Unsupported)),
        }
    }

    /// Batch version of [`AudioBackend::meter_source`].
    ///
    /// Every application source is served from one process enumeration (see
    /// [`MacOsBackend::channel_objects`]), so a tick that meters many
    /// applications costs the same as a tick that meters one.
    fn meter_many(&self, sources: &[ChannelId]) -> Result<Vec<MeterReading>> {
        let mut objects: Option<HashMap<String, Vec<u32>>> = None;
        let mut readings = Vec::with_capacity(sources.len());
        for source in sources {
            let reading = match source {
                ChannelId::LocalApplication(id) if self.has_process_objects => {
                    if objects.is_none() {
                        objects = self.channel_objects().ok();
                    }
                    let resolved = objects.as_ref().and_then(|map| map.get(id));
                    self.application_level(id, resolved.map(Vec::as_slice))
                }
                other => self.meter_source(other)?,
            };
            readings.push(reading);
        }
        Ok(readings)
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
            // Nothing is installed. Installing is possible whenever this build
            // can fetch the driver package; the user is asked explicitly, the
            // device is never installed on its own.
            let installable = crate::virtual_device::supported();
            return VirtualDeviceStatus {
                state: if installable {
                    VirtualDeviceState::InstallAvailable
                } else {
                    VirtualDeviceState::NotInstalled
                },
                device_ids: Vec::new(),
                install_supported: installable,
                supported_targets: crate::virtual_device::supported_targets(),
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
            supported_targets: crate::virtual_device::supported_targets(),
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

/// Adopt an owner that renders audio through a helper without being an audio
/// client itself.
///
/// This is what makes Safari appear while it plays: the WebKit GPU helper holds
/// the output stream and reports Safari as its responsible pid, but Safari's own
/// process never opens one, so it is absent from the CoreAudio process list. The
/// adopted owner is appended as a primary record, so the helper folds into a
/// real application group instead of a helper-only one.
///
/// Only a genuine user-facing application — AppKit's regular or accessory policy
/// — with a usable identity is adopted. A daemon, an XPC service, a
/// helper-named bundle or a process AppKit does not track is left alone, so
/// adoption cannot invent a stray or duplicate application.
fn adopt_owner(adopted: &mut HashMap<u32, apps::AppMeta>, pid: u32) {
    if adopted.contains_key(&pid) {
        return;
    }
    let Some(meta) = apps::meta(pid) else {
        return;
    };
    if is_adoptable_owner(&meta) {
        adopted.insert(pid, meta);
    }
}

/// Whether an absent owner is a real application worth adopting.
///
/// The decision is separated from [`adopt_owner`] so it can be reasoned about
/// and tested without a running process.
fn is_adoptable_owner(meta: &apps::AppMeta) -> bool {
    let user_facing = matches!(
        meta.activation,
        Some(apps::Activation::Regular) | Some(apps::Activation::Accessory)
    );
    let named = !is_helper_name(meta.bundle_id.as_deref(), meta.executable.as_deref());
    let identified = meta
        .bundle_id
        .as_deref()
        .is_some_and(|bundle| !bundle.is_empty())
        || meta.bundle_path.is_some();
    user_facing && named && identified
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

    #[test]
    fn adopts_the_application_behind_an_audio_helper() {
        // Safari: a regular application whose audio is rendered by its WebKit
        // helper. It is not an audio client itself, so it must be adopted.
        let meta = meta_with(
            apps::Activation::Regular,
            "/Applications/Safari.app/Contents/MacOS/Safari",
        );
        assert!(is_adoptable_owner(&meta));

        // A menu bar application is user facing too.
        let accessory = meta_with(
            apps::Activation::Accessory,
            "/Applications/Example.app/Contents/MacOS/Example",
        );
        assert!(is_adoptable_owner(&accessory));
    }

    #[test]
    fn never_adopts_background_processes() {
        let prohibited = meta_with(
            apps::Activation::Prohibited,
            "/Applications/Example.app/Contents/MacOS/Example",
        );
        assert!(!is_adoptable_owner(&prohibited));

        // An untracked activation is not a user-facing application either.
        let mut unknown = meta_with(
            apps::Activation::Regular,
            "/Applications/Example.app/Contents/MacOS/Example",
        );
        unknown.activation = None;
        assert!(!is_adoptable_owner(&unknown));
    }

    #[test]
    fn never_adopts_a_helper_or_an_identityless_process() {
        // An owner that is itself named like a helper must not become an app.
        let mut helper = meta_with(
            apps::Activation::Accessory,
            "/Applications/Example.app/Contents/XPCServices/thing.xpc",
        );
        helper.bundle_id = Some("com.vendor.Thing.helper".into());
        assert!(!is_adoptable_owner(&helper));

        // Without any identity there is nothing to group an application under.
        let mut anonymous = meta_with(
            apps::Activation::Regular,
            "/Applications/Example.app/Contents/MacOS/Example",
        );
        anonymous.bundle_id = None;
        anonymous.bundle_path = None;
        assert!(!is_adoptable_owner(&anonymous));
    }
}
