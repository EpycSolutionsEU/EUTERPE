//! Account authentication routes.

use axum::extract::State;
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::{Deserialize, Serialize};

use crate::crypto::{hash_password, verify_password};
use crate::error::{ApiError, ApiResult};
use crate::models::{AuthResponse, EmailTicket, PublicUser};
use crate::rbac;
use crate::routes::Auth;
use crate::state::SharedState;
use crate::store;

/// Device context supplied by the client on registration/login.
#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeviceContext {
    /// Stable client device id.
    #[serde(default)]
    pub device_id: String,
    /// Human readable device name.
    #[serde(default)]
    pub device_name: String,
    /// Platform string.
    #[serde(default)]
    pub platform: String,
}

/// Registration request.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RegisterRequest {
    /// E-mail address.
    pub email: String,
    /// Password (at least 8 characters).
    pub password: String,
    /// Optional display name.
    #[serde(default)]
    pub display_name: String,
    /// Device context.
    #[serde(flatten)]
    pub device: DeviceContext,
}

/// Login request.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LoginRequest {
    /// E-mail address.
    pub email: String,
    /// Password.
    pub password: String,
    /// Device context.
    #[serde(flatten)]
    pub device: DeviceContext,
}

/// Password-reset request.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ResetRequest {
    /// E-mail address.
    pub email: String,
}

/// Password-reset confirmation.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ResetConfirm {
    /// One-time token from the reset mail.
    pub token: String,
    /// New password.
    pub password: String,
}

/// Verification request.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VerifyRequest {
    /// One-time token from the verification mail.
    pub token: String,
}

/// Response to a reset request.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ResetRequested {
    /// Always true: the response never reveals whether the address exists.
    pub requested: bool,
    /// Present only in development when the mail was not delivered.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ticket: Option<EmailTicket>,
}

/// Response to a simple acknowledgement.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Ack {
    /// Whether the action succeeded.
    pub ok: bool,
}

/// Normalise and lightly validate an e-mail address.
fn normalise_email(email: &str) -> ApiResult<String> {
    let trimmed = email.trim().to_ascii_lowercase();
    let valid = trimmed.len() >= 3
        && trimmed.contains('@')
        && trimmed.split('@').nth(1).is_some_and(|domain| domain.contains('.'));
    if !valid {
        return Err(ApiError::BadRequest("enter a valid e-mail address".into()));
    }
    Ok(trimmed)
}

/// POST /auth/register
async fn register(
    State(state): State<SharedState>,
    Json(body): Json<RegisterRequest>,
) -> ApiResult<Json<AuthResponse>> {
    let email = normalise_email(&body.email)?;
    let password_hash = hash_password(&body.password)?;
    let display_name = if body.display_name.trim().is_empty() {
        email.split('@').next().unwrap_or("EUTERPE user").to_string()
    } else {
        body.display_name.trim().to_string()
    };

    let (user, ticket) = state.db.with(|conn| {
        let user = store::create_user(conn, &email, &password_hash, &display_name)?;
        // An operator may pre-declare administrator addresses; doing this on
        // registration means the very first account can be an administrator
        // without a manual database edit.
        rbac::bootstrap_env_admin(conn, &user.id, &user.email)?;
        let ticket = issue_and_send(conn, &state, &user, "verify")?;
        Ok((user, ticket))
    })?;

    let (token, expires_at, _session) = state.db.with(|conn| {
        store::create_session(
            conn,
            &user.id,
            &body.device.device_id,
            &body.device.device_name,
            &body.device.platform,
            state.config.session_ttl_ms,
        )
    })?;

    Ok(Json(AuthResponse {
        token,
        expires_at,
        user,
        email_ticket: ticket,
    }))
}

/// POST /auth/login
async fn login(
    State(state): State<SharedState>,
    Json(body): Json<LoginRequest>,
) -> ApiResult<Json<AuthResponse>> {
    let email = normalise_email(&body.email)?;
    let found = state.db.with(|conn| store::user_by_email(conn, &email))?;
    let Some((user, password_hash)) = found else {
        // Same message for unknown address and wrong password.
        return Err(ApiError::Unauthorized);
    };
    if !verify_password(&body.password, &password_hash) {
        return Err(ApiError::Unauthorized);
    }

    // Re-check the administrator bootstrap on every login so an address added
    // to `EUTERPE_ADMIN_EMAILS` is honoured for existing accounts too.
    state
        .db
        .with(|conn| rbac::bootstrap_env_admin(conn, &user.id, &user.email))?;

    let (token, expires_at, _session) = state.db.with(|conn| {
        store::create_session(
            conn,
            &user.id,
            &body.device.device_id,
            &body.device.device_name,
            &body.device.platform,
            state.config.session_ttl_ms,
        )
    })?;

    Ok(Json(AuthResponse {
        token,
        expires_at,
        user,
        email_ticket: None,
    }))
}

/// POST /auth/logout
async fn logout(
    State(state): State<SharedState>,
    auth: Auth,
) -> ApiResult<Json<Ack>> {
    state
        .db
        .with(|conn| store::revoke_session(conn, &auth.ctx.user.id, &auth.ctx.session_id))?;
    Ok(Json(Ack { ok: true }))
}

/// GET /auth/me
async fn me(auth: Auth) -> Json<PublicUser> {
    Json(auth.ctx.user)
}

/// POST /auth/verify-email
async fn verify_email(
    State(state): State<SharedState>,
    Json(body): Json<VerifyRequest>,
) -> ApiResult<Json<PublicUser>> {
    let user = state.db.with(|conn| {
        let user_id = store::consume_email_token(conn, "verify", &body.token)?;
        store::mark_email_verified(conn, &user_id)?;
        store::user_by_id(conn, &user_id)?.ok_or_else(|| ApiError::NotFound("account".into()))
    })?;
    Ok(Json(user))
}

/// POST /auth/verify-email/request — resend the verification message.
async fn request_verification(
    State(state): State<SharedState>,
    auth: Auth,
) -> ApiResult<Json<ResetRequested>> {
    let user = auth.ctx.user;
    if user.email_verified {
        return Ok(Json(ResetRequested {
            requested: true,
            ticket: None,
        }));
    }
    let ticket = state
        .db
        .with(|conn| issue_and_send(conn, &state, &user, "verify"))?;
    Ok(Json(ResetRequested {
        requested: true,
        ticket,
    }))
}

/// POST /auth/password-reset/request
async fn request_reset(
    State(state): State<SharedState>,
    Json(body): Json<ResetRequest>,
) -> ApiResult<Json<ResetRequested>> {
    let email = normalise_email(&body.email)?;
    let ticket = state.db.with(|conn| {
        match store::user_by_email(conn, &email)? {
            Some((user, _)) => issue_and_send(conn, &state, &user, "reset"),
            // Do not disclose whether the address exists.
            None => Ok(None),
        }
    })?;
    Ok(Json(ResetRequested {
        requested: true,
        ticket,
    }))
}

/// POST /auth/password-reset/confirm
async fn confirm_reset(
    State(state): State<SharedState>,
    Json(body): Json<ResetConfirm>,
) -> ApiResult<Json<Ack>> {
    let password_hash = hash_password(&body.password)?;
    state.db.with(|conn| {
        let user_id = store::consume_email_token(conn, "reset", &body.token)?;
        store::set_password(conn, &user_id, &password_hash)?;
        // A password change invalidates every existing session.
        conn.execute(
            "UPDATE sessions SET revoked = 1 WHERE user_id = ?1",
            [user_id],
        )?;
        Ok(())
    })?;
    Ok(Json(Ack { ok: true }))
}

/// Issue a one-time token, e-mail it, and (in development) return it.
fn issue_and_send(
    conn: &rusqlite::Connection,
    state: &SharedState,
    user: &PublicUser,
    kind: &str,
) -> ApiResult<Option<EmailTicket>> {
    let (token, expires_at) = store::issue_email_token(
        conn,
        &user.id,
        kind,
        state.config.email_token_ttl_ms,
    )?;
    let subject = match kind {
        "verify" => "Confirm your EUTERPE account",
        _ => "Reset your EUTERPE password",
    };
    let body = format!(
        "EUTERPE {kind} token for {email}:\n\n{token}\n\nThis token expires in one hour.",
        email = user.email
    );
    let delivered = state.mailer.send(&user.email, subject, &body);

    // The token is surfaced to the caller only when it could not be delivered
    // *and* the server runs in development mode. In production an operator must
    // configure a mail transport; the backend never pretends one exists.
    let ticket = (!delivered && state.config.dev_mode).then(|| EmailTicket {
        kind: kind.to_string(),
        token,
        expires_at,
        delivered,
    });
    Ok(ticket)
}

/// Routes contributed by this module.
pub fn routes() -> Router<SharedState> {
    Router::new()
        .route("/auth/register", post(register))
        .route("/auth/login", post(login))
        .route("/auth/logout", post(logout))
        .route("/auth/me", get(me))
        .route("/auth/verify-email", post(verify_email))
        .route("/auth/verify-email/request", post(request_verification))
        .route("/auth/password-reset/request", post(request_reset))
        .route("/auth/password-reset/confirm", post(confirm_reset))
}
