//! Wire types shared with the desktop and mobile clients.
//!
//! All structs use `camelCase` on the wire to match the rest of the EUTERPE
//! command layer, and every field that may legitimately be unknown is optional
//! rather than defaulted to a fabricated value.

use serde::{Deserialize, Serialize};

/// The authenticated account, without any secret material.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PublicUser {
    /// Account id.
    pub id: String,
    /// E-mail address.
    pub email: String,
    /// Whether the address has been confirmed.
    pub email_verified: bool,
    /// Display name.
    pub display_name: String,
    /// Creation time (Unix milliseconds).
    pub created_at: i64,
}

/// A signed-in session (device login).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionInfo {
    /// Session id.
    pub id: String,
    /// Client device id.
    pub device_id: String,
    /// Client device name.
    pub device_name: String,
    /// Client platform.
    pub platform: String,
    /// When the session was created.
    pub created_at: i64,
    /// When the session was last used.
    pub last_seen_at: i64,
    /// When the session expires.
    pub expires_at: i64,
    /// Whether this is the session making the request.
    pub current: bool,
}

/// A device registered to the account.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DeviceInfo {
    /// Client device id.
    pub device_id: String,
    /// Device name.
    pub name: String,
    /// Platform.
    pub platform: String,
    /// When the device first signed in.
    pub created_at: i64,
    /// When the device was last seen.
    pub last_seen_at: i64,
}

/// Response to a successful registration or login.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AuthResponse {
    /// Opaque bearer token. Returned exactly once.
    pub token: String,
    /// When the token expires.
    pub expires_at: i64,
    /// The account.
    pub user: PublicUser,
    /// Present when a verification mail could not be delivered, so the flow can
    /// still be completed. Never present when mail delivery is configured.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub email_ticket: Option<EmailTicket>,
}

/// A one-time e-mail token handed back to the client.
///
/// This is only ever included when the deployment has no mail transport
/// configured (`delivered = false`) or in development mode; the field exists so
/// a self-hoster can verify an account without an SMTP server rather than the
/// backend pretending a message was sent.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EmailTicket {
    /// `verify` or `reset`.
    pub kind: String,
    /// The one-time token.
    pub token: String,
    /// When the token expires.
    pub expires_at: i64,
    /// Whether the token was also e-mailed to the address.
    pub delivered: bool,
}

/// One synchronised key/value record.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncRecord {
    /// Settings key (namespaced, e.g. `mixer.profile.live`).
    pub key: String,
    /// JSON-encoded value.
    pub value: String,
    /// Server-assigned revision of this key.
    pub revision: i64,
    /// Last modification time (Unix milliseconds).
    pub updated_at: i64,
    /// Tombstone flag for deletions.
    pub deleted: bool,
}

/// A record uploaded by a client.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncRecordInput {
    /// Settings key.
    pub key: String,
    /// JSON-encoded value.
    pub value: String,
    /// Client-local modification time, used to resolve conflicts.
    pub updated_at: i64,
    /// Tombstone flag.
    #[serde(default)]
    pub deleted: bool,
    /// Revision the client based this change on (0 for a new key).
    #[serde(default)]
    pub base_revision: i64,
}

/// Body of a push request.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncPushRequest {
    /// Records to upload.
    pub records: Vec<SyncRecordInput>,
}

/// A key the server refused because the client's change was stale.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncConflict {
    /// The contested key.
    pub key: String,
    /// The authoritative server record the client should adopt.
    pub server: SyncRecord,
}

/// Result of a push.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncPushResponse {
    /// Keys accepted and stored.
    pub applied: Vec<String>,
    /// Keys rejected because a newer server revision exists.
    pub conflicts: Vec<SyncConflict>,
    /// Monotonic store revision after the push.
    pub revision: i64,
    /// Server time when the push was processed.
    pub served_at: i64,
}

/// Result of a pull.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncPullResponse {
    /// Every record changed since the requested revision.
    pub records: Vec<SyncRecord>,
    /// Monotonic store revision at this point.
    pub revision: i64,
    /// Server time when the pull was served.
    pub served_at: i64,
}

/// A subscription plan.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Plan {
    /// Plan id (`free`, `premium`).
    pub id: String,
    /// Display name.
    pub name: String,
    /// Price in the smallest currency unit per interval.
    pub price_cents: i64,
    /// ISO-4217 currency code.
    pub currency: String,
    /// Billing interval (`month`, `year`).
    pub interval: String,
    /// Feature keys granted by the plan.
    pub features: Vec<String>,
}

/// The caller's effective entitlements, computed server-side.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Entitlements {
    /// Plan id the entitlements derive from.
    pub plan_id: String,
    /// Plan display name.
    pub plan_name: String,
    /// Subscription status (`active`, `trialing`, `past_due`, `canceled`, `none`).
    pub status: String,
    /// Granted feature keys.
    pub features: Vec<String>,
    /// Convenience flag: any paid feature is granted.
    pub premium: bool,
}

/// The caller's subscription, as displayed in the account area.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SubscriptionView {
    /// Plan id.
    pub plan_id: String,
    /// Plan name.
    pub plan_name: String,
    /// Status.
    pub status: String,
    /// Whether the subscription ends at the period end.
    pub cancel_at_period_end: bool,
    /// End of the current period (Unix milliseconds, 0 when not applicable).
    pub current_period_end: i64,
    /// Payment provider that manages the subscription (`none` for free).
    pub provider: String,
}

/// An invoice line.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InvoiceView {
    /// Invoice id.
    pub id: String,
    /// Amount in the smallest currency unit.
    pub amount_cents: i64,
    /// Currency.
    pub currency: String,
    /// Status (`paid`, `open`, `void`, `refunded`).
    pub status: String,
    /// Human readable description.
    pub description: String,
    /// Issue time.
    pub issued_at: i64,
    /// Payment time, when paid.
    pub paid_at: Option<i64>,
}

/// State of the payment integration for this deployment.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BillingStatus {
    /// Payment provider id (`none` when unconfigured).
    pub provider: String,
    /// Whether the provider has usable credentials.
    pub provider_configured: bool,
    /// Whether a checkout can be started right now.
    pub checkout_available: bool,
    /// Operator-facing explanation, shown verbatim in the UI.
    pub note: String,
}

/// Request body for starting a checkout.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CheckoutRequest {
    /// Target plan id.
    pub plan_id: String,
    /// URL the provider should return the user to.
    #[serde(default)]
    pub success_url: String,
    /// URL the provider should return the user to on cancellation.
    #[serde(default)]
    pub cancel_url: String,
}

/// Response to a checkout request.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CheckoutResponse {
    /// Where to send the user. Empty when the provider is unconfigured.
    pub url: String,
    /// Provider session/identifier.
    pub provider_session_id: String,
}
