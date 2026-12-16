//! EUTERPE headless agent.
//!
//! The agent exposes one machine's audio system to the EUTERPE network. It is
//! the same control plane the desktop application runs, without a user
//! interface, so a Windows or macOS box can be controlled from another device
//! (or from the mobile apps) with no window open.
//!
//! What it does:
//! * boots the [`Host`] (platform audio backend + config + pairing),
//! * serves the ECP/1 control plane on the configured TCP port,
//! * advertises `_euterpe._tcp.local.` over mDNS and browses for peers.
//!
//! The audio plane (UDP streaming) is a separate milestone; the control plane
//! is deliberately useful on its own, so remote mixing works today.

use std::sync::Arc;

use anyhow::Context;
use euterpe_core::audio::Direction;
use euterpe_core::host::Host;
use euterpe_core::net::{Discovery, start_server};

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .init();

    let host = Arc::new(Host::boot().context("failed to initialise the audio host")?);
    let identity = host.identity();
    let config = host.config();
    let capabilities = host.capabilities();

    tracing::info!(
        device = %identity.device_name,
        platform = %identity.platform,
        backend = %capabilities.backend,
        "EUTERPE agent starting"
    );
    tracing::info!(pin = %host.pin(), "pairing PIN (enter this on the other device)");

    match host.snapshot() {
        Ok(snapshot) => {
            tracing::info!(
                devices = snapshot.devices.len(),
                processes = snapshot.processes.len(),
                master_volume = ?snapshot.master_volume,
                "audio snapshot available"
            );
        }
        Err(err) => tracing::warn!("could not read the initial audio snapshot: {err}"),
    }

    // LAN discovery: advertise ourselves and watch for peers.
    let discovery = match Discovery::new() {
        Ok(discovery) => {
            if let Err(err) = discovery.advertise(
                &identity.device_id,
                &identity.device_name,
                &identity.platform,
                &identity.app_version,
                config.control_port,
            ) {
                tracing::warn!("mDNS advertise failed: {err}");
            } else {
                tracing::info!(port = config.control_port, "advertising on the LAN via mDNS");
            }
            Some(discovery)
        }
        Err(err) => {
            tracing::warn!("mDNS discovery unavailable: {err}");
            None
        }
    };

    // Control plane.
    let (_addr, _handle) = start_server(host.clone(), config.control_port)
        .await
        .with_context(|| format!("failed to bind control port {}", config.control_port))?;
    tracing::info!(
        port = config.control_port,
        "control plane listening (remote control is live)"
    );

    log_defaults(&host);

    tokio::signal::ctrl_c()
        .await
        .context("failed to listen for shutdown signal")?;
    tracing::info!("shutting down");
    if let Some(discovery) = discovery {
        discovery.stop_advertising();
        discovery.shutdown();
    }

    Ok(())
}

/// Log the default endpoints once, so the operator can confirm the host is
/// wired to the expected devices.
fn log_defaults(host: &Host) {
    let backend = host.backend();
    for direction in [Direction::Input, Direction::Output] {
        match backend.default_device(direction) {
            Ok(Some(id)) => tracing::info!(direction = direction.label(), device = %id, "default device"),
            Ok(None) => tracing::info!(direction = direction.label(), "no default device"),
            Err(err) => tracing::warn!(direction = direction.label(), "default device lookup failed: {err}"),
        }
    }
}
