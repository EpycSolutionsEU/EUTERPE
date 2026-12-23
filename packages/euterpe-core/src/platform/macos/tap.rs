//! Per-application volume/mute and live level metering built on Core Audio
//! Process Taps.
//!
//! The HAL exposes no per-process volume or mute property, so per-application
//! control is realised the way macOS 14.2 intends:
//!
//! 1. A [`CATapDescription`] selects the processes to tap and is turned into a
//!    Process Tap via `AudioHardwareCreateProcessTap`.
//! 2. A private aggregate device is created that contains the tap.
//! 3. A device IOProc on that aggregate reads the tapped audio.
//!
//! Two session modes share that machinery:
//!
//! * [`Mode::Render`] replaces the process's own output: the tap is created with
//!   [`CATapMuteBehavior::MutedWhenTapped`] and the aggregate *also* contains
//!   the current default output device, so the callback can re-render the tapped
//!   audio at a per-process gain. That gain is the volume; zero is mute.
//! * [`Mode::Monitor`] only measures: the tap is created with
//!   [`CATapMuteBehavior::Unmuted`] and the aggregate contains nothing but the
//!   tap, so the original signal keeps playing untouched and the callback merely
//!   reports the level.
//!
//! `MutedWhenTapped` is deliberate: the original signal keeps playing until this
//! engine actually reads the tap, so a failed start never leaves a process
//! silenced without a working render path. A render session therefore *upgrades*
//! a monitor session rather than muting blindly.

use std::collections::HashSet;
use std::ffi::c_void;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

use core_foundation::array::CFArray;
use core_foundation::base::{CFType, TCFType};
use core_foundation::boolean::CFBoolean;
use core_foundation::dictionary::CFDictionary;
use core_foundation::string::CFString;
use objc2::AllocAnyThread;
use objc2_core_audio::{CATapDescription, CATapMuteBehavior};
use objc2_foundation::{NSArray, NSNumber, NSString};
use parking_lot::Mutex;

use crate::audio::backend::checked_process_volume;
use crate::audio::types::MeterLevel;
use crate::error::{EuterpeError, Result};

use super::coreaudio;
use super::coreaudio::{AudioBufferList, AudioDeviceIOProc, kAudioObjectPropertyScopeOutput};

/// Upper bound on channels handled per IO cycle; fixed arrays keep the render
/// callback allocation free.
const MAX_CHANNELS: usize = 64;

/// Reserved key of the whole-system monitor session.
pub const SYSTEM_KEY: &str = "@system";

/// UID prefix of the private aggregate devices EUTERPE creates for its own
/// process taps. These devices are internal plumbing: they carry tapped audio
/// for metering and per-process gain, are never a real user-facing endpoint and
/// must be hidden from the device list and the mixer.
pub const AGGREGATE_UID_PREFIX: &str = "com.euterpe.tap.";

/// Maximum number of concurrent passive monitors. Beyond this the least
/// recently used monitor is torn down, so metering a long list of applications
/// can never grow the number of aggregate devices without bound.
const MAX_MONITORS: usize = 12;

/// What a session taps.
#[derive(Debug, Clone)]
pub enum TapSource {
    /// One application, addressed through its CoreAudio process objects.
    Processes(Vec<u32>),
    /// The whole system output, excluding this process.
    System,
}

/// How a session interacts with the original signal.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Mode {
    /// Re-renders the tapped audio with a per-process gain.
    Render,
    /// Passively measures the tapped audio; the original is untouched.
    Monitor,
}

/// A lock-free level cell written by the real-time callback.
///
/// Atomics are used rather than a mutex so the audio thread never blocks on the
/// UI thread reading a meter.
struct AtomicLevel {
    peak: AtomicU32,
    rms: AtomicU32,
}

impl AtomicLevel {
    fn new() -> Self {
        AtomicLevel {
            peak: AtomicU32::new(0),
            rms: AtomicU32::new(0),
        }
    }

    /// Apply fast attack / slow release smoothing and publish the result.
    fn update(&self, reading: MeterLevel) {
        let previous_peak = f32::from_bits(self.peak.load(Ordering::Relaxed));
        let previous_rms = f32::from_bits(self.rms.load(Ordering::Relaxed));
        let peak = if reading.peak > previous_peak {
            reading.peak
        } else {
            previous_peak * 0.82 + reading.peak * 0.18
        };
        let rms = previous_rms * 0.6 + reading.rms * 0.4;
        self.peak.store(peak.to_bits(), Ordering::Relaxed);
        self.rms.store(rms.to_bits(), Ordering::Relaxed);
    }

    fn load(&self) -> MeterLevel {
        MeterLevel {
            peak: f32::from_bits(self.peak.load(Ordering::Relaxed)),
            rms: f32::from_bits(self.rms.load(Ordering::Relaxed)),
        }
    }
}

/// State shared with the real-time callback.
struct CallbackState {
    /// Effective gain for render sessions (stored as `f32` bits).
    gain: AtomicU32,
    /// Live level written by every session kind.
    level: Arc<AtomicLevel>,
    /// True when the callback must also write the output.
    render: bool,
}

/// The effective gain for a `(volume, muted)` pair.
fn gain_bits(volume: f32, muted: bool) -> u32 {
    let gain = if muted { 0.0 } else { volume };
    gain.to_bits()
}

/// One live tap session.
struct Session {
    mode: Mode,
    /// The Process Tap object id.
    tap: u32,
    /// The private aggregate device that carries the tap.
    aggregate: u32,
    /// Shared with the render callback.
    state: Arc<CallbackState>,
    /// Last volume requested by the user.
    volume: f32,
    /// Last mute state requested by the user.
    muted: bool,
    /// Monotonic tick of the last access, used to evict stale monitors.
    last_used: u64,
}

/// Owns the per-application tap sessions and their HAL resources.
pub struct TapManager {
    sessions: Mutex<State>,
}

struct State {
    sessions: std::collections::HashMap<String, Session>,
    clock: u64,
}

impl TapManager {
    /// Create an empty manager. No HAL resources are allocated until a source is
    /// actually controlled or metered.
    pub fn new() -> Self {
        TapManager {
            sessions: Mutex::new(State {
                sessions: std::collections::HashMap::new(),
                clock: 0,
            }),
        }
    }

    /// The `(volume, muted)` currently applied to a source, if it is renderable.
    pub fn state(&self, key: &str) -> Option<(f32, bool)> {
        self.sessions
            .lock()
            .sessions
            .get(key)
            .filter(|session| session.mode == Mode::Render)
            .map(|session| (session.volume, session.muted))
    }

    /// Apply a per-application volume, creating or upgrading the session.
    ///
    /// The render path applies an arbitrary gain, so a volume above unity is a
    /// genuine boost, not a clamped no-op.
    pub fn set_volume(&self, key: &str, source: TapSource, volume: f32) -> Result<()> {
        let volume = checked_process_volume(volume, true)?;
        let mut guard = self.sessions.lock();
        let clock = next_tick(&mut guard);

        if let Some(session) = guard.sessions.get_mut(key) {
            session.volume = volume;
            session.last_used = clock;
            if session.mode == Mode::Render {
                session
                    .state
                    .gain
                    .store(gain_bits(volume, session.muted), Ordering::Relaxed);
                return Ok(());
            }
            // A monitor session must become a render session to apply gain.
            let muted = session.muted;
            let replaced = std::mem::replace(
                session,
                create_session(key, source, Mode::Render, volume, muted)?,
            );
            destroy_session(&replaced);
            return Ok(());
        }

        if volume == 1.0 {
            // The default is unity gain, so there is nothing to render. Start
            // the engine only when the process is attenuated or boosted.
            return Ok(());
        }
        let session = create_session(key, source, Mode::Render, volume, false)?;
        guard.sessions.insert(key.to_string(), session);
        Ok(())
    }

    /// Apply a per-application mute, creating or upgrading the session.
    pub fn set_muted(&self, key: &str, source: TapSource, muted: bool) -> Result<()> {
        let mut guard = self.sessions.lock();
        let clock = next_tick(&mut guard);

        if let Some(session) = guard.sessions.get_mut(key) {
            session.muted = muted;
            session.last_used = clock;
            if session.mode == Mode::Render {
                session
                    .state
                    .gain
                    .store(gain_bits(session.volume, muted), Ordering::Relaxed);
                return Ok(());
            }
            let volume = session.volume;
            let replaced = std::mem::replace(
                session,
                create_session(key, source, Mode::Render, volume, muted)?,
            );
            destroy_session(&replaced);
            return Ok(());
        }

        if !muted {
            return Ok(());
        }
        let session = create_session(key, source, Mode::Render, 1.0, true)?;
        guard.sessions.insert(key.to_string(), session);
        Ok(())
    }

    /// Ensure a passive level monitor exists for a source.
    ///
    /// A render session already carries the audio, so it doubles as the monitor;
    /// otherwise a tap-only aggregate is created. Beyond [`MAX_MONITORS`] the
    /// least recently used monitor is released.
    pub fn ensure_monitor(&self, key: &str, source: TapSource) -> Result<()> {
        let mut guard = self.sessions.lock();
        let clock = next_tick(&mut guard);

        if let Some(session) = guard.sessions.get_mut(key) {
            session.last_used = clock;
            return Ok(());
        }
        let session = create_session(key, source, Mode::Monitor, 1.0, false)?;
        guard.sessions.insert(key.to_string(), session);
        evict_stale_monitors(&mut guard);
        Ok(())
    }

    /// The current level of a session, if one exists.
    pub fn level(&self, key: &str) -> Option<MeterLevel> {
        self.sessions
            .lock()
            .sessions
            .get(key)
            .map(|session| session.state.level.load())
    }

    /// Drop every passive monitor whose key is not in `keep`.
    ///
    /// Render sessions are always kept: they carry audio the user asked to
    /// control, so releasing them would change what they can hear.
    pub fn retain_monitors(&self, keep: &HashSet<String>) {
        let mut guard = self.sessions.lock();
        let stale: Vec<String> = guard
            .sessions
            .iter()
            .filter(|(key, session)| {
                session.mode == Mode::Monitor && key.as_str() != SYSTEM_KEY && !keep.contains(*key)
            })
            .map(|(key, _)| key.clone())
            .collect();
        for key in stale {
            if let Some(session) = guard.sessions.remove(&key) {
                destroy_session(&session);
            }
        }
    }

    /// Destroy every session, restoring the affected processes to their
    /// untouched signal path.
    pub fn clear(&self) {
        let sessions: Vec<Session> = {
            let mut guard = self.sessions.lock();
            guard.sessions.drain().map(|(_, session)| session).collect()
        };
        for session in &sessions {
            destroy_session(session);
        }
    }
}

impl Default for TapManager {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for TapManager {
    fn drop(&mut self) {
        self.clear();
    }
}

/// Advance the access clock and return the new value.
fn next_tick(state: &mut State) -> u64 {
    state.clock = state.clock.wrapping_add(1);
    state.clock
}

/// Release the least recently used passive monitors beyond [`MAX_MONITORS`].
fn evict_stale_monitors(state: &mut State) {
    loop {
        let monitors: Vec<(String, u64)> = state
            .sessions
            .iter()
            .filter(|(key, session)| {
                session.mode == Mode::Monitor && key.as_str() != SYSTEM_KEY
            })
            .map(|(key, session)| (key.clone(), session.last_used))
            .collect();
        if monitors.len() <= MAX_MONITORS {
            return;
        }
        let Some((victim, _)) = monitors.into_iter().min_by_key(|(_, used)| *used) else {
            return;
        };
        if let Some(session) = state.sessions.remove(&victim) {
            destroy_session(&session);
        }
    }
}

/// Build a tap + aggregate device + IOProc for one source.
///
/// On any failure the partially built HAL objects are torn down so a process is
/// never left silenced without a working render path.
fn create_session(
    key: &str,
    source: TapSource,
    mode: Mode,
    volume: f32,
    muted: bool,
) -> Result<Session> {
    let state = Arc::new(CallbackState {
        gain: AtomicU32::new(gain_bits(volume, muted)),
        level: Arc::new(AtomicLevel::new()),
        render: mode == Mode::Render,
    });
    let tap = create_tap(key, &source, mode)?;

    match build_aggregate(key, tap, mode, &state) {
        Ok(aggregate) => Ok(Session {
            mode,
            tap,
            aggregate,
            state,
            volume,
            muted,
            last_used: 0,
        }),
        Err(err) => {
            let _ = coreaudio::destroy_process_tap(tap);
            Err(err)
        }
    }
}

/// Create the private aggregate device and start the IOProc on it.
fn build_aggregate(
    key: &str,
    tap: u32,
    mode: Mode,
    state: &Arc<CallbackState>,
) -> Result<u32> {
    let tap_uid = coreaudio::tap_uid(tap).map_err(|s| tap_err("read tap uid", s))?;
    let aggregate_uid = format!(
        "{}{}.{}",
        AGGREGATE_UID_PREFIX,
        sanitize_uid(key),
        uuid::Uuid::new_v4()
    );

    let description = match mode {
        Mode::Render => {
            let main = coreaudio::default_device(kAudioObjectPropertyScopeOutput)
                .map_err(|s| tap_err("read default output device", s))?;
            let main_uid =
                coreaudio::device_uid(main).map_err(|s| tap_err("read output device uid", s))?;
            let name = format!("EUTERPE Render ({key})");
            render_aggregate_description(&aggregate_uid, &name, &tap_uid, &main_uid)
        }
        Mode::Monitor => {
            let name = format!("EUTERPE Monitor ({key})");
            monitor_aggregate_description(&aggregate_uid, &name, &tap_uid)
        }
    };
    let description_ref = description.as_concrete_TypeRef() as *const c_void;

    let aggregate = coreaudio::create_aggregate_device(description_ref)
        .map_err(|s| tap_err("create aggregate device", s))?;

    // The callback reads the state out of the Arc kept alive by the session; the
    // pointer stays valid until the IOProc is removed again.
    let client_data = Arc::as_ptr(state) as *const c_void as *mut c_void;

    let started = (|| -> Result<()> {
        coreaudio::device_add_io_proc(aggregate, DEVICE_IO_PROC, client_data)
            .map_err(|s| tap_err("add ioproc", s))?;
        coreaudio::device_start(aggregate, DEVICE_IO_PROC)
            .map_err(|s| tap_err("start aggregate device", s))?;
        Ok(())
    })();

    match started {
        Ok(()) => Ok(aggregate),
        Err(err) => {
            let _ = coreaudio::device_remove_io_proc(aggregate, DEVICE_IO_PROC);
            let _ = coreaudio::destroy_aggregate_device(aggregate);
            Err(err)
        }
    }
}

/// Release every HAL object owned by a session, in reverse creation order.
fn destroy_session(session: &Session) {
    let _ = coreaudio::device_stop(session.aggregate, DEVICE_IO_PROC);
    let _ = coreaudio::device_remove_io_proc(session.aggregate, DEVICE_IO_PROC);
    let _ = coreaudio::destroy_aggregate_device(session.aggregate);
    let _ = coreaudio::destroy_process_tap(session.tap);
}

/// Create a Process Tap for a source with the mute behaviour of a mode.
fn create_tap(key: &str, source: &TapSource, mode: Mode) -> Result<u32> {
    let label = format!("EUTERPE tap ({key})");

    // SAFETY: the description is a fresh allocation that is fully configured
    // below before it is handed to the HAL.
    let description = unsafe {
        match source {
            TapSource::Processes(objects) => {
                let numbers: Vec<_> = objects
                    .iter()
                    .map(|object| NSNumber::numberWithUnsignedInt(*object))
                    .collect();
                let processes = NSArray::from_retained_slice(&numbers);
                CATapDescription::initStereoMixdownOfProcesses(CATapDescription::alloc(), &processes)
            }
            TapSource::System => {
                let excluded = self_process_objects();
                let numbers: Vec<_> = excluded
                    .iter()
                    .map(|object| NSNumber::numberWithUnsignedInt(*object))
                    .collect();
                let processes = NSArray::from_retained_slice(&numbers);
                CATapDescription::initStereoGlobalTapButExcludeProcesses(
                    CATapDescription::alloc(),
                    &processes,
                )
            }
        }
    };
    let name = NSString::from_str(&label);
    let behavior = match mode {
        // The original keeps playing until this engine reads the tap.
        Mode::Render => CATapMuteBehavior::MutedWhenTapped,
        // Passive metering must never alter what the user hears.
        Mode::Monitor => CATapMuteBehavior::Unmuted,
    };
    unsafe {
        description.setName(&name);
        description.setPrivate(true);
        description.setMuteBehavior(behavior);
    }

    let raw = &*description as *const CATapDescription as *const c_void;
    coreaudio::create_process_tap(raw).map_err(|s| tap_err("create process tap", s))
}

/// CoreAudio process objects belonging to this process, excluded from the
/// system tap so EUTERPE never measures its own output.
fn self_process_objects() -> Vec<u32> {
    let Ok(objects) = coreaudio::process_object_list() else {
        return Vec::new();
    };
    let own = std::process::id();
    objects
        .into_iter()
        .filter(|object| coreaudio::process_pid(*object).map(|pid| pid == own).unwrap_or(false))
        .collect()
}

/// A UID-safe rendering of a session key (bundle ids contain dots, which is
/// fine, but process keys contain characters that are not).
fn sanitize_uid(key: &str) -> String {
    key.chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '.' || c == '-' { c } else { '_' })
        .collect()
}

/// Build an aggregate description that re-renders the tap into the default
/// output device (render sessions).
fn render_aggregate_description(
    uid: &str,
    name: &str,
    tap_uid: &str,
    main_uid: &str,
) -> CFDictionary<CFString, CFType> {
    let sub_device = CFDictionary::from_CFType_pairs(&[(
        CFString::new("uid"),
        CFString::new(main_uid).into_CFType(),
    )]);
    let tap_entry = tap_entry(tap_uid);
    let sub_devices = CFArray::from_CFTypes(&[sub_device]);
    let taps = CFArray::from_CFTypes(&[tap_entry]);

    let pairs: Vec<(CFString, CFType)> = vec![
        (CFString::new("uid"), CFString::new(uid).into_CFType()),
        (CFString::new("name"), CFString::new(name).into_CFType()),
        (CFString::new("private"), CFBoolean::true_value().into_CFType()),
        (CFString::new("tapautostart"), CFBoolean::true_value().into_CFType()),
        (CFString::new("master"), CFString::new(main_uid).into_CFType()),
        (CFString::new("subdevices"), sub_devices.into_CFType()),
        (CFString::new("taps"), taps.into_CFType()),
    ];
    CFDictionary::from_CFType_pairs(&pairs)
}

/// Build an aggregate description that contains nothing but the tap, so a
/// passive monitor neither drives nor duplicates the real output device.
fn monitor_aggregate_description(uid: &str, name: &str, tap_uid: &str) -> CFDictionary<CFString, CFType> {
    let taps = CFArray::from_CFTypes(&[tap_entry(tap_uid)]);
    let pairs: Vec<(CFString, CFType)> = vec![
        (CFString::new("uid"), CFString::new(uid).into_CFType()),
        (CFString::new("name"), CFString::new(name).into_CFType()),
        (CFString::new("private"), CFBoolean::true_value().into_CFType()),
        (CFString::new("tapautostart"), CFBoolean::true_value().into_CFType()),
        (CFString::new("stacked"), CFBoolean::false_value().into_CFType()),
        (CFString::new("subdevices"), CFArray::<CFType>::from_CFTypes(&[]).into_CFType()),
        (CFString::new("taps"), taps.into_CFType()),
    ];
    CFDictionary::from_CFType_pairs(&pairs)
}

/// One sub-tap entry with drift compensation enabled.
fn tap_entry(tap_uid: &str) -> CFDictionary<CFString, CFType> {
    CFDictionary::from_CFType_pairs(&[
        (CFString::new("uid"), CFString::new(tap_uid).into_CFType()),
        (CFString::new("drift"), CFBoolean::true_value().into_CFType()),
    ])
}

fn tap_err(context: &str, status: i32) -> EuterpeError {
    EuterpeError::Backend(format!("{context} failed (OSStatus {status})"))
}

/// A view of a single (possibly interleaved) channel inside an `AudioBufferList`.
#[derive(Clone, Copy)]
struct ChannelRef {
    data: *mut f32,
    /// Distance in samples between two consecutive frames of this channel.
    stride: usize,
    /// Number of frames available.
    frames: usize,
}

impl ChannelRef {
    const EMPTY: ChannelRef = ChannelRef {
        data: std::ptr::null_mut(),
        stride: 0,
        frames: 0,
    };

    /// # Safety
    /// `frame` must be `< self.frames`.
    unsafe fn read(&self, frame: usize) -> f32 {
        *self.data.add(frame * self.stride)
    }

    /// # Safety
    /// `frame` must be `< self.frames`.
    unsafe fn write(&self, frame: usize, value: f32) {
        *self.data.add(frame * self.stride) = value;
    }
}

/// Flatten an `AudioBufferList` into per-channel views, splitting interleaved
/// buffers by their channel count.
///
/// # Safety
/// `list` must point to a valid, fully populated `AudioBufferList`.
unsafe fn collect_channels(
    list: &AudioBufferList,
    out: &mut [ChannelRef; MAX_CHANNELS],
    len: &mut usize,
) {
    let buffers = list.m_number_buffers as usize;
    for index in 0..buffers {
        if *len >= MAX_CHANNELS {
            break;
        }
        let buffer = list.buffer(index);
        let channels = buffer.m_number_channels as usize;
        if channels == 0 || buffer.m_data.is_null() {
            continue;
        }
        let frames = buffer.m_data_byte_size as usize / (std::mem::size_of::<f32>() * channels);
        let base = buffer.m_data as *mut f32;
        for channel in 0..channels {
            if *len >= MAX_CHANNELS {
                break;
            }
            out[*len] = ChannelRef {
                data: base.add(channel),
                stride: channels,
                frames,
            };
            *len += 1;
        }
    }
}

/// Peak and RMS across every channel of a capture, scaled by a gain.
///
/// # Safety
/// Every channel must reference valid, readable memory.
unsafe fn measure(channels: &[ChannelRef], gain: f32) -> MeterLevel {
    let mut peak = 0.0f32;
    let mut sum_sq = 0.0f64;
    let mut count = 0usize;
    for channel in channels {
        for frame in 0..channel.frames {
            let sample = channel.read(frame) * gain;
            let magnitude = sample.abs();
            if magnitude > peak {
                peak = magnitude;
            }
            sum_sq += (sample as f64) * (sample as f64);
            count += 1;
        }
    }
    let rms = if count == 0 {
        0.0
    } else {
        (sum_sq / count as f64).sqrt() as f32
    };
    MeterLevel { peak, rms }
}

/// The device IOProc shared by render and monitor sessions.
///
/// It must not allocate or lock, so it reads the shared gain atomically, copies
/// samples through stack-resident channel views and publishes the level through
/// atomics.
unsafe extern "C" fn device_io_proc(
    _device: u32,
    _now: *const c_void,
    input: *const AudioBufferList,
    _input_time: *const c_void,
    output: *mut AudioBufferList,
    _output_time: *const c_void,
    client_data: *mut c_void,
) -> i32 {
    if input.is_null() || client_data.is_null() {
        return 0;
    }
    let state = &*(client_data as *const CallbackState);

    let input = &*input;
    let mut source: [ChannelRef; MAX_CHANNELS] = [ChannelRef::EMPTY; MAX_CHANNELS];
    let mut source_len = 0usize;
    collect_channels(input, &mut source, &mut source_len);
    if source_len == 0 {
        return 0;
    }

    // A render session multiplies the tapped audio by its gain, so the audible
    // level is the tapped level scaled by that gain; a monitor session leaves
    // the signal untouched. Measuring the scaled level keeps the meter in step
    // with the fader (post-fader) instead of reporting the pre-gain source.
    let gain = if state.render {
        f32::from_bits(state.gain.load(Ordering::Relaxed))
    } else {
        1.0
    };
    state.level.update(measure(&source[..source_len], gain));

    if !state.render || output.is_null() {
        return 0;
    }

    let output = &mut *output;
    let mut sink: [ChannelRef; MAX_CHANNELS] = [ChannelRef::EMPTY; MAX_CHANNELS];
    let mut sink_len = 0usize;
    collect_channels(output, &mut sink, &mut sink_len);
    if sink_len == 0 {
        return 0;
    }

    for (index, out_channel) in sink[..sink_len].iter().enumerate() {
        let in_channel = &source[index % source_len];
        let frames = out_channel.frames.min(in_channel.frames);
        for frame in 0..frames {
            out_channel.write(frame, in_channel.read(frame) * gain);
        }
        // Silence the tail so no stale samples from the zeroed buffer leak.
        for frame in frames..out_channel.frames {
            out_channel.write(frame, 0.0);
        }
    }
    0
}

/// Stable function pointer used both to register and to start/stop the IOProc.
const DEVICE_IO_PROC: AudioDeviceIOProc = device_io_proc;
