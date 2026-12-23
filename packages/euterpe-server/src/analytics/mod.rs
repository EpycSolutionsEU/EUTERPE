//! Analytics: pseudonymous, opt-in product telemetry.
//!
//! The backend receives a deliberately small, strictly validated event stream
//! from clients that have opted in. Events carry only a client-generated
//! installation id and a bounded set of properties; they are never joined to an
//! account, never contain an IP address and never contain device identifiers.
//! Raw events are kept for [`RETENTION_DAYS`] and then replaced by the daily
//! aggregates in [`aggregate`].

pub mod aggregate;
pub mod dashboard;
pub mod events;
pub mod limiter;
pub mod maintenance;
pub mod store;

pub use events::{EventInput, ValidatedEvent};

/// Raw events (and their installation ids) are deleted after this many days.
pub const RETENTION_DAYS: i64 = 90;

/// Milliseconds in one day.
pub(crate) const MS_PER_DAY: i64 = 86_400_000;

/// UTC day string (`YYYY-MM-DD`) for a millisecond timestamp.
pub fn day_string(ms: i64) -> String {
    let (year, month, day) = civil_from_days(ms.div_euclid(MS_PER_DAY));
    format!("{year:04}-{month:02}-{day:02}")
}

/// Start-of-day timestamp for a `YYYY-MM-DD` string, in milliseconds.
pub fn day_start_ms(day: &str) -> Option<i64> {
    let mut parts = day.split('-');
    let year: i64 = parts.next()?.parse().ok()?;
    let month: u32 = parts.next()?.parse().ok()?;
    let day: u32 = parts.next()?.parse().ok()?;
    if parts.next().is_some() || !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return None;
    }
    Some(days_from_civil(year, month, day) * MS_PER_DAY)
}

/// The retention cutoff: events received before this instant are swept.
pub fn retention_cutoff(now_ms: i64) -> i64 {
    now_ms - RETENTION_DAYS * MS_PER_DAY
}

/// Convert a count of days since the Unix epoch into a civil `(year, month,
/// day)`. Based on Howard Hinnant's `civil_from_days`.
fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let year = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    (
        if month <= 2 { year + 1 } else { year },
        month as u32,
        day as u32,
    )
}

/// Inverse of [`civil_from_days`].
fn days_from_civil(year: i64, month: u32, day: u32) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = if year >= 0 { year } else { year - 399 } / 400;
    let yoe = year - era * 400;
    let mp = if month > 2 { month - 3 } else { month + 9 } as i64;
    let doy = (153 * mp + 2) / 5 + day as i64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn day_string_round_trips() {
        // 2023-11-14T22:13:20Z
        let ms = 1_700_000_000_000;
        assert_eq!(day_string(ms), "2023-11-14");
        assert_eq!(day_start_ms("2023-11-14"), Some(1_699_920_000_000));
    }

    #[test]
    fn epoch_day_is_1970_01_01() {
        assert_eq!(day_string(0), "1970-01-01");
    }

    #[test]
    fn day_start_rejects_malformed_input() {
        assert!(day_start_ms("2023-13-01").is_none());
        assert!(day_start_ms("today").is_none());
        assert!(day_start_ms("2023-11").is_none());
    }

    #[test]
    fn retention_cutoff_is_90_days_back() {
        let now = 10 * MS_PER_DAY;
        assert_eq!(retention_cutoff(now), now - 90 * MS_PER_DAY);
    }
}
