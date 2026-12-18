//! Read-side queries for the internal analytics dashboard.
//!
//! Every function reads the daily aggregates in `analytics_daily`, never the raw
//! events, so a retention sweep can never remove data the dashboard still needs.
//! The one exception is the DAU/WAU/MAU helper, which has to look at distinct
//! installation ids and is therefore bounded by the raw-data retention window.
//!
//! Small cohorts are suppressed: a breakdown value backed by fewer than
//! [`MIN_COHORT`] installations is omitted, because a tiny group is effectively
//! identifying even when it carries no name.

use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;

use crate::error::{ApiError, ApiResult};

use super::aggregate::{METRIC_ACTIVE, METRIC_EVENT, METRIC_NEW_INSTALLATIONS};
use super::MS_PER_DAY;

/// Breakdown values backed by fewer than this many installations are
/// suppressed.
pub const MIN_COHORT: i64 = 5;

/// The dimensions `active` can be broken down by (the stored prefix).
pub const BREAKDOWN_DIMENSIONS: &[&str] =
    &["platform", "os_version", "app_version", "release_channel"];

/// One day of a series.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DayPoint {
    /// UTC day, `YYYY-MM-DD`.
    pub day: String,
    /// Aggregate count for that day.
    pub count: i64,
}

/// One breakdown value.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Breakdown {
    /// Dimension value (kind, platform, version, ...).
    pub value: String,
    /// Aggregate count.
    pub count: i64,
}

/// Range totals.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Totals {
    /// First day of the range.
    pub from_day: String,
    /// Last day of the range.
    pub to_day: String,
    /// Summed event count.
    pub events: i64,
    /// Summed new-installation count.
    pub new_installations: i64,
    /// Distinct active installations on the most recent day with data.
    pub active_latest: i64,
}

/// The most recent day that has aggregate rows, if any.
pub fn latest_day(conn: &Connection) -> ApiResult<Option<String>> {
    Ok(conn.query_row("SELECT MAX(day) FROM analytics_daily", [], |row| {
        row.get::<_, Option<String>>(0)
    })?)
}

/// Summed event counts per kind over `[from, to]`, largest first.
pub fn event_totals(conn: &Connection, from: &str, to: &str) -> ApiResult<Vec<Breakdown>> {
    let mut stmt = conn.prepare(
        "SELECT dimension, SUM(count) AS total FROM analytics_daily
         WHERE metric = ?1 AND day >= ?2 AND day <= ?3
         GROUP BY dimension ORDER BY total DESC",
    )?;
    let rows = stmt.query_map(params![METRIC_EVENT, from, to], |row| {
        Ok(Breakdown {
            value: row.get(0)?,
            count: row.get(1)?,
        })
    })?;
    let mut out = Vec::new();
    for row in rows {
        out.push(row?);
    }
    Ok(out)
}

/// A per-day series for one metric and dimension over `[from, to]`.
pub fn series(
    conn: &Connection,
    metric: &str,
    dimension: &str,
    from: &str,
    to: &str,
) -> ApiResult<Vec<DayPoint>> {
    let mut stmt = conn.prepare(
        "SELECT day, SUM(count) AS total FROM analytics_daily
         WHERE metric = ?1 AND dimension = ?2 AND day >= ?3 AND day <= ?4
         GROUP BY day ORDER BY day",
    )?;
    let rows = stmt.query_map(params![metric, dimension, from, to], |row| {
        Ok(DayPoint {
            day: row.get(0)?,
            count: row.get(1)?,
        })
    })?;
    let mut out = Vec::new();
    for row in rows {
        out.push(row?);
    }
    Ok(out)
}

/// Range totals plus the latest active count.
pub fn totals(conn: &Connection, from: &str, to: &str) -> ApiResult<Totals> {
    let active_latest = match latest_day(conn)? {
        Some(day) => active_total(conn, &day)?,
        None => 0,
    };
    Ok(Totals {
        from_day: from.to_string(),
        to_day: to.to_string(),
        events: sum_metric(conn, METRIC_EVENT, from, to)?,
        new_installations: sum_metric(conn, METRIC_NEW_INSTALLATIONS, from, to)?,
        active_latest,
    })
}

/// Distinct active installations on one day.
pub fn active_total(conn: &Connection, day: &str) -> ApiResult<i64> {
    let total: Option<i64> = conn
        .query_row(
            "SELECT count FROM analytics_daily
             WHERE day = ?1 AND metric = ?2 AND dimension = ''",
            params![day, METRIC_ACTIVE],
            |row| row.get(0),
        )
        .optional()?;
    Ok(total.unwrap_or(0))
}

/// Active installations on one day, broken down by `dimension`, with small
/// cohorts suppressed.
pub fn active_breakdown(
    conn: &Connection,
    day: &str,
    dimension: &str,
) -> ApiResult<Vec<Breakdown>> {
    if !BREAKDOWN_DIMENSIONS.contains(&dimension) {
        return Err(ApiError::BadRequest(format!(
            "unknown dimension '{dimension}'"
        )));
    }
    let prefix = format!("{dimension}:");
    let mut stmt = conn.prepare(
        "SELECT dimension, count FROM analytics_daily
         WHERE day = ?1 AND metric = ?2 AND dimension GLOB ?3
         ORDER BY count DESC",
    )?;
    let rows = stmt.query_map(params![day, METRIC_ACTIVE, format!("{prefix}*")], |row| {
        Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?))
    })?;
    let mut out = Vec::new();
    for row in rows {
        let (stored, count) = row?;
        if count < MIN_COHORT {
            continue;
        }
        out.push(Breakdown {
            value: stored.strip_prefix(&prefix).unwrap_or(&stored).to_string(),
            count,
        });
    }
    Ok(out)
}

/// Distinct active installations over the last `days` UTC days (today
/// inclusive). This backs DAU (1), WAU (7) and MAU (30).
///
/// It reads the raw events, because a distinct count across days cannot be
/// summed from the per-day aggregates. It is therefore limited to the raw-data
/// retention window, which is exactly the limitation the retention rules
/// accept for historical figures.
pub fn active_installations(conn: &Connection, days: i64, now_ms: i64) -> ApiResult<i64> {
    let today_start = now_ms.div_euclid(MS_PER_DAY) * MS_PER_DAY;
    let from = today_start - (days.max(1) - 1) * MS_PER_DAY;
    let count: i64 = conn.query_row(
        "SELECT COUNT(DISTINCT installation_id) FROM analytics_events WHERE received_at >= ?1",
        [from],
        |row| row.get(0),
    )?;
    Ok(count)
}

/// Sum a metric's counts over a day range.
fn sum_metric(conn: &Connection, metric: &str, from: &str, to: &str) -> ApiResult<i64> {
    let total: Option<i64> = conn.query_row(
        "SELECT SUM(count) FROM analytics_daily
         WHERE metric = ?1 AND day >= ?2 AND day <= ?3",
        params![metric, from, to],
        |row| row.get(0),
    )?;
    Ok(total.unwrap_or(0))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::Db;

    /// Seed two days of aggregates plus one small cohort.
    fn seed(conn: &Connection) {
        for (day, count) in [("2026-01-01", 10_i64), ("2026-01-02", 20)] {
            conn.execute(
                "INSERT INTO analytics_daily (day, metric, dimension, count)
                 VALUES (?1, 'active', '', ?2)",
                params![day, count],
            )
            .unwrap();
            conn.execute(
                "INSERT INTO analytics_daily (day, metric, dimension, count)
                 VALUES (?1, 'event', 'application_started', ?2)",
                params![day, count],
            )
            .unwrap();
        }
        conn.execute(
            "INSERT INTO analytics_daily (day, metric, dimension, count)
             VALUES ('2026-01-02', 'active', 'platform:macos', 20)",
            [],
        )
        .unwrap();
        // Below MIN_COHORT and therefore suppressed.
        conn.execute(
            "INSERT INTO analytics_daily (day, metric, dimension, count)
             VALUES ('2026-01-02', 'active', 'platform:linux', 2)",
            [],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO analytics_daily (day, metric, dimension, count)
             VALUES ('2026-01-02', 'new_installations', '', 4)",
            [],
        )
        .unwrap();
    }

    #[test]
    fn event_totals_sum_across_days() {
        let db = Db::open_in_memory().unwrap();
        db.with(|conn| {
            seed(conn);
            let totals = event_totals(conn, "2026-01-01", "2026-01-02")?;
            assert_eq!(totals.len(), 1);
            assert_eq!(totals[0].value, "application_started");
            assert_eq!(totals[0].count, 30);
            Ok(())
        })
        .unwrap();
    }

    #[test]
    fn series_returns_one_point_per_day() {
        let db = Db::open_in_memory().unwrap();
        db.with(|conn| {
            seed(conn);
            let points = series(conn, METRIC_ACTIVE, "", "2026-01-01", "2026-01-02")?;
            assert_eq!(points.len(), 2);
            assert_eq!(points[0].day, "2026-01-01");
            assert_eq!(points[1].count, 20);
            Ok(())
        })
        .unwrap();
    }

    #[test]
    fn totals_report_latest_active() {
        let db = Db::open_in_memory().unwrap();
        db.with(|conn| {
            seed(conn);
            let totals = totals(conn, "2026-01-01", "2026-01-31")?;
            assert_eq!(totals.events, 30);
            assert_eq!(totals.new_installations, 4);
            assert_eq!(totals.active_latest, 20);
            Ok(())
        })
        .unwrap();
    }

    #[test]
    fn small_cohorts_are_suppressed() {
        let db = Db::open_in_memory().unwrap();
        db.with(|conn| {
            seed(conn);
            let values = active_breakdown(conn, "2026-01-02", "platform")?;
            assert_eq!(values.len(), 1);
            assert_eq!(values[0].value, "macos");
            assert_eq!(values[0].count, 20);
            Ok(())
        })
        .unwrap();
    }

    #[test]
    fn unknown_dimension_is_rejected() {
        let db = Db::open_in_memory().unwrap();
        let result = db.with(|conn| active_breakdown(conn, "2026-01-02", "email"));
        assert!(result.is_err());
    }
}
