//! The analytics event catalogue and its validation.
//!
//! Consent is only half of data minimisation; the other half is refusing
//! anything outside a fixed schema. Every event must name a known kind, carry a
//! parseable installation and event id, sit inside a bounded time window and
//! restrict its extra properties to the typed whitelist below. Anything else is
//! rejected instead of stored.

use serde::Deserialize;
use serde_json::{Map, Value};

/// Wire schema version understood by this build.
pub const SCHEMA_VERSION: i64 = 1;

/// Maximum events accepted in one batch.
pub const MAX_BATCH: usize = 50;

/// Maximum number of extra properties per event.
pub const MAX_PROPERTIES: usize = 8;

/// Largest e-mail-free, control-character-free version string.
const MAX_VERSION_LEN: usize = 32;
/// Largest operating system version string.
const MAX_OS_LEN: usize = 48;
/// Largest release channel string.
const MAX_CHANNEL_LEN: usize = 24;

/// An event may not be older than this (server clock) to limit backlog replay.
const MAX_PAST_MS: i64 = 30 * 24 * 60 * 60 * 1000;
/// An event may not be further in the future than this to limit clock abuse.
const MAX_FUTURE_MS: i64 = 5 * 60 * 1000;

/// The known event kinds. An event with any other kind is rejected.
pub const EVENT_KINDS: &[&str] = &[
    // Application lifecycle.
    "application_started",
    "application_closed",
    "application_session_started",
    "application_session_ended",
    // Installation.
    "installation_first_seen",
    "installation_active",
    "installation_version_changed",
    // Platform.
    "platform_detected",
    "operating_system_version_changed",
    // Feature usage.
    "local_mixer_opened",
    "remote_mixer_opened",
    "audio_stream_started",
    "audio_stream_ended",
    "device_connection_started",
    "device_connection_ended",
    "profile_created",
    "profile_loaded",
    // Updates (emitted from the existing GitHub updater).
    "update_available",
    "update_download_started",
    "update_download_completed",
    "update_installation_completed",
    "update_failed",
    // Stability.
    "application_error",
    "application_crash",
    "backend_connection_failed",
    "backend_connection_restored",
];

/// The platforms an event may declare.
pub const PLATFORMS: &[&str] = &["macos", "windows", "ios", "android", "linux"];

/// The type a whitelisted property value must have.
enum PropKind {
    /// A bounded text value.
    Text(usize),
    /// A finite number.
    Number,
}

/// A permitted extra property.
struct PropertyRule {
    key: &'static str,
    kind: PropKind,
}

/// The typed whitelist of extra properties. Any key not listed here is
/// rejected, so a client cannot smuggle free-form data into the store.
const PROPERTY_WHITELIST: &[PropertyRule] = &[
    PropertyRule {
        key: "errorCategory",
        kind: PropKind::Text(48),
    },
    PropertyRule {
        key: "errorCode",
        kind: PropKind::Text(48),
    },
    PropertyRule {
        key: "reason",
        kind: PropKind::Text(48),
    },
    PropertyRule {
        key: "fromVersion",
        kind: PropKind::Text(MAX_VERSION_LEN),
    },
    PropertyRule {
        key: "toVersion",
        kind: PropKind::Text(MAX_VERSION_LEN),
    },
    PropertyRule {
        key: "durationMs",
        kind: PropKind::Number,
    },
    PropertyRule {
        key: "count",
        kind: PropKind::Number,
    },
];

/// An event as received on the wire.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EventInput {
    /// Client-generated unique event id.
    pub event_id: String,
    /// Event kind, must be a member of [`EVENT_KINDS`].
    pub kind: String,
    /// Client clock time in milliseconds since the Unix epoch.
    pub occurred_at: i64,
    /// Pseudonymous installation id.
    pub installation_id: String,
    /// Application version.
    #[serde(default)]
    pub app_version: String,
    /// Platform, must be a member of [`PLATFORMS`].
    #[serde(default)]
    pub platform: String,
    /// Operating system version.
    #[serde(default)]
    pub os_version: String,
    /// Release channel (for example `stable` or `beta`).
    #[serde(default)]
    pub release_channel: String,
    /// Wire schema version.
    #[serde(default = "default_schema_version")]
    pub schema_version: i64,
    /// Extra, whitelisted properties.
    #[serde(default)]
    pub properties: Map<String, Value>,
}

/// Default schema version for requests that omit it.
fn default_schema_version() -> i64 {
    SCHEMA_VERSION
}

/// An event that passed validation and is ready to be stored.
#[derive(Debug)]
pub struct ValidatedEvent {
    /// Client-generated unique event id.
    pub event_id: String,
    /// Event kind.
    pub kind: String,
    /// Pseudonymous installation id.
    pub installation_id: String,
    /// Client clock time in milliseconds since the Unix epoch.
    pub occurred_at: i64,
    /// Application version.
    pub app_version: String,
    /// Platform.
    pub platform: String,
    /// Operating system version.
    pub os_version: String,
    /// Release channel.
    pub release_channel: String,
    /// Wire schema version.
    pub schema_version: i64,
    /// Validated extra properties.
    pub properties: Map<String, Value>,
}

/// Whether `kind` is a known event kind.
pub fn is_known_kind(kind: &str) -> bool {
    EVENT_KINDS.contains(&kind)
}

/// Ensure the batch and every event pass validation.
///
/// The returned vector preserves order. The first event to fail aborts the
/// batch so the client can drop the offending event instead of silently losing
/// the ones after it.
pub fn validate_batch(
    events: &[EventInput],
    now_ms: i64,
) -> Result<Vec<ValidatedEvent>, String> {
    if events.is_empty() {
        return Err("no events supplied".into());
    }
    if events.len() > MAX_BATCH {
        return Err(format!("batch larger than {MAX_BATCH} events"));
    }
    let mut validated = Vec::with_capacity(events.len());
    for (index, event) in events.iter().enumerate() {
        match validate(event, now_ms) {
            Ok(event) => validated.push(event),
            // Prefix the position so the client can identify the rejection.
            Err(reason) => return Err(format!("event {index}: {reason}")),
        }
    }
    Ok(validated)
}

/// Validate a single event.
pub fn validate(input: &EventInput, now_ms: i64) -> Result<ValidatedEvent, String> {
    if uuid::Uuid::parse_str(&input.event_id).is_err() {
        return Err("eventId must be a UUID".into());
    }
    if uuid::Uuid::parse_str(&input.installation_id).is_err() {
        return Err("installationId must be a UUID".into());
    }
    if !is_known_kind(&input.kind) {
        return Err(format!("unknown event kind '{}'", input.kind));
    }
    if input.schema_version != SCHEMA_VERSION {
        return Err(format!(
            "unsupported schemaVersion {} (expected {SCHEMA_VERSION})",
            input.schema_version
        ));
    }
    if input.occurred_at < now_ms - MAX_PAST_MS {
        return Err("occurredAt is too far in the past".into());
    }
    if input.occurred_at > now_ms + MAX_FUTURE_MS {
        return Err("occurredAt is in the future".into());
    }

    let platform = sanitize(input.platform.trim(), 16)?;
    let platform = if platform.is_empty() {
        "unknown".to_string()
    } else if PLATFORMS.contains(&platform.as_str()) {
        platform
    } else {
        return Err(format!("unsupported platform '{platform}'"));
    };

    let properties = validate_properties(&input.properties)?;

    Ok(ValidatedEvent {
        event_id: input.event_id.clone(),
        kind: input.kind.clone(),
        installation_id: input.installation_id.clone(),
        occurred_at: input.occurred_at,
        app_version: sanitize(input.app_version.trim(), MAX_VERSION_LEN)?,
        platform,
        os_version: sanitize(input.os_version.trim(), MAX_OS_LEN)?,
        release_channel: sanitize(input.release_channel.trim(), MAX_CHANNEL_LEN)?,
        schema_version: input.schema_version,
        properties,
    })
}

/// Reject a string that contains control characters or exceeds `max` characters.
fn sanitize(value: &str, max: usize) -> Result<String, String> {
    if value.chars().any(char::is_control) {
        return Err("value contains control characters".into());
    }
    if value.chars().count() > max {
        return Err(format!("value longer than {max} characters"));
    }
    Ok(value.to_string())
}

/// Validate the extra properties against the typed whitelist.
fn validate_properties(input: &Map<String, Value>) -> Result<Map<String, Value>, String> {
    if input.len() > MAX_PROPERTIES {
        return Err(format!("more than {MAX_PROPERTIES} properties"));
    }
    let mut output = Map::new();
    for (key, value) in input {
        let rule = PROPERTY_WHITELIST
            .iter()
            .find(|rule| rule.key == key)
            .ok_or_else(|| format!("property '{key}' is not allowed"))?;
        let checked = match rule.kind {
            PropKind::Text(max) => {
                let text = value
                    .as_str()
                    .ok_or_else(|| format!("property '{key}' must be text"))?;
                Value::String(sanitize(text.trim(), max)?)
            }
            PropKind::Number => {
                // Preserve integers as integers; fall back to a finite float.
                if let Some(integer) = value.as_i64() {
                    Value::from(integer)
                } else {
                    let number = value
                        .as_f64()
                        .filter(|number| number.is_finite())
                        .ok_or_else(|| format!("property '{key}' must be a finite number"))?;
                    Value::from(number)
                }
            }
        };
        output.insert(key.clone(), checked);
    }
    Ok(output)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const NOW: i64 = 1_700_000_000_000;

    fn event(kind: &str) -> EventInput {
        EventInput {
            event_id: "11111111-2222-4333-8444-555555555555".into(),
            kind: kind.into(),
            occurred_at: NOW,
            installation_id: "99999999-8888-4777-8666-555555555555".into(),
            app_version: "0.1.0-alpha.2".into(),
            platform: "macos".into(),
            os_version: "14.5".into(),
            release_channel: "stable".into(),
            schema_version: SCHEMA_VERSION,
            properties: Map::new(),
        }
    }

    #[test]
    fn accepts_a_known_event() {
        let validated = validate(&event("application_started"), NOW).unwrap();
        assert_eq!(validated.kind, "application_started");
        assert_eq!(validated.platform, "macos");
    }

    #[test]
    fn rejects_unknown_kind() {
        let mut input = event("application_started");
        input.kind = "exfiltrate_everything".into();
        assert!(validate(&input, NOW).is_err());
    }

    #[test]
    fn rejects_bad_identifiers() {
        let mut input = event("application_started");
        input.installation_id = "not-a-uuid".into();
        assert!(validate(&input, NOW).is_err());
    }

    #[test]
    fn rejects_far_future_and_far_past() {
        let mut future = event("application_started");
        future.occurred_at = NOW + MAX_FUTURE_MS + 1;
        assert!(validate(&future, NOW).is_err());

        let mut past = event("application_started");
        past.occurred_at = NOW - MAX_PAST_MS - 1;
        assert!(validate(&past, NOW).is_err());
    }

    #[test]
    fn unknown_platform_becomes_rejection() {
        let mut input = event("application_started");
        input.platform = "solaris".into();
        assert!(validate(&input, NOW).is_err());
    }

    #[test]
    fn empty_platform_is_stored_as_unknown() {
        let mut input = event("application_started");
        input.platform = String::new();
        assert_eq!(validate(&input, NOW).unwrap().platform, "unknown");
    }

    #[test]
    fn rejects_property_outside_whitelist() {
        let mut input = event("application_error");
        input.properties.insert("email".into(), json!("a@b.c"));
        assert!(validate(&input, NOW).is_err());
    }

    #[test]
    fn rejects_wrong_property_type() {
        let mut input = event("application_error");
        input.properties.insert("durationMs".into(), json!("soon"));
        assert!(validate(&input, NOW).is_err());
    }

    #[test]
    fn accepts_whitelisted_properties() {
        let mut input = event("application_error");
        input.properties.insert("errorCode".into(), json!("E_AUDIO"));
        input.properties.insert("durationMs".into(), json!(1234));
        let validated = validate(&input, NOW).unwrap();
        assert_eq!(validated.properties.len(), 2);
    }

    #[test]
    fn rejects_control_characters() {
        let mut input = event("application_started");
        input.app_version = "1.0\n2.0".into();
        assert!(validate(&input, NOW).is_err());
    }

    #[test]
    fn batch_size_is_bounded() {
        let batch: Vec<EventInput> = (0..=MAX_BATCH)
            .map(|_| event("application_started"))
            .collect();
        assert!(validate_batch(&batch, NOW).is_err());
    }

    #[test]
    fn empty_batch_is_rejected() {
        assert!(validate_batch(&[], NOW).is_err());
    }
}
