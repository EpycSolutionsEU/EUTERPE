//! Local mixer: the portable mixing model shared by the local and remote views.
//!
//! A [`MixerChannel`] represents one controllable audio source (a local
//! endpoint, a local application, an incoming remote stream or an outgoing
//! remote stream). Channels are identified by a [`ChannelId`] that encodes
//! *where* the source lives so a remote application can never be confused with
//! a local one.

use serde::{Deserialize, Serialize};

use crate::audio::types::{Direction, MeterLevel, ProcessKind};

/// Whether a channel represents local hardware/software or a remote host.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChannelOrigin {
    /// Local system output (master).
    LocalSystem,
    /// Local audio endpoint (device).
    LocalDevice,
    /// Local application/process.
    LocalApplication,
    /// Audio received from a remote peer (incoming stream).
    RemoteIncoming,
    /// Microphone or other input sent to a remote peer (outgoing stream).
    RemoteOutgoing,
}

/// Identifies a mixer channel including its origin.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "origin", content = "ref_id")]
pub enum ChannelId {
    /// The local system master output.
    LocalSystem,
    /// A local endpoint.
    LocalDevice(DeviceRef),
    /// A local application process.
    LocalApplication(String),
    /// An incoming stream from a remote device.
    RemoteIncoming(StreamRef),
    /// An outgoing stream to a remote device.
    RemoteOutgoing(StreamRef),
}

/// A local device reference with direction.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct DeviceRef {
    /// Device id.
    pub id: String,
    /// Direction.
    pub direction: Direction,
}

/// A stream reference on a remote device.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct StreamRef {
    /// Stable device id of the peer.
    pub peer: String,
    /// Stream identifier (independent per direction).
    pub stream: String,
}

impl ChannelId {
    /// Classify the channel origin.
    pub fn origin(&self) -> ChannelOrigin {
        match self {
            ChannelId::LocalSystem => ChannelOrigin::LocalSystem,
            ChannelId::LocalDevice(_) => ChannelOrigin::LocalDevice,
            ChannelId::LocalApplication(_) => ChannelOrigin::LocalApplication,
            ChannelId::RemoteIncoming(_) => ChannelOrigin::RemoteIncoming,
            ChannelId::RemoteOutgoing(_) => ChannelOrigin::RemoteOutgoing,
        }
    }

    /// True when the channel is owned by the local machine.
    pub fn is_local(&self) -> bool {
        !matches!(
            self,
            ChannelId::RemoteIncoming(_) | ChannelId::RemoteOutgoing(_)
        )
    }
}

/// One mixer channel.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MixerChannel {
    /// Channel identity.
    pub id: ChannelId,
    /// Display name.
    pub name: String,
    /// Fader gain in dB. 0 dB is unity.
    pub gain_db: f32,
    /// Mute flag.
    pub muted: bool,
    /// Optional solo flag (mixer convenience).
    pub solo: bool,
    /// Live level, updated by the metering subsystem.
    pub level: MeterLevel,
    /// True when this channel can be written back to the OS.
    pub writable: bool,
    /// Routing destination ids (output devices or remote peers).
    pub routes: Vec<String>,
    /// Source classification. Helpers are hidden from the default view so the
    /// mixer stays focused on real, user-facing sources.
    #[serde(default)]
    pub kind: ProcessKind,
    /// Application icon as a `data:` URI, when the platform provides one.
    #[serde(default)]
    pub icon: Option<String>,
}

impl MixerChannel {
    /// Create a channel at unity gain.
    pub fn new(id: ChannelId, name: impl Into<String>, writable: bool) -> Self {
        MixerChannel {
            id,
            name: name.into(),
            gain_db: 0.0,
            muted: false,
            solo: false,
            level: MeterLevel::SILENT,
            writable,
            routes: Vec::new(),
            kind: ProcessKind::default(),
            icon: None,
        }
    }

    /// Linear gain derived from the dB fader, honouring mute and solo.
    pub fn linear_gain(&self, any_solo: bool) -> f32 {
        if self.muted || (any_solo && !self.solo) {
            return 0.0;
        }
        db_to_linear(self.gain_db)
    }
}

/// Convert decibels to linear amplitude.
pub fn db_to_linear(db: f32) -> f32 {
    10f32.powf(db / 20.0)
}

/// Convert linear amplitude to decibels.
pub fn linear_to_db(linear: f32) -> f32 {
    if linear <= 0.0 {
        f32::NEG_INFINITY
    } else {
        20.0 * linear.log10()
    }
}
