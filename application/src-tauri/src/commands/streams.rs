//! Streaming subsystem commands.

use serde::Serialize;
use tauri::State;

use crate::state::AppState;

/// One audio stream (populated once the UDP audio plane is enabled).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StreamInfo {
    /// Stream id.
    pub id: String,
    /// `incoming` or `outgoing`.
    pub direction: String,
    /// Peer device id.
    pub peer: String,
    /// Codec name.
    pub codec: String,
    /// Target bitrate in bits per second.
    pub bitrate: u32,
    /// Lifecycle state.
    pub state: String,
}

/// Streaming subsystem status.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StreamsStatus {
    /// Whether the audio plane is compiled in and enabled.
    pub plane_enabled: bool,
    /// Active streams.
    pub streams: Vec<StreamInfo>,
    /// Explanation shown when no streams exist.
    pub note: String,
}

/// Streams currently carrying audio.
///
/// The UDP audio plane is a separate milestone; until it is enabled this
/// honestly reports that no streams exist rather than showing fake ones.
#[tauri::command]
pub fn get_streams(_state: State<'_, AppState>) -> StreamsStatus {
    StreamsStatus {
        plane_enabled: false,
        streams: Vec::new(),
        note: "The UDP audio plane (Opus over RTP-style datagrams) is not enabled in this build. \
               Remote control and mixing work without it; see the roadmap for the streaming milestone."
            .to_string(),
    }
}
