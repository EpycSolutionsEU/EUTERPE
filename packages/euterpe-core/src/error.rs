//! Error types shared across the EUTERPE core.

use thiserror::Error;

/// Result alias used throughout the core.
pub type Result<T> = std::result::Result<T, EuterpeError>;

/// Errors that can originate from audio backends, networking or configuration.
#[derive(Debug, Error)]
pub enum EuterpeError {
    /// The requested operation is not supported by the current platform backend.
    #[error("operation not supported on this platform: {0}")]
    Unsupported(String),

    /// A referenced device, process or session does not exist.
    #[error("not found: {0}")]
    NotFound(String),

    /// The operating system denied access (e.g. missing microphone permission).
    #[error("permission denied: {0}")]
    PermissionDenied(String),

    /// The underlying audio backend reported an error.
    #[error("audio backend error: {0}")]
    Backend(String),

    /// Networking error.
    #[error("network error: {0}")]
    Network(String),

    /// Protocol framing or decoding error.
    #[error("protocol error: {0}")]
    Protocol(String),

    /// Configuration load/save error.
    #[error("config error: {0}")]
    Config(String),

    /// Generic I/O error.
    #[error(transparent)]
    Io(#[from] std::io::Error),

    /// Any other error.
    #[error("{0}")]
    Other(String),
}

impl EuterpeError {
    /// Helper to build a backend error from any displayable value.
    pub fn backend(msg: impl std::fmt::Display) -> Self {
        EuterpeError::Backend(msg.to_string())
    }

    /// Helper to build an unsupported error from any displayable value.
    pub fn unsupported(msg: impl std::fmt::Display) -> Self {
        EuterpeError::Unsupported(msg.to_string())
    }
}
