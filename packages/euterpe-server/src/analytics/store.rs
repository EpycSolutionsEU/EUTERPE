//! Persistence for analytics installations, events and consent.
//!
//! Every function takes the connection the caller already holds from
//! [`crate::db::Db::with`]; none of them open their own. Raw event rows are the
//! only place an installation id is linked to activity, and they are bounded by
//! [`super::RETENTION_DAYS`].

use rusqlite::{params, Connection, OptionalExtension};

use crate::config::now_ms;
use crate::error::ApiResult;

use super::ValidatedEvent;

/// Insert or refresh an installation. Returns `true` when it is seen for the
/// first time. Empty descriptive fields never overwrite a known value.
pub fn upsert_installation(
    conn: &Connection,
    installation_id: &str,
    platform: &str,
    os_version: &str,
    app_version: &str,
    release_channel: &str,
) -> ApiResult<bool> {
    let now = now_ms();
    let known: Option<i64> = conn
        .query_row(
            "SELECT first_seen_at FROM analytics_installations WHERE id = ?1",
            [installation_id],
            |row| row.get(0),
        )
        .optional()?;
    conn.execute(
        "INSERT INTO analytics_installations
            (id, platform, os_version, app_version, release_channel, first_seen_at, last_seen_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?6)
         ON CONFLICT(id) DO UPDATE SET
            last_seen_at    = excluded.last_seen_at,
            platform        = CASE WHEN excluded.platform != ''        THEN excluded.platform        ELSE platform        END,
            os_version      = CASE WHEN excluded.os_version != ''      THEN excluded.os_version      ELSE os_version      END,
            app_version     = CASE WHEN excluded.app_version != ''     THEN excluded.app_version     ELSE app_version     END,
            release_channel = CASE WHEN excluded.release_channel != '' THEN excluded.release_channel ELSE release_channel END",
        params![installation_id, platform, os_version, app_version, release_channel, now],
    )?;
    Ok(known.is_none())
}

/// Whether an installation id is known.
pub fn installation_exists(conn: &Connection, installation_id: &str) -> ApiResult<bool> {
    let found: Option<String> = conn
        .query_row(
            "SELECT id FROM analytics_installations WHERE id = ?1",
            [installation_id],
            |row| row.get(0),
        )
        .optional()?;
    Ok(found.is_some())
}

/// Insert one event. Returns `false` when the event id was already stored
/// (duplicate delivery), which the caller reports but does not treat as an
/// error.
pub fn insert_event(conn: &Connection, event: &ValidatedEvent, received_at: i64) -> ApiResult<bool> {
    let properties = serde_json::to_string(&event.properties)?;
    let changed = conn.execute(
        "INSERT OR IGNORE INTO analytics_events
            (event_id, installation_id, kind, occurred_at, received_at,
             app_version, platform, os_version, release_channel, schema_version, properties)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
        params![
            event.event_id,
            event.installation_id,
            event.kind,
            event.occurred_at,
            received_at,
            event.app_version,
            event.platform,
            event.os_version,
            event.release_channel,
            event.schema_version,
            properties
        ],
    )?;
    Ok(changed > 0)
}

/// Insert a batch, returning how many events were newly stored (duplicates are
/// skipped).
pub fn insert_events(
    conn: &Connection,
    events: &[ValidatedEvent],
    received_at: i64,
) -> ApiResult<usize> {
    let mut stored = 0;
    for event in events {
        if insert_event(conn, event, received_at)? {
            stored += 1;
        }
    }
    Ok(stored)
}

/// Append a consent change to the ledger.
pub fn record_consent(
    conn: &Connection,
    installation_id: &str,
    granted: bool,
    consent_version: &str,
    policy_version: &str,
) -> ApiResult<()> {
    conn.execute(
        "INSERT INTO analytics_consent
            (id, installation_id, granted, consent_version, policy_version, recorded_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![
            uuid::Uuid::new_v4().to_string(),
            installation_id,
            granted as i64,
            consent_version,
            policy_version,
            now_ms()
        ],
    )?;
    Ok(())
}

/// The most recent consent state for an installation, or `None` if never
/// recorded.
pub fn latest_consent(conn: &Connection, installation_id: &str) -> ApiResult<Option<bool>> {
    let granted: Option<i64> = conn
        .query_row(
            "SELECT granted FROM analytics_consent
             WHERE installation_id = ?1
             ORDER BY recorded_at DESC, rowid DESC LIMIT 1",
            [installation_id],
            |row| row.get(0),
        )
        .optional()?;
    Ok(granted.map(|value| value != 0))
}

/// Delete every raw trace of an installation: its events and its consent
/// ledger. Aggregate rows are untouched because they hold no installation id.
/// Returns the number of deleted events.
pub fn purge_installation(conn: &Connection, installation_id: &str) -> ApiResult<usize> {
    let removed = conn.execute(
        "DELETE FROM analytics_events WHERE installation_id = ?1",
        [installation_id],
    )?;
    conn.execute(
        "DELETE FROM analytics_consent WHERE installation_id = ?1",
        [installation_id],
    )?;
    conn.execute(
        "DELETE FROM analytics_installations WHERE id = ?1",
        [installation_id],
    )?;
    Ok(removed)
}

/// Delete an installation's raw events and its installation record, but keep the
/// consent ledger.
///
/// This is what a consent *withdrawal* does: the activity is erased while the
/// recorded denial stays behind, so a client that keeps sending anyway is still
/// rejected. A full deletion uses [`purge_installation`] instead. Returns the
/// number of deleted events.
pub fn forget_activity(conn: &Connection, installation_id: &str) -> ApiResult<usize> {
    let removed = conn.execute(
        "DELETE FROM analytics_events WHERE installation_id = ?1",
        [installation_id],
    )?;
    conn.execute(
        "DELETE FROM analytics_installations WHERE id = ?1",
        [installation_id],
    )?;
    Ok(removed)
}

/// Delete raw events received before `cutoff_ms`. Returns the number of deleted
/// events. `received_at` (server clock) is used so a client cannot keep an event
/// alive by reporting a skewed `occurredAt`.
pub fn delete_events_before(conn: &Connection, cutoff_ms: i64) -> ApiResult<usize> {
    let removed = conn.execute(
        "DELETE FROM analytics_events WHERE received_at < ?1",
        [cutoff_ms],
    )?;
    Ok(removed)
}

/// Total raw events currently stored.
pub fn count_events(conn: &Connection) -> ApiResult<i64> {
    Ok(conn.query_row("SELECT COUNT(*) FROM analytics_events", [], |row| row.get(0))?)
}

/// Total installations currently stored.
pub fn count_installations(conn: &Connection) -> ApiResult<i64> {
    Ok(conn.query_row("SELECT COUNT(*) FROM analytics_installations", [], |row| {
        row.get(0)
    })?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::Db;
    use crate::analytics::events;

    fn test_db() -> Db {
        Db::open_in_memory().unwrap()
    }

    fn sample_event(kind: &str) -> ValidatedEvent {
        events::validate(&events::EventInput {
            event_id: uuid::Uuid::new_v4().to_string(),
            kind: kind.into(),
            occurred_at: now_ms(),
            installation_id: "99999999-8888-4777-8666-555555555555".into(),
            app_version: "0.1.0".into(),
            platform: "macos".into(),
            os_version: "14.5".into(),
            release_channel: "stable".into(),
            schema_version: events::SCHEMA_VERSION,
            properties: Default::default(),
        }, now_ms())
        .unwrap()
    }

    #[test]
    fn installation_first_seen_then_refreshed() {
        let db = test_db();
        let first = db
            .with(|conn| upsert_installation(conn, "abc", "macos", "14.5", "0.1.0", "stable"))
            .unwrap();
        let second = db
            .with(|conn| upsert_installation(conn, "abc", "macos", "14.6", "0.1.1", "stable"))
            .unwrap();
        assert!(first);
        assert!(!second);
        assert_eq!(db.with(count_installations).unwrap(), 1);
    }

    #[test]
    fn duplicate_event_is_not_stored_twice() {
        let db = test_db();
        let event = sample_event("application_started");
        let first = db.with(|conn| insert_event(conn, &event, now_ms())).unwrap();
        let second = db.with(|conn| insert_event(conn, &event, now_ms())).unwrap();
        assert!(first);
        assert!(!second);
        assert_eq!(db.with(count_events).unwrap(), 1);
    }

    #[test]
    fn consent_ledger_returns_latest_state() {
        let db = test_db();
        db.with(|conn| record_consent(conn, "abc", true, "v1", "2026-01")).unwrap();
        db.with(|conn| record_consent(conn, "abc", false, "v1", "2026-01")).unwrap();
        let latest = db.with(|conn| latest_consent(conn, "abc")).unwrap();
        assert_eq!(latest, Some(false));
    }

    #[test]
    fn purge_removes_installation_and_events() {
        let db = test_db();
        let installation_id = "99999999-8888-4777-8666-555555555555";
        db.with(|conn| upsert_installation(conn, installation_id, "macos", "", "0.1.0", "stable"))
            .unwrap();
        db.with(|conn| insert_event(conn, &sample_event("application_started"), now_ms()))
            .unwrap();
        db.with(|conn| record_consent(conn, installation_id, true, "v1", "2026-01")).unwrap();

        db.with(|conn| purge_installation(conn, installation_id)).unwrap();
        assert_eq!(db.with(count_events).unwrap(), 0);
        assert_eq!(db.with(count_installations).unwrap(), 0);
        assert_eq!(db.with(|conn| latest_consent(conn, installation_id)).unwrap(), None);
    }

    #[test]
    fn retention_deletes_only_old_events() {
        let db = test_db();
        let old = sample_event("application_started");
        db.with(|conn| insert_event(conn, &old, 1_000)).unwrap();
        let fresh = sample_event("application_started");
        db.with(|conn| insert_event(conn, &fresh, now_ms())).unwrap();

        let removed = db.with(|conn| delete_events_before(conn, 2_000)).unwrap();
        assert_eq!(removed, 1);
        assert_eq!(db.with(count_events).unwrap(), 1);
    }

    #[test]
    fn withdrawal_erases_activity_but_keeps_the_denial() {
        let db = test_db();
        let installation_id = "99999999-8888-4777-8666-555555555555";
        db.with(|conn| upsert_installation(conn, installation_id, "macos", "", "0.1.0", "stable"))
            .unwrap();
        db.with(|conn| insert_event(conn, &sample_event("application_started"), now_ms()))
            .unwrap();
        db.with(|conn| record_consent(conn, installation_id, false, "v1", "2026-01")).unwrap();

        db.with(|conn| forget_activity(conn, installation_id)).unwrap();
        assert_eq!(db.with(count_events).unwrap(), 0);
        assert_eq!(db.with(count_installations).unwrap(), 0);
        // The recorded denial survives so further events stay rejected.
        assert_eq!(
            db.with(|conn| latest_consent(conn, installation_id)).unwrap(),
            Some(false)
        );
    }
}
