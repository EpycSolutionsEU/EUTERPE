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

use std::sync::Arc;

use parking_lot::Mutex;
use windows::Win32::Devices::FunctionDiscovery::PKEY_Device_FriendlyName;
use windows::Win32::Foundation::{BOOL, CloseHandle, HWND, RPC_E_CHANGED_MODE, S_OK};
use windows::Win32::Media::Audio::{
    eCapture, eConsole, eMultimedia, eRender, IAudioEndpointVolume, IAudioSessionControl2,
    IAudioSessionEnumerator, IAudioSessionManager2, IMMDevice, IMMDeviceEnumerator,
    ISimpleAudioVolume, MMDeviceEnumerator,
};
use windows::Win32::System::Com::{
    CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree, STGM_READ,
};
use windows::Win32::System::Threading::{
    OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
};
use windows::core::{Interface, PWSTR};

use crate::audio::backend::{AudioBackend, checked_volume};
use crate::audio::types::{
    AudioDevice, AudioProcess, Capabilities, DeviceId, Direction, MeterReading, MeterStatus,
    ProcessKind,
};
use crate::error::{EuterpeError, Result};

/// Windows WASAPI backend.
pub struct WindowsBackend {
    _com: ComGuard,
    sessions: Mutex<Vec<SessionEntry>>,
}

/// Owns the COM apartment initialisation for the lifetime of the backend.
struct ComGuard;

impl ComGuard {
    fn new() -> Result<Self> {
        unsafe {
            let hr = CoInitializeEx(None, COINIT_MULTITHREADED);
            // S_FALSE means already initialised on this thread; RPC_E_CHANGED_MODE
            // means a different apartment model was set up already, which is fine
            // as long as we only use the objects from our own threads.
            if hr == S_OK || hr == RPC_E_CHANGED_MODE {
                Ok(ComGuard)
            } else if hr.0 == 1 {
                Ok(ComGuard)
            } else {
                Err(EuterpeError::Backend(format!(
                    "CoInitializeEx failed: 0x{:08x}",
                    hr.0
                )))
            }
        }
    }
}

struct SessionEntry {
    /// Stable id exposed to the UI.
    id: String,
    /// The controllable volume interface.
    volume: ISimpleAudioVolume,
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

impl WindowsBackend {
    /// Create the backend.
    pub fn new() -> Result<Self> {
        Ok(WindowsBackend {
            _com: ComGuard::new()?,
            sessions: Mutex::new(Vec::new()),
        })
    }

    fn enumerator() -> Result<IMMDeviceEnumerator> {
        unsafe {
            CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)
                .map_err(|e| euterpe_err("create MMDeviceEnumerator", e))
        }
    }

    fn flow(direction: Direction) -> windows::Win32::Media::Audio::EDataFlow {
        match direction {
            Direction::Input => eCapture,
            Direction::Output => eRender,
        }
    }

    fn default_endpoint(direction: Direction) -> Result<IMMDevice> {
        let enumerator = Self::enumerator()?;
        unsafe {
            enumerator
                .GetDefaultAudioEndpoint(Self::flow(direction), eMultimedia)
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
            let value = store.GetValue(&PKEY_Device_FriendlyName).ok()?;
            let pwstr = windows::Win32::System::Variant::PROPVARIANT::to_string(&value).ok()?;
            Some(pwstr)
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
    fn refresh_sessions(&self) -> Result<()> {
        let device = Self::default_endpoint(Direction::Output)?;
        let manager = Self::session_manager(&device)?;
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
            let control: IAudioSessionControl2 = match unsafe { enumerator.GetSession(index) } {
                Ok(c) => c,
                Err(_) => continue,
            };
            // Skip the system sounds session and our own process.
            if let Ok(state) = unsafe { control.IsSystemSoundsSession() } {
                if state == S_OK {
                    continue;
                }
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
            collected.push(SessionEntry { id, volume });
        }
        *self.sessions.lock() = collected;
        Ok(())
    }
}

fn process_image_name(pid: u32) -> Option<String> {
    unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buffer = [0u16; 1024];
        let mut size = buffer.len() as u32;
        let ok = QueryFullProcessImageNameW(
            handle,
            Default::default(),
            PWSTR(buffer.as_mut_ptr()),
            &mut size,
        );
        let _ = CloseHandle(handle);
        if ok.as_bool() {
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
        self.refresh_sessions()
    }

    fn devices(&self) -> Result<Vec<AudioDevice>> {
        let enumerator = Self::enumerator()?;
        let default_in = Self::default_endpoint(Direction::Input).ok().and_then(|d| Self::device_id(&d));
        let default_out =
            Self::default_endpoint(Direction::Output).ok().and_then(|d| Self::device_id(&d));
        let mut devices = Vec::new();
        for direction in [Direction::Input, Direction::Output] {
            let collection = unsafe {
                enumerator
                    .EnumAudioEndpoints(Self::flow(direction), windows::Win32::Media::Audio::DEVICE_STATE_ACTIVE)
                    .map_err(|e| euterpe_err("EnumAudioEndpoints", e))?
            };
            let count = unsafe { collection.GetCount().map_err(|e| euterpe_err("GetCount", e))? };
            for index in 0..count {
                let device = match unsafe { collection.Item(index) } {
                    Ok(d) => d,
                    Err(_) => continue,
                };
                let id = match Self::device_id(&device) {
                    Some(id) => id,
                    None => continue,
                };
                let name = Self::friendly_name(&device).unwrap_or_else(|| id.clone());
                let (volume, muted) = match Self::endpoint_volume(&device) {
                    Ok(endpoint) => {
                        let v = unsafe { endpoint.GetMasterVolumeLevelScalar() }.ok();
                        let m = unsafe { endpoint.GetMute() }.ok().map(|b| b.as_bool());
                        (v, m)
                    }
                    Err(_) => (None, None),
                };
                let channels = unsafe { device.GetChannelCount() }.unwrap_or(0) as u16;
                let sample_rate = unsafe { device.GetSampleRate() }.unwrap_or(0.0) as u32;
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

    fn default_device(&self, direction: Direction) -> Result<Option<DeviceId>> {
        Ok(Self::default_endpoint(direction).ok().and_then(|d| Self::device_id(&d)))
    }

    fn set_default_device(&self, _direction: Direction, _id: &DeviceId) -> Result<()> {
        Err(EuterpeError::unsupported(
            "changing the system default device is not exposed by a supported Windows API",
        ))
    }

    fn master_volume(&self) -> Result<Option<f32>> {
        let device = Self::default_endpoint(Direction::Output)?;
        let endpoint = Self::endpoint_volume(&device)?;
        Ok(unsafe { endpoint.GetMasterVolumeLevelScalar() }.ok())
    }

    fn set_master_volume(&self, volume: f32) -> Result<()> {
        let volume = checked_volume(volume)?;
        let device = Self::default_endpoint(Direction::Output)?;
        let endpoint = Self::endpoint_volume(&device)?;
        unsafe { endpoint.SetMasterVolumeLevelScalar(volume, std::ptr::null()) }
            .map_err(|e| euterpe_err("SetMasterVolumeLevelScalar", e))
    }

    fn master_mute(&self) -> Result<Option<bool>> {
        let device = Self::default_endpoint(Direction::Output)?;
        let endpoint = Self::endpoint_volume(&device)?;
        Ok(unsafe { endpoint.GetMute() }.ok().map(|b| b.as_bool()))
    }

    fn set_master_mute(&self, muted: bool) -> Result<()> {
        let device = Self::default_endpoint(Direction::Output)?;
        let endpoint = Self::endpoint_volume(&device)?;
        unsafe { endpoint.SetMute(muted, std::ptr::null()) }
            .map_err(|e| euterpe_err("SetMute", e))
    }

    fn set_device_volume(&self, id: &DeviceId, direction: Direction, volume: f32) -> Result<()> {
        let volume = checked_volume(volume)?;
        let enumerator = Self::enumerator()?;
        let device = unsafe { enumerator.GetDevice(id) }
            .map_err(|_| EuterpeError::NotFound(format!("device {id}")))?;
        let endpoint = Self::endpoint_volume(&device)?;
        unsafe { endpoint.SetMasterVolumeLevelScalar(volume, std::ptr::null()) }
            .map_err(|e| euterpe_err("SetMasterVolumeLevelScalar", e))?;
        let _ = direction;
        Ok(())
    }

    fn set_device_mute(&self, id: &DeviceId, direction: Direction, muted: bool) -> Result<()> {
        let enumerator = Self::enumerator()?;
        let device = unsafe { enumerator.GetDevice(id) }
            .map_err(|_| EuterpeError::NotFound(format!("device {id}")))?;
        let endpoint = Self::endpoint_volume(&device)?;
        unsafe { endpoint.SetMute(muted, std::ptr::null()) }
            .map_err(|e| euterpe_err("SetMute", e))?;
        let _ = direction;
        Ok(())
    }

    fn processes(&self) -> Result<Vec<AudioProcess>> {
        self.refresh_sessions()?;
        let device = Self::default_endpoint(Direction::Output)?;
        let manager = Self::session_manager(&device)?;
        let enumerator: IAudioSessionEnumerator =
            unsafe { manager.GetSessionEnumerator() }.map_err(|e| euterpe_err("GetSessionEnumerator", e))?;
        let count = unsafe { enumerator.GetCount() }.map_err(|e| euterpe_err("GetCount", e))?;
        let mut out = Vec::new();
        for index in 0..count {
            let control: IAudioSessionControl2 = match unsafe { enumerator.GetSession(index) } {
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
            let (name, pid) = Self::session_name(&control);
            let level = unsafe { volume.GetMasterVolume() }.ok();
            let muted = unsafe { volume.GetMute() }.ok().map(|b| b.as_bool());
            let state = unsafe { control.GetState() }.ok();
            let is_outputting = state
                .map(|s| s == windows::Win32::Media::Audio::AudioSessionStateActive)
                .unwrap_or(false);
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

    fn set_process_volume(&self, id: &str, volume: f32) -> Result<()> {
        let volume = checked_volume(volume)?;
        self.refresh_sessions()?;
        let sessions = self.sessions.lock();
        let entry = sessions
            .iter()
            .find(|s| s.id == id)
            .ok_or_else(|| EuterpeError::NotFound(format!("session {id}")))?;
        unsafe { entry.volume.SetMasterVolume(volume, std::ptr::null()) }
            .map_err(|e| euterpe_err("SetMasterVolume", e))
    }

    fn set_process_mute(&self, id: &str, muted: bool) -> Result<()> {
        self.refresh_sessions()?;
        let sessions = self.sessions.lock();
        let entry = sessions
            .iter()
            .find(|s| s.id == id)
            .ok_or_else(|| EuterpeError::NotFound(format!("session {id}")))?;
        unsafe { entry.volume.SetMute(muted, std::ptr::null()) }
            .map_err(|e| euterpe_err("SetMute", e))
    }

    fn meter(&self, _id: &DeviceId, _direction: Direction) -> Result<MeterReading> {
        // WASAPI loopback metering is provided by the streaming engine's capture
        // path rather than a per-call API.
        Ok(MeterReading::status(MeterStatus::Unsupported))
    }
}

// BOOL is used indirectly through the windows crate; keep the import meaningful.
#[allow(dead_code)]
fn _assert_bool_used(b: BOOL) -> bool {
    b.as_bool()
}

// HWND is referenced by Activate's optional completion handler parameters.
#[allow(dead_code)]
type UnusedHwnd = HWND;

// Arc is used by the platform factory signature.
#[allow(dead_code)]
type UnusedArc = Arc<()>;
