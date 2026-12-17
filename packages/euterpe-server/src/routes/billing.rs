//! Subscription, entitlement and billing routes.
//!
//! The server is the only source of truth for what an account is entitled to.
//! Nothing here invents a payment: when no provider is configured, checkout and
//! cancellation fail with a clear `not_configured` error and the endpoint that
//! reports the deployment's billing status explains exactly what is missing.

use axum::body::Bytes;
use axum::extract::State;
use axum::http::HeaderMap;
use axum::routing::{get, post};
use axum::{Json, Router};

use crate::config::now_ms;
use crate::error::{ApiError, ApiResult};
use crate::models::{
    BillingStatus, CheckoutRequest, CheckoutResponse, Entitlements, InvoiceView, Plan,
    SubscriptionView,
};
use crate::payments::{CheckoutContext, PaymentEvent, PaymentEventKind};
use crate::routes::auth::Ack;
use crate::routes::Auth;
use crate::state::SharedState;
use crate::{plans, store};

/// GET /billing/plans — every plan on offer.
async fn list_plans(State(state): State<SharedState>) -> ApiResult<Json<Vec<Plan>>> {
    let plans = state.db.with(plans::list_plans)?;
    Ok(Json(plans))
}

/// GET /billing/entitlements — what this account may actually use.
async fn entitlements(
    State(state): State<SharedState>,
    auth: Auth,
) -> ApiResult<Json<Entitlements>> {
    let entitlements = state
        .db
        .with(|conn| resolve_entitlements(conn, &auth.ctx.user.id))?;
    Ok(Json(entitlements))
}

/// GET /billing/subscription — the account's subscription, or `null`.
async fn subscription(
    State(state): State<SharedState>,
    auth: Auth,
) -> ApiResult<Json<Option<SubscriptionView>>> {
    let subscription = state
        .db
        .with(|conn| store::subscription(conn, &auth.ctx.user.id))?;
    Ok(Json(subscription))
}

/// GET /billing/invoices — the account's invoices, newest first.
async fn invoices(
    State(state): State<SharedState>,
    auth: Auth,
) -> ApiResult<Json<Vec<InvoiceView>>> {
    let invoices = state
        .db
        .with(|conn| store::list_invoices(conn, &auth.ctx.user.id))?;
    Ok(Json(invoices))
}

/// GET /billing/status — whether this deployment can take payments at all.
async fn status(State(state): State<SharedState>) -> Json<BillingStatus> {
    let provider = state.payments.status();
    Json(BillingStatus {
        provider: provider.id,
        provider_configured: provider.configured,
        checkout_available: provider.configured,
        note: provider.note,
    })
}

/// POST /billing/checkout — start a paid subscription.
async fn checkout(
    State(state): State<SharedState>,
    auth: Auth,
    Json(body): Json<CheckoutRequest>,
) -> ApiResult<Json<CheckoutResponse>> {
    let plan = state
        .db
        .with(|conn| plans::plan_by_id(conn, &body.plan_id))?
        .ok_or_else(|| ApiError::NotFound(format!("plan '{}'", body.plan_id)))?;
    if plan.price_cents <= 0 {
        return Err(ApiError::BadRequest(
            "the free plan does not require checkout".into(),
        ));
    }

    let context = CheckoutContext {
        user_id: auth.ctx.user.id.clone(),
        email: auth.ctx.user.email.clone(),
        plan,
        success_url: body.success_url,
        cancel_url: body.cancel_url,
    };

    // The Stripe adapter uses a blocking HTTP client, so it runs off the async
    // worker threads rather than stalling the runtime.
    let payments = state.payments.clone();
    let response = tokio::task::spawn_blocking(move || payments.create_checkout(&context))
        .await
        .map_err(|err| ApiError::Internal(format!("checkout task: {err}")))??;
    Ok(Json(response))
}

/// POST /billing/cancel — cancel the account's subscription at the provider.
async fn cancel(State(state): State<SharedState>, auth: Auth) -> ApiResult<Json<Ack>> {
    let user_id = auth.ctx.user.id.clone();
    let subscription = state
        .db
        .with(|conn| store::subscription(conn, &user_id))?
        .ok_or_else(|| ApiError::NotFound("subscription".into()))?;
    if subscription.provider == "none" {
        return Err(ApiError::NotConfigured(
            "this subscription is not managed by a payment provider".into(),
        ));
    }
    let provider_subscription_id = state
        .db
        .with(|conn| store::provider_subscription_id(conn, &user_id))?
        .ok_or_else(|| {
            ApiError::NotConfigured("the provider subscription id is missing".into())
        })?;

    let payments = state.payments.clone();
    let to_cancel = provider_subscription_id.clone();
    tokio::task::spawn_blocking(move || payments.cancel_subscription(&to_cancel))
        .await
        .map_err(|err| ApiError::Internal(format!("cancel task: {err}")))??;

    // The provider cancelled immediately; the account's effective status is
    // updated here so the UI is correct even before the webhook arrives.
    state.db.with(|conn| {
        store::upsert_subscription(
            conn,
            &user_id,
            &subscription.plan_id,
            "canceled",
            &subscription.provider,
            &provider_subscription_id,
            subscription.current_period_end,
            false,
        )
    })?;
    Ok(Json(Ack { ok: true }))
}

/// POST /billing/webhook — provider callbacks (signature-verified).
async fn webhook(
    State(state): State<SharedState>,
    headers: HeaderMap,
    body: Bytes,
) -> ApiResult<Json<Ack>> {
    let signature = headers
        .get("stripe-signature")
        .and_then(|value| value.to_str().ok())
        .map(str::to_string);
    let payload = body.to_vec();

    let payments = state.payments.clone();
    let event = tokio::task::spawn_blocking(move || {
        payments.parse_webhook(signature.as_deref(), &payload)
    })
    .await
    .map_err(|err| ApiError::Internal(format!("webhook task: {err}")))??;

    apply_event(&state, &event)?;
    Ok(Json(Ack { ok: true }))
}

/// Compute the effective entitlements for an account.
fn resolve_entitlements(
    conn: &rusqlite::Connection,
    user_id: &str,
) -> ApiResult<Entitlements> {
    let plan_id = store::entitled_plan_id(conn, user_id)?;
    let status = store::subscription(conn, user_id)?
        .map(|view| view.status)
        .unwrap_or_else(|| "none".to_string());

    let plan = plans::plan_by_id(conn, &plan_id)?
        .ok_or_else(|| ApiError::Internal(format!("unknown plan '{plan_id}'")))?;
    let free = plans::plan_by_id(conn, plans::PLAN_FREE)?
        .ok_or_else(|| ApiError::Internal("the free plan is missing".into()))?;
    Ok(plans::entitlements_for(&plan, &status, &free))
}

/// Apply a normalised provider event, idempotently.
fn apply_event(state: &SharedState, event: &PaymentEvent) -> ApiResult<()> {
    let provider = state.payments.id();
    state.db.with(|conn| {
        // Providers retry webhooks; the unique (provider, event_id) row makes
        // replaying an event a no-op instead of a double charge or reset.
        if !store::record_event(conn, &provider, &event.event_id, "")? {
            return Ok(());
        }

        match event.kind {
            PaymentEventKind::SubscriptionActivated | PaymentEventKind::SubscriptionUpdated => {
                let Some(user_id) = resolve_user(conn, event)? else {
                    return Ok(());
                };
                let existing = store::subscription(conn, &user_id)?;
                let plan_id = event
                    .plan_id
                    .clone()
                    .or_else(|| existing.as_ref().map(|view| view.plan_id.clone()))
                    .unwrap_or_else(|| plans::PLAN_PREMIUM.to_string());
                let status = event
                    .status
                    .clone()
                    .unwrap_or_else(|| "active".to_string());
                let period_end = event
                    .current_period_end
                    .or_else(|| existing.as_ref().map(|view| view.current_period_end))
                    .unwrap_or(0);
                store::upsert_subscription(
                    conn,
                    &user_id,
                    &plan_id,
                    &status,
                    &provider,
                    event.provider_subscription_id.as_deref().unwrap_or_default(),
                    period_end,
                    false,
                )?;
            }
            PaymentEventKind::SubscriptionCanceled => {
                let Some(user_id) = resolve_user(conn, event)? else {
                    return Ok(());
                };
                let Some(existing) = store::subscription(conn, &user_id)? else {
                    return Ok(());
                };
                store::upsert_subscription(
                    conn,
                    &user_id,
                    &existing.plan_id,
                    "canceled",
                    &provider,
                    event.provider_subscription_id.as_deref().unwrap_or_default(),
                    event.current_period_end.unwrap_or(existing.current_period_end),
                    false,
                )?;
            }
            PaymentEventKind::InvoicePaid | PaymentEventKind::InvoicePaymentFailed => {
                let Some(user_id) = resolve_user(conn, event)? else {
                    return Ok(());
                };
                let invoice_id = event.invoice_id.clone().unwrap_or_default();
                if invoice_id.is_empty() {
                    return Ok(());
                }
                let paid = event.kind == PaymentEventKind::InvoicePaid;
                store::upsert_invoice(
                    conn,
                    &user_id,
                    &invoice_id,
                    event.amount_cents.unwrap_or(0),
                    event.currency.as_deref().unwrap_or("EUR"),
                    if paid { "paid" } else { "open" },
                    if paid {
                        "Subscription payment"
                    } else {
                        "Failed subscription payment"
                    },
                    now_ms(),
                    paid.then(now_ms),
                )?;
            }
            PaymentEventKind::Ignored => {}
        }
        Ok(())
    })
}

/// Resolve the account an event belongs to, from metadata or the provider id.
fn resolve_user(
    conn: &rusqlite::Connection,
    event: &PaymentEvent,
) -> ApiResult<Option<String>> {
    if let Some(user_id) = &event.user_id {
        return Ok(Some(user_id.clone()));
    }
    if let Some(subscription_id) = &event.provider_subscription_id {
        return store::subscription_by_provider_id(conn, subscription_id);
    }
    Ok(None)
}

/// Routes contributed by this module.
pub fn routes() -> Router<SharedState> {
    Router::new()
        .route("/billing/plans", get(list_plans))
        .route("/billing/entitlements", get(entitlements))
        .route("/billing/subscription", get(subscription))
        .route("/billing/invoices", get(invoices))
        .route("/billing/status", get(status))
        .route("/billing/checkout", post(checkout))
        .route("/billing/cancel", post(cancel))
        .route("/billing/webhook", post(webhook))
}
