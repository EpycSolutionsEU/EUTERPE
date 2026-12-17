//! Windows audio control backend built on WASAPI and the Core Audio session
//! APIs.
//!
//! Confirmed mechanisms used here:
//! * `IMMDeviceEnumerator` for endpoint enumeration and defaults,
//! * `IAudioEndpointVolume` for endpoint (and system) volume + mute,
//! * `IAudioSessionManager2` / `IAudioSessionEnumerator` /
//!   `IAudioSessionControl2` for per-application session enumeration,
//! * `ISimpleAudioVolume` for genuine per-application volume and mute.
//!
//! Windows has no supported public API to change the *system default device*
//! (that lives in the undocumented `IPolicyConfig`), so
//! `default_device_switch` is reported as `false` rather than faked.
//!
//! All COM work runs on a dedicated multi-threaded-apartment thread (see
//! [`ComWorker`]). The process main thread must stay in a single-threaded
//! apartment, because WebView2 — which hosts the Tauri window — can only be
//! created on an STA thread.

use std::sync::Arc;
use std::sync::mpsc::{self, Sender};

use parking_lot::Mutex;
use windows::Win32::Devices::FunctionDiscovery::PKEY_Device_FriendlyName;
use windows::Win32::Foundation::{CloseHandle, RPC_E_CHANGED_MODE, S_OK};
use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
use windows::Win32::Media::Audio::{
    AudioSessionStateActive, DEVICE_STATE_ACTIVE, EDataFlow, IAudioClient, IAudioSessionControl2,
    IAudioSessionEnumerator, IAudioSessionManager2, IMMDevice, IMMDeviceEnumerator,
    ISimpleAudioVolume, MMDeviceEnumerator, eCapture, eMultimedia, eRender,
};
use windows::Win32::System::Com::StructuredStorage::{
    PropVariantClear, PropVariantToStringAlloc,
};
use windows::Win32::System::Com::{
    CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree,
    CoUninitialize, STGM_READ,
};
use windows::Win32::System::Threading::{
    OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
};
use windows::core::{HSTRING, Interface, PWSTR};

use crate::audio::backend::{AudioBackend, checked_volume};
use crate::audio::types::{
    AudioDevice, AudioProcess, Capabilities, DeviceId, Direction, MeterReading, MeterStatus,
    ProcessKind,
};
use crate::error::{EuterpeError, Result};

/// Windows WASAPI backend.
pub struct WindowsBackend {
    /// The apartment thread every COM call is marshalled onto.
    com: ComWorker,
    /// Per-application volume interfaces, created and used only on [`ComWorker`].
    sessions: Arc<Mutex<Vec<SessionEntry>>>,
}

/// A single unit of work executed on the apartment thread.
type Job = Box<dyn FnOnce() + Send + 'static>;

/// A dedicated multi-threaded-apartment (MTA) thread.
///
/// The process main / UI thread must stay in a single-threaded apartment: the
/// WebView2 host that renders the Tauri window can only be created on an STA
/// thread, and initialising the UI thread as MTA makes WebView2 creation fail
/// (the window then never opens). Every WASAPI call is therefore marshalled
/// onto this worker, which owns the MTA. Objects created on it are free-threaded
/// and may be used from any thread, so the shared audio interfaces stay valid.
struct ComWorker {
    jobs: Mutex<Sender<Job>>,
}

impl ComWorker {
    /// Start the apartment thread.
    fn start() -> Result<Self> {
        let (jobs, receiver) = mpsc::channel::<Job>();
        std::thread::Builder::new()
            .name("euterpe-wasapi".into())
            .spawn(move || {
                // S_FALSE (already initialised) and RPC_E_CHANGED_MODE (another
                // apartment already set on this fresh thread) both mean COM is
                // usable, so they are treated as success.
                let hr = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
                if hr != S_OK && hr != RPC_E_CHANGED_MODE && hr.0 != 1 {
                    tracing::error!(
                        "cannot initialise the WASAPI COM apartment: 0x{:08x}",
                        hr.0
                    );
                    return;
                }
                while let Ok(job) = receiver.recv() {
                    job();
                }
                unsafe { CoUninitialize() };
            })
            .map_err(|err| {
                EuterpeError::Backend(format!("cannot start the WASAPI worker thread: {err}"))
            })?;
        Ok(ComWorker { jobs: Mutex::new(jobs) })
    }

    /// Run `job` on the apartment thread and wait for its result.
    fn run<T, F>(&self, job: F) -> T
    where
        T: Send + 'static,
        F: FnOnce() -> T + Send + 'static,
    {
        let (result_tx, result_rx) = mpsc::sync_channel(1);
        self.jobs
            .lock()
            .send(Box::new(move || {
                let _ = result_tx.send(job());
            }))
            .expect("the WASAPI worker thread stopped");
        result_rx.recv().expect("the WASAPI worker thread stopped")
    }
}

/// A session volume interface plus the marker that lets it live in shared state.
///
/// The sessions are created inside a multi-threaded apartment
/// (`COINIT_MULTITHREADED`), so the underlying COM object is free-threaded and
/// safe to use from any thread. The `windows` crate cannot know the apartment
/// model and therefore marks interface pointers as `!Send`, which this wrapper
/// re-asserts explicitly.
struct SendVolume(ISimpleAudioVolume);

// SAFETY: the object is created in a multi-threaded apartment, so its COM
// interface is agile and may be used from any thread.
unsafe impl Send for SendVolume {}

struct SessionEntry {
    /// Stable id exposed to the UI.
    id: String,
    /// The controllable volume interface.
    volume: SendVolume,
}

fn euterpe_err(context: &str, err: windows::core::Error) -> EuterpeError {
    EuterpeError::Backend(format!("{context}: {err}"))
}

fn pwstr_to_string(ptr: PWSTR) -> String {
    if ptr.is_null() {
        return String::new();
    }
    let s = unsafe { ptr.to_string().unwrap_or_default() };
    unsafe { CoTaskMemFree(Some(ptr.0 as *const _)) };
    s
}

fn enumerator() -> Result<IMMDeviceEnumerator> {
    unsafe {
        CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)
            .map_err(|e| euterpe_err("create MMDeviceEnumerator", e))
    }
}

fn flow(direction: Direction) -> EDataFlow {
    match direction {
        Direction::Input => eCapture,
        Direction::Output => eRender,
    }
}

fn default_endpoint(direction: Direction) -> Result<IMMDevice> {
    let enumerator = enumerator()?;
    unsafe {
        enumerator
            .GetDefaultAudioEndpoint(flow(direction), eMultimedia)
            .map_err(|e| euterpe_err("GetDefaultAudioEndpoint", e))
    }
}

fn endpoint_volume(device: &IMMDevice) -> Result<IAudioEndpointVolume> {
    unsafe {
        device
            .Activate(CLSCTX_ALL, None)
            .map_err(|e| euterpe_err("activate IAudioEndpointVolume", e))
    }
}

fn device_id(device: &IMMDevice) -> Option<String> {
    unsafe { device.GetId().ok().map(pwstr_to_string) }
}

fn friendly_name(device: &IMMDevice) -> Option<String> {
    unsafe {
        let store = device.OpenPropertyStore(STGM_READ).ok()?;
        let mut value = store.GetValue(&PKEY_Device_FriendlyName).ok()?;
        let name = PropVariantToStringAlloc(&value).ok().map(pwstr_to_string);
        let _ = PropVariantClear(&mut value);
        name
    }
}

/// Channel count and sample rate from the endpoint's shared-mode mix format.
fn device_format(device: &IMMDevice) -> (u16, u32) {
    unsafe {
        let client: IAudioClient = match device.Activate(CLSCTX_ALL, None) {
            Ok(client) => client,
            Err(_) => return (0, 0),
        };
        let format = match client.GetMixFormat() {
            Ok(format) => format,
            Err(_) => return (0, 0),
        };
        let channels = (*format).nChannels;
        let sample_rate = (*format).nSamplesPerSec;
        CoTaskMemFree(Some(format as *const _));
        (channels, sample_rate)
    }
}

fn session_manager(device: &IMMDevice) -> Result<IAudioSessionManager2> {
    unsafe {
        device
            .Activate(CLSCTX_ALL, None)
            .map_err(|e| euterpe_err("activate IAudioSessionManager2", e))
    }
}

/// Display name for a session: executable base name, fallback to the id.
fn session_name(control: &IAudioSessionControl2) -> (String, Option<u32>) {
    let pid = unsafe { control.GetProcessId().ok() };
    let name = pid
        .and_then(process_image_name)
        .map(|path| {
            std::path::Path::new(&path)
                .file_stem()
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or(path)
        })
        .unwrap_or_else(|| "Unknown application".to_string());
    (name, pid)
}

/// Refresh the cached per-application session list.
fn refresh_sessions(sessions: &Mutex<Vec<SessionEntry>>) -> Result<()> {
    let device = default_endpoint(Direction::Output)?;
    let manager = session_manager(&device)?;
    let enumerator: IAudioSessionEnumerator = unsafe {
        manager
            .GetSessionEnumerator()
            .map_err(|e| euterpe_err("GetSessionEnumerator", e))?
    };
    let count = unsafe {
        enumerator
            .GetCount()
            .map_err(|e| euterpe_err("GetCount", e))?
    };
    let mut collected = Vec::new();
    for index in 0..count {
        let control: IAudioSessionControl2 = match unsafe { enumerator.GetSession(index) }
            .and_then(|c| c.cast())
        {
            Ok(c) => c,
            Err(_) => continue,
        };
        // Skip the system sounds session.
        if unsafe { control.IsSystemSoundsSession() } == S_OK {
            continue;
        }
        let volume: ISimpleAudioVolume = match control.cast() {
            Ok(v) => v,
            Err(_) => continue,
        };
        let id = unsafe { control.GetSessionInstanceIdentifier() }
            .map(pwstr_to_string)
            .unwrap_or_default();
        if id.is_empty() {
            continue;
        }
        collected.push(SessionEntry { id, volume: SendVolume(volume) });
    }
    *sessions.lock() = collected;
    Ok(())
}

/// Enumerate all active endpoints and their volume state.
fn collect_devices() -> Result<Vec<AudioDevice>> {
    let enumerator = enumerator()?;
    let default_in = default_endpoint(Direction::Input).ok().and_then(|d| device_id(&d));
    let default_out = default_endpoint(Direction::Output).ok().and_then(|d| device_id(&d));
    let mut devices = Vec::new();
    for direction in [Direction::Input, Direction::Output] {
        let collection = unsafe {
            enumerator
                .EnumAudioEndpoints(flow(direction), DEVICE_STATE_ACTIVE)
                .map_err(|e| euterpe_err("EnumAudioEndpoints", e))?
        };
        let count = unsafe { collection.GetCount().map_err(|e| euterpe_err("GetCount", e))? };
        for index in 0..count {
            let device = match unsafe { collection.Item(index) } {
                Ok(d) => d,
                Err(_) => continue,
            };
            let id = match device_id(&device) {
                Some(id) => id,
                None => continue,
            };
            let name = friendly_name(&device).unwrap_or_else(|| id.clone());
            let (volume, muted) = match endpoint_volume(&device) {
                Ok(endpoint) => {
                    let v = unsafe { endpoint.GetMasterVolumeLevelScalar() }.ok();
                    let m = unsafe { endpoint.GetMute() }.ok().map(|b| b.as_bool());
                    (v, m)
                }
                Err(_) => (None, None),
            };
            let (channels, sample_rate) = device_format(&device);
            let is_default = match direction {
                Direction::Input => default_in.as_deref() == Some(id.as_str()),
                Direction::Output => default_out.as_deref() == Some(id.as_str()),
            };
            devices.push(AudioDevice {
                id,
                name,
                direction,
                is_default,
                is_virtual: false,
                channels,
                sample_rate,
                volume,
                muted,
            });
        }
    }
    Ok(devices)
}

/// Enumerate applications producing audio and their volume state.
fn collect_processes(sessions: &Mutex<Vec<SessionEntry>>) -> Result<Vec<AudioProcess>> {
    refresh_sessions(sessions)?;
    let device = default_endpoint(Direction::Output)?;
    let manager = session_manager(&device)?;
    let enumerator: IAudioSessionEnumerator = unsafe { manager.GetSessionEnumerator() }
        .map_err(|e| euterpe_err("GetSessionEnumerator", e))?;
    let count = unsafe { enumerator.GetCount() }.map_err(|e| euterpe_err("GetCount", e))?;
    let mut out = Vec::new();
    for index in 0..count {
        let control: IAudioSessionControl2 =
            match unsafe { enumerator.GetSession(index) }.and_then(|c| c.cast()) {
                Ok(c) => c,
                Err(_) => continue,
            };
        if unsafe { control.IsSystemSoundsSession() } == S_OK {
            continue;
        }
        let session_id = unsafe { control.GetSessionInstanceIdentifier() }
            .map(pwstr_to_string)
            .unwrap_or_default();
        if session_id == std::process::id().to_string() {
            continue;
        }
        let volume: ISimpleAudioVolume = match control.cast() {
            Ok(v) => v,
            Err(_) => continue,
        };
        let (name, pid) = session_name(&control);
        let level = unsafe { volume.GetMasterVolume() }.ok();
        let muted = unsafe { volume.GetMute() }.ok().map(|b| b.as_bool());
        let state = unsafe { control.GetState() }.ok();
        let is_outputting = state.map(|s| s == AudioSessionStateActive).unwrap_or(false);
        out.push(AudioProcess {
            id: session_id,
            name,
            pid,
            bundle_id: None,
            is_outputting,
            volume: level,
            muted,
            kind: ProcessKind::Application,
            executable: None,
            icon: None,
        });
    }
    Ok(out)
}

impl WindowsBackend {
    /// Create the backend.
    pub fn new() -> Result<Self> {
        Ok(WindowsBackend {
            com: ComWorker::start()?,
            sessions: Arc::new(Mutex::new(Vec::new())),
        })
    }
}

fn process_image_name(pid: u32) -> Option<String> {
    unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buffer = [0u16; 1024];
        let mut size = buffer.len() as u32;
        let result = QueryFullProcessImageNameW(
            handle,
            Default::default(),
            PWSTR(buffer.as_mut_ptr()),
            &mut size,
        );
        let _ = CloseHandle(handle);
        if result.is_ok() {
            Some(String::from_utf16_lossy(&buffer[..size as usize]))
        } else {
            None
        }
    }
}

impl AudioBackend for WindowsBackend {
    fn capabilities(&self) -> Capabilities {
        Capabilities {
            backend: "windows-wasapi".into(),
            version: env!("CARGO_PKG_VERSION").into(),
            master_volume: true,
            device_volume: true,
            device_mute: true,
            // Changing the system default endpoint requires the undocumented
            // IPolicyConfig interface, so it is not offered.
            default_device_switch: false,
            process_enumeration: true,
            per_process_volume: true,
            per_process_mute: true,
            input_metering: false,
            output_metering: false,
            notes: vec![
                "Per-application volume/mute use IAudioSessionControl2 + ISimpleAudioVolume.".into(),
                "Setting the system default device is not exposed on Windows.".into(),
            ],
        }
    }

    fn refresh(&self) -> Result<()> {
        let sessions = self.sessions.clone();
        self.com.run(move || refresh_sessions(&sessions))
    }

    fn devices(&self) -> Result<Vec<AudioDevice>> {
        self.com.run(collect_devices)
    }

    fn default_device(&self, direction: Direction) -> Result<Option<DeviceId>> {
        self.com
            .run(move || Ok(default_endpoint(direction).ok().and_then(|d| device_id(&d))))
    }

    fn set_default_device(&self, _direction: Direction, _id: &DeviceId) -> Result<()> {
        Err(EuterpeError::unsupported(
            "changing the system default device is not exposed by a supported Windows API",
        ))
    }

    fn master_volume(&self) -> Result<Option<f32>> {
        self.com.run(|| {
            let device = default_endpoint(Direction::Output)?;
            let endpoint = endpoint_volume(&device)?;
            Ok(unsafe { endpoint.GetMasterVolumeLevelScalar() }.ok())
        })
    }

    fn set_master_volume(&self, volume: f32) -> Result<()> {
        let volume = checked_volume(volume)?;
        self.com.run(move || {
            let device = default_endpoint(Direction::Output)?;
            let endpoint = endpoint_volume(&device)?;
            unsafe { endpoint.SetMasterVolumeLevelScalar(volume, std::ptr::null()) }
                .map_err(|e| euterpe_err("SetMasterVolumeLevelScalar", e))
        })
    }

    fn master_mute(&self) -> Result<Option<bool>> {
        self.com.run(|| {
            let device = default_endpoint(Direction::Output)?;
            let endpoint = endpoint_volume(&device)?;
            Ok(unsafe { endpoint.GetMute() }.ok().map(|b| b.as_bool()))
        })
    }

    fn set_master_mute(&self, muted: bool) -> Result<()> {
        self.com.run(move || {
            let device = default_endpoint(Direction::Output)?;
            let endpoint = endpoint_volume(&device)?;
            unsafe { endpoint.SetMute(muted, std::ptr::null()) }
                .map_err(|e| euterpe_err("SetMute", e))
        })
    }

    fn set_device_volume(&self, id: &DeviceId, direction: Direction, volume: f32) -> Result<()> {
        let volume = checked_volume(volume)?;
        let id = id.clone();
        self.com.run(move || {
            let enumerator = enumerator()?;
            let id_wide = HSTRING::from(id.as_str());
            let device = unsafe { enumerator.GetDevice(&id_wide) }
                .map_err(|_| EuterpeError::NotFound(format!("device {id}")))?;
            let endpoint = endpoint_volume(&device)?;
            unsafe { endpoint.SetMasterVolumeLevelScalar(volume, std::ptr::null()) }
                .map_err(|e| euterpe_err("SetMasterVolumeLevelScalar", e))?;
            let _ = direction;
            Ok(())
        })
    }

    fn set_device_mute(&self, id: &DeviceId, direction: Direction, muted: bool) -> Result<()> {
        let id = id.clone();
        self.com.run(move || {
            let enumerator = enumerator()?;
            let id_wide = HSTRING::from(id.as_str());
            let device = unsafe { enumerator.GetDevice(&id_wide) }
                .map_err(|_| EuterpeError::NotFound(format!("device {id}")))?;
            let endpoint = endpoint_volume(&device)?;
            unsafe { endpoint.SetMute(muted, std::ptr::null()) }
                .map_err(|e| euterpe_err("SetMute", e))?;
            let _ = direction;
            Ok(())
        })
    }

    fn processes(&self) -> Result<Vec<AudioProcess>> {
        let sessions = self.sessions.clone();
        self.com.run(move || collect_processes(&sessions))
    }

    fn set_process_volume(&self, id: &str, volume: f32) -> Result<()> {
        let volume = checked_volume(volume)?;
        let id = id.to_string();
        let sessions = self.sessions.clone();
        self.com.run(move || {
            refresh_sessions(&sessions)?;
            let sessions = sessions.lock();
            let entry = sessions
                .iter()
                .find(|s| s.id == id)
                .ok_or_else(|| EuterpeError::NotFound(format!("session {id}")))?;
            unsafe { entry.volume.0.SetMasterVolume(volume, std::ptr::null()) }
                .map_err(|e| euterpe_err("SetMasterVolume", e))
        })
    }

    fn set_process_mute(&self, id: &str, muted: bool) -> Result<()> {
        let id = id.to_string();
        let sessions = self.sessions.clone();
        self.com.run(move || {
            refresh_sessions(&sessions)?;
            let sessions = sessions.lock();
            let entry = sessions
                .iter()
                .find(|s| s.id == id)
                .ok_or_else(|| EuterpeError::NotFound(format!("session {id}")))?;
            unsafe { entry.volume.0.SetMute(muted, std::ptr::null()) }
                .map_err(|e| euterpe_err("SetMute", e))
        })
    }

    fn meter(&self, _id: &DeviceId, _direction: Direction) -> Result<MeterReading> {
        // WASAPI loopback metering is provided by the streaming engine's capture
        // path rather than a per-call API.
        Ok(MeterReading::status(MeterStatus::Unsupported))
    }
}
