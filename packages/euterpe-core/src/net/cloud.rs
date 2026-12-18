//! Account, cloud-sync and billing client for the central EUTERPE backend.
//!
//! The backend (`euterpe-server`) is the mandatory, centrally operated service
//! behind every account, cloud-sync and billing feature. Its base URL is fixed
//! at build time from the `EUTERPE_BACKEND_URL` environment variable (see
//! [`CENTRAL_BACKEND_URL`]), so a build without it fails rather than degrading
//! into a local-only mode. There is no self-hosting switch and no
//! user-configurable endpoint.
//!
//! This module is the only place in the core that talks to the backend, and it
//! is never on the local audio control path: local audio (mixer, device
//! management, metering, direct device communication) keeps working while the
//! backend is unreachable. Nothing here fabricates state. Without a session
//! token an authenticated call fails with [`CloudError::NotSignedIn`]; when the
//! backend cannot be reached the call fails with [`CloudError::Transport`];
//! when the deployment has no payment provider the backend's own
//! `not_configured` reply is surfaced verbatim. The client never invents a
//! subscription or an invoice.

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize, Serializer};
use thiserror::Error;

use crate::config::Config;

/// Base URL of the central EUTERPE backend.
///
/// Resolved at build time from the `EUTERPE_BACKEND_URL` environment variable.
/// The backend is a mandatory part of the product architecture, so a build
/// without this variable fails (`env!`) instead of silently running in a
/// local-only mode. Self-hosting is not supported.
pub const CENTRAL_BACKEND_URL: &str = env!("EUTERPE_BACKEND_URL");

/// Result alias for cloud operations.
pub type CloudResult<T> = Result<T, CloudError>;

/// Errors returned by the cloud client.
#[derive(Debug, Error)]
pub enum CloudError {
    /// An authenticated call was made without a session token.
    #[error("not signed in")]
    NotSignedIn,
    /// The backend answered with a structured error body.
    #[error("{message}")]
    Api {
        /// HTTP status code.
        status: u16,
        /// Stable machine code from the backend (`unauthorized`, `not_configured`, ...).
        code: String,
        /// Human readable message.
        message: String,
    },
    /// The request could not be delivered.
    #[error("network error: {0}")]
    Transport(String),
    /// The response could not be decoded.
    #[error("unexpected response: {0}")]
    Decode(String),
    /// A local failure (configuration write, ...) while performing a cloud action.
    #[error("{0}")]
    Internal(String),
}

impl CloudError {
    /// Stable machine code, mirroring the backend's error codes.
    pub fn code(&self) -> &str {
        match self {
            CloudError::NotSignedIn => "not_signed_in",
            CloudError::Api { code, .. } => code,
            CloudError::Transport(_) => "transport_error",
            CloudError::Decode(_) => "decode_error",
            CloudError::Internal(_) => "internal_error",
        }
    }

    /// HTTP status, when the failure came from the backend.
    pub fn status(&self) -> Option<u16> {
        match self {
            CloudError::Api { status, .. } => Some(*status),
            _ => None,
        }
    }

    /// Whether the failure is an authentication problem.
    pub fn is_unauthorized(&self) -> bool {
        matches!(self, CloudError::NotSignedIn) || self.code() == "unauthorized"
    }
}

// Tauri commands hand this type straight to the webview, so it serialises as a
// flat `{ "code", "message" }` object rather than a tagged enum.
impl Serialize for CloudError {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeStruct;
        let mut state = serializer.serialize_struct("CloudError", 2)?;
        state.serialize_field("code", self.code())?;
        state.serialize_field("message", &self.to_string())?;
        state.end()
    }
}

/// Current time in Unix milliseconds.
fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

// ---------------------------------------------------------------------------
// Wire types (mirrors of `euterpe-server::models`)
// ---------------------------------------------------------------------------

/// The authenticated account, without secret material.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CloudUser {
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

/// A one-time e-mail token handed back by the backend.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EmailTicket {
    /// `verify` or `reset`.
    pub kind: String,
    /// The one-time token.
    pub token: String,
    /// Expiry (Unix milliseconds).
    pub expires_at: i64,
    /// Whether the token was also e-mailed.
    pub delivered: bool,
}

/// Response to a successful registration or login.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CloudAuthResponse {
    /// Opaque bearer token.
    pub token: String,
    /// Expiry (Unix milliseconds).
    pub expires_at: i64,
    /// The account.
    pub user: CloudUser,
    /// Present only when the backend could not deliver a verification mail.
    #[serde(default)]
    pub email_ticket: Option<EmailTicket>,
}

/// Response to an e-mail-driven flow (verification/reset request).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ResetRequested {
    /// Always `true`: the response never reveals whether an address exists.
    pub requested: bool,
    /// One-time token, only in development when mail was not delivered.
    #[serde(default)]
    pub ticket: Option<EmailTicket>,
}

/// A signed-in session (device login).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CloudSession {
    /// Session id.
    pub id: String,
    /// Client device id.
    pub device_id: String,
    /// Client device name.
    pub device_name: String,
    /// Client platform.
    pub platform: String,
    /// Creation time.
    pub created_at: i64,
    /// Last use time.
    pub last_seen_at: i64,
    /// Expiry.
    pub expires_at: i64,
    /// Whether this is the session making the request.
    pub current: bool,
}

/// Result of listing sessions.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionList {
    /// Active sessions.
    pub sessions: Vec<CloudSession>,
    /// Id of the session making the request.
    pub current_session_id: String,
}

/// A device registered to the account.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CloudDevice {
    /// Client device id.
    pub device_id: String,
    /// Device name.
    pub name: String,
    /// Platform.
    pub platform: String,
    /// First sign-in time.
    pub created_at: i64,
    /// Last seen time.
    pub last_seen_at: i64,
}

/// One synchronised key/value record as stored server-side.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncRecord {
    /// Settings key.
    pub key: String,
    /// JSON-encoded value.
    pub value: String,
    /// Server-assigned revision.
    pub revision: i64,
    /// Last modification time (Unix milliseconds).
    pub updated_at: i64,
    /// Tombstone flag.
    pub deleted: bool,
}

/// A record uploaded by this client.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncRecordInput {
    /// Settings key.
    pub key: String,
    /// JSON-encoded value.
    pub value: String,
    /// Client-local modification time.
    pub updated_at: i64,
    /// Tombstone flag.
    pub deleted: bool,
    /// Revision this change was based on (0 for a new key).
    pub base_revision: i64,
}

/// A key the server refused because the client's change was stale.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncConflict {
    /// The contested key.
    pub key: String,
    /// The authoritative server record.
    pub server: SyncRecord,
}

/// Result of a push.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncPushResponse {
    /// Keys accepted and stored.
    pub applied: Vec<String>,
    /// Keys rejected because a newer server revision exists.
    pub conflicts: Vec<SyncConflict>,
    /// Store revision after the push.
    pub revision: i64,
    /// Server time.
    pub served_at: i64,
}

/// Result of a pull.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncPullResponse {
    /// Every record changed since the requested revision.
    pub records: Vec<SyncRecord>,
    /// Store revision at this point.
    pub revision: i64,
    /// Server time.
    pub served_at: i64,
}

/// A subscription plan.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CloudPlan {
    /// Plan id.
    pub id: String,
    /// Display name.
    pub name: String,
    /// Price in the smallest currency unit per interval.
    pub price_cents: i64,
    /// ISO-4217 currency code.
    pub currency: String,
    /// Billing interval.
    pub interval: String,
    /// Feature keys granted by the plan.
    pub features: Vec<String>,
}

/// The caller's effective entitlements.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Entitlements {
    /// Plan id the entitlements derive from.
    pub plan_id: String,
    /// Plan display name.
    pub plan_name: String,
    /// Subscription status.
    pub status: String,
    /// Granted feature keys.
    pub features: Vec<String>,
    /// Convenience flag: any paid feature is granted.
    pub premium: bool,
}

/// The caller's subscription.
#[derive(Debug, Clone, Serialize, Deserialize)]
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
    /// End of the current period.
    pub current_period_end: i64,
    /// Payment provider managing the subscription (`none` for free).
    pub provider: String,
}

/// An invoice line.
#[derive(Debug, Clone, Serialize, Deserialize)]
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

/// State of the payment integration for the deployment.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BillingStatus {
    /// Payment provider id (`none` when unconfigured).
    pub provider: String,
    /// Whether the provider has usable credentials.
    pub provider_configured: bool,
    /// Whether a checkout can be started right now.
    pub checkout_available: bool,
    /// Operator-facing explanation.
    pub note: String,
}

/// Response to a checkout request.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CheckoutResponse {
    /// Where to send the user.
    pub url: String,
    /// Provider session/identifier.
    pub provider_session_id: String,
}

/// Device context sent with registration/login.
#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DeviceContext {
    /// Stable client device id.
    pub device_id: String,
    /// Human readable device name.
    pub device_name: String,
    /// Platform string.
    pub platform: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct RegisterBody<'a> {
    email: &'a str,
    password: &'a str,
    display_name: &'a str,
    #[serde(flatten)]
    device: &'a DeviceContext,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct LoginBody<'a> {
    email: &'a str,
    password: &'a str,
    #[serde(flatten)]
    device: &'a DeviceContext,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct EmailBody<'a> {
    email: &'a str,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct VerifyBody<'a> {
    token: &'a str,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct ResetConfirmBody<'a> {
    token: &'a str,
    password: &'a str,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct ProfilePatchBody<'a> {
    #[serde(skip_serializing_if = "Option::is_none")]
    display_name: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    email: Option<&'a str>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct PasswordBody<'a> {
    current_password: &'a str,
    new_password: &'a str,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct CheckoutBody<'a> {
    plan_id: &'a str,
    success_url: &'a str,
    cancel_url: &'a str,
}

#[derive(Debug, Serialize)]
struct PushBody<'a> {
    records: &'a [SyncRecordInput],
}

/// Acknowledgement body returned by several endpoints.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Ack {
    /// Whether the action succeeded.
    pub ok: bool,
}

#[derive(Debug, Deserialize)]
struct ErrorBody {
    code: String,
    message: String,
}

// ---------------------------------------------------------------------------
// HTTP client
// ---------------------------------------------------------------------------

/// An HTTP client for the central EUTERPE backend.
///
/// The client is cheap to clone (the underlying `reqwest::Client` pools
/// connections), so command handlers clone it instead of holding a lock across
/// an `await`.
#[derive(Clone)]
pub struct CloudClient {
    http: reqwest::Client,
    base_url: String,
    token: Option<String>,
}

impl CloudClient {
    /// Build a client for the central backend, optionally carrying a stored token.
    pub fn new(token: Option<String>) -> CloudResult<Self> {
        let http = reqwest::Client::builder()
            .timeout(Duration::from_secs(20))
            .build()
            .map_err(|err| CloudError::Transport(err.to_string()))?;
        Ok(CloudClient {
            http,
            base_url: normalise_base(CENTRAL_BACKEND_URL.to_string()),
            token: token.filter(|value| !value.is_empty()),
        })
    }

    /// The base URL of the central backend.
    pub fn base_url(&self) -> &str {
        &self.base_url
    }

    /// Whether a session token is held.
    pub fn is_signed_in(&self) -> bool {
        self.token.is_some()
    }

    /// Replace the stored session token.
    pub fn set_token(&mut self, token: Option<String>) {
        self.token = token.filter(|value| !value.is_empty());
    }

    fn builder(
        &self,
        method: reqwest::Method,
        path: &str,
        auth: bool,
    ) -> CloudResult<reqwest::RequestBuilder> {
        let mut request = self.http.request(method, format!("{}{path}", self.base_url));
        if auth {
            let token = self.token.as_deref().ok_or(CloudError::NotSignedIn)?;
            request = request.bearer_auth(token);
        }
        Ok(request)
    }

    async fn execute<T: DeserializeOwned>(
        &self,
        request: reqwest::RequestBuilder,
    ) -> CloudResult<T> {
        let response = request
            .send()
            .await
            .map_err(|err| CloudError::Transport(err.to_string()))?;
        let status = response.status();
        let bytes = response
            .bytes()
            .await
            .map_err(|err| CloudError::Transport(err.to_string()))?;
        if !status.is_success() {
            return Err(parse_error(status.as_u16(), &bytes));
        }
        serde_json::from_slice::<T>(&bytes).map_err(|err| CloudError::Decode(err.to_string()))
    }

    async fn get<T: DeserializeOwned>(&self, path: &str, auth: bool) -> CloudResult<T> {
        let request = self.builder(reqwest::Method::GET, path, auth)?;
        self.execute(request).await
    }

    async fn post<B: Serialize, T: DeserializeOwned>(
        &self,
        path: &str,
        body: &B,
        auth: bool,
    ) -> CloudResult<T> {
        let request = self.builder(reqwest::Method::POST, path, auth)?.json(body);
        self.execute(request).await
    }

    async fn patch<B: Serialize, T: DeserializeOwned>(
        &self,
        path: &str,
        body: &B,
        auth: bool,
    ) -> CloudResult<T> {
        let request = self.builder(reqwest::Method::PATCH, path, auth)?.json(body);
        self.execute(request).await
    }

    async fn delete<T: DeserializeOwned>(&self, path: &str, auth: bool) -> CloudResult<T> {
        let request = self.builder(reqwest::Method::DELETE, path, auth)?;
        self.execute(request).await
    }

    // -- Auth ---------------------------------------------------------------

    /// Create an account and open a session.
    pub async fn register(
        &self,
        email: &str,
        password: &str,
        display_name: &str,
        device: &DeviceContext,
    ) -> CloudResult<CloudAuthResponse> {
        let body = RegisterBody {
            email,
            password,
            display_name,
            device,
        };
        self.post("/auth/register", &body, false).await
    }

    /// Sign in with e-mail and password.
    pub async fn login(
        &self,
        email: &str,
        password: &str,
        device: &DeviceContext,
    ) -> CloudResult<CloudAuthResponse> {
        let body = LoginBody {
            email,
            password,
            device,
        };
        self.post("/auth/login", &body, false).await
    }

    /// Revoke the current session.
    pub async fn logout(&self) -> CloudResult<()> {
        let _: Ack = self.post("/auth/logout", &serde_json::json!({}), true).await?;
        Ok(())
    }

    /// The account behind the current token.
    pub async fn me(&self) -> CloudResult<CloudUser> {
        self.get("/auth/me", true).await
    }

    /// Confirm an address with a one-time token.
    pub async fn verify_email(&self, token: &str) -> CloudResult<CloudUser> {
        self.post("/auth/verify-email", &VerifyBody { token }, false)
            .await
    }

    /// Ask the backend to resend the verification message.
    pub async fn request_verification(&self) -> CloudResult<ResetRequested> {
        self.post("/auth/verify-email/request", &serde_json::json!({}), true)
            .await
    }

    /// Request a password-reset token.
    pub async fn request_reset(&self, email: &str) -> CloudResult<ResetRequested> {
        self.post("/auth/password-reset/request", &EmailBody { email }, false)
            .await
    }

    /// Complete a password reset.
    pub async fn confirm_reset(&self, token: &str, password: &str) -> CloudResult<()> {
        let _: Ack = self
            .post(
                "/auth/password-reset/confirm",
                &ResetConfirmBody { token, password },
                false,
            )
            .await?;
        Ok(())
    }

    // -- Account ------------------------------------------------------------

    /// Update the display name and/or e-mail address.
    pub async fn update_profile(
        &self,
        display_name: Option<&str>,
        email: Option<&str>,
    ) -> CloudResult<CloudUser> {
        let body = ProfilePatchBody {
            display_name,
            email,
        };
        self.patch("/account/profile", &body, true).await
    }

    /// Change the password (requires the current one).
    pub async fn change_password(
        &self,
        current_password: &str,
        new_password: &str,
    ) -> CloudResult<()> {
        let _: Ack = self
            .post(
                "/account/password",
                &PasswordBody {
                    current_password,
                    new_password,
                },
                true,
            )
            .await?;
        Ok(())
    }

    /// List active sessions.
    pub async fn sessions(&self) -> CloudResult<SessionList> {
        self.get("/account/sessions", true).await
    }

    /// Revoke one session by id.
    pub async fn revoke_session(&self, id: &str) -> CloudResult<()> {
        let path = format!("/account/sessions/{}", encode_segment(id));
        let _: Ack = self.delete(&path, true).await?;
        Ok(())
    }

    /// Revoke every session except the current one.
    pub async fn revoke_other_sessions(&self) -> CloudResult<()> {
        let _: Ack = self
            .post("/account/sessions/revoke-others", &serde_json::json!({}), true)
            .await?;
        Ok(())
    }

    /// List devices registered to the account.
    pub async fn devices(&self) -> CloudResult<Vec<CloudDevice>> {
        self.get("/account/devices", true).await
    }

    /// Revoke a device by id.
    pub async fn revoke_device(&self, id: &str) -> CloudResult<()> {
        let path = format!("/account/devices/{}", encode_segment(id));
        let _: Ack = self.delete(&path, true).await?;
        Ok(())
    }

    // -- Sync ---------------------------------------------------------------

    /// Fetch every record changed after `since`.
    pub async fn sync_pull(&self, since: i64) -> CloudResult<SyncPullResponse> {
        let path = format!("/sync/pull?since={}", since.max(0));
        self.get(&path, true).await
    }

    /// Upload local changes.
    pub async fn sync_push(&self, records: &[SyncRecordInput]) -> CloudResult<SyncPushResponse> {
        self.post("/sync/push", &PushBody { records }, true).await
    }

    // -- Billing ------------------------------------------------------------

    /// Every plan on offer (no authentication required).
    pub async fn plans(&self) -> CloudResult<Vec<CloudPlan>> {
        self.get("/billing/plans", false).await
    }

    /// The deployment's billing status (no authentication required).
    pub async fn billing_status(&self) -> CloudResult<BillingStatus> {
        self.get("/billing/status", false).await
    }

    /// This account's entitlements.
    pub async fn entitlements(&self) -> CloudResult<Entitlements> {
        self.get("/billing/entitlements", true).await
    }

    /// This account's subscription, or `None` when it has none.
    pub async fn subscription(&self) -> CloudResult<Option<SubscriptionView>> {
        self.get("/billing/subscription", true).await
    }

    /// This account's invoices, newest first.
    pub async fn invoices(&self) -> CloudResult<Vec<InvoiceView>> {
        self.get("/billing/invoices", true).await
    }

    /// Start a checkout for a plan.
    pub async fn checkout(
        &self,
        plan_id: &str,
        success_url: &str,
        cancel_url: &str,
    ) -> CloudResult<CheckoutResponse> {
        let body = CheckoutBody {
            plan_id,
            success_url,
            cancel_url,
        };
        self.post("/billing/checkout", &body, true).await
    }

    /// Cancel the account's subscription at the provider.
    pub async fn cancel_subscription(&self) -> CloudResult<()> {
        let _: Ack = self
            .post("/billing/cancel", &serde_json::json!({}), true)
            .await?;
        Ok(())
    }
}

/// Parse a non-success response body into a [`CloudError`].
///
/// Shared with the analytics client, which talks to the same backend and uses
/// the same `{code, message}` error shape.
pub(crate) fn parse_error(status: u16, bytes: &[u8]) -> CloudError {
    match serde_json::from_slice::<ErrorBody>(bytes) {
        Ok(body) => CloudError::Api {
            status,
            code: body.code,
            message: body.message,
        },
        Err(_) => CloudError::Api {
            status,
            code: "http_error".to_string(),
            message: format!("the backend answered with HTTP {status}"),
        },
    }
}

/// Trim trailing slashes from a base URL.
///
/// Shared with the analytics client so both resolve the same backend base URL.
pub(crate) fn normalise_base(base: String) -> String {
    base.trim().trim_end_matches('/').to_string()
}

/// Percent-encode a single URL path segment.
fn encode_segment(segment: &str) -> String {
    let mut out = String::with_capacity(segment.len());
    for byte in segment.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(byte as char)
            }
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}

// ---------------------------------------------------------------------------
// Synchronised configuration
// ---------------------------------------------------------------------------

/// Key under which saved mixer profiles (faders, mute, solo, routing) sync.
pub const KEY_PROFILES: &str = "mixer.profiles";
/// Key under which UI preferences sync.
pub const KEY_UI: &str = "ui.preferences";
/// Key under which device-level preferences sync.
pub const KEY_DEVICE: &str = "device.preferences";

/// A local change awaiting upload.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PendingChange {
    /// Settings key.
    pub key: String,
    /// JSON-encoded value.
    pub value: String,
    /// Local modification time.
    pub updated_at: i64,
    /// Tombstone flag.
    pub deleted: bool,
    /// Revision the change was based on.
    pub base_revision: i64,
}

impl PendingChange {
    /// The wire form of this change.
    pub fn to_input(&self) -> SyncRecordInput {
        SyncRecordInput {
            key: self.key.clone(),
            value: self.value.clone(),
            updated_at: self.updated_at,
            deleted: self.deleted,
            base_revision: self.base_revision,
        }
    }
}

/// A key whose local change clashed with a newer server revision.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CloudConflict {
    /// The contested key.
    pub key: String,
    /// The local change that could not be applied.
    pub local: PendingChange,
    /// The authoritative server record.
    pub server: SyncRecord,
}

/// Account summary cached for display while offline.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CloudAccount {
    /// Account id.
    pub id: String,
    /// E-mail address.
    pub email: String,
    /// Display name.
    pub display_name: String,
    /// Whether the address has been confirmed.
    pub email_verified: bool,
    /// Creation time.
    pub created_at: i64,
}

impl From<&CloudUser> for CloudAccount {
    fn from(user: &CloudUser) -> Self {
        CloudAccount {
            id: user.id.clone(),
            email: user.email.clone(),
            display_name: user.display_name.clone(),
            email_verified: user.email_verified,
            created_at: user.created_at,
        }
    }
}

/// The account/cloud half of the application configuration.
///
/// The backend endpoint itself is not stored here: it is the compile-time
/// constant [`CENTRAL_BACKEND_URL`]. Only the session and the synchronisation
/// state live in the configuration. It is kept strictly separate from the local
/// audio configuration so signing out has no effect on local behaviour, and so
/// a half-finished sync can never corrupt local mixer or device settings.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CloudConfig {
    /// Session bearer token, when signed in.
    #[serde(default)]
    pub token: Option<String>,
    /// Token expiry (Unix milliseconds).
    pub token_expires_at: i64,
    /// Whether this device takes part in cloud sync.
    pub sync_enabled: bool,
    /// Last server revision successfully reconciled.
    pub revision: i64,
    /// Last known server records for the synchronised keys.
    #[serde(default)]
    pub synced: Vec<SyncRecord>,
    /// Local changes awaiting upload, including the offline queue.
    #[serde(default)]
    pub pending: Vec<PendingChange>,
    /// Clashes awaiting an explicit user decision.
    #[serde(default)]
    pub conflicts: Vec<CloudConflict>,
    /// Cached account summary for offline display.
    #[serde(default)]
    pub account: Option<CloudAccount>,
}

/// Build every syncable key/value pair for a configuration.
pub fn export_records(config: &Config) -> Vec<(String, String)> {
    let profiles = serde_json::to_string(&config.profiles).unwrap_or_else(|_| "[]".to_string());
    let ui = serde_json::json!({
        "darkTheme": config.dark_theme,
        "language": config.language,
    });
    let device = serde_json::json!({
        "deviceName": config.device_name,
        "launchAtStartup": config.launch_at_startup,
        "startMinimized": config.start_minimized,
        "minimizeToTray": config.minimize_to_tray,
        "showHelpers": config.show_helpers,
    });
    vec![
        (KEY_PROFILES.to_string(), profiles),
        (KEY_UI.to_string(), ui.to_string()),
        (KEY_DEVICE.to_string(), device.to_string()),
    ]
}

/// Apply a single pulled record's value to the configuration.
pub fn import_record(config: &mut Config, key: &str, value: &str) {
    match key {
        KEY_PROFILES => {
            if let Ok(profiles) = serde_json::from_str::<Vec<crate::config::Profile>>(value) {
                config.profiles = profiles;
            }
        }
        KEY_UI => {
            if let Ok(json) = serde_json::from_str::<serde_json::Value>(value) {
                if let Some(dark) = json.get("darkTheme").and_then(|v| v.as_bool()) {
                    config.dark_theme = dark;
                }
                if let Some(language) = json.get("language").and_then(|v| v.as_str()) {
                    config.language = language.to_string();
                }
            }
        }
        KEY_DEVICE => {
            if let Ok(json) = serde_json::from_str::<serde_json::Value>(value) {
                if let Some(name) = json.get("deviceName").and_then(|v| v.as_str()) {
                    config.device_name = name.to_string();
                }
                for (field, target) in [
                    ("launchAtStartup", &mut config.launch_at_startup),
                    ("startMinimized", &mut config.start_minimized),
                    ("minimizeToTray", &mut config.minimize_to_tray),
                    ("showHelpers", &mut config.show_helpers),
                ] {
                    if let Some(value) = json.get(field).and_then(|v| v.as_bool()) {
                        *target = value;
                    }
                }
            }
        }
        _ => {}
    }
}

/// Local records that differ from the last synchronised snapshot.
///
/// Keys with an unresolved conflict are excluded: pushing them again would only
/// clash once more, so the user must decide first.
pub fn local_changes(config: &Config) -> Vec<PendingChange> {
    let now = now_ms();
    export_records(config)
        .into_iter()
        .filter(|(key, _)| {
            !config
                .cloud
                .conflicts
                .iter()
                .any(|conflict| &conflict.key == key)
        })
        .filter_map(|(key, value)| {
            let synced = config.cloud.synced.iter().find(|record| record.key == key);
            match synced {
                // Unchanged since the last reconciliation.
                Some(record) if record.value == value && !record.deleted => None,
                Some(record) => Some(PendingChange {
                    key,
                    value,
                    updated_at: now,
                    deleted: false,
                    base_revision: record.revision,
                }),
                None => Some(PendingChange {
                    key,
                    value,
                    updated_at: now,
                    deleted: false,
                    base_revision: 0,
                }),
            }
        })
        .collect()
}

/// Insert local changes into the queue, replacing earlier edits of the same key.
pub fn enqueue(pending: &mut Vec<PendingChange>, changes: Vec<PendingChange>) {
    for change in changes {
        match pending.iter_mut().find(|entry| entry.key == change.key) {
            Some(existing) => *existing = change,
            None => pending.push(change),
        }
    }
}

/// Fold a pull response into the configuration.
pub fn apply_pull(config: &mut Config, response: &SyncPullResponse) {
    for record in &response.records {
        if !record.deleted {
            import_record(config, &record.key, &record.value);
        }
    }
    for record in &response.records {
        match config
            .cloud
            .synced
            .iter_mut()
            .find(|entry| entry.key == record.key)
        {
            Some(existing) => *existing = record.clone(),
            None => config.cloud.synced.push(record.clone()),
        }
    }
    config.cloud.revision = response.revision;
}

/// Fold a push response into the configuration.
///
/// Accepted keys leave the queue and refresh the snapshot; rejected keys become
/// explicit [`CloudConflict`]s so neither side is silently overwritten.
pub fn apply_push(config: &mut Config, sent: &[PendingChange], response: &SyncPushResponse) {
    for change in sent {
        if !response.applied.contains(&change.key) {
            continue;
        }
        config.cloud.pending.retain(|entry| entry.key != change.key);
        let record = SyncRecord {
            key: change.key.clone(),
            value: change.value.clone(),
            revision: response.revision,
            updated_at: change.updated_at,
            deleted: change.deleted,
        };
        match config
            .cloud
            .synced
            .iter_mut()
            .find(|entry| entry.key == change.key)
        {
            Some(existing) => *existing = record,
            None => config.cloud.synced.push(record),
        }
    }

    for conflict in &response.conflicts {
        let Some(local) = config
            .cloud
            .pending
            .iter()
            .find(|entry| entry.key == conflict.key)
            .cloned()
        else {
            continue;
        };
        config.cloud.pending.retain(|entry| entry.key != conflict.key);
        config.cloud.conflicts.retain(|entry| entry.key != conflict.key);
        config.cloud.conflicts.push(CloudConflict {
            key: conflict.key.clone(),
            local,
            server: conflict.server.clone(),
        });
    }
    config.cloud.revision = response.revision;
}

/// Adopt the server copy of a conflicted key, discarding the local change.
pub fn resolve_conflict_use_server(config: &mut Config, key: &str) -> bool {
    let Some(position) = config.cloud.conflicts.iter().position(|c| c.key == key) else {
        return false;
    };
    let conflict = config.cloud.conflicts.remove(position);
    if !conflict.server.deleted {
        import_record(config, &conflict.server.key, &conflict.server.value);
    }
    match config
        .cloud
        .synced
        .iter_mut()
        .find(|entry| entry.key == conflict.server.key)
    {
        Some(existing) => *existing = conflict.server,
        None => config.cloud.synced.push(conflict.server),
    }
    true
}

/// Keep the local change and overwrite the server copy on the next push.
pub fn resolve_conflict_keep_local(config: &mut Config, key: &str) -> bool {
    let Some(position) = config.cloud.conflicts.iter().position(|c| c.key == key) else {
        return false;
    };
    let conflict = config.cloud.conflicts.remove(position);
    let mut local = conflict.local;
    local.base_revision = conflict.server.revision;
    enqueue(&mut config.cloud.pending, vec![local]);
    true
}

/// Cache the account summary after signing in or refreshing.
pub fn store_account(config: &mut Config, user: &CloudUser) {
    config.cloud.account = Some(CloudAccount::from(user));
}
