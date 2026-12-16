//! Audio subsystem: portable types, the backend trait and the mixer model.

pub mod backend;
pub mod mixer;
pub mod types;

pub use backend::{AudioBackend, checked_volume};
pub use mixer::{ChannelId, ChannelOrigin, DeviceRef, MixerChannel, StreamRef, db_to_linear, linear_to_db};
pub use types::{
    AudioDevice, AudioProcess, AudioSnapshot, Capabilities, DeviceId, Direction, MeterLevel,
    MeterReading, MeterStatus, VirtualDeviceState, VirtualDeviceStatus, now_ms,
};
