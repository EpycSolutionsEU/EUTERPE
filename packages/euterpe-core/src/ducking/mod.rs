//! Configurable audio-ducking profiles.
//!
//! This module is the single home of the ducking feature. It holds the
//! persisted data model (profiles, application rules and the application
//! registry) together with the one engine that is allowed to change volumes for
//! it. Everything else — the settings UI, the tray master switch, the headless
//! agent — goes through these types, so there is never a second, competing
//! volume controller.
//!
//! The pieces map onto the product specification one-to-one:
//!
//! * [`DuckingConfig`] — persisted state: the master switch, the grace period,
//!   the application registry and the profiles.
//! * [`RegistryEntry`] — a known application, listed independently of whether it
//!   currently has an audio session.
//! * [`DuckingProfile`] / [`ApplicationRule`] — a profile and the per-application
//!   rules inside it.
//! * [`DuckingEngine`] — the runtime state machine: it decides which profile is
//!   active and writes the resulting volumes. It is the only writer.
//!
//! The engine is written as a small state machine over a "snapshot" of visible
//! applications so it can be tested without an audio backend, in the same spirit
//! as the pure decision function it replaces.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use crate::audio::types::AudioProcess;

/// Milliseconds since the Unix epoch.
pub fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|elapsed| elapsed.as_millis() as u64)
        .unwrap_or(0)
}

/// Binary default for flags that are on unless the user turns them off.
fn default_true() -> bool {
    true
}

/// Default reduction applied by a new profile: 80 % off the original volume.
fn default_reduction_percent() -> f32 {
    80.0
}

/// Default grace period in seconds.
fn default_grace_period_seconds() -> f32 {
    5.0
}

// ---------------------------------------------------------------------------
// Data model
// ---------------------------------------------------------------------------

/// How the engine lowers one application inside a profile.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum DuckMode {
    /// Use the profile's default reduction.
    Inherit,
    /// Lower by this percentage of the original volume (0..=100).
    Custom {
        /// Reduction strength in percent, not the remaining volume.
        percent: f32,
    },
    /// Never lower this application.
    Exclude,
}

impl Default for DuckMode {
    fn default() -> Self {
        DuckMode::Inherit
    }
}

/// One application's rule inside a profile.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ApplicationRule {
    /// Stable application id (the same value the registry stores).
    pub app_id: String,
    /// Whether the rule is active. A disabled rule falls back to the profile
    /// default.
    #[serde(default = "default_true")]
    pub enabled: bool,
    /// How much to lower this application.
    #[serde(default)]
    pub mode: DuckMode,
}

/// What kind of event activates a profile.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TriggerKind {
    /// A call runs in one of the trigger applications (the behaviour the
    /// feature had before profiles existed).
    #[default]
    Call,
    /// One of the trigger applications is rendering audio.
    AppAudio,
}

/// Which applications activate a profile.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct TriggerConfig {
    /// How the trigger applications are interpreted.
    #[serde(default)]
    pub kind: TriggerKind,
    /// Trigger applications by stable id.
    #[serde(default)]
    pub apps: Vec<String>,
}

/// A configurable ducking profile.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DuckingProfile {
    /// Stable profile id.
    pub id: String,
    /// User-facing name.
    pub name: String,
    /// Optional description.
    #[serde(default)]
    pub description: String,
    /// Whether the profile may run at all.
    #[serde(default = "default_true")]
    pub enabled: bool,
    /// Which applications activate the profile.
    #[serde(default)]
    pub trigger: TriggerConfig,
    /// Profile-wide default reduction in percent, used when an application has
    /// no individual rule.
    #[serde(default = "default_reduction_percent")]
    pub default_reduction_percent: f32,
    /// Per-application rules.
    #[serde(default)]
    pub rules: Vec<ApplicationRule>,
    /// Creation time (milliseconds since the epoch).
    #[serde(default)]
    pub created_at: u64,
    /// Last modification time (milliseconds since the epoch).
    #[serde(default)]
    pub modified_at: u64,
}

impl DuckingProfile {
    /// A minimal profile with sane defaults.
    pub fn new(id: impl Into<String>, name: impl Into<String>) -> Self {
        let now = now_ms();
        DuckingProfile {
            id: id.into(),
            name: name.into(),
            description: String::new(),
            enabled: true,
            trigger: TriggerConfig::default(),
            default_reduction_percent: default_reduction_percent(),
            rules: Vec::new(),
            created_at: now,
            modified_at: now,
        }
    }

    /// The reduction percentage that applies to `process`: `Some(percent)` to
    /// lower it, `None` to leave it untouched.
    fn reduction_for(&self, process: &AudioProcess) -> Option<f32> {
        match self.rules.iter().find(|rule| matches_app(&rule.app_id, process)) {
            Some(rule) if rule.enabled => match rule.mode {
                DuckMode::Exclude => None,
                DuckMode::Inherit => Some(self.default_reduction_percent.clamp(0.0, 100.0)),
                DuckMode::Custom { percent } => Some(percent.clamp(0.0, 100.0)),
            },
            // No rule, or a disabled rule: fall back to the profile default.
            _ => Some(self.default_reduction_percent.clamp(0.0, 100.0)),
        }
    }

    /// Whether `process` activates this profile.
    fn triggered_by(&self, process: &AudioProcess) -> bool {
        self.trigger
            .apps
            .iter()
            .any(|app| matches_app(app, process))
    }
}

/// One known application in the persistent registry.
///
/// The registry is deliberately independent of the live audio-session list: an
/// application stays listed — with its name and icon — even while it is closed
/// or silent, so a profile that references it never loses its entry.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RegistryEntry {
    /// Stable application id.
    pub app_id: String,
    /// Display name, resolved independently of the audio session.
    pub name: String,
    /// Icon as a `data:` URI, when one could be resolved.
    #[serde(default)]
    pub icon: Option<String>,
    /// When the entry was added (milliseconds since the epoch).
    #[serde(default)]
    pub added_at: u64,
}

/// Persisted ducking configuration.
///
/// The two `master_enabled` and `grace_period_seconds` fields are the top-level
/// controls; `registry` and `profiles` carry the user's configured data. The
/// `legacy_*` fields only exist to read a file written before profiles existed
/// and are never written back.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DuckingConfig {
    /// Master switch: the single top-level authority. When off, every ducking
    /// activity stops and all lowered volumes are restored, but the profiles and
    /// the registry stay exactly as they are.
    #[serde(default)]
    pub master_enabled: bool,
    /// Grace period in seconds before an inactive profile binding is released.
    #[serde(default = "default_grace_period_seconds")]
    pub grace_period_seconds: f32,
    /// Known applications.
    #[serde(default)]
    pub registry: Vec<RegistryEntry>,
    /// Configured profiles.
    #[serde(default)]
    pub profiles: Vec<DuckingProfile>,

    // One-time migration from the pre-profile format. Never serialised.
    #[serde(rename = "enabled", default, skip_serializing)]
    legacy_enabled: Option<bool>,
    #[serde(rename = "level", default, skip_serializing)]
    legacy_level: Option<f32>,
    #[serde(rename = "apps", default, skip_serializing)]
    legacy_apps: Option<Vec<String>>,
}

impl Default for DuckingConfig {
    fn default() -> Self {
        DuckingConfig {
            master_enabled: false,
            grace_period_seconds: default_grace_period_seconds(),
            registry: Vec::new(),
            profiles: Vec::new(),
            legacy_enabled: None,
            legacy_level: None,
            legacy_apps: None,
        }
    }
}

impl DuckingConfig {
    /// Bring a configuration written before the profile system into the new
    /// shape, so the user's previous call-ducking settings survive the update.
    ///
    /// The old single switch becomes the master switch and the old call
    /// application list becomes one "Communication" profile. The old absolute
    /// level becomes a reduction percentage, because the two describe the same
    /// thing from opposite ends: a target of 20 % means an 80 % reduction.
    pub fn migrate_legacy(&mut self) {
        let Some(enabled) = self.legacy_enabled.take() else {
            return;
        };
        let level = self.legacy_level.take();
        let apps = self.legacy_apps.take().unwrap_or_default();

        // Only seed the profile once. A file that already carries profiles has
        // been migrated or configured already.
        if self.profiles.is_empty() {
            let reduction = ((1.0 - level.unwrap_or(0.2).clamp(0.0, 1.0)) * 100.0).clamp(0.0, 100.0);
            let now = now_ms();
            for app in &apps {
                if !self.registry.iter().any(|entry| entry.app_id == *app) {
                    self.registry.push(RegistryEntry {
                        app_id: app.clone(),
                        name: app.clone(),
                        icon: None,
                        added_at: now,
                    });
                }
            }
            let mut profile = DuckingProfile::new("communication", "Communication");
            profile.trigger = TriggerConfig {
                kind: TriggerKind::Call,
                apps,
            };
            profile.default_reduction_percent = reduction;
            profile.created_at = now;
            profile.modified_at = now;
            self.profiles.push(profile);
        }

        self.master_enabled = enabled;
    }

    /// Look up a profile by id.
    pub fn profile(&self, id: &str) -> Option<&DuckingProfile> {
        self.profiles.iter().find(|profile| profile.id == id)
    }
}

/// Whether an application id (as stored in a profile or the registry) matches a
/// discovered process.
///
/// Matching prefers the verified native application id, which survives an
/// update, and accepts the derived application id as a fallback.
fn matches_app(app: &str, process: &AudioProcess) -> bool {
    process.native_app_id.as_deref() == Some(app) || process.id == app
}

// ---------------------------------------------------------------------------
// Runtime engine
// ---------------------------------------------------------------------------

/// What the engine remembers about one lowered application.
#[derive(Debug, Clone, Copy)]
struct DuckEntry {
    /// The application's volume before the engine lowered it. This is the stable
    /// base every reduction is computed from, so reductions never stack.
    base: f32,
    /// The value the engine last wrote, used to notice external changes.
    applied: f32,
}

/// The profile currently locked in, and the trigger application that caused it.
#[derive(Debug, Clone)]
struct Binding {
    profile_id: String,
    trigger_app_id: String,
    /// When the trigger last showed activity.
    last_active_ms: u64,
    /// True while the trigger is observed quiet but the binding is still being
    /// held through the grace period.
    in_grace: bool,
}

/// The engine's public view of what it is doing, for the status display.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct DuckingStatus {
    /// Whether the master switch is on.
    pub master_enabled: bool,
    /// The active profile's id, if one is bound.
    pub active_profile_id: Option<String>,
    /// The active profile's name, if one is bound.
    pub active_profile_name: Option<String>,
    /// The trigger application that selected the active profile, if any.
    pub trigger_app_id: Option<String>,
    /// Whether the active profile is currently holding through its grace period.
    pub in_grace: bool,
}

/// The single ducking state machine.
///
/// One instance lives in the host. It is the only component that changes
/// volumes for the feature, so no two profiles can act on the same application
/// independently.
#[derive(Debug, Default)]
pub struct DuckingEngine {
    /// Applications currently lowered, mapped to their entries.
    lowered: HashMap<String, DuckEntry>,
    /// The locked-in profile binding, if any.
    binding: Option<Binding>,
}

impl DuckingEngine {
    /// A fresh engine that has lowered nothing.
    pub fn new() -> Self {
        DuckingEngine::default()
    }

    /// Run one decision cycle.
    ///
    /// `processes` is the current set of visible applications, `levels` maps an
    /// application id to a measured peak level where the platform offers one
    /// (an empty map is fine). Returns the volume writes to apply; the engine's
    /// internal state is updated in place.
    pub fn step(
        &mut self,
        config: &DuckingConfig,
        processes: &[AudioProcess],
        levels: &HashMap<String, f32>,
        now: u64,
    ) -> Vec<(String, f32)> {
        if !config.master_enabled {
            // Master off: stop everything and restore, but keep no binding, so
            // switching back on re-evaluates the situation from scratch. The
            // profiles and the registry live in `config` and are untouched.
            self.binding = None;
            return self.release_all();
        }

        self.update_binding(config, processes, levels, now);

        match self.binding.as_ref().and_then(|binding| {
            config
                .profiles
                .iter()
                .find(|profile| profile.id == binding.profile_id && profile.enabled)
        }) {
            Some(profile) => self.duck_for_profile(profile, processes),
            None => {
                // The bound profile disappeared or was disabled: release.
                self.binding = None;
                self.release_all()
            }
        }
    }

    /// The engine's current status for `config`.
    pub fn status(&self, config: &DuckingConfig) -> DuckingStatus {
        let binding = self.binding.as_ref();
        let profile = binding.and_then(|binding| config.profile(&binding.profile_id));
        DuckingStatus {
            master_enabled: config.master_enabled,
            active_profile_id: profile.map(|profile| profile.id.clone()),
            active_profile_name: profile.map(|profile| profile.name.clone()),
            trigger_app_id: binding.map(|binding| binding.trigger_app_id.clone()),
            in_grace: binding.map(|binding| binding.in_grace).unwrap_or(false),
        }
    }

    /// Validate the current binding, release it after the grace period, or pick
    /// a new profile when nothing is bound.
    fn update_binding(
        &mut self,
        config: &DuckingConfig,
        processes: &[AudioProcess],
        levels: &HashMap<String, f32>,
        now: u64,
    ) {
        if let Some(binding) = self.binding.as_mut() {
            let active = processes
                .iter()
                .any(|process| process.is_outputting && matches_app(&binding.trigger_app_id, process));

            if active {
                binding.last_active_ms = now;
                binding.in_grace = false;
                return;
            }

            // The trigger went quiet: hold through the grace period measured
            // from the last time it was actually active, so a short silence does
            // not tear the profile down and a long gap releases it promptly.
            binding.in_grace = true;
            let grace_ms = seconds_to_ms(config.grace_period_seconds);
            if now.saturating_sub(binding.last_active_ms) < grace_ms {
                return;
            }
            self.binding = None;
        }

        self.select(config, processes, levels, now);
    }

    /// Choose the profile to bind when nothing is bound.
    ///
    /// There is no fixed application priority: among every enabled profile whose
    /// trigger is active, the loudest trigger application wins. Ties break on
    /// application id then profile id, so the result is deterministic.
    fn select(
        &mut self,
        config: &DuckingConfig,
        processes: &[AudioProcess],
        levels: &HashMap<String, f32>,
        now: u64,
    ) {
        let mut best: Option<(&DuckingProfile, &AudioProcess, f32)> = None;

        for profile in config
            .profiles
            .iter()
            .filter(|profile| profile.enabled && !profile.trigger.apps.is_empty())
        {
            for process in processes.iter().filter(|process| process.is_outputting) {
                if !profile.triggered_by(process) {
                    continue;
                }
                let score = loudness(process, levels);
                let better = match best {
                    None => true,
                    Some((best_profile, best_process, best_score)) => {
                        score > best_score
                            || (score == best_score
                                && (process.id.as_str(), profile.id.as_str())
                                    < (best_process.id.as_str(), best_profile.id.as_str()))
                    }
                };
                if better {
                    best = Some((profile, process, score));
                }
            }
        }

        if let Some((profile, process, _)) = best {
            self.binding = Some(Binding {
                profile_id: profile.id.clone(),
                trigger_app_id: process.id.clone(),
                last_active_ms: now,
                in_grace: false,
            });
        }
    }

    /// Compute the volume writes for the bound profile and update the lowered
    /// set. Applications that were lowered but are no longer targets of the
    /// active profile — because the profile switched or a rule changed — are
    /// restored in the same pass, so a switch carries no leftover ducking.
    fn duck_for_profile(
        &mut self,
        profile: &DuckingProfile,
        processes: &[AudioProcess],
    ) -> Vec<(String, f32)> {
        let mut next: HashMap<String, DuckEntry> = HashMap::new();
        let mut writes: Vec<(String, f32)> = Vec::new();

        for process in processes {
            // The trigger applications cause the profile; they are never lowered.
            if profile.triggered_by(process) {
                continue;
            }
            let previous = self.lowered.get(&process.id).copied();
            if !process.is_outputting && previous.is_none() {
                continue;
            }
            let Some(percent) = profile.reduction_for(process) else {
                continue;
            };
            let Some(current) = process.volume else {
                // No controllable volume: remember the base so a later restore
                // can still happen, but write nothing.
                if let Some(entry) = previous {
                    next.insert(process.id.clone(), entry);
                }
                continue;
            };

            // The base is the value the application had before the engine
            // touched it. If the application is no longer at the value the
            // engine last wrote, the user or the OS changed it, so the base is
            // re-anchored to honour that external change.
            let base = match previous {
                Some(entry) if (current - entry.applied).abs() > 0.01 => current,
                Some(entry) => entry.base,
                None => current,
            };
            let target = (base * (1.0 - percent / 100.0)).clamp(0.0, 1.0);
            if (current - target).abs() > 0.005 {
                writes.push((process.id.clone(), target));
            }
            next.insert(
                process.id.clone(),
                DuckEntry {
                    base,
                    applied: target,
                },
            );
        }

        for (id, entry) in &self.lowered {
            if !next.contains_key(id) {
                writes.push((id.clone(), entry.base));
            }
        }

        self.lowered = next;
        writes
    }

    /// Restore every lowered application to its base volume and clear the state.
    fn release_all(&mut self) -> Vec<(String, f32)> {
        if self.lowered.is_empty() {
            return Vec::new();
        }
        self.lowered
            .drain()
            .map(|(id, entry)| (id, entry.base))
            .collect()
    }
}

/// Activity strength of an application: the measured peak when the platform
/// offers one, otherwise the volume the engine can see, so a host without live
/// metering (Linux) still ranks triggers.
fn loudness(process: &AudioProcess, levels: &HashMap<String, f32>) -> f32 {
    match levels.get(&process.id).copied() {
        Some(level) if level > 0.0 => level,
        _ => process.volume.unwrap_or(0.0),
    }
}

/// Convert a seconds value to milliseconds, clamping negatives to zero.
fn seconds_to_ms(seconds: f32) -> u64 {
    (seconds.max(0.0) * 1000.0) as u64
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::types::Platform;

    /// Process value for the engine tests: only the fields the engine reads are
    /// meaningful, everything else is inert.
    fn process(id: &str, outputting: bool, volume: Option<f32>) -> AudioProcess {
        AudioProcess {
            id: id.to_string(),
            name: id.to_string(),
            pid: None,
            bundle_id: None,
            is_outputting: outputting,
            volume,
            muted: None,
            kind: Default::default(),
            executable: None,
            icon: None,
            platform: Platform::Unknown,
            native_app_id: Some(id.to_string()),
            process_ids: Vec::new(),
            session_ids: Vec::new(),
        }
    }

    /// A profile whose trigger is `apps` and whose default reduction is
    /// `percent`.
    fn profile(id: &str, apps: &[&str], percent: f32) -> DuckingProfile {
        let mut profile = DuckingProfile::new(id, id);
        profile.trigger = TriggerConfig {
            kind: TriggerKind::Call,
            apps: apps.iter().map(|app| app.to_string()).collect(),
        };
        profile.default_reduction_percent = percent;
        profile
    }

    /// Master on, a five second grace period and the given profiles.
    fn config(profiles: Vec<DuckingProfile>) -> DuckingConfig {
        DuckingConfig {
            master_enabled: true,
            grace_period_seconds: 5.0,
            registry: Vec::new(),
            profiles,
            ..DuckingConfig::default()
        }
    }

    #[test]
    fn lowers_other_apps_while_the_trigger_outputs() {
        let cfg = config(vec![profile("communication", &["call"], 80.0)]);
        let procs = vec![
            process("call", true, Some(1.0)),
            process("music", true, Some(0.8)),
        ];
        let mut engine = DuckingEngine::new();
        let writes = engine.step(&cfg, &procs, &HashMap::new(), 0);
        // 0.8 * (1 - 0.80) = 0.16
        assert_eq!(writes, vec![("music".to_string(), 0.16)]);
    }

    #[test]
    fn master_off_restores_and_stays_quiet() {
        let mut cfg = config(vec![profile("communication", &["call"], 80.0)]);
        let procs = vec![
            process("call", true, Some(1.0)),
            process("music", true, Some(0.8)),
        ];
        let mut engine = DuckingEngine::new();
        engine.step(&cfg, &procs, &HashMap::new(), 0);

        cfg.master_enabled = false;
        let writes = engine.step(&cfg, &procs, &HashMap::new(), 1);
        assert_eq!(writes, vec![("music".to_string(), 0.8)]);
        // Nothing is bound while the master is off.
        assert!(engine.status(&cfg).active_profile_id.is_none());
        // A second cycle writes nothing.
        assert!(engine.step(&cfg, &procs, &HashMap::new(), 2).is_empty());
    }

    #[test]
    fn reduction_is_never_cumulative() {
        let cfg = config(vec![profile("communication", &["call"], 25.0)]);
        let mut engine = DuckingEngine::new();
        // First pass: 0.8 -> 0.6.
        let first = vec![process("call", true, Some(1.0)), process("music", true, Some(0.8))];
        assert_eq!(
            engine.step(&cfg, &first, &HashMap::new(), 0),
            vec![("music".to_string(), 0.6)]
        );
        // The next snapshot reports the ducked value. The base stays the original
        // 0.8, so the engine writes nothing and the reduction never stacks.
        let ducked = vec![process("call", true, Some(1.0)), process("music", true, Some(0.6))];
        assert!(engine.step(&cfg, &ducked, &HashMap::new(), 1).is_empty());
    }

    #[test]
    fn external_volume_change_is_honoured_on_restore() {
        let mut cfg = config(vec![profile("communication", &["call"], 50.0)]);
        let mut engine = DuckingEngine::new();

        let ducked = vec![
            process("call", true, Some(1.0)),
            process("music", true, Some(0.8)),
        ];
        assert_eq!(
            engine.step(&cfg, &ducked, &HashMap::new(), 0),
            vec![("music".to_string(), 0.4)]
        );

        // The user raises the volume while ducking is active. The base is
        // re-anchored so the new value is respected.
        let changed = vec![
            process("call", true, Some(1.0)),
            process("music", true, Some(1.0)),
        ];
        assert_eq!(
            engine.step(&cfg, &changed, &HashMap::new(), 1),
            vec![("music".to_string(), 0.5)]
        );

        // When the call ends, the re-anchored base is restored, not the stale
        // original 0.8.
        cfg.master_enabled = false;
        assert_eq!(
            engine.step(&cfg, &changed, &HashMap::new(), 2),
            vec![("music".to_string(), 1.0)]
        );
    }

    #[test]
    fn excluded_apps_are_left_untouched() {
        let mut prof = profile("communication", &["call"], 80.0);
        prof.rules.push(ApplicationRule {
            app_id: "discord".into(),
            enabled: true,
            mode: DuckMode::Exclude,
        });
        let cfg = config(vec![prof]);
        let procs = vec![
            process("call", true, Some(1.0)),
            process("discord", true, Some(0.9)),
            process("music", true, Some(0.8)),
        ];
        let mut engine = DuckingEngine::new();
        let writes = engine.step(&cfg, &procs, &HashMap::new(), 0);
        assert_eq!(writes, vec![("music".to_string(), 0.16)]);
    }

    #[test]
    fn loudest_trigger_wins_the_initial_selection() {
        let cfg = config(vec![
            profile("gaming", &["game"], 50.0),
            profile("communication", &["call"], 50.0),
        ]);
        let procs = vec![
            process("call", true, Some(0.3)),
            process("game", true, Some(0.9)),
            process("music", true, Some(0.8)),
        ];
        let levels = HashMap::from([("call".to_string(), 0.2), ("game".to_string(), 0.7)]);
        let mut engine = DuckingEngine::new();
        engine.step(&cfg, &procs, &levels, 0);
        assert_eq!(engine.status(&cfg).active_profile_id.as_deref(), Some("gaming"));
    }

    #[test]
    fn selection_is_locked_until_released() {
        let cfg = config(vec![
            profile("gaming", &["game"], 50.0),
            profile("communication", &["call"], 50.0),
        ]);
        let mut engine = DuckingEngine::new();

        let first = vec![
            process("call", true, Some(0.9)),
            process("game", true, Some(0.2)),
        ];
        engine.step(&cfg, &first, &HashMap::new(), 0);
        assert_eq!(
            engine.status(&cfg).active_profile_id.as_deref(),
            Some("communication")
        );

        // The game becomes louder, but the binding stays locked.
        let louder_game = vec![
            process("call", true, Some(0.9)),
            process("game", true, Some(1.0)),
        ];
        engine.step(&cfg, &louder_game, &HashMap::new(), 1_000);
        assert_eq!(
            engine.status(&cfg).active_profile_id.as_deref(),
            Some("communication")
        );
    }

    #[test]
    fn short_silence_holds_the_profile_through_the_grace_period() {
        let cfg = config(vec![profile("communication", &["call"], 50.0)]);
        let mut engine = DuckingEngine::new();

        let active = vec![process("call", true, Some(1.0)), process("music", true, Some(0.8))];
        engine.step(&cfg, &active, &HashMap::new(), 0);

        // The call goes quiet: the profile stays bound (grace), and the music
        // is not restored yet.
        let quiet = vec![process("call", false, Some(1.0)), process("music", true, Some(0.4))];
        assert!(engine.step(&cfg, &quiet, &HashMap::new(), 1_000).is_empty());
        assert!(engine.status(&cfg).in_grace);

        // Audio returns within the grace period: the same profile stays active.
        engine.step(&cfg, &active, &HashMap::new(), 2_000);
        assert!(!engine.status(&cfg).in_grace);
        assert_eq!(
            engine.status(&cfg).active_profile_id.as_deref(),
            Some("communication")
        );
    }

    #[test]
    fn profile_is_released_after_the_grace_period() {
        let cfg = config(vec![profile("communication", &["call"], 50.0)]);
        let mut engine = DuckingEngine::new();

        let active = vec![process("call", true, Some(1.0)), process("music", true, Some(0.8))];
        engine.step(&cfg, &active, &HashMap::new(), 0);

        // Six seconds after the call went quiet, the profile is released and the
        // music is restored.
        let quiet = vec![process("call", false, Some(1.0)), process("music", true, Some(0.4))];
        let writes = engine.step(&cfg, &quiet, &HashMap::new(), 6_000);
        assert_eq!(writes, vec![("music".to_string(), 0.8)]);
        assert!(engine.status(&cfg).active_profile_id.is_none());
    }

    #[test]
    fn switching_profile_restores_apps_the_new_profile_no_longer_targets() {
        let mut gaming = profile("gaming", &["game"], 50.0);
        // The game profile leaves music alone, so the music lowered by the call
        // profile must come back up when the call ends.
        gaming.rules.push(ApplicationRule {
            app_id: "music".into(),
            enabled: true,
            mode: DuckMode::Exclude,
        });
        let cfg = config(vec![profile("communication", &["call"], 50.0), gaming]);
        let mut engine = DuckingEngine::new();

        // A call lowers the music.
        let call = vec![process("call", true, Some(1.0)), process("music", true, Some(0.8))];
        engine.step(&cfg, &call, &HashMap::new(), 0);

        // The call ends, the game takes over. The music must come back up even
        // though the profile switched — it is simply restored first.
        let call_gone = vec![
            process("call", false, Some(1.0)),
            process("game", true, Some(1.0)),
            process("music", true, Some(0.4)),
        ];
        let writes = engine.step(&cfg, &call_gone, &HashMap::new(), 10_000);
        // The music is restored to its base while the game profile takes over.
        assert!(writes.contains(&("music".to_string(), 0.8)));
    }

    #[test]
    fn migrate_legacy_builds_a_communication_profile() {
        let mut ducking: DuckingConfig = serde_json::from_str(
            r#"{ "enabled": true, "level": 0.25, "apps": ["com.example.call"] }"#,
        )
        .expect("legacy config parses");
        ducking.migrate_legacy();

        assert!(ducking.master_enabled);
        assert_eq!(ducking.profiles.len(), 1);
        let profile = &ducking.profiles[0];
        assert_eq!(profile.trigger.apps, vec!["com.example.call".to_string()]);
        // A target level of 25 % is a 75 % reduction.
        assert!((profile.default_reduction_percent - 75.0).abs() < f32::EPSILON);

        // The legacy top-level keys are not serialised back. (A profile carries
        // its own `enabled` field, so the check is on the top-level object.)
        let value: serde_json::Value = serde_json::to_value(&ducking).expect("serialise");
        let object = value.as_object().expect("config is an object");
        assert!(!object.contains_key("enabled"));
        assert!(!object.contains_key("apps"));
        assert!(!object.contains_key("level"));
        assert!(object.contains_key("master_enabled"));
    }
}
