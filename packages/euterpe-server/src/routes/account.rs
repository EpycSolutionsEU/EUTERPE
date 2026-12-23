//! Account, session and device management routes.

use axum::extract::{Path, State};
use axum::routing::{delete, get, patch, post};
use axum::{Json, Router};
use serde::{Deserialize, Serialize};

use crate::crypto::{hash_password, verify_password};
use crate::error::{ApiError, ApiResult};
use crate::models::{DeviceInfo, PublicUser, SessionInfo};
use crate::rbac;
use crate::routes::auth::Ack;
use crate::routes::Auth;
use crate::state::SharedState;
use crate::store;

/// Profile update request.
#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProfilePatch {
    /// New display name.
    #[serde(default)]
    pub display_name: Option<String>,
    /// New e-mail address (resets verification).
    #[serde(default)]
    pub email: Option<String>,
}

/// Password change request.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PasswordChange {
    /// Current password, re-checked even though the request is authenticated.
    pub current_password: String,
    /// New password.
    pub new_password: String,
}

/// Response for session management.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionList {
    /// Active sessions, most recent first.
    pub sessions: Vec<SessionInfo>,
    /// Id of the session making the request.
    pub current_session_id: String,
}

/// The caller's roles and effective permissions.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Permissions {
    /// Granted role ids.
    pub roles: Vec<String>,
    /// Effective permission keys.
    pub permissions: Vec<String>,
}

/// PATCH /account/profile
async fn update_profile(
    State(state): State<SharedState>,
    auth: Auth,
    Json(body): Json<ProfilePatch>,
) -> ApiResult<Json<PublicUser>> {
    let display_name = body
        .display_name
        .as_deref()
        .map(str::trim)
        .filter(|name| !name.is_empty());
    let email = match body.email.as_deref().map(str::trim) {
        Some(value) if !value.is_empty() => {
            let normalised = value.to_ascii_lowercase();
            if !normalised.contains('@') {
                return Err(ApiError::BadRequest("enter a valid e-mail address".into()));
            }
            Some(normalised)
        }
        _ => None,
    };
    if display_name.is_none() && email.is_none() {
        return Err(ApiError::BadRequest("nothing to update".into()));
    }

    let user = state.db.with(|conn| {
        store::update_profile(conn, &auth.ctx.user.id, display_name, email.as_deref())
    })?;
    Ok(Json(user))
}

/// POST /account/password
async fn change_password(
    State(state): State<SharedState>,
    auth: Auth,
    Json(body): Json<PasswordChange>,
) -> ApiResult<Json<Ack>> {
    let new_hash = hash_password(&body.new_password)?;
    state.db.with(|conn| {
        let (_, current_hash) = store::user_by_email(conn, &auth.ctx.user.email)?
            .ok_or_else(|| ApiError::NotFound("account".into()))?;
        if !verify_password(&body.current_password, &current_hash) {
            return Err(ApiError::Unauthorized);
        }
        store::set_password(conn, &auth.ctx.user.id, &new_hash)?;
        // Keep the current session, drop the others.
        conn.execute(
            "UPDATE sessions SET revoked = 1 WHERE user_id = ?1 AND id != ?2",
            rusqlite::params![auth.ctx.user.id, auth.ctx.session_id],
        )?;
        Ok(())
    })?;
    Ok(Json(Ack { ok: true }))
}

/// GET /account/sessions
async fn sessions(State(state): State<SharedState>, auth: Auth) -> ApiResult<Json<SessionList>> {
    let current = auth.ctx.session_id.clone();
    let mut list = state
        .db
        .with(|conn| store::list_sessions(conn, &auth.ctx.user.id))?;
    for session in &mut list {
        session.current = session.id == current;
    }
    Ok(Json(SessionList {
        sessions: list,
        current_session_id: current,
    }))
}

/// DELETE /account/sessions/{id}
async fn revoke_session(
    State(state): State<SharedState>,
    auth: Auth,
    Path(id): Path<String>,
) -> ApiResult<Json<Ack>> {
    state
        .db
        .with(|conn| store::revoke_session(conn, &auth.ctx.user.id, &id))?;
    Ok(Json(Ack { ok: true }))
}

/// POST /account/sessions/revoke-others
async fn revoke_others(State(state): State<SharedState>, auth: Auth) -> ApiResult<Json<Ack>> {
    state.db.with(|conn| {
        store::revoke_other_sessions(conn, &auth.ctx.user.id, &auth.ctx.session_id)
    })?;
    Ok(Json(Ack { ok: true }))
}

/// GET /account/devices
async fn devices(State(state): State<SharedState>, auth: Auth) -> ApiResult<Json<Vec<DeviceInfo>>> {
    let list = state
        .db
        .with(|conn| store::list_devices(conn, &auth.ctx.user.id))?;
    Ok(Json(list))
}

/// DELETE /account/devices/{id}
async fn revoke_device(
    State(state): State<SharedState>,
    auth: Auth,
    Path(id): Path<String>,
) -> ApiResult<Json<Ack>> {
    state
        .db
        .with(|conn| store::revoke_device(conn, &auth.ctx.user.id, &id))?;
    Ok(Json(Ack { ok: true }))
}

/// GET /account/permissions
///
/// The caller's own roles and effective permissions. The client uses this to
/// decide whether to surface administrative areas such as the analytics
/// dashboard; it never grants access on its own.
async fn permissions(
    State(state): State<SharedState>,
    auth: Auth,
) -> ApiResult<Json<Permissions>> {
    let result = state.db.with(|conn| {
        Ok(Permissions {
            roles: rbac::roles_for_user(conn, &auth.ctx.user.id)?,
            permissions: rbac::permissions_for_user(conn, &auth.ctx.user.id)?,
        })
    })?;
    Ok(Json(result))
}

/// Routes contributed by this module.
pub fn routes() -> Router<SharedState> {
    Router::new()
        .route("/account/profile", patch(update_profile))
        .route("/account/password", post(change_password))
        .route("/account/permissions", get(permissions))
        .route("/account/sessions", get(sessions))
        .route("/account/sessions/revoke-others", post(revoke_others))
        .route("/account/sessions/{id}", delete(revoke_session))
        .route("/account/devices", get(devices))
        .route("/account/devices/{id}", delete(revoke_device))
}
