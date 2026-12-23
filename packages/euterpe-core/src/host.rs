//! The `Host`: the single owner of a machine's audio state.
//!
//! The host combines the platform [`AudioBackend`] with the mixer model,
//! configuration and pairing state. Everything the user interface, the headless
//! agent and the control-plane server do goes through this type, so local
//! control and remote control follow exactly the same code path — a remote
//! command is simply a [`ChannelCommand`] applied to a [`ChannelId`].
//!
//! The host never fabricates state: if a backend cannot read a value the
//! corresponding field is `None` and the user interface renders it as
//! unavailable instead of inventing a number.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use parking_lot::Mutex;

use crate::audio::backend::AudioBackend;
use crate::audio::mixer::{ChannelId, DeviceRef, MixerChannel};
use crate::audio::types::{
    AudioProcess, AudioSnapshot, Capabilities, DeviceId, Direction, MeterLevel, ProcessKind,
    VirtualDeviceStatus,
};
use crate::config::{Config, ConfigStore, InstallTarget, TrayConfig, VirtualDeviceConfig};
use crate::ducking::{now_ms, DuckingConfig, DuckingEngine, DuckingStatus};
use crate::diagnostics::{Counter, Diagnostics, DiagnosticsReport};
use crate::error::{EuterpeError, Result};
use crate::net::pairing::PairingStore;
use crate::net::protocol::{ChannelCommand, PeerIdentity, PeerRole};

/// The application version reported to peers and shown in the UI.
pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");

/// Operating system string used in peer identities ("macos", "windows", "ios",
/// "android", "linux", ...).
pub const fn platform_name() -> &'static str {
    std::env::consts::OS
}

/// A machine running EUTERPE.
pub struct Host {
    backend: Arc<dyn AudioBackend>,
    store: ConfigStore,
    config: Mutex<Config>,
    pairing: PairingStore,
    diagnostics: Diagnostics,
    mixer: Mutex<HashMap<ChannelId, MixerChannel>>,
    /// The single ducking state machine. It is the only component that lowers
    /// volumes for the feature, so profiles can never act independently on the
    /// same application.
    ducking: Mutex<DuckingEngine>,
}

impl Host {
    /// Build a host from an explicit backend and config store.
    pub fn new(backend: Arc<dyn AudioBackend>, store: ConfigStore) -> Self {
        let config = store.load();
        let pairing = PairingStore::from_parts(config.pairing.pin.clone(), config.pairing.tokens.clone());
        Host {
            backend,
            store,
            config: Mutex::new(config),
            pairing,
            diagnostics: Diagnostics::new(),
            mixer: Mutex::new(HashMap::new()),
            ducking: Mutex::new(DuckingEngine::new()),
        }
    }

    /// Build a host using the backend and config location for this platform.
    pub fn boot() -> Result<Self> {
        let backend = crate::platform::backend_for_current_platform()?;
        Ok(Host::new(backend, ConfigStore::default_location()))
    }

    /// Build a host storing its configuration inside `dir`.
    ///
    /// The mobile companions use this: Android does not expose a writable
    /// "home" directory through the environment, so the app passes its
    /// sandbox path in explicitly.
    pub fn boot_in(dir: impl Into<std::path::PathBuf>) -> Result<Self> {
        let backend = crate::platform::backend_for_current_platform()?;
        Ok(Host::new(backend, ConfigStore::at(dir.into().join("config.json"))))
    }

    /// The platform audio backend.
    pub fn backend(&self) -> Arc<dyn AudioBackend> {
        self.backend.clone()
    }

    /// Runtime counters.
    pub fn diagnostics(&self) -> &Diagnostics {
        &self.diagnostics
    }

    /// Counter snapshot for the Diagnostics view.
    pub fn diagnostics_report(&self) -> DiagnosticsReport {
        self.diagnostics.snapshot()
    }

    /// Current capabilities of the host.
    pub fn capabilities(&self) -> Capabilities {
        self.backend.capabilities()
    }

    /// The state of the optional EUTERPE virtual audio device.
    ///
    /// Straight from the backend's real probe: the device is reported as
    /// installed only when the operating system lists it.
    pub fn virtual_device(&self) -> VirtualDeviceStatus {
        self.backend.virtual_device()
    }

    /// Persisted virtual-device download/install state.
    pub fn virtual_device_config(&self) -> VirtualDeviceConfig {
        self.config.lock().virtual_device.clone()
    }

    /// Persisted tray layout (density, pinned, hidden and reordered channels).
    pub fn tray_config(&self) -> TrayConfig {
        self.config.lock().tray.clone()
    }

    /// Replace the tray layout and persist it.
    pub fn set_tray_config(&self, tray: TrayConfig) -> Result<()> {
        self.update_config(|config| config.tray = tray)
    }

    /// Persistent ducking configuration: the master switch, the grace period,
    /// the application registry and the profiles.
    pub fn ducking_config(&self) -> DuckingConfig {
        self.config.lock().ducking.clone()
    }

    /// The engine's current ducking status, for the settings and tray UI.
    pub fn ducking_status(&self) -> DuckingStatus {
        let config = self.config.lock();
        self.ducking.lock().status(&config.ducking)
    }

    /// Replace the ducking configuration and persist it.
    ///
    /// Turning the master switch off takes effect on the next [`Host::refresh`],
    /// which restores every application the engine had lowered; the profiles and
    /// the registry stay exactly as they are.
    pub fn set_ducking_config(&self, ducking: DuckingConfig) -> Result<()> {
        self.update_config(|config| config.ducking = ducking)
    }

    /// Record the release version of the driver archive now stored on disk.
    pub fn set_driver_stored_version(&self, version: impl Into<String>) -> Result<()> {
        self.update_config(|config| {
            config.virtual_device.stored_version = Some(version.into());
            config.virtual_device.last_error = None;
        })
    }

    /// Record a successful installation and where it landed.
    pub fn set_driver_installed(
        &self,
        path: impl Into<String>,
        target: InstallTarget,
        version: Option<String>,
    ) -> Result<()> {
        let installed_at = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|elapsed| elapsed.as_millis() as u64)
            .unwrap_or(0);
        self.update_config(|config| {
            config.virtual_device.install_target = target;
            config.virtual_device.installed_path = Some(path.into());
            config.virtual_device.installed_version = version;
            config.virtual_device.installed_at_ms = Some(installed_at);
            config.virtual_device.last_error = None;
        })
    }

    /// Clear the recorded installation after an uninstall.
    pub fn clear_driver_installed(&self) -> Result<()> {
        self.update_config(|config| {
            config.virtual_device.installed_path = None;
            config.virtual_device.installed_version = None;
            config.virtual_device.installed_at_ms = None;
            config.virtual_device.last_error = None;
        })
    }

    /// Record the message of the last failed download or install attempt.
    pub fn set_driver_error(&self, message: impl Into<String>) -> Result<()> {
        self.update_config(|config| {
            config.virtual_device.last_error = Some(message.into());
        })
    }

    /// Identity advertised to peers. The host holds both roles because EUTERPE
    /// is symmetric: any machine can control and be controlled at once.
    pub fn identity(&self) -> PeerIdentity {
        let config = self.config.lock();
        PeerIdentity {
            device_id: config.device_id.clone(),
            device_name: config.device_name.clone(),
            platform: platform_name().to_string(),
            app_version: APP_VERSION.to_string(),
            roles: vec![PeerRole::Host, PeerRole::Client],
        }
    }

    /// Host-side pairing state.
    pub fn pairing(&self) -> &PairingStore {
        &self.pairing
    }

    /// The PIN a client types to pair, displayed by the UI.
    pub fn pin(&self) -> String {
        self.pairing.pin()
    }

    /// Rotate the PIN.
    pub fn regenerate_pin(&self) -> String {
        let pin = self.pairing.regenerate_pin();
        self.persist_pairing();
        pin
    }

    /// Device ids currently holding a session token.
    pub fn paired_devices(&self) -> Vec<String> {
        self.pairing.paired_devices()
    }

    /// A copy of the current configuration.
    pub fn config(&self) -> Config {
        self.config.lock().clone()
    }

    /// Mutate the configuration and persist it.
    pub fn update_config(&self, edit: impl FnOnce(&mut Config)) -> Result<()> {
        let snapshot = {
            let mut config = self.config.lock();
            edit(&mut config);
            config.clone()
        };
        self.store.save(&snapshot)
    }

    /// Persist the in-memory pairing state into the config file so pairings
    /// survive a restart.
    pub fn persist_pairing(&self) {
        let state = self.pairing.export();
        let snapshot = {
            let mut config = self.config.lock();
            config.pairing = state;
            config.clone()
        };
        if let Err(err) = self.store.save(&snapshot) {
            tracing::warn!("failed to persist pairing state: {err}");
        }
    }

    /// A full point-in-time snapshot of host audio state.
    pub fn snapshot(&self) -> Result<AudioSnapshot> {
        self.diagnostics.bump(Counter::SnapshotsTaken);
        match self.backend.snapshot() {
            Ok(snapshot) => Ok(snapshot),
            Err(err) => {
                self.diagnostics.bump(Counter::BackendErrors);
                Err(err)
            }
        }
    }

    /// Refresh backend caches and return the rebuilt mixer channel list.
    pub fn refresh(&self) -> Result<Vec<MixerChannel>> {
        self.backend.refresh()?;
        let snapshot = self.snapshot()?;
        self.apply_ducking(&snapshot);
        Ok(self.sync_mixer(&snapshot))
    }

    /// Run one ducking decision cycle and write the resulting volumes.
    ///
    /// The decision itself lives in [`DuckingEngine`], a pure state machine, so
    /// it can be tested without an audio backend; this method only gathers the
    /// current loudness, writes the outcome through the backend and keeps the
    /// engine's state.
    fn apply_ducking(&self, snapshot: &AudioSnapshot) {
        let config = self.ducking_config();
        let levels = self.meter_levels(&snapshot.processes);
        let mut engine = self.ducking.lock();
        let writes = engine.step(&config, &snapshot.processes, &levels, now_ms());
        for (id, volume) in writes {
            // A failure is not fatal: the application simply stays where it is
            // and is retried on the next refresh.
            let _ = self.backend.set_process_volume(&id, volume);
        }
    }

    /// Measured peak level per application, used to rank triggers by how loud
    /// they actually are.
    ///
    /// An empty map is fine and expected on a platform without live metering
    /// (Linux): the engine then falls back to the volume it can read, so
    /// trigger selection still works.
    fn meter_levels(&self, processes: &[AudioProcess]) -> HashMap<String, f32> {
        let sources: Vec<ChannelId> = processes
            .iter()
            .filter(|process| process.is_outputting)
            .map(|process| ChannelId::LocalApplication(process.id.clone()))
            .collect();
        if sources.is_empty() {
            return HashMap::new();
        }
        let Ok(readings) = self.backend.meter_many(&sources) else {
            return HashMap::new();
        };
        let mut levels = HashMap::new();
        for (source, reading) in sources.iter().zip(readings) {
            if let (ChannelId::LocalApplication(id), Some(level)) = (source, reading.level) {
                levels.insert(id.clone(), level.peak);
            }
        }
        levels
    }

    /// The current mixer channels, in stable display order.
    pub fn channels(&self) -> Vec<MixerChannel> {
        let mut channels: Vec<MixerChannel> = self.mixer.lock().values().cloned().collect();
        channels.sort_by(|a, b| {
            origin_rank(&a.id)
                .cmp(&origin_rank(&b.id))
                .then_with(|| a.name.cmp(&b.name))
        });
        channels
    }

    /// Apply a command addressed by its wire channel string.
    ///
    /// This is the entry point used by the control plane, so a remote operator
    /// and the local UI share one implementation. Success and failure are both
    /// counted in diagnostics.
    pub fn apply_remote_command(&self, channel: &str, command: &ChannelCommand) -> Result<()> {
        let id = channel_from_wire(channel)?;
        match self.apply_channel_command(&id, command) {
            Ok(()) => {
                self.diagnostics.bump(Counter::RemoteCommandsApplied);
                Ok(())
            }
            Err(err) => {
                self.diagnostics.bump(Counter::RemoteCommandsRejected);
                Err(err)
            }
        }
    }

    /// Apply a command to a mixer channel.
    ///
    /// Mixer-level properties (fader gain, solo, routing) are stored locally.
    /// Volume and mute on a *local* channel are written straight through to the
    /// operating system; on a remote channel they only touch mixer state, which
    /// the stream layer forwards once streaming is enabled.
    pub fn apply_channel_command(&self, id: &ChannelId, command: &ChannelCommand) -> Result<()> {
        match command {
            ChannelCommand::SetGainDb { gain_db } => {
                self.mutate_channel(id, |channel| channel.gain_db = *gain_db);
                Ok(())
            }
            ChannelCommand::SetSolo { solo } => {
                self.mutate_channel(id, |channel| channel.solo = *solo);
                Ok(())
            }
            ChannelCommand::SetRoutes { routes } => {
                self.mutate_channel(id, |channel| channel.routes = routes.clone());
                Ok(())
            }
            ChannelCommand::SetMute { muted } => {
                if id.is_local() {
                    self.write_local_mute(id, *muted)?;
                }
                self.mutate_channel(id, |channel| channel.muted = *muted);
                Ok(())
            }
            ChannelCommand::SetVolume { volume } => {
                if id.is_local() {
                    self.write_local_volume(id, *volume)?;
                }
                Ok(())
            }
        }
    }

    /// Write a volume to the operating system for a local channel.
    fn write_local_volume(&self, id: &ChannelId, volume: f32) -> Result<()> {
        let result = match id {
            ChannelId::LocalSystem => self.backend.set_master_volume(volume),
            ChannelId::LocalDevice(device) => {
                self.backend.set_device_volume(&device.id, device.direction, volume)
            }
            ChannelId::LocalApplication(process) => self.backend.set_process_volume(process, volume),
            ChannelId::RemoteIncoming(_) | ChannelId::RemoteOutgoing(_) => return Ok(()),
        };
        self.finish_backend_result(result)
    }

    /// Write a mute state to the operating system for a local channel.
    fn write_local_mute(&self, id: &ChannelId, muted: bool) -> Result<()> {
        let result = match id {
            ChannelId::LocalSystem => self.backend.set_master_mute(muted),
            ChannelId::LocalDevice(device) => {
                self.backend.set_device_mute(&device.id, device.direction, muted)
            }
            ChannelId::LocalApplication(process) => self.backend.set_process_mute(process, muted),
            ChannelId::RemoteIncoming(_) | ChannelId::RemoteOutgoing(_) => return Ok(()),
        };
        self.finish_backend_result(result)
    }

    fn finish_backend_result(&self, result: Result<()>) -> Result<()> {
        if result.is_err() {
            self.diagnostics.bump(Counter::BackendErrors);
        }
        result
    }

    /// Convenience wrappers used by the UI and the agent.

    /// Set the system output master volume.
    pub fn set_master_volume(&self, volume: f32) -> Result<()> {
        self.apply_channel_command(&ChannelId::LocalSystem, &ChannelCommand::SetVolume { volume })
    }

    /// Set the system output master mute.
    pub fn set_master_mute(&self, muted: bool) -> Result<()> {
        self.apply_channel_command(&ChannelId::LocalSystem, &ChannelCommand::SetMute { muted })
    }

    /// Set the volume of a specific endpoint.
    pub fn set_device_volume(&self, id: &DeviceId, direction: Direction, volume: f32) -> Result<()> {
        self.apply_channel_command(
            &local_device(id, direction),
            &ChannelCommand::SetVolume { volume },
        )
    }

    /// Set the mute state of a specific endpoint.
    pub fn set_device_mute(&self, id: &DeviceId, direction: Direction, muted: bool) -> Result<()> {
        self.apply_channel_command(
            &local_device(id, direction),
            &ChannelCommand::SetMute { muted },
        )
    }

    /// Set the volume of a single application.
    pub fn set_process_volume(&self, id: &str, volume: f32) -> Result<()> {
        let channel = ChannelId::LocalApplication(id.to_string());
        self.apply_channel_command(&channel, &ChannelCommand::SetVolume { volume })
    }

    /// Set the mute state of a single application.
    pub fn set_process_mute(&self, id: &str, muted: bool) -> Result<()> {
        let channel = ChannelId::LocalApplication(id.to_string());
        self.apply_channel_command(&channel, &ChannelCommand::SetMute { muted })
    }

    /// Route a single application's output to a chosen output endpoint.
    ///
    /// Delegates straight to the backend: only a backend that advertises
    /// [`Capabilities::per_process_routing`] implements it, so a host without
    /// that capability returns an honest unsupported error.
    pub fn set_process_route(&self, id: &str, device: &DeviceId) -> Result<()> {
        self.finish_backend_result(self.backend.set_process_route(id, device))
    }

    /// Bring an application's window to the foreground.
    ///
    /// Delegates straight to the backend: only a backend that advertises
    /// [`Capabilities::process_activation`] implements it, so a host without
    /// that capability returns an honest unsupported error.
    pub fn activate_process(&self, id: &str) -> Result<()> {
        self.finish_backend_result(self.backend.activate_process(id))
    }

    /// Switch the system default endpoint for a direction.
    pub fn set_default_device(&self, direction: Direction, id: &DeviceId) -> Result<()> {
        self.finish_backend_result(self.backend.set_default_device(direction, id))
    }

    /// Update a mixer channel if it exists.
    fn mutate_channel(&self, id: &ChannelId, edit: impl FnOnce(&mut MixerChannel)) {
        let mut mixer = self.mixer.lock();
        if let Some(channel) = mixer.get_mut(id) {
            edit(channel);
        }
    }

    /// Rebuild the mixer channel set from a fresh snapshot, preserving the
    /// user's fader/mute/solo/routing choices.
    fn sync_mixer(&self, snapshot: &AudioSnapshot) -> Vec<MixerChannel> {
        let capabilities = &snapshot.capabilities;
        let mut mixer = self.mixer.lock();

        // Live local channels derived from the snapshot.
        let mut live: HashSet<ChannelId> = HashSet::new();
        let mut described: Vec<DescribedChannel> = Vec::new();

        live.insert(ChannelId::LocalSystem);
        described.push(DescribedChannel {
            id: ChannelId::LocalSystem,
            name: "System Output".to_string(),
            writable: capabilities.master_volume || capabilities.device_mute,
            level: MeterLevel::SILENT,
            kind: ProcessKind::System,
            icon: None,
        });

        for device in &snapshot.devices {
            let channel = local_device(&device.id, device.direction);
            live.insert(channel.clone());
            described.push(DescribedChannel {
                id: channel,
                name: format!("{} ({})", device.name, device.direction.label()),
                writable: capabilities.device_volume || capabilities.device_mute,
                level: MeterLevel::SILENT,
                kind: ProcessKind::System,
                icon: None,
            });
        }

        for process in &snapshot.processes {
            let channel = ChannelId::LocalApplication(process.id.clone());
            live.insert(channel.clone());
            described.push(DescribedChannel {
                id: channel,
                name: process.name.clone(),
                writable: capabilities.per_process_volume || capabilities.per_process_mute,
                level: MeterLevel::SILENT,
                kind: process.kind,
                icon: process.icon.clone(),
            });
        }

        // Drop local channels that no longer exist. Remote channels are owned by
        // the stream layer and kept until it removes them.
        mixer.retain(|id, _| !id.is_local() || live.contains(id));

        for described in described {
            let DescribedChannel {
                id,
                name,
                writable,
                level,
                kind,
                icon,
            } = described;
            match mixer.get_mut(&id) {
                Some(channel) => {
                    channel.name = name;
                    channel.writable = writable;
                    channel.kind = kind;
                    channel.icon = icon;
                    if channel.level.peak == 0.0 && channel.level.rms == 0.0 {
                        channel.level = level;
                    }
                }
                None => {
                    let mut channel = MixerChannel::new(id, name, writable);
                    channel.level = level;
                    channel.kind = kind;
                    channel.icon = icon;
                    mixer.insert(channel.id.clone(), channel);
                }
            }
        }

        let mut channels: Vec<MixerChannel> = mixer.values().cloned().collect();
        channels.sort_by(|a, b| {
            origin_rank(&a.id)
                .cmp(&origin_rank(&b.id))
                .then_with(|| a.name.cmp(&b.name))
        });
        channels
    }

    /// Register a remote stream channel so it appears in the mixer.
    pub fn register_remote_channel(&self, id: ChannelId, name: impl Into<String>) {
        debug_assert!(!id.is_local());
        let mut mixer = self.mixer.lock();
        mixer
            .entry(id.clone())
            .or_insert_with(|| MixerChannel::new(id, name, true));
    }

    /// Remove a remote stream channel.
    pub fn remove_remote_channel(&self, id: &ChannelId) {
        self.mixer.lock().remove(id);
    }

    /// Update the live level of a channel (called by the metering subsystem).
    pub fn set_channel_level(&self, id: &ChannelId, level: MeterLevel) {
        self.mutate_channel(id, |channel| channel.level = level);
    }
}

/// Build a local device channel id.
fn local_device(id: &DeviceId, direction: Direction) -> ChannelId {
    ChannelId::LocalDevice(DeviceRef {
        id: id.clone(),
        direction,
    })
}

/// A mixer channel to (re)build from a snapshot during [`Host::sync_mixer`].
struct DescribedChannel {
    id: ChannelId,
    name: String,
    writable: bool,
    level: MeterLevel,
    kind: ProcessKind,
    icon: Option<String>,
}

/// Stable display ordering for channel origin.
fn origin_rank(id: &ChannelId) -> u8 {
    match id {
        ChannelId::LocalSystem => 0,
        ChannelId::LocalDevice(_) => 1,
        ChannelId::LocalApplication(_) => 2,
        ChannelId::RemoteIncoming(_) => 3,
        ChannelId::RemoteOutgoing(_) => 4,
    }
}
/// Serialise a channel id for the control plane.
pub fn channel_to_wire(id: &ChannelId) -> Result<String> {
    serde_json::to_string(id).map_err(|e| EuterpeError::Protocol(format!("encode channel: {e}")))
}

/// Parse a channel id received over the control plane.
pub fn channel_from_wire(channel: &str) -> Result<ChannelId> {
    serde_json::from_str(channel)
        .map_err(|e| EuterpeError::Protocol(format!("invalid channel id {channel:?}: {e}")))
}
