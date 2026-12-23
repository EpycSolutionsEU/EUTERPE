//! Administrative routes.
//!
//! Access is decided by the account's effective permissions through the
//! `Require` extractor, never by a hard-coded role name. An account without the
//! required permission is rejected with `403 forbidden` before the handler body
//! runs.

use axum::extract::{Path, State};
use axum::routing::{delete, get};
use axum::{Json, Router};

use crate::error::{ApiError, ApiResult};
use crate::rbac::{self, Role};
use crate::routes::{CanManageRoles, Require};
use crate::state::SharedState;
use crate::store;

/// Body identifying the role to grant.
#[derive(Debug, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RoleRequest {
    /// Role id to grant.
    pub role_id: String,
}

/// The role catalogue.
#[derive(Debug, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RoleList {
    /// Every role with its permissions.
    pub roles: Vec<Role>,
}

/// An account's roles and effective permissions.
#[derive(Debug, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UserRoles {
    /// Account id.
    pub user_id: String,
    /// Granted role ids.
    pub roles: Vec<String>,
    /// Effective permission keys.
    pub permissions: Vec<String>,
}

/// Load an account's roles and permissions, rejecting unknown accounts.
fn read_user_roles(conn: &rusqlite::Connection, id: &str) -> ApiResult<UserRoles> {
    if store::user_by_id(conn, id)?.is_none() {
        return Err(ApiError::NotFound("account".into()));
    }
    Ok(UserRoles {
        user_id: id.to_string(),
        roles: rbac::roles_for_user(conn, id)?,
        permissions: rbac::permissions_for_user(conn, id)?,
    })
}

/// GET /admin/roles — the full role catalogue.
async fn list_roles(
    State(state): State<SharedState>,
    _guard: Require<CanManageRoles>,
) -> ApiResult<Json<RoleList>> {
    let roles = state.db.with(rbac::list_roles)?;
    Ok(Json(RoleList { roles }))
}

/// GET /admin/users/{id}/roles
async fn user_roles(
    State(state): State<SharedState>,
    _guard: Require<CanManageRoles>,
    Path(id): Path<String>,
) -> ApiResult<Json<UserRoles>> {
    let result = state.db.with(|conn| read_user_roles(conn, &id))?;
    Ok(Json(result))
}

/// POST /admin/users/{id}/roles — grant a role.
async fn grant_role(
    State(state): State<SharedState>,
    _guard: Require<CanManageRoles>,
    Path(id): Path<String>,
    Json(body): Json<RoleRequest>,
) -> ApiResult<Json<UserRoles>> {
    let result = state.db.with(|conn| {
        if store::user_by_id(conn, &id)?.is_none() {
            return Err(ApiError::NotFound("account".into()));
        }
        rbac::grant_role(conn, &id, &body.role_id)?;
        read_user_roles(conn, &id)
    })?;
    Ok(Json(result))
}

/// DELETE /admin/users/{id}/roles/{role} — revoke a role.
async fn revoke_role(
    State(state): State<SharedState>,
    _guard: Require<CanManageRoles>,
    Path((id, role)): Path<(String, String)>,
) -> ApiResult<Json<UserRoles>> {
    let result = state.db.with(|conn| {
        if store::user_by_id(conn, &id)?.is_none() {
            return Err(ApiError::NotFound("account".into()));
        }
        rbac::revoke_role(conn, &id, &role)?;
        read_user_roles(conn, &id)
    })?;
    Ok(Json(result))
}

/// Routes contributed by this module.
pub fn routes() -> Router<SharedState> {
    Router::new()
        .route("/admin/roles", get(list_roles))
        .route("/admin/users/{id}/roles", get(user_roles).post(grant_role))
        .route("/admin/users/{id}/roles/{role}", delete(revoke_role))
}
