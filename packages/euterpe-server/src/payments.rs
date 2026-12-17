//! Payment-provider abstraction.
//!
//! Billing logic in the routes talks only to [`PaymentProvider`]. A deployment
//! that has not configured a provider gets [`UnconfiguredProvider`], which
//! answers every commercial action with a clear `not_configured` error instead
//! of inventing a successful payment. The bundled [`StripeProvider`] implements
//! the same trait for operators who export real credentials.

use std::collections::BTreeMap;

use hmac::{Hmac, Mac};
use sha2::Sha256;

use crate::error::{ApiError, ApiResult};
use crate::models::{CheckoutResponse, Plan};

type HmacSha256 = Hmac<Sha256>;

/// Reported state of a payment integration.
#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderStatus {
    /// Provider id.
    pub id: String,
    /// Whether usable credentials are present.
    pub configured: bool,
    /// Operator-facing explanation.
    pub note: String,
}

/// Everything needed to start a checkout.
#[derive(Debug, Clone)]
pub struct CheckoutContext {
    /// Account id the subscription belongs to.
    pub user_id: String,
    /// Account e-mail.
    pub email: String,
    /// Plan being purchased.
    pub plan: Plan,
    /// Return URL on success.
    pub success_url: String,
    /// Return URL on cancellation.
    pub cancel_url: String,
}

/// Normalised billing event produced from a provider webhook.
#[derive(Debug, Clone)]
pub struct PaymentEvent {
    /// What happened.
    pub kind: PaymentEventKind,
    /// Provider event id, used for idempotency.
    pub event_id: String,
    /// Account id, taken from checkout metadata.
    pub user_id: Option<String>,
    /// Plan id, taken from checkout metadata.
    pub plan_id: Option<String>,
    /// Provider subscription id.
    pub provider_subscription_id: Option<String>,
    /// Subscription status the provider reports.
    pub status: Option<String>,
    /// End of the current period (Unix milliseconds).
    pub current_period_end: Option<i64>,
    /// Amount for invoice events (smallest currency unit).
    pub amount_cents: Option<i64>,
    /// Currency for invoice events.
    pub currency: Option<String>,
    /// Provider invoice id.
    pub invoice_id: Option<String>,
}

/// Normalised event kinds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PaymentEventKind {
    /// A subscription became active (checkout completed, or a trial started).
    SubscriptionActivated,
    /// A subscription's status or period changed.
    SubscriptionUpdated,
    /// A subscription was cancelled at the provider.
    SubscriptionCanceled,
    /// An invoice was paid.
    InvoicePaid,
    /// An invoice payment failed.
    InvoicePaymentFailed,
    /// An event this backend does not act on.
    Ignored,
}

/// A payment integration.
pub trait PaymentProvider: Send + Sync {
    /// Provider id.
    fn id(&self) -> String;
    /// Whether the provider can be used.
    fn status(&self) -> ProviderStatus;
    /// Start a checkout and return where to send the user.
    fn create_checkout(&self, context: &CheckoutContext) -> ApiResult<CheckoutResponse>;
    /// Cancel a subscription at the provider.
    fn cancel_subscription(&self, provider_subscription_id: &str) -> ApiResult<()>;
    /// Validate a webhook and normalise it. Must reject an invalid signature.
    fn parse_webhook(&self, signature: Option<&str>, body: &[u8]) -> ApiResult<PaymentEvent>;
}

/// The provider used when no credentials are configured.
pub struct UnconfiguredProvider;

impl PaymentProvider for UnconfiguredProvider {
    fn id(&self) -> String {
        "none".into()
    }

    fn status(&self) -> ProviderStatus {
        ProviderStatus {
            id: "none".into(),
            configured: false,
            note: "No payment provider is configured. Set EUTERPE_STRIPE_SECRET_KEY and \
                   EUTERPE_STRIPE_WEBHOOK_SECRET to enable checkout, and set \
                   EUTERPE_STRIPE_PRICE_<PLAN> to map a plan to a Stripe price. Until then no \
                   subscription or payment can be created."
                .into(),
        }
    }

    fn create_checkout(&self, _context: &CheckoutContext) -> ApiResult<CheckoutResponse> {
        Err(ApiError::NotConfigured(self.status().note))
    }

    fn cancel_subscription(&self, _provider_subscription_id: &str) -> ApiResult<()> {
        Err(ApiError::NotConfigured(self.status().note))
    }

    fn parse_webhook(&self, _signature: Option<&str>, _body: &[u8]) -> ApiResult<PaymentEvent> {
        Err(ApiError::NotConfigured(self.status().note))
    }
}

/// Stripe adapter.
///
/// Enabled by exporting `EUTERPE_STRIPE_SECRET_KEY`; webhooks additionally
/// require `EUTERPE_STRIPE_WEBHOOK_SECRET`. Plan-to-price mapping is read from
/// `EUTERPE_STRIPE_PRICE_<PLAN_ID_UPPERCASE>` (for example
/// `EUTERPE_STRIPE_PRICE_PREMIUM`).
pub struct StripeProvider {
    secret_key: Option<String>,
    webhook_secret: Option<String>,
    prices: BTreeMap<String, String>,
}

impl StripeProvider {
    /// Build from the process environment.
    pub fn from_env() -> Self {
        let mut prices = BTreeMap::new();
        for (key, value) in std::env::vars() {
            if let Some(plan) = key.strip_prefix("EUTERPE_STRIPE_PRICE_") {
                prices.insert(plan.to_ascii_lowercase(), value);
            }
        }
        StripeProvider {
            secret_key: non_empty(std::env::var("EUTERPE_STRIPE_SECRET_KEY").ok()),
            webhook_secret: non_empty(std::env::var("EUTERPE_STRIPE_WEBHOOK_SECRET").ok()),
            prices,
        }
    }

    fn price_for(&self, plan_id: &str) -> Option<&str> {
        self.prices.get(plan_id).map(String::as_str)
    }
}

fn non_empty(value: Option<String>) -> Option<String> {
    value.filter(|v| !v.trim().is_empty())
}

impl PaymentProvider for StripeProvider {
    fn id(&self) -> String {
        "stripe".into()
    }

    fn status(&self) -> ProviderStatus {
        let configured = self.secret_key.is_some();
        let note = if configured {
            "Stripe is configured. Checkout is created against the mapped Stripe prices.".into()
        } else {
            "Stripe is selected but EUTERPE_STRIPE_SECRET_KEY is not set, so checkout is disabled."
                .into()
        };
        ProviderStatus {
            id: "stripe".into(),
            configured,
            note,
        }
    }

    fn create_checkout(&self, context: &CheckoutContext) -> ApiResult<CheckoutResponse> {
        let secret = self
            .secret_key
            .as_deref()
            .ok_or_else(|| ApiError::NotConfigured(self.status().note))?;
        let price = self.price_for(&context.plan.id).ok_or_else(|| {
            ApiError::NotConfigured(format!(
                "no Stripe price is mapped for plan '{}' (set EUTERPE_STRIPE_PRICE_{})",
                context.plan.id,
                context.plan.id.to_ascii_uppercase()
            ))
        })?;

        let form = [
            ("mode", "subscription".to_string()),
            ("line_items[0][price]", price.to_string()),
            ("line_items[0][quantity]", "1".to_string()),
            ("success_url", fallback(&context.success_url)),
            ("cancel_url", fallback(&context.cancel_url)),
            ("client_reference_id", context.user_id.clone()),
            ("metadata[user_id]", context.user_id.clone()),
            ("metadata[plan_id]", context.plan.id.clone()),
            ("customer_email", context.email.clone()),
        ];

        let client = reqwest::blocking::Client::new();
        let response = client
            .post("https://api.stripe.com/v1/checkout/sessions")
            .bearer_auth(secret)
            .form(&form)
            .send()
            .map_err(|err| ApiError::Upstream(format!("stripe checkout: {err}")))?;

        let status = response.status();
        let body: serde_json::Value = response
            .json()
            .map_err(|err| ApiError::Upstream(format!("stripe response: {err}")))?;
        if !status.is_success() {
            let message = body
                .get("error")
                .and_then(|error| error.get("message"))
                .and_then(|value| value.as_str())
                .unwrap_or("stripe rejected the checkout request");
            return Err(ApiError::Upstream(message.to_string()));
        }

        Ok(CheckoutResponse {
            url: body
                .get("url")
                .and_then(|value| value.as_str())
                .unwrap_or_default()
                .to_string(),
            provider_session_id: body
                .get("id")
                .and_then(|value| value.as_str())
                .unwrap_or_default()
                .to_string(),
        })
    }

    fn cancel_subscription(&self, provider_subscription_id: &str) -> ApiResult<()> {
        let secret = self
            .secret_key
            .as_deref()
            .ok_or_else(|| ApiError::NotConfigured(self.status().note))?;
        let url = format!("https://api.stripe.com/v1/subscriptions/{provider_subscription_id}");
        let client = reqwest::blocking::Client::new();
        let response = client
            .delete(url)
            .bearer_auth(secret)
            .send()
            .map_err(|err| ApiError::Upstream(format!("stripe cancel: {err}")))?;
        if !response.status().is_success() {
            return Err(ApiError::Upstream(
                "stripe rejected the cancellation".to_string(),
            ));
        }
        Ok(())
    }

    fn parse_webhook(&self, signature: Option<&str>, body: &[u8]) -> ApiResult<PaymentEvent> {
        let secret = self
            .webhook_secret
            .as_deref()
            .ok_or_else(|| ApiError::NotConfigured(self.status().note))?;
        let signature = signature.ok_or_else(|| {
            ApiError::BadRequest("missing Stripe-Signature header".to_string())
        })?;
        verify_stripe_signature(secret, signature, body)?;

        let payload: serde_json::Value = serde_json::from_slice(body)?;
        Ok(normalise_stripe_event(&payload))
    }
}

/// Verify a Stripe webhook signature (`t=<ts>,v1=<sig>`).
fn verify_stripe_signature(secret: &str, header: &str, body: &[u8]) -> ApiResult<()> {
    let mut timestamp = None;
    let mut signatures: Vec<String> = Vec::new();
    for part in header.split(',') {
        let mut pair = part.splitn(2, '=');
        match (pair.next(), pair.next()) {
            (Some("t"), Some(value)) => timestamp = Some(value.to_string()),
            (Some("v1"), Some(value)) => signatures.push(value.to_string()),
            _ => {}
        }
    }
    let timestamp =
        timestamp.ok_or_else(|| ApiError::BadRequest("signature has no timestamp".into()))?;
    if signatures.is_empty() {
        return Err(ApiError::BadRequest("signature has no v1 component".into()));
    }

    let mut mac = HmacSha256::new_from_slice(secret.as_bytes())
        .map_err(|err| ApiError::Internal(format!("hmac key: {err}")))?;
    mac.update(timestamp.as_bytes());
    mac.update(b".");
    mac.update(body);
    let expected = mac.finalize().into_bytes();
    let expected_hex = hex_encode(&expected);

    // Constant-time comparison against each provided signature.
    let valid = signatures
        .iter()
        .any(|candidate| constant_time_eq(candidate.as_bytes(), expected_hex.as_bytes()));
    if valid {
        Ok(())
    } else {
        Err(ApiError::Unauthorized)
    }
}

fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (x, y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

fn hex_encode(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        out.push(HEX[(byte >> 4) as usize] as char);
        out.push(HEX[(byte & 0x0f) as usize] as char);
    }
    out
}

fn normalise_stripe_event(payload: &serde_json::Value) -> PaymentEvent {
    let event_id = payload
        .get("id")
        .and_then(|value| value.as_str())
        .unwrap_or_default()
        .to_string();
    let event_type = payload
        .get("type")
        .and_then(|value| value.as_str())
        .unwrap_or_default();
    let object = payload
        .get("data")
        .and_then(|data| data.get("object"))
        .cloned()
        .unwrap_or(serde_json::Value::Null);

    let metadata = object.get("metadata");
    let meta = |key: &str| {
        metadata
            .and_then(|value| value.get(key))
            .and_then(|value| value.as_str())
            .map(|value| value.to_string())
    };

    let period_end = object
        .get("current_period_end")
        .and_then(|value| value.as_i64())
        .map(|seconds| seconds * 1000);

    let mut event = PaymentEvent {
        kind: PaymentEventKind::Ignored,
        event_id,
        user_id: meta("user_id"),
        plan_id: meta("plan_id"),
        provider_subscription_id: object
            .get("subscription")
            .or_else(|| object.get("id"))
            .and_then(|value| value.as_str())
            .map(|value| value.to_string()),
        status: object
            .get("status")
            .and_then(|value| value.as_str())
            .map(|value| value.to_string()),
        current_period_end: period_end,
        amount_cents: object
            .get("amount_paid")
            .or_else(|| object.get("amount_due"))
            .and_then(|value| value.as_i64()),
        currency: object
            .get("currency")
            .and_then(|value| value.as_str())
            .map(|value| value.to_string()),
        invoice_id: object
            .get("id")
            .and_then(|value| value.as_str())
            .map(|value| value.to_string()),
    };

    event.kind = match event_type {
        "checkout.session.completed" => {
            event.user_id = event.user_id.or_else(|| {
                object
                    .get("client_reference_id")
                    .and_then(|value| value.as_str())
                    .map(|value| value.to_string())
            });
            event.provider_subscription_id = object
                .get("subscription")
                .and_then(|value| value.as_str())
                .map(|value| value.to_string());
            PaymentEventKind::SubscriptionActivated
        }
        "customer.subscription.created" | "customer.subscription.updated" => {
            event.invoice_id = None;
            PaymentEventKind::SubscriptionUpdated
        }
        "customer.subscription.deleted" => {
            event.invoice_id = None;
            PaymentEventKind::SubscriptionCanceled
        }
        "invoice.paid" => PaymentEventKind::InvoicePaid,
        "invoice.payment_failed" => PaymentEventKind::InvoicePaymentFailed,
        _ => PaymentEventKind::Ignored,
    };

    event
}

fn fallback(url: &str) -> String {
    if url.trim().is_empty() {
        "https://euterpe.local/billing/complete".to_string()
    } else {
        url.to_string()
    }
}
