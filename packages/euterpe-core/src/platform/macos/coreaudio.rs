//! Minimal, hand written CoreAudio (HAL) bindings used by [`super::MacOsBackend`].
//!
//! Only the subset of the AudioObject property API that EUTERPE needs is bound.
//! All selector values were verified against the macOS SDK headers
//! (`CoreAudio.framework/Headers/AudioHardware.h` and `AudioHardwareBase.h`).

#![allow(non_upper_case_globals, non_camel_case_types, non_snake_case, dead_code)]

use std::ffi::CStr;

use core_foundation_sys::base::{Boolean, CFIndex, CFTypeRef, OSStatus, kCFAllocatorDefault};
use core_foundation_sys::string::{
    CFStringGetCString, CFStringGetLength, CFStringGetMaximumSizeForEncoding, CFStringRef,
    kCFStringEncodingUTF8,
};
use libc::{c_char, c_void};

/// The system-wide AudioObject (the HAL root object).
pub const kAudioObjectSystemObject: u32 = 1;
/// The "no object" sentinel returned for unresolvable ids.
pub const kAudioObjectUnknown: u32 = 0;

/// Encode a four character code as a `u32` in big-endian byte order.
pub const fn fourcc(code: &[u8; 4]) -> u32 {
    ((code[0] as u32) << 24)
        | ((code[1] as u32) << 16)
        | ((code[2] as u32) << 8)
        | (code[3] as u32)
}

// --- Scopes and elements -----------------------------------------------------

pub const kAudioObjectPropertyScopeGlobal: u32 = fourcc(b"glob");
pub const kAudioObjectPropertyScopeInput: u32 = fourcc(b"inpt");
pub const kAudioObjectPropertyScopeOutput: u32 = fourcc(b"outp");
pub const kAudioObjectPropertyElementMain: u32 = 0;

// --- AudioObject base selectors ---------------------------------------------

pub const kAudioObjectPropertyName: u32 = fourcc(b"lnam");
pub const kAudioObjectPropertyClass: u32 = fourcc(b"clas");

// --- System (AudioObjectSystemObject) properties -----------------------------

pub const kAudioHardwarePropertyDevices: u32 = fourcc(b"dev#");
pub const kAudioHardwarePropertyDefaultInputDevice: u32 = fourcc(b"dIn ");
pub const kAudioHardwarePropertyDefaultOutputDevice: u32 = fourcc(b"dOut");
pub const kAudioHardwarePropertyProcessObjectList: u32 = fourcc(b"prs#");
pub const kAudioHardwarePropertyProcessIsMain: u32 = fourcc(b"main");

// --- Device properties -------------------------------------------------------

pub const kAudioDevicePropertyDeviceUID: u32 = fourcc(b"uid ");
pub const kAudioDevicePropertyTransportType: u32 = fourcc(b"tran");
pub const kAudioDevicePropertyStreamConfiguration: u32 = fourcc(b"slay");
pub const kAudioDevicePropertyVolumeScalar: u32 = fourcc(b"volm");
pub const kAudioDevicePropertyMute: u32 = fourcc(b"mute");
pub const kAudioDevicePropertyNominalSampleRate: u32 = fourcc(b"nsrt");
pub const kAudioDevicePropertyDeviceIsAlive: u32 = fourcc(b"livn");
pub const kAudioDevicePropertyDeviceIsRunningSomewhere: u32 = fourcc(b"gone");

/// Device is a virtual/aggregate endpoint rather than physical hardware.
pub const kAudioDeviceTransportTypeVirtual: u32 = fourcc(b"virt");
pub const kAudioDeviceTransportTypeAggregate: u32 = fourcc(b"aggr");

/// Wireless Bluetooth audio endpoints: classic Bluetooth (`'blue'`) and
/// Bluetooth Low Energy (`'blet'`). The mixer groups these under the
/// "Connected devices" area.
pub const kAudioDeviceTransportTypeBluetooth: u32 = fourcc(b"blue");
pub const kAudioDeviceTransportTypeBluetoothLE: u32 = fourcc(b"blet");

/// Apple Continuity capture endpoints. A connected iPhone or iPad exposes its
/// microphone to macOS through Continuity rather than Bluetooth, so the HAL
/// reports one of these transports instead of `'blue'`/`'blet'`:
/// `'ccwd'` for a Continuity Capture device and `'ccwl'` for the wireless
/// variant. The mixer treats both as wireless endpoints so they are listed
/// with the Bluetooth devices under "Connected devices".
pub const kAudioDeviceTransportTypeContinuityCapture: u32 = fourcc(b"ccwd");
pub const kAudioDeviceTransportTypeContinuityCaptureWireless: u32 = fourcc(b"ccwl");

// --- Process properties ------------------------------------------------------

pub const kAudioProcessPropertyPID: u32 = fourcc(b"ppid");
pub const kAudioProcessPropertyBundleID: u32 = fourcc(b"pbid");
pub const kAudioProcessPropertyIsRunningOutput: u32 = fourcc(b"piro");
pub const kAudioProcessPropertyIsRunning: u32 = fourcc(b"pir?");

/// `AudioObjectPropertyAddress` as defined by the HAL.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct AudioObjectPropertyAddress {
    pub mSelector: u32,
    pub mScope: u32,
    pub mElement: u32,
}

impl AudioObjectPropertyAddress {
    /// Build an address for the main element of the global scope.
    pub const fn global(selector: u32) -> Self {
        AudioObjectPropertyAddress {
            mSelector: selector,
            mScope: kAudioObjectPropertyScopeGlobal,
            mElement: kAudioObjectPropertyElementMain,
        }
    }

    /// Build an address for a specific scope/element.
    pub const fn scoped(selector: u32, scope: u32, element: u32) -> Self {
        AudioObjectPropertyAddress {
            mSelector: selector,
            mScope: scope,
            mElement: element,
        }
    }
}

/// Mirror of the C `AudioBuffer` layout from `CoreAudioTypes/CoreAudioTypes.h`.
///
/// The pointer member is 8-byte aligned, so `mData` sits at offset 8 and the
/// whole struct is 16 bytes wide on 64-bit targets.
#[repr(C)]
pub struct AudioBuffer {
    pub m_number_channels: u32,
    pub m_data_byte_size: u32,
    pub m_data: *mut c_void,
}

/// Mirror of the C `AudioBufferList` layout.
///
/// `mBuffers` is 8-byte aligned, so the header is 8 bytes (`mNumberBuffers`
/// plus 4 bytes of padding) and `mBuffers` starts at offset 8. The C flexible
/// array is modelled as a one element array; callers index past it with
/// [`AudioBufferList::buffer`].
#[repr(C)]
pub struct AudioBufferList {
    pub m_number_buffers: u32,
    /// Padding that keeps `m_buffers` 8-byte aligned, exactly like the C struct.
    pub m_reserved: u32,
    pub m_buffers: [AudioBuffer; 1],
}

impl AudioBufferList {
    /// Borrow the `index`-th `AudioBuffer`.
    ///
    /// # Safety
    /// The list must actually contain at least `index + 1` buffers, as reported
    /// by `m_number_buffers`.
    pub unsafe fn buffer(&self, index: usize) -> &AudioBuffer {
        let base = (self as *const AudioBufferList as *const u8)
            .add(std::mem::offset_of!(AudioBufferList, m_buffers))
            as *const AudioBuffer;
        &*base.add(index)
    }
}

#[link(name = "CoreAudio", kind = "framework")]
extern "C" {
    fn AudioObjectGetPropertyDataSize(
        in_object_id: u32,
        in_address: *const AudioObjectPropertyAddress,
        in_qualifier_data_size: u32,
        in_qualifier_data: *const c_void,
        out_data_size: *mut u32,
    ) -> OSStatus;

    fn AudioObjectGetPropertyData(
        in_object_id: u32,
        in_address: *const AudioObjectPropertyAddress,
        in_qualifier_data_size: u32,
        in_qualifier_data: *const c_void,
        io_data_size: *mut u32,
        out_data: *mut c_void,
    ) -> OSStatus;

    fn AudioObjectSetPropertyData(
        in_object_id: u32,
        in_address: *const AudioObjectPropertyAddress,
        in_qualifier_data_size: u32,
        in_qualifier_data: *const c_void,
        in_data_size: u32,
        in_data: *const c_void,
    ) -> OSStatus;

    fn AudioObjectHasProperty(
        in_object_id: u32,
        in_address: *const AudioObjectPropertyAddress,
    ) -> Boolean;

    // --- Property change notifications ---------------------------------------

    fn AudioObjectAddPropertyListener(
        in_object_id: u32,
        in_address: *const AudioObjectPropertyAddress,
        in_listener: AudioObjectPropertyListenerProc,
        in_client_data: *mut c_void,
    ) -> OSStatus;

    fn AudioObjectRemovePropertyListener(
        in_object_id: u32,
        in_address: *const AudioObjectPropertyAddress,
        in_listener: AudioObjectPropertyListenerProc,
        in_client_data: *mut c_void,
    ) -> OSStatus;

    // --- Process Taps + aggregate devices (macOS 14.2+) -----------------------

    fn AudioHardwareCreateProcessTap(description: *const c_void, out_tap_id: *mut u32) -> OSStatus;
    fn AudioHardwareDestroyProcessTap(tap_id: u32) -> OSStatus;
    fn AudioHardwareCreateAggregateDevice(
        description: *const c_void,
        out_device_id: *mut u32,
    ) -> OSStatus;
    fn AudioHardwareDestroyAggregateDevice(device_id: u32) -> OSStatus;

    // --- Device IO callbacks --------------------------------------------------

    fn AudioDeviceAddIOProc(
        device_id: u32,
        proc_id: AudioDeviceIOProc,
        client_data: *mut c_void,
    ) -> OSStatus;
    fn AudioDeviceRemoveIOProc(device_id: u32, proc_id: AudioDeviceIOProc) -> OSStatus;
    fn AudioDeviceStart(device_id: u32, proc_id: AudioDeviceIOProc) -> OSStatus;
    fn AudioDeviceStop(device_id: u32, proc_id: AudioDeviceIOProc) -> OSStatus;
}

/// C `AudioDeviceIOProc` callback signature.
///
/// The `AudioTimeStamp` parameters are ignored by EUTERPE's render callback and
/// therefore typed as `*const c_void`; pointers share the same ABI so this stays
/// layout compatible with the C declaration.
pub type AudioDeviceIOProc = unsafe extern "C" fn(
    device: u32,
    now: *const c_void,
    input_data: *const AudioBufferList,
    input_time: *const c_void,
    output_data: *mut AudioBufferList,
    output_time: *const c_void,
    client_data: *mut c_void,
) -> OSStatus;

/// C `AudioObjectPropertyListenerProc` callback signature.
///
/// The HAL invokes this on its own thread whenever one of the registered
/// addresses changes. `client_data` is the pointer handed to
/// [`add_property_listener`] and must stay valid until the listener is removed.
pub type AudioObjectPropertyListenerProc = unsafe extern "C" fn(
    object: u32,
    number_addresses: u32,
    addresses: *const AudioObjectPropertyAddress,
    client_data: *mut c_void,
) -> OSStatus;

/// Result of a HAL call, converting the `OSStatus` into a Rust result.
type HalResult<T> = std::result::Result<T, OSStatus>;

fn check(status: OSStatus) -> HalResult<()> {
    if status == 0 {
        Ok(())
    } else {
        Err(status)
    }
}

/// True when `object` exposes the property described by `address`.
pub fn has_property(object: u32, address: &AudioObjectPropertyAddress) -> bool {
    unsafe { AudioObjectHasProperty(object, address) != 0 }
}

/// Register a change listener for one property address on an object.
///
/// `client_data` is passed back verbatim on every notification; the caller owns
/// it and must keep it alive until [`remove_property_listener`] returns.
pub fn add_property_listener(
    object: u32,
    address: &AudioObjectPropertyAddress,
    listener: AudioObjectPropertyListenerProc,
    client_data: *mut c_void,
) -> HalResult<()> {
    check(unsafe { AudioObjectAddPropertyListener(object, address, listener, client_data) })
}

/// Remove a listener registered with [`add_property_listener`].
pub fn remove_property_listener(
    object: u32,
    address: &AudioObjectPropertyAddress,
    listener: AudioObjectPropertyListenerProc,
    client_data: *mut c_void,
) -> HalResult<()> {
    check(unsafe { AudioObjectRemovePropertyListener(object, address, listener, client_data) })
}

fn property_size(object: u32, address: &AudioObjectPropertyAddress) -> HalResult<u32> {
    let mut size: u32 = 0;
    check(unsafe {
        AudioObjectGetPropertyDataSize(object, address, 0, std::ptr::null(), &mut size)
    })?;
    Ok(size)
}

/// Read a property into a raw byte buffer.
fn get_raw(object: u32, address: &AudioObjectPropertyAddress, out: &mut [u8]) -> HalResult<()> {
    let mut size = out.len() as u32;
    check(unsafe {
        AudioObjectGetPropertyData(
            object,
            address,
            0,
            std::ptr::null(),
            &mut size,
            out.as_mut_ptr() as *mut c_void,
        )
    })
}

fn set_raw(object: u32, address: &AudioObjectPropertyAddress, data: &[u8]) -> HalResult<()> {
    check(unsafe {
        AudioObjectSetPropertyData(
            object,
            address,
            0,
            std::ptr::null(),
            data.len() as u32,
            data.as_ptr() as *const c_void,
        )
    })
}

/// Read a `u32` sized property.
pub fn get_u32(object: u32, address: &AudioObjectPropertyAddress) -> HalResult<u32> {
    let mut buf = [0u8; 4];
    get_raw(object, address, &mut buf)?;
    Ok(u32::from_ne_bytes(buf))
}

/// Write a `u32` sized property.
pub fn set_u32(object: u32, address: &AudioObjectPropertyAddress, value: u32) -> HalResult<()> {
    set_raw(object, address, &value.to_ne_bytes())
}

/// Read a `f32` (scalar) property.
pub fn get_f32(object: u32, address: &AudioObjectPropertyAddress) -> HalResult<f32> {
    let mut buf = [0u8; 4];
    get_raw(object, address, &mut buf)?;
    Ok(f32::from_ne_bytes(buf))
}

/// Write a `f32` (scalar) property.
pub fn set_f32(object: u32, address: &AudioObjectPropertyAddress, value: f32) -> HalResult<()> {
    set_raw(object, address, &value.to_ne_bytes())
}

/// Read a `f64` property (e.g. nominal sample rate).
pub fn get_f64(object: u32, address: &AudioObjectPropertyAddress) -> HalResult<f64> {
    let mut buf = [0u8; 8];
    get_raw(object, address, &mut buf)?;
    Ok(f64::from_ne_bytes(buf))
}

/// Read a CFString property and copy it into an owned Rust string.
///
/// The HAL hands back a +1 retained CFString for CFString properties, so it is
/// released here after being copied.
pub fn get_string(object: u32, address: &AudioObjectPropertyAddress) -> HalResult<String> {
    let mut ptr: CFStringRef = std::ptr::null();
    let mut size = std::mem::size_of::<CFStringRef>() as u32;
    check(unsafe {
        AudioObjectGetPropertyData(
            object,
            address,
            0,
            std::ptr::null(),
            &mut size,
            &mut ptr as *mut CFStringRef as *mut c_void,
        )
    })?;
    if ptr.is_null() {
        return Err(-1);
    }
    let string = cfstring_to_string(ptr).unwrap_or_default();
    unsafe { core_foundation_sys::base::CFRelease(ptr as CFTypeRef) };
    Ok(string)
}

/// Copy a `CFStringRef` into an owned `String` without releasing it.
pub fn cfstring_to_string(s: CFStringRef) -> Option<String> {
    unsafe {
        let len = CFStringGetLength(s);
        let max = CFStringGetMaximumSizeForEncoding(len, kCFStringEncodingUTF8) + 1;
        let mut buf = vec![0i8; max as usize];
        let ok = CFStringGetCString(s, buf.as_mut_ptr() as *mut c_char, max, kCFStringEncodingUTF8);
        if ok == 0 {
            return None;
        }
        Some(CStr::from_ptr(buf.as_ptr()).to_string_lossy().into_owned())
    }
}

/// Read a variable length array of `u32` (AudioObjectID lists).
pub fn get_u32_array(object: u32, address: &AudioObjectPropertyAddress) -> HalResult<Vec<u32>> {
    let size = property_size(object, address)?;
    if size == 0 {
        return Ok(Vec::new());
    }
    let count = size as usize / 4;
    let mut buf = vec![0u8; count * 4];
    get_raw(object, address, &mut buf)?;
    Ok(buf
        .chunks_exact(4)
        .map(|c| u32::from_ne_bytes([c[0], c[1], c[2], c[3]]))
        .collect())
}

/// Count the total number of channels a device exposes in a scope.
///
/// Walks the `AudioBufferList` returned by `kAudioDevicePropertyStreamConfiguration`.
pub fn channel_count(object: u32, scope: u32) -> u32 {
    let address = AudioObjectPropertyAddress::scoped(kAudioDevicePropertyStreamConfiguration, scope, 0);
    let header = std::mem::offset_of!(AudioBufferList, m_buffers);
    let entry = std::mem::size_of::<AudioBuffer>();
    let size = match property_size(object, &address) {
        Ok(s) if s as usize >= header + entry => s,
        _ => return 0,
    };
    let mut buf = vec![0u8; size as usize];
    if get_raw(object, &address, &mut buf).is_err() {
        return 0;
    }
    let list = buf.as_ptr() as *const AudioBufferList;
    // mNumberBuffers is the first u32; mBuffers starts after the 8-byte header.
    let number_buffers = unsafe { (*list).m_number_buffers } as usize;
    let mut total = 0u32;
    for i in 0..number_buffers {
        if header + (i + 1) * entry > buf.len() {
            break;
        }
        total += unsafe { (*list).buffer(i).m_number_channels };
    }
    total
}

/// List every device (all transports, all directions) as AudioObjectIDs.
pub fn device_list() -> HalResult<Vec<u32>> {
    get_u32_array(
        kAudioObjectSystemObject,
        &AudioObjectPropertyAddress::global(kAudioHardwarePropertyDevices),
    )
}

/// The current default device id for a direction scope.
pub fn default_device(scope: u32) -> HalResult<u32> {
    let selector = if scope == kAudioObjectPropertyScopeInput {
        kAudioHardwarePropertyDefaultInputDevice
    } else {
        kAudioHardwarePropertyDefaultOutputDevice
    };
    get_u32(
        kAudioObjectSystemObject,
        &AudioObjectPropertyAddress::global(selector),
    )
}

/// Set the default device for a direction scope.
pub fn set_default_device(scope: u32, device: u32) -> HalResult<()> {
    let selector = if scope == kAudioObjectPropertyScopeInput {
        kAudioHardwarePropertyDefaultInputDevice
    } else {
        kAudioHardwarePropertyDefaultOutputDevice
    };
    set_u32(
        kAudioObjectSystemObject,
        &AudioObjectPropertyAddress::global(selector),
        device,
    )
}

/// Device UID (stable identifier across launches).
pub fn device_uid(device: u32) -> HalResult<String> {
    get_string(device, &AudioObjectPropertyAddress::global(kAudioDevicePropertyDeviceUID))
}

/// Device display name.
pub fn device_name(device: u32) -> HalResult<String> {
    get_string(device, &AudioObjectPropertyAddress::global(kAudioObjectPropertyName))
}

/// Device transport type (physical vs virtual/aggregate).
pub fn transport_type(device: u32) -> HalResult<u32> {
    get_u32(device, &AudioObjectPropertyAddress::global(kAudioDevicePropertyTransportType))
}

/// Nominal sample rate of a device.
pub fn nominal_sample_rate(device: u32) -> HalResult<f64> {
    get_f64(device, &AudioObjectPropertyAddress::global(kAudioDevicePropertyNominalSampleRate))
}

/// Whether the device is currently alive.
pub fn device_is_alive(device: u32) -> bool {
    get_u32(device, &AudioObjectPropertyAddress::global(kAudioDevicePropertyDeviceIsAlive))
        .map(|v| v != 0)
        .unwrap_or(false)
}

fn volume_address(scope: u32, element: u32) -> AudioObjectPropertyAddress {
    AudioObjectPropertyAddress::scoped(kAudioDevicePropertyVolumeScalar, scope, element)
}

/// Read the volume of one element (channel) of a device.
pub fn element_volume(device: u32, scope: u32, element: u32) -> HalResult<f32> {
    get_f32(device, &volume_address(scope, element))
}

/// Write the volume of one element (channel) of a device.
pub fn set_element_volume(device: u32, scope: u32, element: u32, value: f32) -> HalResult<()> {
    set_f32(device, &volume_address(scope, element), value)
}

fn mute_address(scope: u32, element: u32) -> AudioObjectPropertyAddress {
    AudioObjectPropertyAddress::scoped(kAudioDevicePropertyMute, scope, element)
}

/// Read the mute state of one element of a device.
pub fn element_mute(device: u32, scope: u32, element: u32) -> HalResult<bool> {
    get_u32(device, &mute_address(scope, element)).map(|v| v != 0)
}

/// Write the mute state of one element of a device.
pub fn set_element_mute(device: u32, scope: u32, element: u32, muted: bool) -> HalResult<()> {
    set_u32(device, &mute_address(scope, element), u32::from(muted))
}

/// `kAudioHardwareServiceDeviceProperty_VirtualMainVolume` ("vmvc").
///
/// This is the scalar the macOS menu-bar volume slider uses and is the most
/// reliable way to read/write the *system* output volume on the default device.
pub const kAudioHardwareServiceDeviceProperty_VirtualMainVolume: u32 = fourcc(b"vmvc");
const kAudioHardwareServiceProperty_ServiceRestarted: u32 = fourcc(b"srst");

/// Read the virtual main volume of the default output device, if exposed.
pub fn virtual_main_volume(device: u32) -> HalResult<f32> {
    get_f32(
        device,
        &AudioObjectPropertyAddress::global(kAudioHardwareServiceDeviceProperty_VirtualMainVolume),
    )
}

/// Write the virtual main volume of the default output device, if exposed.
pub fn set_virtual_main_volume(device: u32, value: f32) -> HalResult<()> {
    set_f32(
        device,
        &AudioObjectPropertyAddress::global(kAudioHardwareServiceDeviceProperty_VirtualMainVolume),
        value,
    )
}

// --- Process objects (macOS 14.2+) ------------------------------------------

/// List the HAL Process objects for all audio client processes.
pub fn process_object_list() -> HalResult<Vec<u32>> {
    get_u32_array(
        kAudioObjectSystemObject,
        &AudioObjectPropertyAddress::global(kAudioHardwarePropertyProcessObjectList),
    )
}

/// PID of a Process object.
pub fn process_pid(process: u32) -> HalResult<u32> {
    get_u32(process, &AudioObjectPropertyAddress::global(kAudioProcessPropertyPID))
}

/// Bundle id of a Process object.
pub fn process_bundle_id(process: u32) -> HalResult<String> {
    get_string(process, &AudioObjectPropertyAddress::global(kAudioProcessPropertyBundleID))
}

/// Display name of a Process object.
pub fn process_name(process: u32) -> HalResult<String> {
    get_string(process, &AudioObjectPropertyAddress::global(kAudioObjectPropertyName))
}

/// Whether the process currently has an active output stream.
pub fn process_is_running_output(process: u32) -> bool {
    get_u32(process, &AudioObjectPropertyAddress::global(kAudioProcessPropertyIsRunningOutput))
        .map(|v| v != 0)
        .unwrap_or(false)
}

/// Whether the HAL exposes "service restarted" (used to detect HAL resets).
pub fn service_restarted_selector() -> u32 {
    kAudioHardwareServiceProperty_ServiceRestarted
}

/// The pid of the process *responsible* for `pid`, i.e. the application whose
/// helper or child it is.
///
/// This is the signal that binds a WebKit "Safari Graphics and Media" GPU helper
/// to Safari even though the helper has been re-parented to `launchd` (ppid 1)
/// and reports its own bundle id. The symbol lives in `libsystem` and is resolved
/// dynamically so EUTERPE never links against a private framework; when it is
/// absent (older systems) `None` is returned and the caller falls back to the
/// remaining identity evidence.
pub fn responsible_pid(pid: u32) -> Option<u32> {
    use std::sync::OnceLock;

    type ResponsibilityFn = unsafe extern "C" fn(libc::pid_t) -> libc::pid_t;

    static SYMBOL: OnceLock<Option<ResponsibilityFn>> = OnceLock::new();
    let symbol = SYMBOL.get_or_init(|| {
        // SAFETY: `RTLD_DEFAULT` resolves against the already loaded images; a
        // null return only means the symbol is not present.
        let ptr = unsafe {
            libc::dlsym(
                libc::RTLD_DEFAULT,
                b"responsibility_get_pid_responsible_for_pid\0".as_ptr() as *const c_char,
            )
        };
        if ptr.is_null() {
            None
        } else {
            // SAFETY: the symbol's ABI is `pid_t(pid_t)`, verified against
            // libsystem's `responsibility.h`.
            Some(unsafe { std::mem::transmute::<*mut c_void, ResponsibilityFn>(ptr) })
        }
    });
    let resolve = (*symbol)?;
    // SAFETY: a `pid_t` is passed and a `pid_t` returned. A non-positive result
    // means "no distinct owner" (the process is its own responsible pid).
    let owner = unsafe { resolve(pid as libc::pid_t) };
    if owner > 0 {
        Some(owner as u32)
    } else {
        None
    }
}

// --- Process Taps (macOS 14.2+) ---------------------------------------------

/// `kAudioTapPropertyUID`: the CFString UID of a created Tap.
pub const kAudioTapPropertyUID: u32 = 0x74756964;

/// UID of a created Process Tap, used to reference it from an aggregate device.
pub fn tap_uid(tap: u32) -> HalResult<String> {
    get_string(tap, &AudioObjectPropertyAddress::global(kAudioTapPropertyUID))
}

/// Create a Process Tap from a `CATapDescription` (its raw Objective-C pointer).
pub fn create_process_tap(description: *const c_void) -> HalResult<u32> {
    let mut tap: u32 = 0;
    check(unsafe { AudioHardwareCreateProcessTap(description, &mut tap) })?;
    Ok(tap)
}

/// Destroy a Process Tap, releasing the tapped process.
pub fn destroy_process_tap(tap: u32) -> HalResult<()> {
    check(unsafe { AudioHardwareDestroyProcessTap(tap) })
}

/// Create a private aggregate device from a `CFDictionaryRef`.
pub fn create_aggregate_device(description: *const c_void) -> HalResult<u32> {
    let mut device: u32 = 0;
    check(unsafe { AudioHardwareCreateAggregateDevice(description, &mut device) })?;
    Ok(device)
}

/// Destroy an aggregate device created by [`create_aggregate_device`].
pub fn destroy_aggregate_device(device: u32) -> HalResult<()> {
    check(unsafe { AudioHardwareDestroyAggregateDevice(device) })
}

/// Register a device IOProc with `client_data` handed back on every IO cycle.
pub fn device_add_io_proc(
    device: u32,
    proc_id: AudioDeviceIOProc,
    client_data: *mut c_void,
) -> HalResult<()> {
    check(unsafe { AudioDeviceAddIOProc(device, proc_id, client_data) })
}

/// Remove a previously registered device IOProc.
pub fn device_remove_io_proc(device: u32, proc_id: AudioDeviceIOProc) -> HalResult<()> {
    check(unsafe { AudioDeviceRemoveIOProc(device, proc_id) })
}

/// Start IO on a device for the given IOProc.
pub fn device_start(device: u32, proc_id: AudioDeviceIOProc) -> HalResult<()> {
    check(unsafe { AudioDeviceStart(device, proc_id) })
}

/// Stop IO on a device for the given IOProc.
pub fn device_stop(device: u32, proc_id: AudioDeviceIOProc) -> HalResult<()> {
    check(unsafe { AudioDeviceStop(device, proc_id) })
}

/// The allocator used for CF objects created via the core-foundation-sys crate.
pub fn default_allocator() -> core_foundation_sys::base::CFAllocatorRef {
    unsafe { kCFAllocatorDefault }
}

/// Size in bytes of a `CFIndex`, exposed for tests.
pub fn cf_index_size() -> usize {
    std::mem::size_of::<CFIndex>()
}
