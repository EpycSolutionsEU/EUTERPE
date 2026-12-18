//! Daily aggregation of raw events.
//!
//! Aggregates are what outlive the raw-data retention window: they hold counts
//! only, never an installation id. [`rollup_day`] rebuilds one UTC day from the
//! raw events, so it is safe to run repeatedly and safe to run late.

use rusqlite::{params, Connection};

use crate::error::ApiResult;

/// Metrics stored in `analytics_daily`.
///
/// * `event` — count of one event kind, `dimension` is the kind.
/// * `active` — distinct active installations, `dimension` is `""` for the
///   total or `<field>:<value>` for a breakdown.
/// * `new_installations` — installations first seen that day.
pub const METRIC_EVENT: &str = "event";
/// Distinct active installations.
pub const METRIC_ACTIVE: &str = "active";
/// Installations seen for the first time.
pub const METRIC_NEW_INSTALLATIONS: &str = "new_installations";

/// The dimensions `active` is broken down by.
const ACTIVE_DIMENSIONS: &[&str] = &["platform", "os_version", "app_version", "release_channel"];

/// Rebuild the aggregate rows for one UTC day. Idempotent.
pub fn rollup_day(conn: &Connection, day: &str, start_ms: i64, end_ms: i64) -> ApiResult<()> {
    conn.execute("DELETE FROM analytics_daily WHERE day = ?1", [day])?;

    // Event counts per kind.
    for (kind, count) in grouped_counts(
        conn,
        "SELECT kind, COUNT(*) FROM analytics_events
         WHERE received_at >= ?1 AND received_at < ?2 GROUP BY kind",
        start_ms,
        end_ms,
    )? {
        put(conn, day, METRIC_EVENT, &kind, count)?;
    }

    // Distinct active installations overall.
    let total: i64 = conn.query_row(
        "SELECT COUNT(DISTINCT installation_id) FROM analytics_events
         WHERE received_at >= ?1 AND received_at < ?2",
        params![start_ms, end_ms],
        |row| row.get(0),
    )?;
    put(conn, day, METRIC_ACTIVE, "", total)?;

    // Distinct active installations per dimension.
    for column in ACTIVE_DIMENSIONS {
        // The column name is from a fixed list, never from input.
        let sql = format!(
            "SELECT {column}, COUNT(DISTINCT installation_id) FROM analytics_events
             WHERE received_at >= ?1 AND received_at < ?2 AND {column} != '' GROUP BY {column}"
        );
        for (value, count) in grouped_counts(conn, &sql, start_ms, end_ms)? {
            put(conn, day, METRIC_ACTIVE, &format!("{column}:{value}"), count)?;
        }
    }

    // Installations first seen that day.
    let fresh: i64 = conn.query_row(
        "SELECT COUNT(*) FROM analytics_installations
         WHERE first_seen_at >= ?1 AND first_seen_at < ?2",
        params![start_ms, end_ms],
        |row| row.get(0),
    )?;
    put(conn, day, METRIC_NEW_INSTALLATIONS, "", fresh)?;

    Ok(())
}

/// Rebuild the aggregates for the last `days` UTC days relative to `now_ms`,
/// today inclusive. Returns how many days were processed.
pub fn rollup_recent(conn: &Connection, days: i64, now_ms: i64) -> ApiResult<usize> {
    let today_start = now_ms.div_euclid(super::MS_PER_DAY) * super::MS_PER_DAY;
    let mut processed = 0;
    for offset in 0..days.max(0) {
        let start = today_start - offset * super::MS_PER_DAY;
        let day = crate::analytics::day_string(start);
        rollup_day(conn, &day, start, start + super::MS_PER_DAY)?;
        processed += 1;
    }
    Ok(processed)
}

/// Run a grouped `SELECT <key>, COUNT(...)` and collect its rows.
fn grouped_counts(
    conn: &Connection,
    sql: &str,
    start_ms: i64,
    end_ms: i64,
) -> ApiResult<Vec<(String, i64)>> {
    let mut stmt = conn.prepare(sql)?;
    let rows = stmt.query_map(params![start_ms, end_ms], |row| {
        Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?))
    })?;
    let mut out = Vec::new();
    for row in rows {
        out.push(row?);
    }
    Ok(out)
}

/// Upsert one aggregate row.
fn put(conn: &Connection, day: &str, metric: &str, dimension: &str, count: i64) -> ApiResult<()> {
    conn.execute(
        "INSERT INTO analytics_daily (day, metric, dimension, count) VALUES (?1, ?2, ?3, ?4)
         ON CONFLICT(day, metric, dimension) DO UPDATE SET count = excluded.count",
        params![day, metric, dimension, count],
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::analytics::{events, store};
    use crate::db::Db;
    use rusqlite::params;

    /// Milliseconds in one day, local to the tests.
    const MS_PER_DAY: i64 = 86_400_000;

    fn test_db() -> Db {
        Db::open_in_memory().unwrap()
    }

    fn make_event(installation_id: &str, kind: &str) -> events::ValidatedEvent {
        events::validate(
            &events::EventInput {
                event_id: uuid::Uuid::new_v4().to_string(),
                kind: kind.into(),
                occurred_at: crate::config::now_ms(),
                installation_id: installation_id.into(),
                app_version: "0.1.0".into(),
                platform: "macos".into(),
                os_version: "14.5".into(),
                release_channel: "stable".into(),
                schema_version: events::SCHEMA_VERSION,
                properties: Default::default(),
            },
            crate::config::now_ms(),
        )
        .unwrap()
    }

    #[test]
    fn rollup_counts_events_and_installations() {
        let db = test_db();
        let a = "11111111-1111-4111-8111-111111111111";
        let b = "22222222-2222-4222-8222-222222222222";
        let day_start = 1_700_000_000_000;
        let day = crate::analytics::day_string(day_start);

        db.with(|conn| {
            store::insert_event(conn, &make_event(a, "application_started"), day_start + 1)?;
            store::insert_event(conn, &make_event(b, "application_started"), day_start + 2)?;
            store::insert_event(conn, &make_event(a, "audio_stream_started"), day_start + 3)?;
            Ok(())
        })
        .unwrap();

        db.with(|conn| rollup_day(conn, &day, day_start, day_start + MS_PER_DAY)).unwrap();

        let active = |dimension: &str| -> i64 {
            db.with(|conn| {
                Ok(conn.query_row(
                    "SELECT count FROM analytics_daily WHERE day = ?1 AND metric = 'active' AND dimension = ?2",
                    params![day, dimension],
                    |row| row.get::<_, i64>(0),
                )?)
            })
            .unwrap()
        };
        let kind_count = |kind: &str| -> i64 {
            db.with(|conn| {
                Ok(conn.query_row(
                    "SELECT count FROM analytics_daily WHERE day = ?1 AND metric = 'event' AND dimension = ?2",
                    params![day, kind],
                    |row| row.get::<_, i64>(0),
                )?)
            })
            .unwrap()
        };

        assert_eq!(active(""), 2);
        assert_eq!(active("platform:macos"), 2);
        assert_eq!(kind_count("application_started"), 2);
        assert_eq!(kind_count("audio_stream_started"), 1);
    }

    #[test]
    fn rollup_is_idempotent() {
        let db = test_db();
        let day_start = 1_700_000_000_000;
        let day = crate::analytics::day_string(day_start);
        db.with(|conn| {
            store::insert_event(
                conn,
                &make_event("33333333-3333-4333-8333-333333333333", "application_started"),
                day_start + 1,
            )
        })
        .unwrap();
        db.with(|conn| rollup_day(conn, &day, day_start, day_start + MS_PER_DAY)).unwrap();
        db.with(|conn| rollup_day(conn, &day, day_start, day_start + MS_PER_DAY)).unwrap();
        let rows: i64 = db
            .with(|conn| {
                Ok(conn.query_row(
                    "SELECT COUNT(*) FROM analytics_daily WHERE day = ?1 AND metric = 'active' AND dimension = ''",
                    [&day],
                    |row| row.get(0),
                )?)
            })
            .unwrap();
        assert_eq!(rows, 1);
    }
}
