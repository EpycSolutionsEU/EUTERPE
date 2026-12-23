//! A capability-less backend used on targets without a native implementation.
//!
//! It exists so the core, the agent and the UI still compile and run (showing an
//! explicit "unsupported platform" state) on Linux or other targets.

use crate::audio::backend::AudioBackend;
use crate::audio::types::{
    AudioDevice, AudioProcess, Capabilities, DeviceId, Direction, MeterReading, MeterStatus,
};
use crate::error::{EuterpeError, Result};

/// Backend that supports nothing.
#[derive(Debug, Default)]
pub struct NullBackend;

impl NullBackend {
    /// Create a new null backend.
    pub fn new() -> Self {
        NullBackend
    }
}

fn unsupported<T>(what: &str) -> Result<T> {
    Err(EuterpeError::unsupported(format!(
        "{what} is not available on this platform"
    )))
}

impl AudioBackend for NullBackend {
    fn capabilities(&self) -> Capabilities {
        Capabilities {
            backend: "null".into(),
            version: env!("CARGO_PKG_VERSION").into(),
            master_volume: false,
            device_volume: false,
            device_mute: false,
            default_device_switch: false,
            wireless_connect: false,
            process_enumeration: false,
            per_process_volume: false,
            per_process_mute: false,
            volume_boost: false,
            per_process_routing: false,
            process_activation: false,
            input_metering: false,
            output_metering: false,
            notes: vec!["No native audio backend for this platform.".into()],
        }
    }

    fn refresh(&self) -> Result<()> {
        Ok(())
    }

    fn devices(&self) -> Result<Vec<AudioDevice>> {
        Ok(Vec::new())
    }

    fn default_device(&self, _direction: Direction) -> Result<Option<DeviceId>> {
        Ok(None)
    }

    fn set_default_device(&self, _direction: Direction, _id: &DeviceId) -> Result<()> {
        unsupported("setting the default device")
    }

    fn master_volume(&self) -> Result<Option<f32>> {
        Ok(None)
    }

    fn set_master_volume(&self, _volume: f32) -> Result<()> {
        unsupported("setting the master volume")
    }

    fn master_mute(&self) -> Result<Option<bool>> {
        Ok(None)
    }

    fn set_master_mute(&self, _muted: bool) -> Result<()> {
        unsupported("setting the master mute")
    }

    fn set_device_volume(&self, _id: &DeviceId, _direction: Direction, _volume: f32) -> Result<()> {
        unsupported("setting a device volume")
    }

    fn set_device_mute(&self, _id: &DeviceId, _direction: Direction, _muted: bool) -> Result<()> {
        unsupported("setting a device mute")
    }

    fn processes(&self) -> Result<Vec<AudioProcess>> {
        Ok(Vec::new())
    }

    fn set_process_volume(&self, _id: &str, _volume: f32) -> Result<()> {
        unsupported("setting an application volume")
    }

    fn set_process_mute(&self, _id: &str, _muted: bool) -> Result<()> {
        unsupported("setting an application mute")
    }

    fn meter(&self, _id: &DeviceId, _direction: Direction) -> Result<MeterReading> {
        Ok(MeterReading::status(MeterStatus::Unsupported))
    }
}
