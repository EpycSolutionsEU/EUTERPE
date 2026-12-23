//! Platform selection: maps the compiling target to a concrete [`AudioBackend`].

use std::sync::Arc;

use crate::audio::AudioBackend;
use crate::error::Result;

#[cfg(target_os = "macos")]
pub mod macos;
#[cfg(target_os = "windows")]
pub mod windows;
#[cfg(target_os = "linux")]
pub mod linux;

/// A backend that reports no capabilities, used on unsupported targets.
pub mod null;

/// Construct the audio backend for the current platform.
///
/// * macOS -> CoreAudio (`CoreAudio` framework + HAL process objects)
/// * Windows -> WASAPI (session manager + endpoint volume)
/// * Linux -> PulseAudio / PipeWire (`pactl` CLI introspection + control)
/// * anything else -> [`null::NullBackend`]
pub fn backend_for_current_platform() -> Result<Arc<dyn AudioBackend>> {
    #[cfg(target_os = "macos")]
    {
        Ok(Arc::new(macos::MacOsBackend::new()?))
    }
    #[cfg(target_os = "windows")]
    {
        Ok(Arc::new(windows::WindowsBackend::new()?))
    }
    #[cfg(target_os = "linux")]
    {
        Ok(Arc::new(linux::LinuxBackend::new()?))
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows", target_os = "linux")))]
    {
        Ok(Arc::new(null::NullBackend::new()))
    }
}

/// The name of the backend that [`backend_for_current_platform`] would build.
pub const fn current_platform_name() -> &'static str {
    #[cfg(target_os = "macos")]
    {
        "macos-coreaudio"
    }
    #[cfg(target_os = "windows")]
    {
        "windows-wasapi"
    }
    #[cfg(target_os = "linux")]
    {
        "linux-pulse"
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows", target_os = "linux")))]
    {
        "null"
    }
}
