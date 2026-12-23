//! HTTP routes.

use std::marker::PhantomData;

use axum::extract::FromRequestParts;
use axum::http::request::Parts;
use axum::routing::get;
use axum::{Json, Router};
use serde::Serialize;

use crate::error::ApiError;
use crate::rbac;
use crate::state::SharedState;
use crate::store::{self, AuthContext};

pub mod account;
pub mod admin;
pub mod analytics;
pub mod auth;
pub mod billing;
pub mod sync;

/// An authenticated request.
///
/// Extracting this in a handler is what enforces authentication: a missing or
/// invalid bearer token is rejected before the handler body runs.
pub struct Auth {
    /// The authenticated context.
    pub ctx: AuthContext,
}

impl FromRequestParts<SharedState> for Auth {
    type Rejection = ApiError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &SharedState,
    ) -> Result<Self, Self::Rejection> {
        let token = bearer_token(parts).ok_or(ApiError::Unauthorized)?;
        let ctx = state.db.with(|conn| store::authenticate(conn, &token))?;
        Ok(Auth { ctx })
    }
}

/// Extract the bearer token from the `Authorization` header.
pub fn bearer_token(parts: &Parts) -> Option<String> {
    let header = parts
        .headers
        .get(axum::http::header::AUTHORIZATION)?
        .to_str()
        .ok()?;
    header
        .strip_prefix("Bearer ")
        .or_else(|| header.strip_prefix("bearer "))
        .map(|token| token.trim().to_string())
        .filter(|token| !token.is_empty())
}

/// A request that must hold a specific permission.
///
/// Extracting this enforces both authentication and authorisation before the
/// handler body runs, exactly like [`Auth`] enforces authentication.
pub struct Require<P: rbac::Permission> {
    /// The authenticated context.
    pub auth: Auth,
    _permission: PhantomData<P>,
}

impl<P: rbac::Permission> FromRequestParts<SharedState> for Require<P> {
    type Rejection = ApiError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &SharedState,
    ) -> Result<Self, Self::Rejection> {
        let auth = Auth::from_request_parts(parts, state).await?;
        state
            .db
            .with(|conn| rbac::ensure(conn, &auth.ctx.user.id, P::KEY))?;
        Ok(Require {
            auth,
            _permission: PhantomData,
        })
    }
}

/// Requires `analytics.read`.
pub struct CanReadAnalytics;
impl rbac::Permission for CanReadAnalytics {
    const KEY: &'static str = rbac::PERM_ANALYTICS_READ;
}

/// Requires `analytics.manage`.
pub struct CanManageAnalytics;
impl rbac::Permission for CanManageAnalytics {
    const KEY: &'static str = rbac::PERM_ANALYTICS_MANAGE;
}

/// Requires `roles.manage`.
pub struct CanManageRoles;
impl rbac::Permission for CanManageRoles {
    const KEY: &'static str = rbac::PERM_ROLES_MANAGE;
}

/// Health and capability report.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ServerInfo {
    /// Backend version.
    pub version: String,
    /// Whether one-time e-mail tokens are returned by the API (development).
    pub dev_mode: bool,
    /// Mail transport status.
    pub mail: crate::mail::MailStatus,
    /// Payment integration status.
    pub payments: crate::payments::ProviderStatus,
}

async fn health() -> &'static str {
    "ok"
}

async fn server_info(state: axum::extract::State<SharedState>) -> Json<ServerInfo> {
    Json(ServerInfo {
        version: env!("CARGO_PKG_VERSION").to_string(),
        dev_mode: state.config.dev_mode,
        mail: state.mailer.status(),
        payments: state.payments.status(),
    })
}

/// Build the application router.
pub fn router(state: SharedState) -> Router {
    Router::new()
        .route("/health", get(health))
        .route("/server/info", get(server_info))
        .merge(auth::routes())
        .merge(account::routes())
        .merge(sync::routes())
        .merge(billing::routes())
        .merge(admin::routes())
        .merge(analytics::routes())
        .with_state(state)
}
