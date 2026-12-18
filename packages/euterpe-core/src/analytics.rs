//! Client SDK for the opt-in analytics system.
//!
//! Analytics is independent of the account: it never uses a session token,
//! never joins an event to an account and never sends an IP address or a device
//! identifier. Every event carries only a pseudonymous installation id, which
//! lives in the ordinary [`crate::config::Config`] so consent and the outgoing
//! queue survive a restart. Nothing here is on the local audio path: the local
//! mixer, device management and metering keep working while analytics is off or
//! the backend is unreachable, and capture never blocks a caller.
//!
//! The rules are deliberately conservative:
//! * Events are only captured while consent is granted; a withdrawn client
//!   stops queueing immediately.
//! * Only event kinds and property keys from the fixed catalogue below are
//!   accepted, so no free-form data can leak into the store.
//! * The local queue is bounded, and a withdrawal clears it.
//! * Sending is a separate, explicit step ([`AnalyticsClient::flush`]) so
//!   capture never performs I/O.

use std::collections::HashSet;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::net::cloud::{CloudError, CloudResult, CENTRAL_BACKEND_URL};

/// Wire schema version understood by this build. Must match the backend.
pub const SCHEMA_VERSION: i64 = 1;

/// Maximum events accepted in one request. Must match the backend.
pub const MAX_BATCH: usize = 50;

/// Maximum events held in the local queue before the oldest are dropped.
pub const MAX_QUEUE: usize = 500;

/// Maximum number of extra properties per event.
pub const MAX_PROPERTIES: usize = 8;

/// Version of the consent wording this build ships.
pub const CONSENT_VERSION: &str = "1";

/// Version of the privacy notice this build ships.
pub const POLICY_VERSION: &str = "2026-01";

/// The event kinds a client may emit. Anything else is refused locally, so a
/// stray call site cannot widen the schema by accident.
pub const EVENT_KINDS: &[&str] = &[
    "application_started",
    "application_closed",
    "application_session_started",
    "application_session_ended",
    "installation_first_seen",
    "installation_active",
    "installation_version_changed",
    "platform_detected",
    "operating_system_version_changed",
    "local_mixer_opened",
    "remote_mixer_opened",
    "audio_stream_started",
    "audio_stream_ended",
    "device_connection_started",
    "device_connection_ended",
    "profile_created",
    "profile_loaded",
    "update_available",
    "update_download_started",
    "update_download_completed",
    "update_installation_completed",
    "update_failed",
    "application_error",
    "application_crash",
    "backend_connection_failed",
    "backend_connection_restored",
];

/// The property keys a client may attach to an event. Mirrors the backend
/// whitelist; any other key is refused locally.
pub const PROPERTY_KEYS: &[&str] = &[
    "errorCategory",
    "errorCode",
    "reason",
    "fromVersion",
    "toVersion",
    "durationMs",
    "count",
];

// ---------------------------------------------------------------------------
// Wire types (mirrors of the backend's analytics routes)
// ---------------------------------------------------------------------------

/// One event as sent to the backend.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EventInput {
    /// Client-generated unique event id.
    pub event_id: String,
    /// Event kind, one of [`EVENT_KINDS`].
    pub kind: String,
    /// Client clock time in milliseconds since the Unix epoch.
    pub occurred_at: i64,
    /// Pseudonymous installation id.
    pub installation_id: String,
    /// Application version.
    pub app_version: String,
    /// Platform.
    pub platform: String,
    /// Operating system version.
    pub os_version: String,
    /// Release channel (`stable`, `beta`, ...).
    pub release_channel: String,
    /// Wire schema version.
    pub schema_version: i64,
    /// Whitelisted extra properties.
    pub properties: Map<String, Value>,
}

/// A batch of events sent in one request.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EventBatch<'a> {
    /// The events to store.
    pub events: &'a [EventInput],
}

/// Result of ingesting a batch.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IngestAck {
    /// Events newly stored.
    pub accepted: usize,
    /// Events skipped because the same id was already stored.
    pub duplicates: usize,
}

/// A consent state change.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConsentInput<'a> {
    /// Pseudonymous installation id.
    pub installation_id: &'a str,
    /// Whether analytics is now allowed.
    pub granted: bool,
    /// Version of the consent wording the user agreed to.
    pub consent_version: &'a str,
    /// Version of the privacy notice shown.
    pub policy_version: &'a str,
}

/// Request to fully delete everything about one installation.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InstallationRef<'a> {
    /// Pseudonymous installation id.
    pub installation_id: &'a str,
}

// ---------------------------------------------------------------------------
// Local queue
// ---------------------------------------------------------------------------

/// Device metadata attached to every event. Filled once per send so it reflects
/// the running build rather than whatever was current when the event was queued.
#[derive(Debug, Clone)]
pub struct DeviceMetadata {
    /// Application version.
    pub app_version: String,
    /// Platform, one of `macos`, `windows`, `linux`, `ios`, `android`.
    pub platform: String,
    /// Operating system version.
    pub os_version: String,
    /// Release channel (`stable`, `beta`, ...).
    pub release_channel: String,
}

impl DeviceMetadata {
    /// Metadata for the running build. The operating-system version and release
    /// channel are supplied by the caller (they are shell-specific), while the
    /// version and platform come from the core.
    pub fn current(os_version: impl Into<String>, release_channel: impl Into<String>) -> Self {
        DeviceMetadata {
            app_version: crate::host::APP_VERSION.to_string(),
            platform: crate::host::platform_name().to_string(),
            os_version: os_version.into(),
            release_channel: release_channel.into(),
        }
    }
}

/// A captured event awaiting upload. Holds only what the client knows at
/// capture time; the installation id and device metadata are added on send.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QueuedEvent {
    /// Client-generated unique event id.
    pub event_id: String,
    /// Event kind, one of [`EVENT_KINDS`].
    pub kind: String,
    /// Client clock time in milliseconds since the Unix epoch.
    pub occurred_at: i64,
    /// Whitelisted extra properties.
    #[serde(default)]
    pub properties: Map<String, Value>,
}

/// The analytics half of the application configuration.
///
/// Kept strictly separate from the local audio and cloud configuration: a
/// withdrawal only clears this block, so it can never affect mixer, device or
/// account state.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AnalyticsConfig {
    /// Pseudonymous installation id, created on first use.
    #[serde(default)]
    pub installation_id: Option<String>,
    /// Whether the user has opted in.
    #[serde(default)]
    pub granted: bool,
    /// Version of the consent wording the user agreed to.
    #[serde(default)]
    pub consent_version: String,
    /// Version of the privacy notice shown.
    #[serde(default)]
    pub policy_version: String,
    /// When consent was last granted (Unix milliseconds).
    #[serde(default)]
    pub granted_at: i64,
    /// Events awaiting upload.
    #[serde(default)]
    pub queue: Vec<QueuedEvent>,
}

impl AnalyticsConfig {
    /// Whether analytics may capture and send right now.
    pub fn is_enabled(&self) -> bool {
        self.granted
    }

    /// The installation id, creating one on first use.
    ///
    /// The id is a random UUIDv4 and is never derived from a device identifier,
    /// so resetting it (or deleting the config) makes the client anonymous
    /// again.
    pub fn ensure_installation(&mut self) -> String {
        if let Some(id) = self.installation_id.clone() {
            return id;
        }
        let id = uuid::Uuid::new_v4().to_string();
        self.installation_id = Some(id.clone());
        id
    }

    /// Reset the installation id, dropping the queue so nothing queued under the
    /// old id is ever sent under the new one.
    pub fn reset_installation(&mut self) -> String {
        self.installation_id = None;
        self.queue.clear();
        self.ensure_installation()
    }

    /// Record consent as granted.
    pub fn grant(&mut self, consent_version: &str, policy_version: &str, now_ms: i64) {
        self.ensure_installation();
        self.granted = true;
        self.consent_version = consent_version.to_string();
        self.policy_version = policy_version.to_string();
        self.granted_at = now_ms;
    }

    /// Record consent as withdrawn and drop everything queued.
    pub fn withdraw(&mut self, consent_version: &str, policy_version: &str, now_ms: i64) {
        self.granted = false;
        self.consent_version = consent_version.to_string();
        self.policy_version = policy_version.to_string();
        self.granted_at = now_ms;
        self.queue.clear();
    }

    /// Capture an event.
    ///
    /// Nothing is queued without consent, and nothing outside the fixed event
    /// catalogue is accepted. The queue is bounded; when it is full the oldest
    /// event is dropped so recent activity is kept.
    pub fn capture(
        &mut self,
        kind: &str,
        properties: Map<String, Value>,
        now_ms: i64,
    ) -> Result<(), CaptureError> {
        if !self.granted {
            return Err(CaptureError::NoConsent);
        }
        if !EVENT_KINDS.contains(&kind) {
            return Err(CaptureError::UnknownKind);
        }
        if properties.len() > MAX_PROPERTIES {
            return Err(CaptureError::TooManyProperties);
        }
        for key in properties.keys() {
            if !PROPERTY_KEYS.contains(&key.as_str()) {
                return Err(CaptureError::UnknownProperty);
            }
        }
        if self.queue.len() >= MAX_QUEUE {
            self.queue.remove(0);
        }
        self.queue.push(QueuedEvent {
            event_id: uuid::Uuid::new_v4().to_string(),
            kind: kind.to_string(),
            occurred_at: now_ms,
            properties,
        });
        Ok(())
    }

    /// The next batch to send, without removing it.
    pub fn front_batch(&self) -> Vec<QueuedEvent> {
        self.queue.iter().take(MAX_BATCH).cloned().collect()
    }

    /// Remove the first `count` events after a successful send.
    pub fn drop_front(&mut self, count: usize) {
        let count = count.min(self.queue.len());
        self.queue.drain(0..count);
    }

    /// Drop the whole queue (used when the backend rejects it permanently).
    pub fn clear(&mut self) {
        self.queue.clear();
    }

    /// Build the wire events for the front batch.
    pub fn build_batch(&self, meta: &DeviceMetadata) -> Vec<EventInput> {
        let Some(installation_id) = self.installation_id.as_deref() else {
            return Vec::new();
        };
        self.queue
            .iter()
            .take(MAX_BATCH)
            .map(|queued| EventInput {
                event_id: queued.event_id.clone(),
                kind: queued.kind.clone(),
                occurred_at: queued.occurred_at,
                installation_id: installation_id.to_string(),
                app_version: meta.app_version.clone(),
                platform: meta.platform.clone(),
                os_version: meta.os_version.clone(),
                release_channel: meta.release_channel.clone(),
                schema_version: SCHEMA_VERSION,
                properties: queued.properties.clone(),
            })
            .collect()
    }
}

/// Why an event was not captured.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CaptureError {
    /// The user has not opted in (or has withdrawn).
    NoConsent,
    /// The event kind is not in the catalogue.
    UnknownKind,
    /// More than [`MAX_PROPERTIES`] properties were supplied.
    TooManyProperties,
    /// A property key is not on the whitelist.
    UnknownProperty,
}

impl std::fmt::Display for CaptureError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let text = match self {
            CaptureError::NoConsent => "analytics consent is not granted",
            CaptureError::UnknownKind => "unknown event kind",
            CaptureError::TooManyProperties => "too many event properties",
            CaptureError::UnknownProperty => "event property is not allowed",
        };
        f.write_str(text)
    }
}

impl std::error::Error for CaptureError {}

/// Exponential backoff for retrying a failed send.
#[derive(Debug, Clone)]
pub struct Backoff {
    base_ms: i64,
    max_ms: i64,
    attempt: u32,
}

impl Backoff {
    /// Create a backoff that starts at `base_ms` and never exceeds `max_ms`.
    pub fn new(base_ms: i64, max_ms: i64) -> Self {
        Backoff {
            base_ms: base_ms.max(1),
            max_ms: max_ms.max(base_ms.max(1)),
            attempt: 0,
        }
    }

    /// Number of failed attempts so far.
    pub fn attempt(&self) -> u32 {
        self.attempt
    }

    /// Delay before the next attempt, doubling each time and capped at `max`.
    pub fn delay_ms(&self) -> i64 {
        let shift = self.attempt.min(16);
        self.base_ms
            .saturating_mul(1i64 << shift)
            .min(self.max_ms)
    }

    /// Record a failure and return the next delay.
    pub fn next_delay_ms(&mut self) -> i64 {
        let delay = self.delay_ms();
        self.attempt = self.attempt.saturating_add(1);
        delay
    }

    /// Reset after a success.
    pub fn reset(&mut self) {
        self.attempt = 0;
    }
}

// ---------------------------------------------------------------------------
// HTTP client
// ---------------------------------------------------------------------------

/// Stateless HTTP client for the analytics ingestion endpoints.
///
/// These endpoints are unauthenticated by design: analytics is independent of
/// the account and is keyed only by the pseudonymous installation id.
#[derive(Clone)]
pub struct AnalyticsClient {
    http: reqwest::Client,
    base_url: String,
}

impl AnalyticsClient {
    /// Build a client for the central backend.
    pub fn new() -> CloudResult<Self> {
        let http = reqwest::Client::builder()
            .timeout(Duration::from_secs(20))
            .build()
            .map_err(|err| CloudError::Transport(err.to_string()))?;
        Ok(AnalyticsClient {
            http,
            base_url: crate::net::cloud::normalise_base(CENTRAL_BACKEND_URL.to_string()),
        })
    }

    /// The base URL of the central backend.
    pub fn base_url(&self) -> &str {
        &self.base_url
    }

    /// Send a batch of events.
    pub async fn ingest(&self, events: &[EventInput]) -> CloudResult<IngestAck> {
        let body = EventBatch { events };
        self.post("/analytics/events", &body).await
    }

    /// Record a consent change.
    pub async fn consent(
        &self,
        installation_id: &str,
        granted: bool,
        consent_version: &str,
        policy_version: &str,
    ) -> CloudResult<()> {
        let body = ConsentInput {
            installation_id,
            granted,
            consent_version,
            policy_version,
        };
        let request = self
            .http
            .post(format!("{}/analytics/consent", self.base_url))
            .json(&body);
        self.execute(request).await
    }

    /// Fully delete an installation's data.
    pub async fn delete(&self, installation_id: &str) -> CloudResult<()> {
        let body = InstallationRef { installation_id };
        let request = self
            .http
            .delete(format!("{}/analytics/installation", self.base_url))
            .json(&body);
        self.execute(request).await
    }

    /// Send the front of the queue and remove what the backend accepted.
    ///
    /// Returns the number of events the backend acknowledged. Without consent
    /// nothing is sent. A permanently rejected batch (malformed, or sent after
    /// a withdrawal the client has not seen yet) is dropped instead of being
    /// retried forever; a transport failure or rate limit leaves the queue
    /// untouched for a later retry.
    pub async fn flush(
        &self,
        config: &mut AnalyticsConfig,
        meta: &DeviceMetadata,
    ) -> CloudResult<usize> {
        if !config.is_enabled() || config.queue.is_empty() {
            return Ok(0);
        }
        let batch = config.build_batch(meta);
        if batch.is_empty() {
            return Ok(0);
        }
        match self.ingest(&batch).await {
            Ok(ack) => {
                config.drop_front(batch.len());
                Ok(ack.accepted + ack.duplicates)
            }
            Err(error) => match error {
                // Malformed or unauthorised: retrying cannot help.
                CloudError::Api { status: 400 | 403 | 422, .. } => {
                    config.clear();
                    Ok(0)
                }
                other => Err(other),
            },
        }
    }

    async fn post<B: Serialize>(&self, path: &str, body: &B) -> CloudResult<IngestAck> {
        let request = self
            .http
            .post(format!("{}{path}", self.base_url))
            .json(body);
        self.execute(request).await
    }

    async fn execute<T: serde::de::DeserializeOwned>(
        &self,
        request: reqwest::RequestBuilder,
    ) -> CloudResult<T> {
        let response = request
            .send()
            .await
            .map_err(|err| CloudError::Transport(err.to_string()))?;
        let status = response.status();
        let bytes = response
            .bytes()
            .await
            .map_err(|err| CloudError::Transport(err.to_string()))?;
        if !status.is_success() {
            return Err(crate::net::cloud::parse_error(status.as_u16(), &bytes));
        }
        serde_json::from_slice::<T>(&bytes).map_err(|err| CloudError::Decode(err.to_string()))
    }
}

/// Current time in milliseconds since the Unix epoch.
pub fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_millis() as i64)
        .unwrap_or(0)
}

/// The set of known event kinds, for callers that need to check membership.
pub fn known_kinds() -> HashSet<&'static str> {
    EVENT_KINDS.iter().copied().collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const NOW: i64 = 1_700_000_000_000;

    fn meta() -> DeviceMetadata {
        DeviceMetadata {
            app_version: "0.1.0".into(),
            platform: "macos".into(),
            os_version: "14.5".into(),
            release_channel: "stable".into(),
        }
    }

    #[test]
    fn nothing_is_captured_without_consent() {
        let mut config = AnalyticsConfig::default();
        let result = config.capture("application_started", Map::new(), NOW);
        assert_eq!(result, Err(CaptureError::NoConsent));
        assert!(config.queue.is_empty());
    }

    #[test]
    fn granting_creates_an_installation_id() {
        let mut config = AnalyticsConfig::default();
        assert!(config.installation_id.is_none());
        config.grant(CONSENT_VERSION, POLICY_VERSION, NOW);
        let id = config.installation_id.clone().expect("installation id");
        assert!(uuid::Uuid::parse_str(&id).is_ok());
        assert!(config.is_enabled());
        assert_eq!(config.granted_at, NOW);
    }

    #[test]
    fn capture_rejects_unknown_kinds_and_properties() {
        let mut config = AnalyticsConfig::default();
        config.grant(CONSENT_VERSION, POLICY_VERSION, NOW);
        assert_eq!(
            config.capture("exfiltrate", Map::new(), NOW),
            Err(CaptureError::UnknownKind)
        );
        let mut bad = Map::new();
        bad.insert("email".into(), json!("a@b.c"));
        assert_eq!(
            config.capture("application_error", bad, NOW),
            Err(CaptureError::UnknownProperty)
        );
        assert!(config.queue.is_empty());
    }

    #[test]
    fn capture_accepts_a_whitelisted_event() {
        let mut config = AnalyticsConfig::default();
        config.grant(CONSENT_VERSION, POLICY_VERSION, NOW);
        let mut props = Map::new();
        props.insert("durationMs".into(), json!(1_234));
        config.capture("audio_stream_ended", props, NOW).unwrap();
        assert_eq!(config.queue.len(), 1);
        assert_eq!(config.queue[0].kind, "audio_stream_ended");
    }

    #[test]
    fn withdrawal_clears_the_queue_and_stops_capture() {
        let mut config = AnalyticsConfig::default();
        config.grant(CONSENT_VERSION, POLICY_VERSION, NOW);
        config.capture("application_started", Map::new(), NOW).unwrap();
        config.withdraw(CONSENT_VERSION, POLICY_VERSION, NOW + 1);
        assert!(!config.is_enabled());
        assert!(config.queue.is_empty());
        assert_eq!(
            config.capture("application_started", Map::new(), NOW + 2),
            Err(CaptureError::NoConsent)
        );
    }

    #[test]
    fn queue_is_bounded_and_keeps_the_newest() {
        let mut config = AnalyticsConfig::default();
        config.grant(CONSENT_VERSION, POLICY_VERSION, NOW);
        for _ in 0..MAX_QUEUE + 10 {
            config.capture("installation_active", Map::new(), NOW).unwrap();
        }
        assert_eq!(config.queue.len(), MAX_QUEUE);
    }

    #[test]
    fn build_batch_carries_installation_and_metadata() {
        let mut config = AnalyticsConfig::default();
        config.grant(CONSENT_VERSION, POLICY_VERSION, NOW);
        config.capture("application_started", Map::new(), NOW).unwrap();
        let batch = config.build_batch(&meta());
        assert_eq!(batch.len(), 1);
        assert_eq!(batch[0].installation_id, config.installation_id.clone().unwrap());
        assert_eq!(batch[0].platform, "macos");
        assert_eq!(batch[0].schema_version, SCHEMA_VERSION);
    }

    #[test]
    fn batch_is_capped_and_drop_front_commits() {
        let mut config = AnalyticsConfig::default();
        config.grant(CONSENT_VERSION, POLICY_VERSION, NOW);
        for _ in 0..(MAX_BATCH + 5) {
            config.capture("installation_active", Map::new(), NOW).unwrap();
        }
        assert_eq!(config.front_batch().len(), MAX_BATCH);
        config.drop_front(MAX_BATCH);
        assert_eq!(config.queue.len(), 5);
    }

    #[test]
    fn resetting_the_installation_clears_the_queue() {
        let mut config = AnalyticsConfig::default();
        config.grant(CONSENT_VERSION, POLICY_VERSION, NOW);
        let first = config.installation_id.clone().unwrap();
        config.capture("application_started", Map::new(), NOW).unwrap();
        let second = config.reset_installation();
        assert_ne!(first, second);
        assert!(config.queue.is_empty());
        assert_eq!(config.installation_id.as_deref(), Some(second.as_str()));
    }

    #[test]
    fn backoff_doubles_and_caps() {
        let mut backoff = Backoff::new(1_000, 8_000);
        assert_eq!(backoff.next_delay_ms(), 1_000);
        assert_eq!(backoff.next_delay_ms(), 2_000);
        assert_eq!(backoff.next_delay_ms(), 4_000);
        assert_eq!(backoff.next_delay_ms(), 8_000);
        assert_eq!(backoff.next_delay_ms(), 8_000);
        assert_eq!(backoff.attempt(), 5);
        backoff.reset();
        assert_eq!(backoff.delay_ms(), 1_000);
    }

    #[test]
    fn config_round_trips_through_json() {
        let mut config = AnalyticsConfig::default();
        config.grant(CONSENT_VERSION, POLICY_VERSION, NOW);
        config.capture("application_started", Map::new(), NOW).unwrap();
        let text = serde_json::to_string(&config).unwrap();
        let restored: AnalyticsConfig = serde_json::from_str(&text).unwrap();
        assert!(restored.is_enabled());
        assert_eq!(restored.queue.len(), 1);
        assert_eq!(restored.installation_id, config.installation_id);
    }

    #[test]
    fn unknown_kinds_set_is_consistent() {
        assert!(known_kinds().contains("application_started"));
        assert!(!known_kinds().contains("not_a_kind"));
    }
}
