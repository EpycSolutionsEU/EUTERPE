//! Pairing and session authorisation.
//!
//! Every remote control action must be authorised. The trust model is:
//! 1. The host shows a short-lived 6 digit PIN.
//! 2. The client confirms the PIN once and is issued a per-device session token.
//! 3. Later connections present the token; the PIN is not needed again until it
//!    is regenerated or the token is revoked.
//!
//! Tokens are stored on the host, so revoking a device immediately invalidates
//! its access. (Transport confidentiality — Noise/TLS on the control socket —
//! is a separate, still-open milestone; see `research/NETWORKING.md`.)

use std::collections::HashMap;

use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Host-side pairing state.
pub struct PairingStore {
    pin: Mutex<String>,
    tokens: Mutex<HashMap<String, String>>,
}

impl PairingStore {
    /// Create a store with a fresh random PIN.
    pub fn new() -> Self {
        PairingStore {
            pin: Mutex::new(generate_pin()),
            tokens: Mutex::new(HashMap::new()),
        }
    }

    /// Restore a store from persisted state (issued tokens + PIN).
    pub fn from_parts(pin: String, tokens: HashMap<String, String>) -> Self {
        PairingStore {
            pin: Mutex::new(pin),
            tokens: Mutex::new(tokens),
        }
    }

    /// The current PIN.
    pub fn pin(&self) -> String {
        self.pin.lock().clone()
    }

    /// Replace the PIN with a new random value, invalidating nothing else.
    pub fn regenerate_pin(&self) -> String {
        let pin = generate_pin();
        *self.pin.lock() = pin.clone();
        pin
    }

    /// Constant-time-ish PIN comparison.
    pub fn verify_pin(&self, candidate: &str) -> bool {
        let expected = self.pin.lock().clone();
        expected.len() == candidate.len()
            && expected
                .bytes()
                .zip(candidate.bytes())
                .fold(0u8, |acc, (a, b)| acc | (a ^ b))
                == 0
    }

    /// Issue (or rotate) a token for a device.
    pub fn issue_token(&self, device_id: &str) -> String {
        let token = Uuid::new_v4().simple().to_string();
        self.tokens.lock().insert(device_id.to_string(), token.clone());
        token
    }

    /// Verify a token presented by a device.
    pub fn verify_token(&self, device_id: &str, token: &str) -> bool {
        self.tokens
            .lock()
            .get(device_id)
            .map(|stored| stored == token)
            .unwrap_or(false)
    }

    /// Revoke a device's token.
    pub fn revoke(&self, device_id: &str) {
        self.tokens.lock().remove(device_id);
    }

    /// Device ids that currently hold a token.
    pub fn paired_devices(&self) -> Vec<String> {
        self.tokens.lock().keys().cloned().collect()
    }

    /// Export for persistence.
    pub fn export(&self) -> PairingState {
        PairingState {
            pin: self.pin.lock().clone(),
            tokens: self.tokens.lock().clone(),
        }
    }
}

impl Default for PairingStore {
    fn default() -> Self {
        Self::new()
    }
}

/// Persistable pairing state.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct PairingState {
    /// Current PIN.
    pub pin: String,
    /// device_id -> token.
    pub tokens: HashMap<String, String>,
}

fn generate_pin() -> String {
    // Derive a 6 digit PIN from a v4 UUID (sufficient entropy for a LAN pairing
    // code that is displayed out-of-band and rotated on demand).
    let uuid = Uuid::new_v4();
    let bytes = uuid.as_bytes();
    let value = u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
    format!("{:06}", value % 1_000_000)
}
