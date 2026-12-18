//! Networking subsystem: protocol, discovery, pairing, sessions and cloud.

pub mod cloud;
pub mod discovery;
pub mod pairing;
pub mod protocol;
pub mod session;

pub use cloud::{
    CloudClient, CloudConfig, CloudConflict, CloudError, CloudResult, CloudUser, DeviceContext,
    PendingChange, CENTRAL_BACKEND_URL,
};
pub use discovery::{DiscoveredPeer, Discovery, PeerRegistry};
pub use pairing::{PairingState, PairingStore};
pub use protocol::{
    AudioDatagramHeader, ChannelCommand, DEFAULT_AUDIO_PORT, DEFAULT_CONTROL_PORT, MDNS_SERVICE_TYPE,
    Message, PROTOCOL_VERSION, PeerIdentity, PeerRole, StreamDirection, StreamState, AUDIO_HEADER_LEN,
};
pub use session::{ControlClient, read_frame, start_server, write_frame};
