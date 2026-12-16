//! Event driven observation of CoreAudio configuration changes.
//!
//! The HAL can tell us when something the user did outside EUTERPE changed the
//! audio setup. EUTERPE registers listeners for three kinds of change:
//!
//! * the system default output device, e.g. when headphones are plugged in or
//!   the device is switched in System Settings,
//! * the set of known devices, e.g. a USB interface being connected,
//! * the volume and mute scalars of the *current* default output device, e.g.
//!   the keyboard volume keys or the macOS menu-bar slider.
//!
//! Because the last group is device scoped, the watcher re-points those
//! listeners whenever the default output device changes. Every notification is
//! forwarded to a single callback so the user interface can re-read the real
//! system state instead of showing a stale value.

use std::ffi::c_void;

use parking_lot::Mutex;

use super::coreaudio::{
    self, AudioObjectPropertyAddress, kAudioDevicePropertyMute, kAudioDevicePropertyVolumeScalar,
    kAudioHardwarePropertyDefaultInputDevice, kAudioHardwarePropertyDefaultOutputDevice,
    kAudioHardwarePropertyDevices, kAudioHardwareServiceDeviceProperty_VirtualMainVolume,
    kAudioObjectPropertyElementMain, kAudioObjectPropertyScopeOutput, kAudioObjectSystemObject,
};
use crate::audio::backend::ChangeListener;

/// The `inClientData` payload shared by every registration.
///
/// A single boxed payload is handed to the HAL for all listeners, so removing a
/// listener never invalidates the pointer another listener is still using.
struct ClientData {
    callback: ChangeListener,
    state: Mutex<State>,
}

/// The device scoped registrations currently in place.
#[derive(Default)]
struct State {
    /// Object id of the device carrying the device scoped listeners, `0` if none.
    device: u32,
    /// Addresses currently registered on [`State::device`].
    addresses: Vec<AudioObjectPropertyAddress>,
}

/// Watch registration for platform audio changes.
///
/// Held by the backend for as long as the process lives; dropping it removes
/// every listener again.
pub struct ChangeWatcher {
    client: *const ClientData,
}

/// Listener invoked by the HAL for every registered address.
unsafe extern "C" fn on_change(
    _object: u32,
    _number_addresses: u32,
    _addresses: *const AudioObjectPropertyAddress,
    client_data: *mut c_void,
) -> i32 {
    if !client_data.is_null() {
        let data = &*(client_data as *const ClientData);
        (data.callback)();
        data.retarget();
    }
    0
}

impl ChangeWatcher {
    /// Install the listeners and start reporting changes through `callback`.
    pub fn install(callback: ChangeListener) -> Self {
        let client = Box::into_raw(Box::new(ClientData {
            callback,
            state: Mutex::new(State::default()),
        }));
        let watcher = ChangeWatcher { client };
        watcher.register_system_listeners();
        // Re-points the device scoped listeners onto the current default output.
        watcher.data().retarget();
        watcher
    }

    fn data(&self) -> &ClientData {
        // Safety: the box is owned by this watcher and outlives every call.
        unsafe { &*self.client }
    }

    fn client_ptr(&self) -> *mut c_void {
        self.client as *mut c_void
    }

    /// System-scope listeners: default devices and the device list.
    fn register_system_listeners(&self) {
        for selector in [
            kAudioHardwarePropertyDefaultOutputDevice,
            kAudioHardwarePropertyDefaultInputDevice,
            kAudioHardwarePropertyDevices,
        ] {
            let address = AudioObjectPropertyAddress::global(selector);
            let _ = coreaudio::add_property_listener(
                kAudioObjectSystemObject,
                &address,
                on_change,
                self.client_ptr(),
            );
        }
    }

    fn remove_system_listeners(&self) {
        for selector in [
            kAudioHardwarePropertyDefaultOutputDevice,
            kAudioHardwarePropertyDefaultInputDevice,
            kAudioHardwarePropertyDevices,
        ] {
            let address = AudioObjectPropertyAddress::global(selector);
            let _ = coreaudio::remove_property_listener(
                kAudioObjectSystemObject,
                &address,
                on_change,
                self.client_ptr(),
            );
        }
    }
}

impl ClientData {
    /// Move the device scoped listeners onto the current default output device.
    ///
    /// No-op while the default output is unchanged, which keeps a volume drag
    /// from touching the HAL listener table on every step.
    fn retarget(&self) {
        let device = current_output_device();
        let (previous, previous_addresses) = {
            let state = self.state.lock();
            if state.device == device {
                return;
            }
            (state.device, state.addresses.clone())
        };

        let client = self as *const ClientData as *mut c_void;
        for address in &previous_addresses {
            let _ = coreaudio::remove_property_listener(previous, address, on_change, client);
        }

        let mut installed = Vec::new();
        if device != 0 {
            for address in device_addresses() {
                if coreaudio::add_property_listener(device, &address, on_change, client).is_ok() {
                    installed.push(address);
                }
            }
        }

        let mut state = self.state.lock();
        state.device = device;
        state.addresses = installed;
    }
}

impl Drop for ChangeWatcher {
    fn drop(&mut self) {
        self.remove_system_listeners();
        let state = std::mem::take(&mut *self.data().state.lock());
        for address in &state.addresses {
            let _ = coreaudio::remove_property_listener(
                state.device,
                address,
                on_change,
                self.client_ptr(),
            );
        }
        // Safety: no listener refers to the payload after the removals above.
        unsafe { drop(Box::from_raw(self.client as *mut ClientData)) };
    }
}

// Safety: the only mutable state lives behind a mutex, and the raw pointer is
// solely dereferenced by the HAL listener callback.
unsafe impl Send for ChangeWatcher {}
unsafe impl Sync for ChangeWatcher {}

/// The audio object id of the current default output device, `0` when unknown.
fn current_output_device() -> u32 {
    coreaudio::default_device(kAudioObjectPropertyScopeOutput).unwrap_or(0)
}

/// Device scoped addresses whose change means "the system volume moved".
fn device_addresses() -> Vec<AudioObjectPropertyAddress> {
    vec![
        // The scalar behind the macOS menu-bar volume slider.
        AudioObjectPropertyAddress::global(kAudioHardwareServiceDeviceProperty_VirtualMainVolume),
        AudioObjectPropertyAddress::scoped(
            kAudioDevicePropertyVolumeScalar,
            kAudioObjectPropertyScopeOutput,
            kAudioObjectPropertyElementMain,
        ),
        AudioObjectPropertyAddress::scoped(
            kAudioDevicePropertyMute,
            kAudioObjectPropertyScopeOutput,
            kAudioObjectPropertyElementMain,
        ),
    ]
}
