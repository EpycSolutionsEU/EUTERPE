//! Windows audio control backend built on WASAPI and the Core Audio session
//! APIs.
//!
//! Confirmed mechanisms used here:
//! * `IMMDeviceEnumerator` for endpoint enumeration and defaults,
//! * `IAudioEndpointVolume` for endpoint (and system) volume + mute,
//! * `IAudioSessionManager2` / `IAudioSessionEnumerator` /
//!   `IAudioSessionControl2` for per-application session enumeration,
//! * `ISimpleAudioVolume` for genuine per-application volume and mute,
//! * `IAudioMeterInformation` for live peak level meters on endpoints and on
//!   individual application sessions,
//! * `SHGetFileInfoW` plus GDI to extract each executable's icon and deliver it
//!   to the mixer as a `data:` PNG, the same shape macOS produces.
//!
//! Windows has no supported public API to change the *system default device*
//! (that lives in the undocumented `IPolicyConfig`), so
//! `default_device_switch` is reported as `false` rather than faked.
//!
//! All COM work runs on a dedicated multi-threaded-apartment thread (see
//! [`ComWorker`]). The process main thread must stay in a single-threaded
//! apartment, because WebView2 — which hosts the Tauri window — can only be
//! created on an STA thread.

use std::collections::HashMap;
use std::sync::Arc;
use std::sync::OnceLock;
use std::sync::mpsc::{self, Sender};

use base64::Engine as _;
use parking_lot::Mutex;
use windows::Win32::Devices::FunctionDiscovery::{
    PKEY_Device_EnumeratorName, PKEY_Device_FriendlyName,
};
use windows::Win32::Foundation::{
    CloseHandle, HANDLE, ERROR_SUCCESS, RPC_E_CHANGED_MODE, S_OK,
};
use windows::Win32::Graphics::Gdi::{
    BI_RGB, BITMAP, BITMAPINFO, BITMAPINFOHEADER, DIB_RGB_COLORS, DeleteObject, GetDC, GetDIBits,
    GetObjectW, ReleaseDC,
};
use windows::Win32::Media::Audio::Endpoints::{IAudioEndpointVolume, IAudioMeterInformation};
use windows::Win32::Media::Audio::{
    AudioSessionStateActive, DEVICE_STATE_ACTIVE, EDataFlow, IAudioClient, IAudioSessionControl2,
    IAudioSessionEnumerator, IAudioSessionManager2, IMMDevice, IMMDeviceEnumerator,
    ISimpleAudioVolume, MMDeviceEnumerator, eCapture, eMultimedia, eRender,
};
use windows::Win32::System::Com::StructuredStorage::{
    PropVariantClear, PropVariantToStringAlloc,
};
use windows::Win32::Storage::Packaging::Appx::{
    GetApplicationUserModelId, GetPackageFamilyName,
};
use windows::Win32::System::Com::{
    CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree,
    CoUninitialize, STGM_READ,
};
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
};
use windows::Win32::System::Threading::{
    OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
};
use windows::Win32::UI::Shell::{SHFILEINFOW, SHGFI_ICON, SHGFI_LARGEICON, SHGetFileInfoW};
use windows::Win32::UI::WindowsAndMessaging::{DestroyIcon, GetIconInfo, HICON, ICONINFO};
use windows::core::{HSTRING, Interface, PWSTR};

use crate::audio::backend::{AudioBackend, checked_volume};
use crate::audio::grouping::{
    self, GroupingProfile, RecordClass, SourceRecord, combine_readings, to_audio_process,
};
use crate::audio::mixer::ChannelId;
use crate::audio::types::{
    AudioDevice, AudioProcess, Capabilities, DeviceId, Direction, MeterLevel, MeterReading,
    MeterStatus, Platform, VirtualDeviceState, VirtualDeviceStatus,
};
use crate::error::{EuterpeError, Result};

/// Friendly-name prefix of the EUTERPE virtual endpoint. Used to detect a real,
/// installed virtual device among the enumerated WASAPI endpoints.
const VIRTUAL_DEVICE_NAME_PREFIX: &str = "EUTERPE Virtual Audio Device";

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

/// A session level-meter interface plus the marker that lets it live in shared
/// state, following the same reasoning as [`SendVolume`].
struct SendMeter(IAudioMeterInformation);

// SAFETY: the object is created in a multi-threaded apartment, so its COM
// interface is agile and may be used from any thread.
unsafe impl Send for SendMeter {}

/// One WASAPI audio session plus the normalized evidence the shared grouping
/// engine needs, and the COM interfaces that actually control it.
///
/// A process may own several sessions; each becomes its own entry here, and the
/// engine folds them onto the same logical application. The session therefore
/// stays individually identifiable and controllable even though the mixer only
/// ever shows the application.
struct SessionEntry {
    /// Normalized evidence for the grouping engine (pid, parent pid, executable,
    /// AppUserModelID / package family name, output activity) and the session's
    /// `GetSessionInstanceIdentifier`, which the detail view lists.
    record: SourceRecord,
    /// Channel id of the application this session was folded into by the last
    /// [`refresh_sessions`]. Empty until then.
    app_id: String,
    /// The controllable volume interface.
    volume: SendVolume,
    /// The session's live level-meter interface.
    meter: SendMeter,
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

/// Activate the level-meter interface on an endpoint (input or output).
fn endpoint_meter(device: &IMMDevice) -> Result<IAudioMeterInformation> {
    unsafe {
        device
            .Activate(CLSCTX_ALL, None)
            .map_err(|e| euterpe_err("activate IAudioMeterInformation", e))
    }
}

/// Read the current peak amplitude (0.0..=1.0) from a meter interface.
///
/// WASAPI only exposes a peak value; there is no separate RMS reading, so
/// callers mirror this value into the RMS field.
fn peak_of(meter: &IAudioMeterInformation) -> Option<f32> {
    unsafe { meter.GetPeakValue() }.ok()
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

/// True for audio endpoints provided by the Bluetooth enumerator (`BTHENUM`).
///
/// Windows exposes the device's enumerator through `PKEY_Device_EnumeratorName`;
/// Bluetooth headsets and speakers report `BTHENUM`, which is the reliable
/// signal for a wireless Bluetooth endpoint.
fn is_bluetooth_endpoint(device: &IMMDevice) -> bool {
    unsafe {
        let Ok(store) = device.OpenPropertyStore(STGM_READ) else {
            return false;
        };
        let Ok(mut value) = store.GetValue(&PKEY_Device_EnumeratorName) else {
            return false;
        };
        let enumerator = PropVariantToStringAlloc(&value).ok().map(pwstr_to_string);
        let _ = PropVariantClear(&mut value);
        enumerator
            .map(|name| name.eq_ignore_ascii_case("BTHENUM"))
            .unwrap_or(false)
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

/// Snapshot of every process's parent, taken from the tool help APIs.
///
/// One snapshot covers every pid, so a process tree of any size costs a single
/// system call instead of one lookup per process. Failures degrade to an empty
/// map: grouping then simply cannot use the parent relationship, which is
/// exactly the honest behaviour when the operating system will not report it.
fn parent_map() -> HashMap<u32, u32> {
    let mut map = HashMap::new();
    unsafe {
        let snapshot = match CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) {
            Ok(snapshot) => snapshot,
            Err(_) => return map,
        };
        let mut entry = PROCESSENTRY32W {
            dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        let mut more = Process32FirstW(snapshot, &mut entry);
        while more.is_ok() {
            map.insert(entry.th32ProcessID, entry.th32ParentProcessID);
            more = Process32NextW(snapshot, &mut entry);
        }
        let _ = CloseHandle(snapshot);
    }
    map
}

/// The verified application identity of a process, if it has one.
///
/// A packaged (MSIX/UWP) process is named by its package family name; an
/// unpackaged application that declared an explicit AppUserModelID is named by
/// that. Both are real application identities — unlike a process or executable
/// name, they are shared by every process of the application and by none of a
/// different one. A process with neither (a renderer, a utility, a plain
/// executable) returns `None` and is grouped by relationship instead.
fn process_app_identity(pid: u32) -> Option<String> {
    unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let identity =
            application_user_model_id(handle).or_else(|| package_family_name(handle));
        let _ = CloseHandle(handle);
        identity
    }
}

/// Read `GetApplicationUserModelId`, tolerating a process without one.
unsafe fn application_user_model_id(handle: HANDLE) -> Option<String> {
    let mut length = 0u32;
    // The first call only discovers the required buffer length; a process with
    // no AppUserModelID reports length 0 and is reported as having none.
    let _ = unsafe { GetApplicationUserModelId(handle, &mut length, None) };
    if length == 0 {
        return None;
    }
    let mut buffer = vec![0u16; length as usize];
    let result = unsafe {
        GetApplicationUserModelId(handle, &mut length, Some(PWSTR(buffer.as_mut_ptr())))
    };
    if result != ERROR_SUCCESS {
        return None;
    }
    // On success `length` counts the terminating NUL.
    utf16_field(&buffer, length)
}

/// Read `GetPackageFamilyName`, tolerating a process outside any package.
unsafe fn package_family_name(handle: HANDLE) -> Option<String> {
    let mut length = 0u32;
    let _ = unsafe { GetPackageFamilyName(handle, &mut length, None) };
    if length == 0 {
        return None;
    }
    let mut buffer = vec![0u16; length as usize];
    let result = unsafe {
        GetPackageFamilyName(handle, &mut length, Some(PWSTR(buffer.as_mut_ptr())))
    };
    if result != ERROR_SUCCESS {
        return None;
    }
    utf16_field(&buffer, length)
}

/// Decode a UTF-16 field whose length includes the trailing NUL.
fn utf16_field(buffer: &[u16], length: u32) -> Option<String> {
    let text_length = (length as usize).saturating_sub(1);
    let text = String::from_utf16_lossy(buffer.get(..text_length)?);
    let trimmed = text.trim_end_matches('\0');
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_string())
    }
}

/// Classify a Windows process toward the user.
///
/// A process that exposes its own application identity (a package family name
/// or an AppUserModelID) owns it and is never folded into another application.
/// A process without one is only treated as a helper — and therefore allowed to
/// follow its parent — when its executable lives inside the parent process's
/// directory, which is how Chrome, Firefox, Electron and similar applications
/// arrange their renderer and utility processes. A process started from an
/// unrelated directory (a game launched by a store client, say) keeps its own
/// identity instead of being swallowed by its launcher.
fn classify(identity: Option<&str>, executable: Option<&str>, parent_executable: Option<&str>) -> RecordClass {
    if identity.is_some_and(|id| !id.is_empty()) {
        return RecordClass::Primary;
    }
    if let (Some(child), Some(parent)) = (executable, parent_executable) {
        let child_dir = executable_directory(child);
        let parent_dir = executable_directory(parent);
        if !child_dir.is_empty()
            && !parent_dir.is_empty()
            && (child_dir == parent_dir || child_dir.starts_with(&format!("{parent_dir}/")))
        {
            return RecordClass::Helper;
        }
    }
    RecordClass::Unknown
}

/// Normalized directory of an executable path (lower case, forward slashes).
fn executable_directory(path: &str) -> String {
    let normalized = grouping::normalize_path(path);
    match normalized.rfind('/') {
        Some(index) => normalized[..index].to_string(),
        None => String::new(),
    }
}

/// Normalize one live audio session into a [`SourceRecord`].
fn source_record(
    pid: u32,
    session_id: String,
    is_outputting: bool,
    parents: &HashMap<u32, u32>,
) -> SourceRecord {
    let executable = process_image_name(pid);
    let parent_pid = parents.get(&pid).copied().filter(|&parent| parent != pid && parent != 0);
    let parent_executable = parent_pid.and_then(process_image_name);
    let app_identity = process_app_identity(pid);
    // The process name is only ever a display fallback; it is never an identity.
    let process_name = executable.as_deref().and_then(|path| {
        std::path::Path::new(path)
            .file_stem()
            .map(|stem| stem.to_string_lossy().into_owned())
    });
    let icon = executable.as_deref().and_then(icon_uri);
    let class = classify(app_identity.as_deref(), executable.as_deref(), parent_executable.as_deref());
    SourceRecord {
        pid,
        parent_pid,
        owner_pid: None,
        app_identity,
        install_root: None,
        executable,
        process_name,
        session_id: Some(session_id),
        display_name: None,
        icon,
        is_outputting,
        class,
    }
}

/// Enumerate every non-system audio session and the normalized record for it.
fn enumerate_sessions() -> Result<Vec<SessionEntry>> {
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
    let parents = parent_map();
    let own_pid = std::process::id();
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
        let id = unsafe { control.GetSessionInstanceIdentifier() }
            .map(pwstr_to_string)
            .unwrap_or_default();
        if id.is_empty() {
            continue;
        }
        let pid = match unsafe { control.GetProcessId() } {
            Ok(pid) => pid,
            Err(_) => continue,
        };
        // Never surface EUTERPE's own playback as an application source.
        if pid == own_pid {
            continue;
        }
        let volume: ISimpleAudioVolume = match control.cast() {
            Ok(v) => v,
            Err(_) => continue,
        };
        // The level meter is the same session control object queried for
        // `IAudioMeterInformation`; skip the session if it does not expose one.
        let meter: IAudioMeterInformation = match control.cast() {
            Ok(m) => m,
            Err(_) => continue,
        };
        let is_outputting = unsafe { control.GetState() }
            .ok()
            .map(|state| state == AudioSessionStateActive)
            .unwrap_or(false);
        let record = source_record(pid, id, is_outputting, &parents);
        collected.push(SessionEntry {
            record,
            app_id: String::new(),
            volume: SendVolume(volume),
            meter: SendMeter(meter),
        });
    }
    Ok(collected)
}

/// Refresh the cached session list and fold it into logical applications.
///
/// The shared grouping engine runs here, once per refresh, and every session is
/// tagged with the application it belongs to. Volume/mute control and metering
/// then reach the sessions through that tag, so a single application entry can
/// still drive all of its underlying sessions.
fn refresh_sessions(sessions: &Mutex<Vec<SessionEntry>>) -> Result<()> {
    let mut collected = enumerate_sessions()?;
    let records: Vec<SourceRecord> =
        collected.iter().map(|session| session.record.clone()).collect();
    let groups = grouping::group(&records, &GroupingProfile::WINDOWS);
    let mut app_of = vec![String::new(); records.len()];
    for group in &groups {
        let id = group.channel_id(Platform::Windows);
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
                is_bluetooth: is_bluetooth_endpoint(&device),
                channels,
                sample_rate,
                volume,
                muted,
            });
        }
    }
    Ok(devices)
}

/// Enumerate logical applications producing audio and their volume state.
///
/// Sessions are normalized into records, folded by the shared grouping engine,
/// and emitted as one [`AudioProcess`] per application — so a browser that opens
/// a dozen renderer sessions still appears exactly once, while every session
/// keeps its own volume interface underneath.
fn collect_processes(sessions: &Mutex<Vec<SessionEntry>>) -> Result<Vec<AudioProcess>> {
    refresh_sessions(sessions)?;
    let guard = sessions.lock();
    let records: Vec<SourceRecord> =
        guard.iter().map(|session| session.record.clone()).collect();
    let groups = grouping::group(&records, &GroupingProfile::WINDOWS);
    let mut out = Vec::with_capacity(groups.len());
    for group in &groups {
        let mut process = to_audio_process(group, &records, Platform::Windows);
        // Live volume/mute are a *session* property on Windows, so they are read
        // from the application's first controllable session and written to all
        // of them (see `set_process_volume` / `set_process_mute`).
        if let Some(session) = group.members.first().map(|&member| &guard[member]) {
            process.volume = unsafe { session.volume.0.GetMasterVolume() }.ok();
            process.muted = unsafe { session.volume.0.GetMute() }.ok().map(|b| b.as_bool());
        }
        out.push(process);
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

/// Encoded icons keyed by executable path.
///
/// The mixer re-enumerates sources frequently; caching the finished `data:` URI
/// avoids re-reading the executable's icon and re-encoding the PNG on every
/// snapshot, mirroring the macOS icon cache in `platform::macos::apps`.
static ICONS: OnceLock<Mutex<HashMap<String, Option<String>>>> = OnceLock::new();

fn icon_cache() -> &'static Mutex<HashMap<String, Option<String>>> {
    ICONS.get_or_init(|| Mutex::new(HashMap::new()))
}

/// Icon of an executable as a `data:image/png;base64,...` URI, cached by path.
fn icon_uri(path: &str) -> Option<String> {
    if let Some(cached) = icon_cache().lock().get(path).cloned() {
        return cached;
    }
    let encoded = encode_icon_for_path(path);
    icon_cache().lock().insert(path.to_string(), encoded.clone());
    encoded
}

/// Extract an executable's icon with the Shell and encode it as a PNG.
///
/// `SHGFI_LARGEICON` yields a 32x32 icon, which is small enough that the
/// base64 payload stays cheap even though it rides along with every snapshot.
fn encode_icon_for_path(path: &str) -> Option<String> {
    unsafe {
        let path_wide = HSTRING::from(path);
        let mut info = SHFILEINFOW::default();
        let result = SHGetFileInfoW(
            &path_wide,
            Default::default(),
            Some(&mut info),
            std::mem::size_of::<SHFILEINFOW>() as u32,
            SHGFI_ICON | SHGFI_LARGEICON,
        );
        if result == 0 || info.hIcon.is_invalid() {
            return None;
        }
        let encoded = encode_hicon(info.hIcon);
        // The Shell allocates the icon; release it once it has been read.
        let _ = DestroyIcon(info.hIcon);
        encoded
    }
}

/// Convert an `HICON` to a `data:image/png;base64,...` URI through GDI.
fn encode_hicon(hicon: HICON) -> Option<String> {
    unsafe {
        let mut icon_info = ICONINFO::default();
        GetIconInfo(hicon, &mut icon_info).ok()?;
        let (color, mask) = (icon_info.hbmColor, icon_info.hbmMask);

        // The colour bitmap carries the icon's dimensions and 32-bit pixels.
        let mut bitmap = BITMAP::default();
        let copied = GetObjectW(
            color.into(),
            std::mem::size_of::<BITMAP>() as i32,
            Some(&mut bitmap as *mut _ as *mut core::ffi::c_void),
        );
        if copied == 0 || bitmap.bmWidth <= 0 || bitmap.bmHeight <= 0 {
            let _ = DeleteObject(color.into());
            let _ = DeleteObject(mask.into());
            return None;
        }
        let (width, height) = (bitmap.bmWidth as u32, bitmap.bmHeight as u32);

        // A top-down 32-bit request: a negative `biHeight` selects top-down row
        // order and `BI_RGB` means uncompressed pixels.
        let mut bitmap_info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: width as i32,
                biHeight: -(height as i32),
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };

        // A screen DC is enough: `GetDIBits` only reads the bitmap's pixels.
        let hdc = GetDC(None);
        let mut pixels = vec![0u8; (width.saturating_mul(height).saturating_mul(4)) as usize];
        let lines = GetDIBits(
            hdc,
            color,
            0,
            height,
            Some(pixels.as_mut_ptr() as *mut core::ffi::c_void),
            &mut bitmap_info,
            DIB_RGB_COLORS,
        );
        ReleaseDC(None, hdc);
        let _ = DeleteObject(color.into());
        let _ = DeleteObject(mask.into());
        if lines == 0 {
            return None;
        }

        // GDI hands back BGRA; PNG wants RGBA. Some legacy icons carry no alpha
        // channel at all (every alpha byte is zero), so fall back to fully
        // opaque to keep such icons visible.
        let opaque = pixels.chunks_exact(4).all(|pixel| pixel[3] == 0);
        for pixel in pixels.chunks_exact_mut(4) {
            pixel.swap(0, 2);
            if opaque {
                pixel[3] = 255;
            }
        }
        encode_png(width, height, &pixels)
    }
}

/// Encode a straight RGBA buffer as a `data:image/png;base64,...` URI.
fn encode_png(width: u32, height: u32, rgba: &[u8]) -> Option<String> {
    let mut out = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut out, width, height);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header().ok()?;
        writer.write_image_data(rgba).ok()?;
    }
    let encoded = base64::engine::general_purpose::STANDARD.encode(&out);
    Some(format!("data:image/png;base64,{encoded}"))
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
            // The operating system owns Bluetooth pairing and connection; a
            // wireless endpoint is not driven by EUTERPE on Windows.
            wireless_connect: false,
            process_enumeration: true,
            per_process_volume: true,
            per_process_mute: true,
            // WASAPI's ISimpleAudioVolume clamps at unity: there is no per-stream
            // gain, so no boost is offered.
            volume_boost: false,
            // WASAPI exposes no per-session routing; a stream follows its
            // endpoint.
            per_process_routing: false,
            // Bringing a window to the foreground needs SetForegroundWindow /
            // AllowSetForegroundWindow coordination that this backend does not
            // implement yet, so the control stays hidden on Windows.
            process_activation: false,
            input_metering: true,
            output_metering: true,
            notes: vec![
                "Per-application volume/mute use IAudioSessionControl2 + ISimpleAudioVolume.".into(),
                "Live levels are read from IAudioMeterInformation (endpoints and per-application sessions).".into(),
                "Windows exposes peak-only metering; the RMS bar mirrors the peak.".into(),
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

    fn virtual_device(&self) -> VirtualDeviceStatus {
        // Real detection: WASAPI lists the EUTERPE endpoint under its friendly
        // name. Install support and the available scopes come from the shared
        // driver module, so the UI mirrors the platform rules without
        // duplicating them.
        let installable = crate::virtual_device::supported();
        let targets = crate::virtual_device::supported_targets();
        let mut device_ids = Vec::new();
        if let Ok(devices) = self.com.run(collect_devices) {
            for device in devices {
                if device.name.starts_with(VIRTUAL_DEVICE_NAME_PREFIX) {
                    device_ids.push(device.id);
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
            detail: "The EUTERPE virtual audio device is installed and the system lists it."
                .into(),
        }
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
            // Windows can only change volume per session, so one application
            // entry updates every session that was folded into it.
            let mut applied = false;
            for entry in sessions.iter().filter(|entry| entry.app_id == id) {
                if unsafe { entry.volume.0.SetMasterVolume(volume, std::ptr::null()) }.is_ok() {
                    applied = true;
                }
            }
            if applied {
                Ok(())
            } else {
                Err(EuterpeError::NotFound(format!("application {id}")))
            }
        })
    }

    fn set_process_mute(&self, id: &str, muted: bool) -> Result<()> {
        let id = id.to_string();
        let sessions = self.sessions.clone();
        self.com.run(move || {
            refresh_sessions(&sessions)?;
            let sessions = sessions.lock();
            let mut applied = false;
            for entry in sessions.iter().filter(|entry| entry.app_id == id) {
                if unsafe { entry.volume.0.SetMute(muted, std::ptr::null()) }.is_ok() {
                    applied = true;
                }
            }
            if applied {
                Ok(())
            } else {
                Err(EuterpeError::NotFound(format!("application {id}")))
            }
        })
    }

    fn meter(&self, id: &DeviceId, _direction: Direction) -> Result<MeterReading> {
        let id = id.clone();
        self.com.run(move || {
            let enumerator = match enumerator() {
                Ok(enumerator) => enumerator,
                Err(_) => return Ok(MeterReading::status(MeterStatus::Unavailable)),
            };
            let device = match unsafe { enumerator.GetDevice(&HSTRING::from(id.as_str())) } {
                Ok(device) => device,
                Err(_) => return Ok(MeterReading::status(MeterStatus::Unavailable)),
            };
            let meter = match endpoint_meter(&device) {
                Ok(meter) => meter,
                Err(_) => return Ok(MeterReading::status(MeterStatus::Unavailable)),
            };
            Ok(match peak_of(&meter) {
                // WASAPI exposes only a peak value, so the RMS field mirrors it.
                Some(peak) => MeterReading::ok(MeterLevel { peak, rms: peak }),
                None => MeterReading::status(MeterStatus::Unavailable),
            })
        })
    }

    fn meter_source(&self, source: &ChannelId) -> Result<MeterReading> {
        match source {
            // The default render endpoint's peak is the real system output mix
            // level, so it is the honest meter for the system channel.
            ChannelId::LocalSystem => self.com.run(|| {
                let device = match default_endpoint(Direction::Output) {
                    Ok(device) => device,
                    Err(_) => return Ok(MeterReading::status(MeterStatus::Unavailable)),
                };
                let meter = match endpoint_meter(&device) {
                    Ok(meter) => meter,
                    Err(_) => return Ok(MeterReading::status(MeterStatus::Unavailable)),
                };
                Ok(match peak_of(&meter) {
                    Some(peak) => MeterReading::ok(MeterLevel { peak, rms: peak }),
                    None => MeterReading::status(MeterStatus::Unavailable),
                })
            }),
            // Every session of the application exposes its own meter interface.
            // Read them all and fold them with the shared rule (maximum, never a
            // sum), so an application playing through several processes shows
            // one honest level rather than an inflated one.
            ChannelId::LocalApplication(id) => {
                let id = id.clone();
                let sessions = self.sessions.clone();
                self.com.run(move || {
                    let sessions = sessions.lock();
                    let readings: Vec<MeterReading> = sessions
                        .iter()
                        .filter(|entry| entry.app_id == id)
                        .map(|entry| match peak_of(&entry.meter.0) {
                            // WASAPI exposes only a peak, so the RMS mirrors it.
                            Some(peak) => MeterReading::ok(MeterLevel { peak, rms: peak }),
                            None => MeterReading::status(MeterStatus::Unavailable),
                        })
                        .collect();
                    Ok(combine_readings(&readings))
                })
            }
            ChannelId::LocalDevice(device) => self.meter(&device.id, device.direction),
            _ => Ok(MeterReading::status(MeterStatus::Unsupported)),
        }
    }
}
