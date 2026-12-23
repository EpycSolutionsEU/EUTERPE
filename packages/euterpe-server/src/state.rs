//! Shared server state.

use std::sync::Arc;

use crate::analytics::limiter::{RateLimiter, EVENT_LIMIT, EVENT_WINDOW_MS};
use crate::config::ServerConfig;
use crate::db::Db;
use crate::mail::{ConsoleMailer, Mailer};
use crate::payments::{PaymentProvider, StripeProvider, UnconfiguredProvider};

/// Everything the route handlers need.
pub struct AppState {
    /// Database handle.
    pub db: Db,
    /// Runtime configuration.
    pub config: ServerConfig,
    /// Transactional mail transport.
    pub mailer: Arc<dyn Mailer>,
    /// Payment integration.
    pub payments: Arc<dyn PaymentProvider>,
    /// Rate limiter for the unauthenticated analytics ingestion endpoint.
    pub analytics_limiter: RateLimiter,
}

/// Cheaply cloneable handle to the state.
pub type SharedState = Arc<AppState>;

impl AppState {
    /// Build the state from the environment.
    pub fn from_env() -> crate::error::ApiResult<Self> {
        let config = ServerConfig::default();
        let db = Db::open(&config.db_path)?;
        db.with(crate::plans::seed_plans)?;
        db.with(crate::rbac::seed_roles)?;

        // The payment provider is selected by configuration, never assumed.
        let payments: Arc<dyn PaymentProvider> =
            if std::env::var("EUTERPE_PAYMENT_PROVIDER").as_deref() == Ok("stripe") {
                Arc::new(StripeProvider::from_env())
            } else {
                Arc::new(UnconfiguredProvider)
            };

        Ok(AppState {
            db,
            config,
            mailer: Arc::new(ConsoleMailer),
            payments,
            analytics_limiter: RateLimiter::new(EVENT_LIMIT, EVENT_WINDOW_MS),
        })
    }

    /// Build with an in-memory database and the console mailer (tests).
    pub fn for_tests() -> crate::error::ApiResult<Self> {
        let config = ServerConfig {
            db_path: std::path::PathBuf::from(":memory:"),
            dev_mode: true,
            ..ServerConfig::default()
        };
        let db = Db::open_in_memory()?;
        db.with(crate::plans::seed_plans)?;
        db.with(crate::rbac::seed_roles)?;
        Ok(AppState {
            db,
            config,
            mailer: Arc::new(ConsoleMailer),
            payments: Arc::new(UnconfiguredProvider),
            analytics_limiter: RateLimiter::new(EVENT_LIMIT, EVENT_WINDOW_MS),
        })
    }
}
