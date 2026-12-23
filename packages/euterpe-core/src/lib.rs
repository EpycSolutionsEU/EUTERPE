//! EUTERPE shared core.
//!
//! This crate is the portable heart of EUTERPE: it is used unchanged by the
//! desktop application (Tauri), the headless control agent and, through the
//! mobile bindings, by the iOS and Android companion apps.
//!
//! Layering:
//! * [`audio`] – platform independent audio types, the [`audio::AudioBackend`]
//!   trait and the mixer model.
//! * [`platform`] – the concrete backend for the current target (CoreAudio on
//!   macOS, WASAPI on Windows, a null backend elsewhere).
//! * [`net`] – the original ECP/1 protocol, LAN discovery, pairing and the
//!   control-plane session.
//! * [`host`] – the state container that ties a backend, configuration, pairing
//!   and the mixer together; the single entry point for local *and* remote
//!   control.
//! * [`config`] – persistent JSON configuration and saved profiles.
//! * [`diagnostics`] – cheap counters surfaced by the Diagnostics view.
//! * [`analytics`] – the opt-in, pseudonymous analytics client and its queue.

pub mod analytics;
pub mod audio;
pub mod config;
pub mod diagnostics;
pub mod ducking;
pub mod error;
#[cfg(feature = "ffi")]
pub mod ffi;
#[cfg(feature = "android-jni")]
pub mod jni_bridge;
pub mod host;
pub mod net;
pub mod platform;
pub mod virtual_device;

pub use analytics::{AnalyticsClient, AnalyticsConfig, DeviceMetadata, QueuedEvent};
pub use audio::{
    AudioBackend, AudioDevice, AudioProcess, AudioSnapshot, Capabilities, ChannelId, ChannelOrigin,
    DeviceId, Direction, MeterLevel, MeterReading, MeterStatus, MixerChannel, VirtualDeviceState,
    VirtualDeviceStatus,
};
pub use config::{Config, ConfigStore, InstallTarget, Profile, VirtualDeviceConfig};
pub use diagnostics::{Counter, Diagnostics, DiagnosticsReport};
pub use error::{EuterpeError, Result};
pub use host::{APP_VERSION, Host, channel_from_wire, channel_to_wire, platform_name};

/// The EUTERPE version string.
pub fn version() -> &'static str {
    APP_VERSION
}
