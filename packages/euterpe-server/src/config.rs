//! Server configuration, read from the environment.

use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

/// Current time in Unix milliseconds.
pub fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_millis() as i64)
        .unwrap_or(0)
}

/// Runtime configuration for the backend.
#[derive(Debug, Clone)]
pub struct ServerConfig {
    /// Address to bind, e.g. `0.0.0.0:8787`.
    pub bind: String,
    /// SQLite database path.
    pub db_path: PathBuf,
    /// Development mode. When on, one-time e-mail tokens are returned by the
    /// API so the account flow can be exercised without a mail transport.
    pub dev_mode: bool,
    /// Session lifetime in milliseconds.
    pub session_ttl_ms: i64,
    /// E-mail token lifetime in milliseconds.
    pub email_token_ttl_ms: i64,
}

impl Default for ServerConfig {
    fn default() -> Self {
        ServerConfig {
            bind: std::env::var("EUTERPE_BIND").unwrap_or_else(|_| "127.0.0.1:8787".into()),
            db_path: std::env::var("EUTERPE_DB")
                .map(PathBuf::from)
                .unwrap_or_else(|_| PathBuf::from("euterpe-server.sqlite")),
            dev_mode: matches!(
                std::env::var("EUTERPE_DEV_MODE").as_deref(),
                Ok("1") | Ok("true") | Ok("yes")
            ),
            session_ttl_ms: 30 * 24 * 60 * 60 * 1000,
            email_token_ttl_ms: 60 * 60 * 1000,
        }
    }
}
