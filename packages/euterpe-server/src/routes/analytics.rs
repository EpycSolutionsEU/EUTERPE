//! Analytics ingestion and the internal analytics dashboard.
//!
//! The ingestion endpoints ([`ingest_route`], [`consent_route`],
//! [`delete_route`]) are intentionally unauthenticated: analytics is independent
//! of the EUTERPE account, so it must not require a login and must never be keyed
//! by an account or session id. They carry only a pseudonymous installation id.
//!
//! The dashboard and health endpoints sit behind the RBAC permissions
//! `analytics.read` and `analytics.manage`, so only internal administrators can
//! read the aggregates. The client never talks to these.
//!
//! Nothing here stores an IP address or a request header, and no request logging
//! is configured for these routes, so the transport-level IP never becomes
//! stored analytics data.

use axum::extract::{Query, State};
use axum::routing::{delete, get, post};
use axum::{Json, Router};
use rusqlite::Connection;
use serde::{Deserialize, Serialize};

use crate::analytics::limiter::RateLimiter;
use crate::analytics::{self, aggregate, dashboard, events, store};
use crate::config::now_ms;
use crate::error::{ApiError, ApiResult};
use crate::routes::auth::Ack;
use crate::routes::{CanManageAnalytics, CanReadAnalytics, Require};
use crate::state::SharedState;

/// Default window for the dashboard overview.
const DEFAULT_WINDOW_DAYS: i64 = 30;
/// Longest window the dashboard may request (the raw-data retention window).
const MAX_WINDOW_DAYS: i64 = 90;
/// Longest accepted consent or policy version string.
const MAX_CONSENT_FIELD_LEN: usize = 32;

/// A batch of events from a client.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EventBatch {
    /// The events to store.
    pub events: Vec<events::EventInput>,
}

/// Result of ingesting a batch.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct IngestAck {
    /// Events newly stored.
    pub accepted: usize,
    /// Events skipped because the same id was already stored.
    pub duplicates: usize,
}

/// A consent state change.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConsentInput {
    /// Pseudonymous installation id.
    pub installation_id: String,
    /// Whether analytics is now allowed.
    pub granted: bool,
    /// Version of the consent wording the user agreed to.
    pub consent_version: String,
    /// Version of the privacy notice shown.
    pub policy_version: String,
}

/// Request to fully delete everything about one installation.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InstallationRef {
    /// Pseudonymous installation id.
    pub installation_id: String,
}

/// Query parameters for the dashboard overview.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OverviewQuery {
    /// Window length in days, clamped to `1..=90`. Defaults to 30.
    #[serde(default)]
    pub days: Option<i64>,
}

/// Query parameters for a breakdown.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BreakdownQuery {
    /// Dimension to break down by (platform, os_version, app_version or
    /// release_channel).
    pub dimension: String,
    /// Day to use; defaults to the most recent day with data.
    #[serde(default)]
    pub day: Option<String>,
}

/// The dashboard overview payload.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OverviewResponse {
    /// First day included.
    pub from_day: String,
    /// Last day included.
    pub to_day: String,
    /// Daily active installations.
    pub dau: i64,
    /// Weekly active installations.
    pub wau: i64,
    /// Monthly active installations.
    pub mau: i64,
    /// Range totals.
    pub totals: dashboard::Totals,
    /// Event counts per kind over the range.
    pub event_totals: Vec<dashboard::Breakdown>,
    /// Distinct active installations per day.
    pub active_series: Vec<dashboard::DayPoint>,
    /// New installations per day.
    pub new_installations_series: Vec<dashboard::DayPoint>,
}

/// One breakdown answer.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BreakdownResponse {
    /// Dimension that was broken down.
    pub dimension: String,
    /// Day the breakdown refers to, `null` when no data exists yet.
    pub day: Option<String>,
    /// Cohorts below this size were suppressed.
    pub min_cohort: i64,
    /// The surviving values.
    pub values: Vec<dashboard::Breakdown>,
}

/// Operational health of the analytics subsystem.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HealthResponse {
    /// Installations currently known.
    pub installations: i64,
    /// Raw events currently stored.
    pub raw_events: i64,
    /// Most recent day with aggregates, if any.
    pub latest_day: Option<String>,
    /// Length of the raw-data retention window.
    pub retention_days: i64,
    /// Timestamp before which raw events will be swept.
    pub retention_cutoff_ms: i64,
    /// Wire schema version in force.
    pub schema_version: i64,
    /// Minimum cohort size the dashboard enforces.
    pub min_cohort: i64,
}

/// Store a validated batch.
///
/// Kept free of HTTP types so it can be tested directly against a database. The
/// consent check runs before anything is written, so a withdrawn client cannot
/// resurrect its installation by pushing events.
fn process_batch(
    conn: &Connection,
    limiter: &RateLimiter,
    batch: &EventBatch,
    now: i64,
) -> ApiResult<IngestAck> {
    let installation_id = batch
        .events
        .first()
        .map(|event| event.installation_id.clone())
        .ok_or_else(|| ApiError::BadRequest("no events supplied".into()))?;
    limiter.check(&installation_id, now)?;

    let validated = events::validate_batch(&batch.events, now).map_err(ApiError::BadRequest)?;
    if validated
        .iter()
        .any(|event| event.installation_id != installation_id)
    {
        return Err(ApiError::BadRequest(
            "a batch may only contain one installation".into(),
        ));
    }
    if store::latest_consent(conn, &installation_id)? == Some(false) {
        return Err(ApiError::Forbidden("analytics consent not granted".into()));
    }

    // Describe the installation with the most recent event's metadata.
    let last = validated
        .last()
        .expect("validate_batch rejects an empty batch");
    store::upsert_installation(
        conn,
        &installation_id,
        &last.platform,
        &last.os_version,
        &last.app_version,
        &last.release_channel,
    )?;
    let stored = store::insert_events(conn, &validated, now)?;
    Ok(IngestAck {
        accepted: stored,
        duplicates: validated.len() - stored,
    })
}

/// Record a consent change and, on withdrawal, erase the installation's raw
/// activity. The denial itself is kept so later events stay rejected.
fn process_consent(
    conn: &Connection,
    limiter: &RateLimiter,
    body: &ConsentInput,
    now: i64,
) -> ApiResult<()> {
    if uuid::Uuid::parse_str(&body.installation_id).is_err() {
        return Err(ApiError::BadRequest("installationId must be a UUID".into()));
    }
    if !bounded(&body.consent_version) || !bounded(&body.policy_version) {
        return Err(ApiError::BadRequest(
            "consentVersion and policyVersion must be non-empty and short".into(),
        ));
    }
    limiter.check(&body.installation_id, now)?;
    store::record_consent(
        conn,
        &body.installation_id,
        body.granted,
        body.consent_version.trim(),
        body.policy_version.trim(),
    )?;
    if !body.granted {
        store::forget_activity(conn, &body.installation_id)?;
    }
    Ok(())
}

/// Fully delete an installation's data.
fn process_delete(
    conn: &Connection,
    limiter: &RateLimiter,
    installation_id: &str,
    now: i64,
) -> ApiResult<usize> {
    if uuid::Uuid::parse_str(installation_id).is_err() {
        return Err(ApiError::BadRequest("installationId must be a UUID".into()));
    }
    limiter.check(installation_id, now)?;
    store::purge_installation(conn, installation_id)
}

/// Whether a string is non-empty and within the accepted length.
fn bounded(value: &str) -> bool {
    let trimmed = value.trim();
    !trimmed.is_empty() && trimmed.chars().count() <= MAX_CONSENT_FIELD_LEN
}

/// POST /analytics/events
async fn ingest_route(
    State(state): State<SharedState>,
    Json(batch): Json<EventBatch>,
) -> ApiResult<Json<IngestAck>> {
    let now = now_ms();
    let ack = state
        .db
        .with(|conn| process_batch(conn, &state.analytics_limiter, &batch, now))?;
    Ok(Json(ack))
}

/// POST /analytics/consent
async fn consent_route(
    State(state): State<SharedState>,
    Json(body): Json<ConsentInput>,
) -> ApiResult<Json<Ack>> {
    let now = now_ms();
    state
        .db
        .with(|conn| process_consent(conn, &state.analytics_limiter, &body, now))?;
    Ok(Json(Ack { ok: true }))
}

/// DELETE /analytics/installation
async fn delete_route(
    State(state): State<SharedState>,
    Json(body): Json<InstallationRef>,
) -> ApiResult<Json<Ack>> {
    let now = now_ms();
    state
        .db
        .with(|conn| process_delete(conn, &state.analytics_limiter, &body.installation_id, now))?;
    Ok(Json(Ack { ok: true }))
}

/// GET /analytics/health — operational view, requires `analytics.manage`.
async fn health_route(
    State(state): State<SharedState>,
    _guard: Require<CanManageAnalytics>,
) -> ApiResult<Json<HealthResponse>> {
    let now = now_ms();
    let response = state.db.with(|conn| {
        Ok(HealthResponse {
            installations: store::count_installations(conn)?,
            raw_events: store::count_events(conn)?,
            latest_day: dashboard::latest_day(conn)?,
            retention_days: analytics::RETENTION_DAYS,
            retention_cutoff_ms: analytics::retention_cutoff(now),
            schema_version: events::SCHEMA_VERSION,
            min_cohort: dashboard::MIN_COHORT,
        })
    })?;
    Ok(Json(response))
}

/// GET /admin/analytics/overview
async fn overview(
    State(state): State<SharedState>,
    _guard: Require<CanReadAnalytics>,
    Query(query): Query<OverviewQuery>,
) -> ApiResult<Json<OverviewResponse>> {
    let days = query
        .days
        .unwrap_or(DEFAULT_WINDOW_DAYS)
        .clamp(1, MAX_WINDOW_DAYS);
    let now = now_ms();
    let response = state.db.with(|conn| {
        let to = analytics::day_string(now);
        let from = analytics::day_string(now - (days - 1) * analytics::MS_PER_DAY);
        Ok(OverviewResponse {
            from_day: from.clone(),
            to_day: to.clone(),
            dau: dashboard::active_installations(conn, 1, now)?,
            wau: dashboard::active_installations(conn, 7, now)?,
            mau: dashboard::active_installations(conn, 30, now)?,
            totals: dashboard::totals(conn, &from, &to)?,
            event_totals: dashboard::event_totals(conn, &from, &to)?,
            active_series: dashboard::series(conn, aggregate::METRIC_ACTIVE, "", &from, &to)?,
            new_installations_series: dashboard::series(
                conn,
                aggregate::METRIC_NEW_INSTALLATIONS,
                "",
                &from,
                &to,
            )?,
        })
    })?;
    Ok(Json(response))
}

/// GET /admin/analytics/breakdown
async fn breakdown(
    State(state): State<SharedState>,
    _guard: Require<CanReadAnalytics>,
    Query(query): Query<BreakdownQuery>,
) -> ApiResult<Json<BreakdownResponse>> {
    if let Some(day) = &query.day {
        if analytics::day_start_ms(day).is_none() {
            return Err(ApiError::BadRequest("day must be YYYY-MM-DD".into()));
        }
    }
    let response = state.db.with(|conn| {
        let day = match &query.day {
            Some(day) => Some(day.clone()),
            None => dashboard::latest_day(conn)?,
        };
        let values = match &day {
            Some(day) => dashboard::active_breakdown(conn, day, &query.dimension)?,
            None => Vec::new(),
        };
        Ok(BreakdownResponse {
            dimension: query.dimension.clone(),
            day,
            min_cohort: dashboard::MIN_COHORT,
            values,
        })
    })?;
    Ok(Json(response))
}

/// Routes contributed by this module.
pub fn routes() -> Router<SharedState> {
    Router::new()
        .route("/analytics/events", post(ingest_route))
        .route("/analytics/consent", post(consent_route))
        .route("/analytics/installation", delete(delete_route))
        .route("/analytics/health", get(health_route))
        .route("/admin/analytics/overview", get(overview))
        .route("/admin/analytics/breakdown", get(breakdown))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::analytics::limiter::{EVENT_LIMIT, EVENT_WINDOW_MS};
    use crate::db::Db;

    const NOW: i64 = 1_700_000_000_000;
    const INSTALLATION: &str = "99999999-8888-4777-8666-555555555555";

    fn input(kind: &str) -> events::EventInput {
        events::EventInput {
            event_id: uuid::Uuid::new_v4().to_string(),
            kind: kind.into(),
            occurred_at: NOW,
            installation_id: INSTALLATION.into(),
            app_version: "0.1.0".into(),
            platform: "macos".into(),
            os_version: "14.5".into(),
            release_channel: "stable".into(),
            schema_version: events::SCHEMA_VERSION,
            properties: Default::default(),
        }
    }

    fn batch(inputs: Vec<events::EventInput>) -> EventBatch {
        EventBatch { events: inputs }
    }

    fn limiter() -> RateLimiter {
        RateLimiter::new(EVENT_LIMIT, EVENT_WINDOW_MS)
    }

    #[test]
    fn stores_a_batch_and_records_the_installation() {
        let db = Db::open_in_memory().unwrap();
        let limiter = limiter();
        let ack = db
            .with(|conn| {
                process_batch(
                    conn,
                    &limiter,
                    &batch(vec![input("application_started"), input("audio_stream_started")]),
                    NOW,
                )
            })
            .unwrap();
        assert_eq!(ack.accepted, 2);
        assert_eq!(ack.duplicates, 0);
        assert_eq!(db.with(store::count_installations).unwrap(), 1);
    }

    #[test]
    fn duplicate_event_ids_are_counted_as_duplicates() {
        let db = Db::open_in_memory().unwrap();
        let limiter = limiter();
        let event = input("application_started");
        let event_id = event.event_id.clone();
        db.with(|conn| process_batch(conn, &limiter, &batch(vec![event]), NOW))
            .unwrap();
        let mut repeat = input("application_started");
        repeat.event_id = event_id;
        let ack = db
            .with(|conn| process_batch(conn, &limiter, &batch(vec![repeat]), NOW))
            .unwrap();
        assert_eq!(ack.accepted, 0);
        assert_eq!(ack.duplicates, 1);
    }

    #[test]
    fn rejects_an_unknown_event_kind() {
        let db = Db::open_in_memory().unwrap();
        let limiter = limiter();
        let mut event = input("application_started");
        event.kind = "exfiltrate".into();
        let result = db.with(|conn| process_batch(conn, &limiter, &batch(vec![event]), NOW));
        assert!(result.is_err());
        assert_eq!(db.with(store::count_events).unwrap(), 0);
    }

    #[test]
    fn rejects_a_mixed_installation_batch() {
        let db = Db::open_in_memory().unwrap();
        let limiter = limiter();
        let mut other = input("application_started");
        other.installation_id = "11111111-2222-4333-8444-555555555555".into();
        let result = db.with(|conn| {
            process_batch(
                conn,
                &limiter,
                &batch(vec![input("application_started"), other]),
                NOW,
            )
        });
        assert!(result.is_err());
    }

    #[test]
    fn empty_batch_is_rejected() {
        let db = Db::open_in_memory().unwrap();
        let limiter = limiter();
        let result = db.with(|conn| process_batch(conn, &limiter, &batch(Vec::new()), NOW));
        assert!(result.is_err());
    }

    #[test]
    fn withdrawal_erases_activity_and_blocks_further_events() {
        let db = Db::open_in_memory().unwrap();
        let limiter = limiter();
        db.with(|conn| process_batch(conn, &limiter, &batch(vec![input("application_started")]), NOW))
            .unwrap();

        db.with(|conn| {
            process_consent(
                conn,
                &limiter,
                &ConsentInput {
                    installation_id: INSTALLATION.into(),
                    granted: false,
                    consent_version: "v1".into(),
                    policy_version: "2026-01".into(),
                },
                NOW,
            )
        })
        .unwrap();
        assert_eq!(db.with(store::count_events).unwrap(), 0);
        assert_eq!(db.with(store::count_installations).unwrap(), 0);

        // A late batch from the same installation is rejected.
        let result = db.with(|conn| {
            process_batch(conn, &limiter, &batch(vec![input("application_started")]), NOW)
        });
        assert!(matches!(result, Err(ApiError::Forbidden(_))));
    }

    #[test]
    fn delete_purges_everything() {
        let db = Db::open_in_memory().unwrap();
        let limiter = limiter();
        db.with(|conn| process_batch(conn, &limiter, &batch(vec![input("application_started")]), NOW))
            .unwrap();
        db.with(|conn| process_delete(conn, &limiter, INSTALLATION, NOW))
            .unwrap();
        assert_eq!(db.with(store::count_events).unwrap(), 0);
        assert_eq!(db.with(store::count_installations).unwrap(), 0);
        // A full delete removes the consent ledger too, so the client can start
        // over with a fresh installation id.
        assert_eq!(
            db.with(|conn| store::latest_consent(conn, INSTALLATION))
                .unwrap(),
            None
        );
    }

    #[test]
    fn ingestion_is_rate_limited() {
        let db = Db::open_in_memory().unwrap();
        let limiter = RateLimiter::new(1, EVENT_WINDOW_MS);
        db.with(|conn| process_batch(conn, &limiter, &batch(vec![input("application_started")]), NOW))
            .unwrap();
        let result = db.with(|conn| {
            process_batch(conn, &limiter, &batch(vec![input("application_started")]), NOW)
        });
        assert!(matches!(result, Err(ApiError::RateLimited(_))));
    }
}
