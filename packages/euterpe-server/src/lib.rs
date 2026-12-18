//! EUTERPE account, cloud-sync and billing backend.
//!
//! This crate is the single, centrally operated service behind every EUTERPE
//! account, cloud-sync and billing feature. It has no dependency on Firebase,
//! AWS or any other managed platform: the operator runs this binary, points
//! `EUTERPE_DB` at a SQLite file, and (optionally) exports payment and mail
//! credentials. Every commercial and mail feature reports an explicit
//! `not_configured` status until those credentials exist, so the service never
//! fabricates a subscription, a payment or a delivered message.

pub mod analytics;
pub mod config;
pub mod crypto;
pub mod db;
pub mod error;
pub mod mail;
pub mod models;
pub mod payments;
pub mod plans;
pub mod rbac;
pub mod routes;
pub mod schema;
pub mod state;
pub mod store;

pub use error::{ApiError, ApiResult};
pub use state::{AppState, SharedState};

use axum::Router;

/// Build the complete HTTP router for a given state.
pub fn router(state: SharedState) -> Router {
    routes::router(state)
}
