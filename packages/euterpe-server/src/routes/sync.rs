//! Cloud synchronisation routes.
//!
//! The store is a per-user key/value map with a monotonic revision. Clients pull
//! everything changed after a revision they already hold and push local changes
//! together with the revision they based them on. A push whose `base_revision`
//! no longer matches the server's copy is rejected as a conflict and the server
//! record is returned so the client can reconcile explicitly instead of one side
//! silently overwriting the other.

use axum::extract::{Query, State};
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::Deserialize;

use crate::config::now_ms;
use crate::error::{ApiError, ApiResult};
use crate::models::{
    SyncConflict, SyncPullResponse, SyncPushRequest, SyncPushResponse,
};
use crate::routes::Auth;
use crate::state::SharedState;
use crate::store;

/// Query parameters for a pull.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PullQuery {
    /// Only return records with a revision greater than this. Defaults to 0,
    /// which returns the whole store.
    #[serde(default)]
    pub since: i64,
}

/// GET /sync/pull?since=<revision>
async fn pull(
    State(state): State<SharedState>,
    auth: Auth,
    Query(query): Query<PullQuery>,
) -> ApiResult<Json<SyncPullResponse>> {
    let since = query.since.max(0);
    let response = state.db.with(|conn| {
        let records = store::sync_pull(conn, &auth.ctx.user.id, since)?;
        let revision = store::sync_revision(conn, &auth.ctx.user.id)?;
        Ok(SyncPullResponse {
            records,
            revision,
            served_at: now_ms(),
        })
    })?;
    Ok(Json(response))
}

/// POST /sync/push
async fn push(
    State(state): State<SharedState>,
    auth: Auth,
    Json(body): Json<SyncPushRequest>,
) -> ApiResult<Json<SyncPushResponse>> {
    let user_id = auth.ctx.user.id.clone();
    let response = state.db.with(|conn| {
        let mut applied: Vec<String> = Vec::new();
        let mut conflicts: Vec<SyncConflict> = Vec::new();

        for input in &body.records {
            let key = input.key.trim();
            if key.is_empty() {
                return Err(ApiError::BadRequest("a record is missing its key".into()));
            }

            match store::sync_record(conn, &user_id, key)? {
                // The client based its change on a revision that is no longer the
                // latest one, so the server keeps its copy and reports the clash.
                Some(server) if server.revision != input.base_revision => {
                    conflicts.push(SyncConflict {
                        key: key.to_string(),
                        server,
                    });
                }
                _ => {
                    store::sync_store(
                        conn,
                        &user_id,
                        key,
                        &input.value,
                        input.updated_at,
                        input.deleted,
                    )?;
                    applied.push(key.to_string());
                }
            }
        }

        let revision = store::sync_revision(conn, &user_id)?;
        Ok(SyncPushResponse {
            applied,
            conflicts,
            revision,
            served_at: now_ms(),
        })
    })?;
    Ok(Json(response))
}

/// Routes contributed by this module.
pub fn routes() -> Router<SharedState> {
    Router::new()
        .route("/sync/pull", get(pull))
        .route("/sync/push", post(push))
}
