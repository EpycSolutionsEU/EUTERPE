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
    pub fn advertise(
        &self,
        device_id: &str,
        device_name: &str,
        platform: &str,
        app_version: &str,
        port: u16,
    ) -> Result<()> {
        let mut properties = HashMap::new();
        properties.insert("device_id".to_string(), device_id.to_string());
        properties.insert("platform".to_string(), platform.to_string());
        properties.insert("version".to_string(), app_version.to_string());
        let info = ServiceInfo::new(
            MDNS_SERVICE_TYPE,
            device_name,
            &format!("{device_name}.local."),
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
