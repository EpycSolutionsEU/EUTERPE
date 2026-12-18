//! Database schema.
//!
//! The tables separate concerns deliberately: account data (`users`,
//! `sessions`, `devices`) is kept apart from the user's synchronised settings
//! (`sync_records`) and from commercial state (`plans`, `subscriptions`,
//! `invoices`, `payment_events`). Nothing here stores audio content — the cloud
//! only ever holds account metadata and the settings a user explicitly syncs.

/// Full schema, applied idempotently on start-up.
pub const SCHEMA: &str = r#"
CREATE TABLE IF NOT EXISTS users (
    id             TEXT PRIMARY KEY,
    email          TEXT NOT NULL UNIQUE,
    email_verified INTEGER NOT NULL DEFAULT 0,
    password_hash  TEXT NOT NULL,
    display_name   TEXT NOT NULL DEFAULT '',
    created_at     INTEGER NOT NULL,
    updated_at     INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS sessions (
    id           TEXT PRIMARY KEY,
    user_id      TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    token_hash   TEXT NOT NULL UNIQUE,
    device_id    TEXT NOT NULL DEFAULT '',
    device_name  TEXT NOT NULL DEFAULT '',
    platform     TEXT NOT NULL DEFAULT '',
    created_at   INTEGER NOT NULL,
    last_seen_at INTEGER NOT NULL,
    expires_at   INTEGER NOT NULL,
    revoked      INTEGER NOT NULL DEFAULT 0
);
CREATE INDEX IF NOT EXISTS idx_sessions_user ON sessions(user_id);

CREATE TABLE IF NOT EXISTS email_tokens (
    id         TEXT PRIMARY KEY,
    user_id    TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    kind       TEXT NOT NULL,
    token_hash TEXT NOT NULL UNIQUE,
    created_at INTEGER NOT NULL,
    expires_at INTEGER NOT NULL,
    used       INTEGER NOT NULL DEFAULT 0
);
CREATE INDEX IF NOT EXISTS idx_email_tokens_user ON email_tokens(user_id, kind);

CREATE TABLE IF NOT EXISTS devices (
    id           TEXT PRIMARY KEY,
    user_id      TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    device_id    TEXT NOT NULL,
    name         TEXT NOT NULL DEFAULT '',
    platform     TEXT NOT NULL DEFAULT '',
    created_at   INTEGER NOT NULL,
    last_seen_at INTEGER NOT NULL,
    UNIQUE(user_id, device_id)
);

CREATE TABLE IF NOT EXISTS sync_records (
    user_id    TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    key        TEXT NOT NULL,
    value      TEXT NOT NULL DEFAULT '',
    revision   INTEGER NOT NULL DEFAULT 0,
    updated_at INTEGER NOT NULL,
    deleted    INTEGER NOT NULL DEFAULT 0,
    PRIMARY KEY (user_id, key)
);

CREATE TABLE IF NOT EXISTS plans (
    id          TEXT PRIMARY KEY,
    name        TEXT NOT NULL,
    price_cents INTEGER NOT NULL DEFAULT 0,
    currency    TEXT NOT NULL DEFAULT 'EUR',
    interval    TEXT NOT NULL DEFAULT 'month',
    features    TEXT NOT NULL DEFAULT '[]',
    sort_order  INTEGER NOT NULL DEFAULT 0,
    active      INTEGER NOT NULL DEFAULT 1
);

CREATE TABLE IF NOT EXISTS subscriptions (
    id                       TEXT PRIMARY KEY,
    user_id                  TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    plan_id                  TEXT NOT NULL REFERENCES plans(id),
    status                   TEXT NOT NULL,
    provider                 TEXT NOT NULL DEFAULT 'none',
    provider_subscription_id TEXT NOT NULL DEFAULT '',
    current_period_end       INTEGER NOT NULL DEFAULT 0,
    cancel_at_period_end     INTEGER NOT NULL DEFAULT 0,
    created_at               INTEGER NOT NULL,
    updated_at               INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_subscriptions_user ON subscriptions(user_id);

CREATE TABLE IF NOT EXISTS invoices (
    id                 TEXT PRIMARY KEY,
    user_id            TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    amount_cents       INTEGER NOT NULL,
    currency           TEXT NOT NULL DEFAULT 'EUR',
    status             TEXT NOT NULL,
    description        TEXT NOT NULL DEFAULT '',
    provider_invoice_id TEXT NOT NULL DEFAULT '',
    issued_at          INTEGER NOT NULL,
    paid_at            INTEGER
);
CREATE INDEX IF NOT EXISTS idx_invoices_user ON invoices(user_id);

CREATE TABLE IF NOT EXISTS payment_events (
    id          TEXT PRIMARY KEY,
    provider    TEXT NOT NULL,
    event_id    TEXT NOT NULL,
    payload     TEXT NOT NULL,
    received_at INTEGER NOT NULL,
    UNIQUE(provider, event_id)
);

-- Role-based access control. Accounts carry roles; roles carry permissions.
-- Keeping this separate from `users` means a role change never touches account
-- data and the permission catalogue stays a single source of truth in code.
CREATE TABLE IF NOT EXISTS roles (
    id          TEXT PRIMARY KEY,
    name        TEXT NOT NULL UNIQUE,
    description TEXT NOT NULL DEFAULT '',
    built_in    INTEGER NOT NULL DEFAULT 0,
    created_at  INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS role_permissions (
    role_id    TEXT NOT NULL REFERENCES roles(id) ON DELETE CASCADE,
    permission TEXT NOT NULL,
    PRIMARY KEY (role_id, permission)
);

CREATE TABLE IF NOT EXISTS user_roles (
    user_id    TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    role_id    TEXT NOT NULL REFERENCES roles(id) ON DELETE CASCADE,
    granted_at INTEGER NOT NULL,
    PRIMARY KEY (user_id, role_id)
);
CREATE INDEX IF NOT EXISTS idx_user_roles_user ON user_roles(user_id);

-- Analytics. Deliberately separate from the account, billing and device tables:
-- an event is keyed only by a pseudonymous installation id and is never joined
-- to a user account. No IP address, no e-mail and no device identifier is ever
-- stored here.
CREATE TABLE IF NOT EXISTS analytics_installations (
    id              TEXT PRIMARY KEY,
    platform        TEXT NOT NULL DEFAULT '',
    os_version      TEXT NOT NULL DEFAULT '',
    app_version     TEXT NOT NULL DEFAULT '',
    release_channel TEXT NOT NULL DEFAULT '',
    first_seen_at   INTEGER NOT NULL,
    last_seen_at    INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS analytics_events (
    event_id        TEXT PRIMARY KEY,
    installation_id TEXT NOT NULL,
    kind            TEXT NOT NULL,
    occurred_at     INTEGER NOT NULL,
    received_at     INTEGER NOT NULL,
    app_version     TEXT NOT NULL DEFAULT '',
    platform        TEXT NOT NULL DEFAULT '',
    os_version      TEXT NOT NULL DEFAULT '',
    release_channel TEXT NOT NULL DEFAULT '',
    schema_version  INTEGER NOT NULL DEFAULT 1,
    properties      TEXT NOT NULL DEFAULT '{}'
);
CREATE INDEX IF NOT EXISTS idx_analytics_events_received ON analytics_events(received_at);
CREATE INDEX IF NOT EXISTS idx_analytics_events_install ON analytics_events(installation_id);
CREATE INDEX IF NOT EXISTS idx_analytics_events_kind ON analytics_events(kind);

-- Consent ledger. One row per consent change so a revocation stays auditable
-- without needing raw event data.
CREATE TABLE IF NOT EXISTS analytics_consent (
    id              TEXT PRIMARY KEY,
    installation_id TEXT NOT NULL,
    granted         INTEGER NOT NULL,
    consent_version TEXT NOT NULL DEFAULT '',
    policy_version  TEXT NOT NULL DEFAULT '',
    recorded_at     INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_analytics_consent_install ON analytics_consent(installation_id);

-- Daily aggregates. These survive the raw-data retention window because they
-- only ever hold counts, never an installation id.
CREATE TABLE IF NOT EXISTS analytics_daily (
    day       TEXT NOT NULL,
    metric    TEXT NOT NULL,
    dimension TEXT NOT NULL DEFAULT '',
    count     INTEGER NOT NULL DEFAULT 0,
    PRIMARY KEY (day, metric, dimension)
);
"#;
