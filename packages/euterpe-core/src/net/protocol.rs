//! EUTERPE Control Protocol (ECP/1).
//!
//! This is an original, independently designed protocol. It is NOT derived from
//! AudioRelay's wire format (which was not recovered and must not be copied).
//!
//! Design goals:
//! * **Separate planes** – a reliable control plane (TCP) carries audio state and
//!   commands; a low-latency datagram plane (UDP) carries encoded audio. The two
//!   are fully independent, so remote mixing works with streaming disabled.
//! * **Independent streams** – every stream has its own id and direction, so
//!   full-duplex is the default rather than a special case.
//! * **Explicit versioning** – a handshake rejects incompatible peers.
//!
//! Control frames are length-prefixed JSON: a big-endian `u32` length followed
//! by that many UTF-8 bytes of a serialised [`Message`].

use serde::{Deserialize, Serialize};

use crate::audio::types::{AudioSnapshot, Capabilities};

/// Protocol major version. Peers must match exactly.
pub const PROTOCOL_VERSION: u16 = 1;

/// Default TCP port for the control plane.
pub const DEFAULT_CONTROL_PORT: u16 = 47810;

/// Default UDP port for the audio plane.
pub const DEFAULT_AUDIO_PORT: u16 = 47811;

/// mDNS service type used for LAN discovery.
pub const MDNS_SERVICE_TYPE: &str = "_euterpe._tcp.local.";

/// Hard limit on a single control frame (1 MiB) to bound memory use.
pub const MAX_FRAME_BYTES: u32 = 1024 * 1024;

/// The role a peer plays in a session. Both peers may hold both roles at once,
/// which is what enables symmetric full-duplex operation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PeerRole {
    /// Hosts the audio system (exports control + capture).
    Host,
    /// Consumes remote control and/or audio.
    Client,
}

/// Direction of a single audio stream.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StreamDirection {
    /// Audio flowing from the peer to us.
    Incoming,
    /// Audio flowing from us to the peer.
    Outgoing,
}

/// Identity advertised by a peer.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PeerIdentity {
    /// Stable device id (UUID persisted in config).
    pub device_id: String,
    /// Human readable device name.
    pub device_name: String,
    /// Platform string, e.g. "macos", "windows", "ios", "android".
    pub platform: String,
    /// EUTERPE version.
    pub app_version: String,
    /// Advertised roles.
    pub roles: Vec<PeerRole>,
}

/// A control command targeting a single mixer channel.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "op")]
pub enum ChannelCommand {
    /// Set a normalized volume 0.0..=1.0.
    SetVolume { volume: f32 },
    /// Set the mute flag.
    SetMute { muted: bool },
    /// Set a fader gain in dB (mixer-level, applied locally).
    SetGainDb { gain_db: f32 },
    /// Set solo.
    SetSolo { solo: bool },
    /// Add or replace the routing destinations.
    SetRoutes { routes: Vec<String> },
}

/// A control-plane message.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "kind")]
pub enum Message {
    /// First frame after connecting. Exchange of identities + versions.
    Hello {
        /// Protocol version of the sender.
        protocol_version: u16,
        /// Sender identity.
        identity: PeerIdentity,
        /// Sender capabilities.
        capabilities: Capabilities,
        /// True when the sender already holds a valid session token.
        has_token: bool,
    },
    /// Response to [`Message::Hello`].
    HelloAck {
        /// Host protocol version.
        protocol_version: u16,
        /// Host identity.
        identity: PeerIdentity,
        /// Host capabilities.
        capabilities: Capabilities,
        /// Whether a pairing PIN is required (no valid token presented).
        pairing_required: bool,
    },
    /// Client presents a pairing PIN.
    PairRequest {
        /// 6 digit PIN displayed on the host.
        pin: String,
        /// Client device id.
        device_id: String,
    },
    /// Host answer to a pairing request.
    PairResult {
        /// Whether pairing succeeded.
        ok: bool,
        /// Session token to present on subsequent connections.
        token: Option<String>,
        /// Human readable failure reason.
        reason: Option<String>,
    },
    /// Client presents a previously issued token.
    Authenticate {
        /// Device id.
        device_id: String,
        /// Session token.
        token: String,
    },
    /// Host answer to [`Message::Authenticate`].
    Authenticated {
        /// Whether the token was accepted.
        ok: bool,
    },
    /// Request the full host audio snapshot.
    GetSnapshot,
    /// A full audio snapshot (response or unsolicited push).
    Snapshot {
        /// The snapshot.
        snapshot: Box<AudioSnapshot>,
    },
    /// Apply a command to a mixer channel.
    Command {
        /// Target channel, encoded as a server-side channel id string.
        channel: String,
        /// The command.
        command: ChannelCommand,
    },
    /// Result of a [`Message::Command`].
    CommandResult {
        /// Correlates with the request id.
        request_id: u64,
        /// Whether it succeeded.
        ok: bool,
        /// Error text on failure.
        error: Option<String>,
    },
    /// Ask the host to start an audio stream.
    StartStream {
        /// Stream id chosen by the requester.
        stream: String,
        /// Direction relative to the requester.
        direction: StreamDirection,
        /// Source channel id (device/application) on the host.
        source: String,
        /// Target device id, when known.
        sink: Option<String>,
        /// Requested Opus bitrate in bits per second.
        bitrate: u32,
    },
    /// Ask the host to stop an audio stream.
    StopStream {
        /// Stream id.
        stream: String,
    },
    /// Stream lifecycle notification.
    StreamState {
        /// Stream id.
        stream: String,
        /// Current state.
        state: StreamState,
        /// Negotiated sample rate.
        sample_rate: Option<u32>,
        /// Negotiated channel count.
        channels: Option<u16>,
    },
    /// Periodic liveness + liveness statistics.
    Heartbeat {
        /// Monotonic sequence number.
        seq: u64,
        /// Sender uptime in milliseconds.
        uptime_ms: u64,
    },
    /// Heartbeat reply.
    HeartbeatAck {
        /// Echoed sequence number.
        seq: u64,
    },
    /// A structured error.
    Error {
        /// Machine readable code.
        code: String,
        /// Human readable message.
        message: String,
    },
}

/// Lifecycle state of an audio stream.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StreamState {
    /// Requested, not yet flowing.
    Starting,
    /// Actively carrying audio.
    Active,
    /// Temporarily stalled (jitter buffer rebuilding).
    Recovering,
    /// Stopped.
    Stopped,
    /// Failed.
    Failed,
}

/// Serialise a message into a length-prefixed frame.
pub fn encode_frame(message: &Message) -> crate::error::Result<Vec<u8>> {
    let payload = serde_json::to_vec(message)
        .map_err(|e| crate::error::EuterpeError::Protocol(format!("encode: {e}")))?;
    if payload.len() as u32 > MAX_FRAME_BYTES {
        return Err(crate::error::EuterpeError::Protocol(format!(
            "frame too large: {} bytes",
            payload.len()
        )));
    }
    let mut frame = Vec::with_capacity(4 + payload.len());
    frame.extend_from_slice(&(payload.len() as u32).to_be_bytes());
    frame.extend_from_slice(&payload);
    Ok(frame)
}

/// Decode a payload (without the length prefix) into a message.
pub fn decode_payload(payload: &[u8]) -> crate::error::Result<Message> {
    serde_json::from_slice(payload)
        .map_err(|e| crate::error::EuterpeError::Protocol(format!("decode: {e}")))
}

/// Read the frame length from a 4 byte big-endian header.
pub fn frame_length(header: [u8; 4]) -> crate::error::Result<u32> {
    let length = u32::from_be_bytes(header);
    if length > MAX_FRAME_BYTES {
        return Err(crate::error::EuterpeError::Protocol(format!(
            "declared frame length {length} exceeds limit"
        )));
    }
    Ok(length)
}

/// Header describing one UDP audio datagram.
///
/// The audio plane is deliberately minimal: a small fixed header followed by an
/// Opus packet. Sequence + timestamp fields let the receiver build a jitter
/// buffer, detect loss/reordering and correct clock drift.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AudioDatagramHeader {
    /// Stream id (hashed to 32 bits).
    pub stream_id: u32,
    /// Monotonic packet sequence.
    pub sequence: u32,
    /// Capture timestamp in 48 kHz sample units (for drift correction).
    pub timestamp: u32,
    /// 0 = PCM, 1 = Opus.
    pub codec: u8,
    /// Number of audio channels.
    pub channels: u8,
}

/// Serialised size of [`AudioDatagramHeader`].
pub const AUDIO_HEADER_LEN: usize = 4 + 4 + 4 + 1 + 1;

impl AudioDatagramHeader {
    /// Write the header into a 14 byte buffer.
    pub fn encode(&self) -> [u8; AUDIO_HEADER_LEN] {
        let mut buf = [0u8; AUDIO_HEADER_LEN];
        buf[0..4].copy_from_slice(&self.stream_id.to_be_bytes());
        buf[4..8].copy_from_slice(&self.sequence.to_be_bytes());
        buf[8..12].copy_from_slice(&self.timestamp.to_be_bytes());
        buf[12] = self.codec;
        buf[13] = self.channels;
        buf
    }

    /// Parse a header from a datagram.
    pub fn decode(buf: &[u8]) -> crate::error::Result<Self> {
        if buf.len() < AUDIO_HEADER_LEN {
            return Err(crate::error::EuterpeError::Protocol(format!(
                "audio datagram too short: {} bytes",
                buf.len()
            )));
        }
        Ok(AudioDatagramHeader {
            stream_id: u32::from_be_bytes([buf[0], buf[1], buf[2], buf[3]]),
            sequence: u32::from_be_bytes([buf[4], buf[5], buf[6], buf[7]]),
            timestamp: u32::from_be_bytes([buf[8], buf[9], buf[10], buf[11]]),
            codec: buf[12],
            channels: buf[13],
        })
    }
}

/// Hash a stream id string into the 32 bit datagram stream id.
pub fn stream_id_of(stream: &str) -> u32 {
    // FNV-1a, chosen for speed and stable output across platforms.
    let mut hash: u32 = 0x811c_9dc5;
    for byte in stream.as_bytes() {
        hash ^= *byte as u32;
        hash = hash.wrapping_mul(0x0100_0193);
    }
    hash
}
