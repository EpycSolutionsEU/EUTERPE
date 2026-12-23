//! Command-line entry point for the EUTERPE backend.
//!
//! Configuration is taken entirely from the environment (see
//! [`euterpe_server::config::ServerConfig`]); nothing here requires a config
//! file, so the operator can run the binary with a single `EUTERPE_DB` path.

use std::sync::Arc;

use euterpe_server::config::ServerConfig;
use euterpe_server::state::AppState;
use euterpe_server::SharedState;

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .init();

    let config = ServerConfig::default();

    let state: SharedState = match AppState::from_env() {
        Ok(state) => Arc::new(state),
        Err(err) => {
            tracing::error!("cannot start the EUTERPE server: {err}");
            std::process::exit(1);
        }
    };

    let app = euterpe_server::router(state.clone());
    let listener = match tokio::net::TcpListener::bind(&config.bind).await {
        Ok(listener) => listener,
        Err(err) => {
            tracing::error!("cannot bind {}: {err}", config.bind);
            std::process::exit(1);
        }
    };

    tracing::info!(
        bind = %config.bind,
        dev_mode = config.dev_mode,
        "EUTERPE server listening"
    );

    // Analytics maintenance runs on its own: it rolls the daily aggregates
    // forward and deletes raw events past the retention window, without anyone
    // having to trigger it.
    euterpe_server::analytics::maintenance::spawn(state);

    if let Err(err) = axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await
    {
        tracing::error!("server error: {err}");
    }
}

/// Resolve when the process is asked to stop.
async fn shutdown_signal() {
    let _ = tokio::signal::ctrl_c().await;
    tracing::info!("shutting down the EUTERPE server");
}
