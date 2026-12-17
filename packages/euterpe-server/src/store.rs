//! Persistence helpers.
//!
//! Routes stay thin: every SQL statement lives here so the storage layout can
//! change without touching the HTTP layer.

use rusqlite::{params, Connection, OptionalExtension};

use crate::config::now_ms;
use crate::crypto::{generate_token, hash_token};
use crate::error::{ApiError, ApiResult};
use crate::models::{
    DeviceInfo, InvoiceView, PublicUser, SessionInfo, SubscriptionView, SyncRecord,
};
use crate::plans;

/// An authenticated request: the account plus the session that proved it.
#[derive(Debug, Clone)]
pub struct AuthContext {
    /// The account.
    pub user: PublicUser,
    /// Session id.
    pub session_id: String,
}

// ---------------------------------------------------------------------------
// Users
// ---------------------------------------------------------------------------

/// Insert a new account. Fails with a conflict when the e-mail exists.
pub fn create_user(
    conn: &Connection,
    email: &str,
    password_hash: &str,
    display_name: &str,
) -> ApiResult<PublicUser> {
    let id = uuid::Uuid::new_v4().to_string();
    let now = now_ms();
    let result = conn.execute(
        "INSERT INTO users (id, email, email_verified, password_hash, display_name, created_at, updated_at)
         VALUES (?1, ?2, 0, ?3, ?4, ?5, ?5)",
        params![id, email, password_hash, display_name, now],
    );
    match result {
        Ok(_) => Ok(PublicUser {
            id,
            email: email.to_string(),
            email_verified: false,
            display_name: display_name.to_string(),
            created_at: now,
        }),
        Err(rusqlite::Error::SqliteFailure(err, _)) if err.code == rusqlite::ErrorCode::ConstraintViolation => {
            Err(ApiError::Conflict("an account with this e-mail already exists".into()))
        }
        Err(err) => Err(ApiError::from(err)),
    }
}

/// Look up an account by e-mail.
pub fn user_by_email(conn: &Connection, email: &str) -> ApiResult<Option<(PublicUser, String)>> {
    conn.query_row(
        "SELECT id, email, email_verified, display_name, created_at, password_hash
         FROM users WHERE email = ?1",
        [email],
        |row| {
            Ok((
                PublicUser {
                    id: row.get(0)?,
                    email: row.get(1)?,
                    email_verified: row.get::<_, i64>(2)? != 0,
                    display_name: row.get(3)?,
                    created_at: row.get(4)?,
                },
                row.get::<_, String>(5)?,
            ))
        },
    )
    .optional()
    .map_err(ApiError::from)
}

/// Look up an account by id.
pub fn user_by_id(conn: &Connection, id: &str) -> ApiResult<Option<PublicUser>> {
    conn.query_row(
        "SELECT id, email, email_verified, display_name, created_at FROM users WHERE id = ?1",
        [id],
        |row| {
            Ok(PublicUser {
                id: row.get(0)?,
                email: row.get(1)?,
                email_verified: row.get::<_, i64>(2)? != 0,
                display_name: row.get(3)?,
                created_at: row.get(4)?,
            })
        },
    )
    .optional()
    .map_err(ApiError::from)
}

/// Update the profile fields a user may change.
pub fn update_profile(
    conn: &Connection,
    user_id: &str,
    display_name: Option<&str>,
    email: Option<&str>,
) -> ApiResult<PublicUser> {
    if let Some(name) = display_name {
        conn.execute(
            "UPDATE users SET display_name = ?2, updated_at = ?3 WHERE id = ?1",
            params![user_id, name, now_ms()],
        )?;
    }
    if let Some(new_email) = email {
        // Changing the address always resets verification.
        let result = conn.execute(
            "UPDATE users SET email = ?2, email_verified = 0, updated_at = ?3 WHERE id = ?1",
            params![user_id, new_email, now_ms()],
        );
        match result {
            Ok(_) => {}
            Err(rusqlite::Error::SqliteFailure(err, _))
                if err.code == rusqlite::ErrorCode::ConstraintViolation =>
            {
                return Err(ApiError::Conflict("that e-mail is already in use".into()));
            }
            Err(err) => return Err(ApiError::from(err)),
        }
    }
    user_by_id(conn, user_id)?.ok_or_else(|| ApiError::NotFound("account".into()))
}

/// Replace an account's password hash.
pub fn set_password(conn: &Connection, user_id: &str, password_hash: &str) -> ApiResult<()> {
    conn.execute(
        "UPDATE users SET password_hash = ?2, updated_at = ?3 WHERE id = ?1",
        params![user_id, password_hash, now_ms()],
    )?;
    Ok(())
}

// ---------------------------------------------------------------------------
// Sessions
// ---------------------------------------------------------------------------

/// Create a session and return the opaque token.
pub fn create_session(
    conn: &Connection,
    user_id: &str,
    device_id: &str,
    device_name: &str,
    platform: &str,
    ttl_ms: i64,
) -> ApiResult<(String, i64, String)> {
    let token = generate_token();
    let token_hash = hash_token(&token);
    let id = uuid::Uuid::new_v4().to_string();
    let now = now_ms();
    let expires_at = now + ttl_ms;
    conn.execute(
        "INSERT INTO sessions
            (id, user_id, token_hash, device_id, device_name, platform, created_at, last_seen_at, expires_at, revoked)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?7, ?8, 0)",
        params![id, user_id, token_hash, device_id, device_name, platform, now, expires_at],
    )?;
    upsert_device(conn, user_id, device_id, device_name, platform)?;
    Ok((token, expires_at, id))
}

/// Resolve a bearer token to an account, rejecting expired or revoked sessions.
pub fn authenticate(conn: &Connection, token: &str) -> ApiResult<AuthContext> {
    let token_hash = hash_token(token);
    let now = now_ms();
    let found: Option<(String, PublicUser, i64, i64)> = conn
        .query_row(
            "SELECT s.id, u.id, u.email, u.email_verified, u.display_name, u.created_at,
                    s.expires_at, s.revoked
             FROM sessions s JOIN users u ON u.id = s.user_id
             WHERE s.token_hash = ?1",
            [token_hash],
            |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    PublicUser {
                        id: row.get(1)?,
                        email: row.get(2)?,
                        email_verified: row.get::<_, i64>(3)? != 0,
                        display_name: row.get(4)?,
                        created_at: row.get(5)?,
                    },
                    row.get::<_, i64>(6)?,
                    row.get::<_, i64>(7)?,
                ))
            },
        )
        .optional()?;

    let (session_id, user, expires_at, revoked) =
        found.ok_or(ApiError::Unauthorized)?;
    if revoked != 0 || expires_at <= now {
        return Err(ApiError::Unauthorized);
    }
    conn.execute(
        "UPDATE sessions SET last_seen_at = ?2 WHERE id = ?1",
        params![session_id, now],
    )?;
    Ok(AuthContext { user, session_id })
}

/// List a user's sessions, newest first.
pub fn list_sessions(conn: &Connection, user_id: &str) -> ApiResult<Vec<SessionInfo>> {
    let mut stmt = conn.prepare(
        "SELECT id, device_id, device_name, platform, created_at, last_seen_at, expires_at
         FROM sessions WHERE user_id = ?1 AND revoked = 0 AND expires_at > ?2
         ORDER BY last_seen_at DESC",
    )?;
    let rows = stmt.query_map(params![user_id, now_ms()], |row| {
        Ok(SessionInfo {
            id: row.get(0)?,
            device_id: row.get(1)?,
            device_name: row.get(2)?,
            platform: row.get(3)?,
            created_at: row.get(4)?,
            last_seen_at: row.get(5)?,
            expires_at: row.get(6)?,
            current: false,
        })
    })?;
    let mut sessions = Vec::new();
    for row in rows {
        sessions.push(row?);
    }
    Ok(sessions)
}

/// Revoke one session, scoped to its owner.
pub fn revoke_session(conn: &Connection, user_id: &str, session_id: &str) -> ApiResult<()> {
    let changed = conn.execute(
        "UPDATE sessions SET revoked = 1 WHERE id = ?1 AND user_id = ?2",
        params![session_id, user_id],
    )?;
    if changed == 0 {
        return Err(ApiError::NotFound("session".into()));
    }
    Ok(())
}

/// Revoke every session except the caller's.
pub fn revoke_other_sessions(conn: &Connection, user_id: &str, keep: &str) -> ApiResult<usize> {
    let changed = conn.execute(
        "UPDATE sessions SET revoked = 1 WHERE user_id = ?1 AND id != ?2",
        params![user_id, keep],
    )?;
    Ok(changed)
}

/// Revoke a session by its raw token (used on logout).
pub fn revoke_by_token(conn: &Connection, token: &str) -> ApiResult<()> {
    conn.execute(
        "UPDATE sessions SET revoked = 1 WHERE token_hash = ?1",
        [hash_token(token)],
    )?;
    Ok(())
}

// ---------------------------------------------------------------------------
// Devices
// ---------------------------------------------------------------------------

/// Record or refresh a device for an account.
pub fn upsert_device(
    conn: &Connection,
    user_id: &str,
    device_id: &str,
    name: &str,
    platform: &str,
) -> ApiResult<()> {
    if device_id.is_empty() {
        return Ok(());
    }
    let now = now_ms();
    conn.execute(
        "INSERT INTO devices (id, user_id, device_id, name, platform, created_at, last_seen_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?6)
         ON CONFLICT(user_id, device_id) DO UPDATE SET
             name = excluded.name,
             platform = excluded.platform,
             last_seen_at = excluded.last_seen_at",
        params![uuid::Uuid::new_v4().to_string(), user_id, device_id, name, platform, now],
    )?;
    Ok(())
}

/// List an account's devices.
pub fn list_devices(conn: &Connection, user_id: &str) -> ApiResult<Vec<DeviceInfo>> {
    let mut stmt = conn.prepare(
        "SELECT device_id, name, platform, created_at, last_seen_at
         FROM devices WHERE user_id = ?1 ORDER BY last_seen_at DESC",
    )?;
    let rows = stmt.query_map([user_id], |row| {
        Ok(DeviceInfo {
            device_id: row.get(0)?,
            name: row.get(1)?,
            platform: row.get(2)?,
            created_at: row.get(3)?,
            last_seen_at: row.get(4)?,
        })
    })?;
    let mut devices = Vec::new();
    for row in rows {
        devices.push(row?);
    }
    Ok(devices)
}

/// Remove a device and revoke every session it held.
pub fn revoke_device(conn: &Connection, user_id: &str, device_id: &str) -> ApiResult<()> {
    let removed = conn.execute(
        "DELETE FROM devices WHERE user_id = ?1 AND device_id = ?2",
        params![user_id, device_id],
    )?;
    conn.execute(
        "UPDATE sessions SET revoked = 1 WHERE user_id = ?1 AND device_id = ?2",
        params![user_id, device_id],
    )?;
    if removed == 0 {
        return Err(ApiError::NotFound("device".into()));
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// E-mail tokens
// ---------------------------------------------------------------------------

/// Issue a one-time e-mail token of the given kind (`verify` or `reset`).
pub fn issue_email_token(
    conn: &Connection,
    user_id: &str,
    kind: &str,
    ttl_ms: i64,
) -> ApiResult<(String, i64)> {
    let token = generate_token();
    let now = now_ms();
    let expires_at = now + ttl_ms;
    conn.execute(
        "INSERT INTO email_tokens (id, user_id, kind, token_hash, created_at, expires_at, used)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, 0)",
        params![
            uuid::Uuid::new_v4().to_string(),
            user_id,
            kind,
            hash_token(&token),
            now,
            expires_at
        ],
    )?;
    Ok((token, expires_at))
}

/// Consume a one-time token, returning the user id it belongs to.
pub fn consume_email_token(conn: &Connection, kind: &str, token: &str) -> ApiResult<String> {
    let token_hash = hash_token(token);
    let now = now_ms();
    let found: Option<(String, String, i64, i64, i64)> = conn
        .query_row(
            "SELECT id, user_id, used, expires_at, created_at FROM email_tokens
             WHERE token_hash = ?1 AND kind = ?2",
            params![token_hash, kind],
            |row| {
                Ok((
                    row.get(0)?,
                    row.get(1)?,
                    row.get(2)?,
                    row.get(3)?,
                    row.get(4)?,
                ))
            },
        )
        .optional()?;
    let (id, user_id, used, expires_at, _created) =
        found.ok_or_else(|| ApiError::BadRequest("token is invalid".into()))?;
    if used != 0 {
        return Err(ApiError::BadRequest("token has already been used".into()));
    }
    if expires_at <= now {
        return Err(ApiError::BadRequest("token has expired".into()));
    }
    conn.execute("UPDATE email_tokens SET used = 1 WHERE id = ?1", [id])?;
    Ok(user_id)
}

/// Mark an account's e-mail as verified.
pub fn mark_email_verified(conn: &Connection, user_id: &str) -> ApiResult<()> {
    conn.execute(
        "UPDATE users SET email_verified = 1, updated_at = ?2 WHERE id = ?1",
        params![user_id, now_ms()],
    )?;
    Ok(())
}

// ---------------------------------------------------------------------------
// Sync
// ---------------------------------------------------------------------------

/// Current store revision for a user (the highest record revision).
pub fn sync_revision(conn: &Connection, user_id: &str) -> ApiResult<i64> {
    let revision: Option<i64> = conn.query_row(
        "SELECT MAX(revision) FROM sync_records WHERE user_id = ?1",
        [user_id],
        |row| row.get(0),
    )?;
    Ok(revision.unwrap_or(0))
}

/// Every record changed after `since`.
pub fn sync_pull(conn: &Connection, user_id: &str, since: i64) -> ApiResult<Vec<SyncRecord>> {
    let mut stmt = conn.prepare(
        "SELECT key, value, revision, updated_at, deleted FROM sync_records
         WHERE user_id = ?1 AND revision > ?2 ORDER BY revision ASC",
    )?;
    let rows = stmt.query_map(params![user_id, since], |row| {
        Ok(SyncRecord {
            key: row.get(0)?,
            value: row.get(1)?,
            revision: row.get(2)?,
            updated_at: row.get(3)?,
            deleted: row.get::<_, i64>(4)? != 0,
        })
    })?;
    let mut records = Vec::new();
    for row in rows {
        records.push(row?);
    }
    Ok(records)
}

/// Fetch a single record.
pub fn sync_record(conn: &Connection, user_id: &str, key: &str) -> ApiResult<Option<SyncRecord>> {
    conn.query_row(
        "SELECT key, value, revision, updated_at, deleted FROM sync_records
         WHERE user_id = ?1 AND key = ?2",
        params![user_id, key],
        |row| {
            Ok(SyncRecord {
                key: row.get(0)?,
                value: row.get(1)?,
                revision: row.get(2)?,
                updated_at: row.get(3)?,
                deleted: row.get::<_, i64>(4)? != 0,
            })
        },
    )
    .optional()
    .map_err(ApiError::from)
}

/// Store a record, assigning the next revision. Returns the new revision.
pub fn sync_store(
    conn: &Connection,
    user_id: &str,
    key: &str,
    value: &str,
    updated_at: i64,
    deleted: bool,
) -> ApiResult<i64> {
    let revision = sync_revision(conn, user_id)? + 1;
    conn.execute(
        "INSERT INTO sync_records (user_id, key, value, revision, updated_at, deleted)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)
         ON CONFLICT(user_id, key) DO UPDATE SET
             value = excluded.value,
             revision = excluded.revision,
             updated_at = excluded.updated_at,
             deleted = excluded.deleted",
        params![user_id, key, value, revision, updated_at, deleted as i64],
    )?;
    Ok(revision)
}

// ---------------------------------------------------------------------------
// Billing
// ---------------------------------------------------------------------------

/// The account's current subscription, if any.
pub fn subscription(conn: &Connection, user_id: &str) -> ApiResult<Option<SubscriptionView>> {
    conn.query_row(
        "SELECT s.plan_id, p.name, s.status, s.cancel_at_period_end, s.current_period_end, s.provider
         FROM subscriptions s JOIN plans p ON p.id = s.plan_id
         WHERE s.user_id = ?1
         ORDER BY s.updated_at DESC LIMIT 1",
        [user_id],
        |row| {
            Ok(SubscriptionView {
                plan_id: row.get(0)?,
                plan_name: row.get(1)?,
                status: row.get(2)?,
                cancel_at_period_end: row.get::<_, i64>(3)? != 0,
                current_period_end: row.get(4)?,
                provider: row.get(5)?,
            })
        },
    )
    .optional()
    .map_err(ApiError::from)
}

/// The plan id an account is entitled to (free when there is no subscription).
pub fn entitled_plan_id(conn: &Connection, user_id: &str) -> ApiResult<String> {
    let plan = conn
        .query_row(
            "SELECT plan_id FROM subscriptions WHERE user_id = ?1
             ORDER BY updated_at DESC LIMIT 1",
            [user_id],
            |row| row.get::<_, String>(0),
        )
        .optional()?;
    Ok(plan.unwrap_or_else(|| plans::PLAN_FREE.to_string()))
}

/// Insert or update an account's subscription.
#[allow(clippy::too_many_arguments)]
pub fn upsert_subscription(
    conn: &Connection,
    user_id: &str,
    plan_id: &str,
    status: &str,
    provider: &str,
    provider_subscription_id: &str,
    current_period_end: i64,
    cancel_at_period_end: bool,
) -> ApiResult<()> {
    let now = now_ms();
    // One subscription row per user keeps the model simple and deterministic.
    conn.execute(
        "INSERT INTO subscriptions
            (id, user_id, plan_id, status, provider, provider_subscription_id,
             current_period_end, cancel_at_period_end, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?9)
         ON CONFLICT(id) DO UPDATE SET
             plan_id = excluded.plan_id,
             status = excluded.status,
             provider = excluded.provider,
             provider_subscription_id = excluded.provider_subscription_id,
             current_period_end = excluded.current_period_end,
             cancel_at_period_end = excluded.cancel_at_period_end,
             updated_at = excluded.updated_at",
        params![
            subscription_row_id(conn, user_id)?,
            user_id,
            plan_id,
            status,
            provider,
            provider_subscription_id,
            current_period_end,
            cancel_at_period_end as i64,
            now
        ],
    )?;
    Ok(())
}

/// Reuse the existing subscription row id, or mint a new one.
fn subscription_row_id(conn: &Connection, user_id: &str) -> ApiResult<String> {
    let existing: Option<String> = conn
        .query_row(
            "SELECT id FROM subscriptions WHERE user_id = ?1 LIMIT 1",
            [user_id],
            |row| row.get(0),
        )
        .optional()?;
    Ok(existing.unwrap_or_else(|| uuid::Uuid::new_v4().to_string()))
}

/// List an account's invoices, newest first.
pub fn list_invoices(conn: &Connection, user_id: &str) -> ApiResult<Vec<InvoiceView>> {
    let mut stmt = conn.prepare(
        "SELECT id, amount_cents, currency, status, description, issued_at, paid_at
         FROM invoices WHERE user_id = ?1 ORDER BY issued_at DESC",
    )?;
    let rows = stmt.query_map([user_id], |row| {
        Ok(InvoiceView {
            id: row.get(0)?,
            amount_cents: row.get(1)?,
            currency: row.get(2)?,
            status: row.get(3)?,
            description: row.get(4)?,
            issued_at: row.get(5)?,
            paid_at: row.get(6)?,
        })
    })?;
    let mut invoices = Vec::new();
    for row in rows {
        invoices.push(row?);
    }
    Ok(invoices)
}

/// Record an invoice, keyed by the provider's id to stay idempotent.
#[allow(clippy::too_many_arguments)]
pub fn upsert_invoice(
    conn: &Connection,
    user_id: &str,
    provider_invoice_id: &str,
    amount_cents: i64,
    currency: &str,
    status: &str,
    description: &str,
    issued_at: i64,
    paid_at: Option<i64>,
) -> ApiResult<()> {
    let existing: Option<String> = conn
        .query_row(
            "SELECT id FROM invoices WHERE user_id = ?1 AND provider_invoice_id = ?2",
            params![user_id, provider_invoice_id],
            |row| row.get(0),
        )
        .optional()?;
    match existing {
        Some(id) => {
            conn.execute(
                "UPDATE invoices SET status = ?2, paid_at = ?3 WHERE id = ?1",
                params![id, status, paid_at],
            )?;
        }
        None => {
            conn.execute(
                "INSERT INTO invoices
                    (id, user_id, amount_cents, currency, status, description,
                     provider_invoice_id, issued_at, paid_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
                params![
                    uuid::Uuid::new_v4().to_string(),
                    user_id,
                    amount_cents,
                    currency,
                    status,
                    description,
                    provider_invoice_id,
                    issued_at,
                    paid_at
                ],
            )?;
        }
    }
    Ok(())
}

/// Record a webhook event, returning `false` when it was already processed.
pub fn record_event(
    conn: &Connection,
    provider: &str,
    event_id: &str,
    payload: &str,
) -> ApiResult<bool> {
    let result = conn.execute(
        "INSERT OR IGNORE INTO payment_events (id, provider, event_id, payload, received_at)
         VALUES (?1, ?2, ?3, ?4, ?5)",
        params![
            uuid::Uuid::new_v4().to_string(),
            provider,
            event_id,
            payload,
            now_ms()
        ],
    )?;
    Ok(result > 0)
}

/// The payment provider's subscription id for an account, when one is set.
pub fn provider_subscription_id(conn: &Connection, user_id: &str) -> ApiResult<Option<String>> {
    let id: Option<String> = conn
        .query_row(
            "SELECT provider_subscription_id FROM subscriptions WHERE user_id = ?1
             ORDER BY updated_at DESC LIMIT 1",
            [user_id],
            |row| row.get(0),
        )
        .optional()?;
    Ok(id.filter(|value| !value.is_empty()))
}

/// Find a subscription by its provider id (used when a webhook omits metadata).
pub fn subscription_by_provider_id(
    conn: &Connection,
    provider_subscription_id: &str,
) -> ApiResult<Option<String>> {
    conn.query_row(
        "SELECT user_id FROM subscriptions WHERE provider_subscription_id = ?1 LIMIT 1",
        [provider_subscription_id],
        |row| row.get(0),
    )
    .optional()
    .map_err(ApiError::from)
}
