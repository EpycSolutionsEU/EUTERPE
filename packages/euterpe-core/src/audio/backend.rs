//! The `AudioBackend` trait: the single seam between the portable core and the
//! operating system audio APIs.
//!
//! Every implementation must report what it can actually do through
//! [`Capabilities`]. The core never assumes an operation succeeded silently:
//! unsupported operations return [`EuterpeError::Unsupported`].

use std::sync::Arc;

use crate::audio::mixer::ChannelId;
use crate::audio::types::{
    AudioDevice, AudioProcess, AudioSnapshot, Capabilities, DeviceId, Direction, MeterReading,
    MeterStatus, VirtualDeviceStatus, now_ms,
};
use crate::error::{EuterpeError, Result};

/// Callback invoked when the platform reports an audio configuration change.
pub type ChangeListener = Arc<dyn Fn() + Send + Sync>;

/// A platform audio control backend.
pub trait AudioBackend: Send + Sync {
    /// Static capabilities of this backend on the current host.
    fn capabilities(&self) -> Capabilities;

    /// Drop any cached enumeration so the next query hits the OS again.
    fn refresh(&self) -> Result<()>;

    /// Enumerate all endpoints known to the host.
    fn devices(&self) -> Result<Vec<AudioDevice>>;

    /// Return the default endpoint id for a direction.
    fn default_device(&self, direction: Direction) -> Result<Option<DeviceId>>;

    /// Change the system default endpoint for a direction.
    fn set_default_device(&self, direction: Direction, id: &DeviceId) -> Result<()>;

    /// Actively bring a wireless endpoint up and make it the system default.
    ///
    /// This is the user-initiated counterpart to the automatic activation
    /// EUTERPE no longer performs: it is only ever called from an explicit user
    /// action. A backend that can drive the connection itself implements it
    /// (macOS opens a real capture stream, which is what makes the operating
    /// system establish the Bluetooth or Continuity link, and then selects the
    /// endpoint as the system default). The default reports the operation as
    /// unsupported so a caller can never believe a device was connected when it
    /// was not; callers gate the control on
    /// [`Capabilities::wireless_connect`].
    fn connect_device(&self, _direction: Direction, _id: &DeviceId) -> Result<()> {
        Err(EuterpeError::unsupported("connecting a wireless endpoint"))
    }

    /// Read the system output master volume (0.0..=1.0).
    fn master_volume(&self) -> Result<Option<f32>>;

    /// Write the system output master volume (0.0..=1.0).
    fn set_master_volume(&self, volume: f32) -> Result<()>;

    /// Read the system output master mute state.
    fn master_mute(&self) -> Result<Option<bool>>;

    /// Write the system output master mute state.
    fn set_master_mute(&self, muted: bool) -> Result<()>;

    /// Write the volume of a specific endpoint.
    fn set_device_volume(&self, id: &DeviceId, direction: Direction, volume: f32) -> Result<()>;

    /// Write the mute state of a specific endpoint.
    fn set_device_mute(&self, id: &DeviceId, direction: Direction, muted: bool) -> Result<()>;

    /// Enumerate applications producing/consuming audio.
    fn processes(&self) -> Result<Vec<AudioProcess>>;

    /// Write the volume of a single application.
    fn set_process_volume(&self, id: &str, volume: f32) -> Result<()>;

    /// Write the mute state of a single application.
    fn set_process_mute(&self, id: &str, muted: bool) -> Result<()>;

    /// Route a single application's output to a chosen output endpoint.
    ///
    /// Only a backend whose sound server exposes a real per-stream routing
    /// operation implements this. The default reports the operation as
    /// unsupported so a caller can never believe a route was applied when it was
    /// not; callers gate the control on
    /// [`Capabilities::per_process_routing`].
    fn set_process_route(&self, _id: &str, _device: &DeviceId) -> Result<()> {
        Err(EuterpeError::unsupported(
            "routing an application to an output device",
        ))
    }

    /// Bring an application's window to the foreground.
    ///
    /// Only a backend whose window system exposes a real activation call
    /// implements this. The default reports the operation as unsupported so a
    /// caller can never believe a window was raised when it was not; callers
    /// gate the control on [`Capabilities::process_activation`].
    fn activate_process(&self, _id: &str) -> Result<()> {
        Err(EuterpeError::unsupported(
            "bringing an application to the foreground",
        ))
    }

    /// Read a live level for an endpoint.
    ///
    /// The result always carries a [`MeterStatus`]: a backend that cannot meter
    /// the endpoint says so instead of returning a fabricated zero level.
    fn meter(&self, id: &DeviceId, direction: Direction) -> Result<MeterReading>;

    /// Register a callback for platform audio configuration changes.
    ///
    /// The callback runs on a platform thread whenever the operating system
    /// reports something that invalidates what EUTERPE displays or controls: the
    /// system default output device changed, a device was connected or removed,
    /// or the system volume / mute was changed outside EUTERPE. It must not
    /// block. Backends that cannot observe such changes return `false` and never
    /// invoke the callback.
    fn watch_changes(&self, _callback: ChangeListener) -> bool {
        false
    }

    /// Read a live level for any mixer source.
    ///
    /// Endpoints delegate to [`AudioBackend::meter`]; backends that can capture
    /// system output or individual applications (e.g. Core Audio Process Taps)
    /// override this to serve those sources too. A source this backend cannot
    /// meter is reported as [`MeterStatus::Unsupported`], never as silence.
    fn meter_source(&self, source: &ChannelId) -> Result<MeterReading> {
        match source {
            ChannelId::LocalDevice(device) => self.meter(&device.id, device.direction),
            _ => Ok(MeterReading::status(MeterStatus::Unsupported)),
        }
    }

    /// Read live levels for several sources in one call.
    ///
    /// The result holds one reading per source, in the order the sources were
    /// given. This exists because resolving a source can be far more expensive
    /// than reading its level: macOS re-reads and regroups the whole CoreAudio
    /// process list to resolve one application. A backend where that work can
    /// serve several sources at once overrides this; the default keeps the
    /// per-source behaviour of [`AudioBackend::meter_source`].
    fn meter_many(&self, sources: &[ChannelId]) -> Result<Vec<MeterReading>> {
        sources
            .iter()
            .map(|source| self.meter_source(source))
            .collect()
    }

    /// Report the state of the optional EUTERPE virtual audio device.
    ///
    /// The virtual device is a real, separately installed CoreAudio driver, not
    /// something EUTERPE fakes with a UI entry. A backend that ships no such
    /// driver answers honestly with [`VirtualDeviceStatus::unsupported`]; a
    /// backend that supports it probes the operating system for the device.
    fn virtual_device(&self) -> VirtualDeviceStatus {
        VirtualDeviceStatus::unsupported(
            "This platform does not provide the optional EUTERPE virtual audio device.",
        )
    }

    /// Convenience: a full snapshot composed from the primitives above.
    ///
    /// Never fails hard on individual optional reads: unavailable values become
    /// `None` so the UI can render a partial view instead of an error screen.
    fn snapshot(&self) -> Result<AudioSnapshot> {
        let devices = self.devices()?;
        let processes = self.processes().unwrap_or_default();
        let default_input = self.default_device(Direction::Input).ok().flatten();
        let default_output = self.default_device(Direction::Output).ok().flatten();
        let master_volume = self.master_volume().ok().flatten();
        let master_muted = self.master_mute().ok().flatten();
        Ok(AudioSnapshot {
            devices,
            processes,
            default_input,
            default_output,
            master_volume,
            master_muted,
            capabilities: self.capabilities(),
            taken_at_ms: now_ms(),
        })
    }
}

/// Validate a normalized volume value.
pub fn checked_volume(volume: f32) -> Result<f32> {
    if !volume.is_finite() || !(0.0..=1.0).contains(&volume) {
        return Err(EuterpeError::Other(format!(
            "volume {volume} out of range 0.0..=1.0"
        )));
    }
    Ok(volume)
}

/// Highest per-application boost factor the mixer offers.
///
/// Boost is a real gain applied to a single application's stream. Four times is
/// the ceiling: beyond it the amplified signal clips for almost every source, so
/// the control would stop being useful.
pub const MAX_BOOST: f32 = 4.0;

/// Validate a per-application volume, optionally allowing a boost above 100%.
///
/// A backend that advertises [`Capabilities::volume_boost`] passes
/// `allow_boost = true`, extending the accepted range to `0.0..=MAX_BOOST`.
/// Every other caller passes `false` and keeps the normalized `0.0..=1.0`
/// range, so a boost is only ever accepted where the backend truly applies it.
pub fn checked_process_volume(volume: f32, allow_boost: bool) -> Result<f32> {
    let max = if allow_boost { MAX_BOOST } else { 1.0 };
    if !volume.is_finite() || !(0.0..=max).contains(&volume) {
        return Err(EuterpeError::Other(format!(
            "process volume {volume} out of range 0.0..={max}"
        )));
    }
    Ok(volume)
}
