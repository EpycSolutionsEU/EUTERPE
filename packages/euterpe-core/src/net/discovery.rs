//! LAN device discovery over mDNS/Bonjour (`_euterpe._tcp.local.`).
//!
//! Discovery and manual IP connection are independent: a peer found here is
//! simply a candidate, and a user can always connect to a host by address even
//! when mDNS is blocked (many corporate networks filter multicast).

use std::collections::HashMap;
use std::net::IpAddr;
use std::sync::Arc;

use mdns_sd::{ServiceDaemon, ServiceEvent, ServiceInfo};
use parking_lot::Mutex;
use serde::{Deserialize, Serialize};

use crate::error::{EuterpeError, Result};
use crate::net::protocol::MDNS_SERVICE_TYPE;

/// A peer discovered on the local network.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiscoveredPeer {
    /// Service instance name (usually the device name).
    pub instance: String,
    /// Advertised device id.
    pub device_id: Option<String>,
    /// Human readable device name, when advertised.
    pub device_name: Option<String>,
    /// Platform string.
    pub platform: Option<String>,
    /// EUTERPE version.
    pub app_version: Option<String>,
    /// Host name.
    pub host: String,
    /// Best reachable address.
    pub address: Option<IpAddr>,
    /// Control-plane TCP port.
    pub port: u16,
}

/// Shared registry of discovered peers keyed by full service name.
pub type PeerRegistry = Arc<Mutex<HashMap<String, DiscoveredPeer>>>;

/// mDNS advertiser + browser for EUTERPE peers.
pub struct Discovery {
    daemon: ServiceDaemon,
    registry: PeerRegistry,
    registered: Mutex<Vec<String>>,
}

impl Discovery {
    /// Start the mDNS daemon and begin browsing.
    pub fn new() -> Result<Self> {
        let daemon = ServiceDaemon::new()
            .map_err(|e| EuterpeError::Network(format!("mdns daemon: {e}")))?;
        let registry: PeerRegistry = Arc::new(Mutex::new(HashMap::new()));
        let receiver = daemon
            .browse(MDNS_SERVICE_TYPE)
            .map_err(|e| EuterpeError::Network(format!("mdns browse: {e}")))?;
        let sink = registry.clone();
        std::thread::Builder::new()
            .name("euterpe-mdns".into())
            .spawn(move || {
                while let Ok(event) = receiver.recv() {
                    match event {
                        ServiceEvent::ServiceResolved(resolved) => {
                            if !resolved.is_valid() {
                                continue;
                            }
                            let address = resolved
                                .get_addresses_v4()
                                .into_iter()
                                .next()
                                .map(IpAddr::V4)
                                .or_else(|| resolved.get_addresses().iter().next().map(|s| s.to_ip_addr()));
                            let peer = DiscoveredPeer {
                                instance: resolved.get_fullname().to_string(),
                                device_id: resolved
                                    .get_property_val_str("device_id")
                                    .map(str::to_string),
                                device_name: resolved
                                    .get_property_val_str("device_name")
                                    .map(str::to_string),
                                platform: resolved.get_property_val_str("platform").map(str::to_string),
                                app_version: resolved
                                    .get_property_val_str("version")
                                    .map(str::to_string),
                                host: resolved.get_hostname().to_string(),
                                address,
                                port: resolved.port,
                            };
                            sink.lock().insert(peer.instance.clone(), peer);
                        }
                        ServiceEvent::ServiceRemoved(_, fullname) => {
                            sink.lock().remove(&fullname);
                        }
                        _ => {}
                    }
                }
            })
            .map_err(|e| EuterpeError::Network(format!("mdns thread: {e}")))?;
        Ok(Discovery {
            daemon,
            registry,
            registered: Mutex::new(Vec::new()),
        })
    }

    /// Access the shared peer registry.
    pub fn registry(&self) -> PeerRegistry {
        self.registry.clone()
    }

    /// Snapshot of currently known peers.
    pub fn peers(&self) -> Vec<DiscoveredPeer> {
        self.registry.lock().values().cloned().collect()
    }

    /// Advertise this host's control endpoint.
    ///
    /// The DNS host label and the service instance name are derived from a
    /// stable, DNS-safe suffix of the device id rather than from the display
    /// name alone. The display name is user visible and may contain spaces,
    /// non-ASCII characters and — with the default "EUTERPE Device" — is
    /// identical on every installation, so using it verbatim produced an invalid
    /// host label that never resolved and a name clash between two devices on
    /// the same network. The readable name is still carried in the
    /// `device_name` TXT property, which is what the interface displays.
    pub fn advertise(
        &self,
        device_id: &str,
        device_name: &str,
        platform: &str,
        app_version: &str,
        port: u16,
    ) -> Result<()> {
        let suffix = short_device_suffix(device_id);
        let host_label = dns_host_label(device_name);
        let host_name = format!("{host_label}-{suffix}.local.");
        let instance = format!("{device_name} ({suffix})");

        let mut properties = HashMap::new();
        properties.insert("device_id".to_string(), device_id.to_string());
        properties.insert("device_name".to_string(), device_name.to_string());
        properties.insert("platform".to_string(), platform.to_string());
        properties.insert("version".to_string(), app_version.to_string());
        let info = ServiceInfo::new(
            MDNS_SERVICE_TYPE,
            &instance,
            &host_name,
            (),
            port,
            properties,
        )
        .map_err(|e| EuterpeError::Network(format!("mdns service info: {e}")))?
        .enable_addr_auto();
        let fullname = info.get_fullname().to_string();
        self.daemon
            .register(info)
            .map_err(|e| EuterpeError::Network(format!("mdns register: {e}")))?;
        self.registered.lock().push(fullname);
        Ok(())
    }

    /// Stop advertising (used when the control port changes).
    pub fn stop_advertising(&self) {
        for fullname in self.registered.lock().drain(..) {
            let _ = self.daemon.unregister(&fullname);
        }
    }

    /// Shut the mDNS daemon down.
    pub fn shutdown(&self) {
        let _ = self.daemon.shutdown();
    }
}

/// A short, stable, DNS-safe suffix for a host label, derived from the device id.
///
/// The device id is a UUID, so its trailing alphanumeric characters are enough
/// to keep two devices distinct while staying short. An unparseable id falls
/// back to a fixed marker so the label is never empty.
fn short_device_suffix(device_id: &str) -> String {
    let clean: String = device_id
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .collect();
    let start = clean.len().saturating_sub(8);
    let suffix = clean[start..].to_ascii_lowercase();
    if suffix.is_empty() {
        "00000000".to_string()
    } else {
        suffix
    }
}

/// Turn a human display name into a valid DNS host label.
///
/// Only `[a-z0-9-]` survives; everything else (spaces, punctuation, non-ASCII)
/// becomes a hyphen. Runs of hyphens collapse, leading/trailing hyphens are
/// trimmed and the label is capped well below the 63 character DNS limit.
fn dns_host_label(name: &str) -> String {
    let mut label: String = name
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_lowercase() } else { '-' })
        .collect();
    while label.contains("--") {
        label = label.replace("--", "-");
    }
    let trimmed: String = label.trim_matches('-').chars().take(40).collect();
    let trimmed = trimmed.trim_matches('-');
    if trimmed.is_empty() {
        "euterpe".to_string()
    } else {
        trimmed.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dns_label_is_safe_for_default_names() {
        // Spaces and case are removed; the result is a valid DNS label.
        assert_eq!(dns_host_label("EUTERPE Device"), "euterpe-device");
        assert_eq!(dns_host_label("Davids MacBook Pro"), "davids-macbook-pro");
        assert_eq!(dns_host_label("Ünïcödé!"), "n-c-d");
        assert_eq!(dns_host_label("   "), "euterpe");
    }

    #[test]
    fn suffix_is_stable_and_unique_tail() {
        assert_eq!(
            short_device_suffix("123e4567-e89b-12d3-a456-426614174000"),
            "14174000"
        );
        assert_eq!(short_device_suffix(""), "00000000");
    }
}
