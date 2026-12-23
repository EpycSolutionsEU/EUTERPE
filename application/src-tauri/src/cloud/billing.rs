//! Plans, entitlements and billing commands.

use euterpe_core::net::cloud::{
    BillingStatus, CheckoutResponse, CloudError, CloudPlan, Entitlements, InvoiceView,
    SubscriptionView,
};
use tauri::State;

use crate::state::AppState;

/// Every plan on offer (no authentication required).
#[tauri::command]
pub async fn cloud_plans(state: State<'_, AppState>) -> Result<Vec<CloudPlan>, CloudError> {
    let client = state.cloud.lock().clone();
    client.plans().await
}

/// Whether this deployment can take payments at all (no authentication required).
#[tauri::command]
pub async fn cloud_billing_status(
    state: State<'_, AppState>,
) -> Result<BillingStatus, CloudError> {
    let client = state.cloud.lock().clone();
    client.billing_status().await
}

/// This account's effective entitlements.
#[tauri::command]
pub async fn cloud_entitlements(state: State<'_, AppState>) -> Result<Entitlements, CloudError> {
    let client = state.cloud.lock().clone();
    client.entitlements().await
}

/// This account's subscription, or `null`.
#[tauri::command]
pub async fn cloud_subscription(
    state: State<'_, AppState>,
) -> Result<Option<SubscriptionView>, CloudError> {
    let client = state.cloud.lock().clone();
    client.subscription().await
}

/// This account's invoices, newest first.
#[tauri::command]
pub async fn cloud_invoices(state: State<'_, AppState>) -> Result<Vec<InvoiceView>, CloudError> {
    let client = state.cloud.lock().clone();
    client.invoices().await
}

/// Start a checkout for a paid plan.
#[tauri::command]
pub async fn cloud_checkout(
    state: State<'_, AppState>,
    plan_id: String,
    success_url: String,
    cancel_url: String,
) -> Result<CheckoutResponse, CloudError> {
    let client = state.cloud.lock().clone();
    client
        .checkout(&plan_id, &success_url, &cancel_url)
        .await
}

/// Cancel the account's subscription at the provider.
#[tauri::command]
pub async fn cloud_cancel_subscription(state: State<'_, AppState>) -> Result<(), CloudError> {
    let client = state.cloud.lock().clone();
    client.cancel_subscription().await
}
