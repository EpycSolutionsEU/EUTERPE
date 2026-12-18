//! Platform neutral application grouping.
//!
//! # Why this module exists
//!
//! Every operating system exposes *processes* and *audio sessions*, but a user
//! thinks in terms of *applications*. A browser renders its audio in a helper,
//! a game may play through a launcher, and an Electron application spreads its
//! playback over several renderer processes. Enumerating processes 1:1 is what
//! made Safari appear twice ("Safari" and "Safari Graphics and Media") and what
//! made Windows list one mixer strip per session.
//!
//! Rather than re-implementing the same reasoning three times, each platform
//! adapter only *normalizes* what its operating system reports into
//! [`SourceRecord`] values; the single [`group`] function here turns those
//! records into [`ApplicationGroup`]s. The rules live in one place, so macOS,
//! Windows and Linux cannot drift apart.
//!
//! # Identity, not process names
//!
//! Grouping is driven by identity evidence, in a fixed and documented order:
//!
//! 1. the application a platform-verified owner is responsible for,
//! 2. the application a helper's parent process belongs to (transitively),
//! 3. the process's own verified application identity (bundle id, AppUserModelID,
//!    package family name, desktop application id),
//! 4. the installation root (an application bundle or install directory, which a
//!    helper shares with the application it belongs to),
//! 5. the executable path.
//!
//! Steps 1 and 2 apply only to a process the platform classifies as a helper; a
//! user-facing application always keeps its own identity and is never folded
//! into another application. A process *name* is never used as an identity — it
//! only ever supplies the display label — because two unrelated applications may
//! share a name while one application's processes may not. Only the last resort,
//! a record that exposes none of the evidence above, is keyed by its pid; that
//! key is explicitly documented as unstable across restarts.

use std::collections::HashMap;

use crate::audio::types::{
    AudioProcess, MeterLevel, MeterReading, MeterStatus, Platform, ProcessKind,
};

/// How a platform classifies one process toward the user.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RecordClass {
    /// A user-facing application: it owns its identity and must not be folded
    /// into another application. macOS maps AppKit's `Regular`/`Accessory`
    /// activation to this, Windows a process with its own AppUserModelID or
    /// unpackaged main executable, Linux a process matched to a desktop entry.
    Primary,
    /// A background helper, renderer, XPC service or daemon. It is folded into
    /// its owning application whenever one can be identified.
    Helper,
    /// The platform cannot classify the process; the engine falls back to the
    /// identity evidence alone.
    #[default]
    Unknown,
}

/// One operating-system level audio source, normalized by a platform adapter.
///
/// A record describes exactly one process (and, when the platform reports audio
/// per session, the session that process owns). Everything here is *evidence*;
/// none of it is a decision. The engine decides.
#[derive(Debug, Clone, Default)]
pub struct SourceRecord {
    /// Operating-system process id. Used to correlate records, never as an
    /// application identity on its own.
    pub pid: u32,
    /// Parent process id, when the platform reports one.
    pub parent_pid: Option<u32>,
    /// The process the platform holds *responsible* for this one: macOS's
    /// responsible pid, or the resolved root ancestor elsewhere. This is the
    /// verified "which application is this helper for" signal.
    pub owner_pid: Option<u32>,
    /// Verified application identity (macOS bundle id, Windows AppUserModelID or
    /// package family name, Linux desktop application id).
    pub app_identity: Option<String>,
    /// Installation root shared by an application and all of its helpers, e.g.
    /// `/Applications/Safari.app` or `C:\Program Files\Vendor\App`.
    pub install_root: Option<String>,
    /// Full executable path, a stable fallback identity.
    pub executable: Option<String>,
    /// Process name. Supplementary only; never used as an identity.
    pub process_name: Option<String>,
    /// Operating-system audio session handle, when this record describes one.
    pub session_id: Option<String>,
    /// User-facing display name the adapter already resolved, when it has one.
    pub display_name: Option<String>,
    /// Application icon as a `data:` URI, when the adapter resolved one.
    pub icon: Option<String>,
    /// True when this record currently renders audio.
    pub is_outputting: bool,
    /// Platform classification of this process.
    pub class: RecordClass,
}

/// Platform specific grouping rules, expressed as data rather than code.
///
/// Both adapters share the engine; only these three facts differ, so no platform
/// gets a private copy of the algorithm.
#[derive(Debug, Clone, Copy)]
pub struct GroupingProfile {
    /// Platform the records come from; stamped into every channel id.
    pub platform: Platform,
    /// Suffixes an operating system appends to a helper's identity, e.g. macOS
    /// builds `com.google.Chrome.helper.renderer` for a Chrome renderer. Cutting
    /// at the marker recovers the application the helper belongs to. Empty when
    /// the platform does not do this.
    pub helper_identity_markers: &'static [&'static str],
    /// Whether `owner_pid` may re-attribute a non-primary process to the
    /// application the platform says is responsible for it.
    pub follow_owner_pid: bool,
    /// Whether a helper without any identity of its own may be folded into its
    /// parent process's application.
    pub follow_parent_pid: bool,
}

impl GroupingProfile {
    /// macOS: helper bundles are marked by a suffix and the responsible-pid API
    /// identifies the owning application even when a helper is re-parented to
    /// `launchd` (WebKit XPC services are).
    pub const MACOS: GroupingProfile = GroupingProfile {
        platform: Platform::MacOs,
        helper_identity_markers: &[".helper", ".xpc", ".renderer", ".gpu"],
        follow_owner_pid: true,
        follow_parent_pid: true,
    };

    /// Windows: packaged applications share a package family name across all of
    /// their processes; unpackaged applications are known by their executable.
    /// Helper processes are recognised through the parent chain.
    pub const WINDOWS: GroupingProfile = GroupingProfile {
        platform: Platform::Windows,
        helper_identity_markers: &[],
        follow_owner_pid: true,
        follow_parent_pid: true,
    };

    /// Linux: desktop entries and Flatpak/Snap identities name the application;
    /// helper processes are recognised through the parent chain.
    pub const LINUX: GroupingProfile = GroupingProfile {
        platform: Platform::Linux,
        helper_identity_markers: &[],
        follow_owner_pid: true,
        follow_parent_pid: true,
    };
}

/// One logical application: the single mixer entry a user should see.
#[derive(Debug, Clone)]
pub struct ApplicationGroup {
    /// Stable grouping key (`app/…`, `root/…`, `exe/…` or, as a documented last
    /// resort, `pid/…`).
    pub key: String,
    /// Verified native application identity, when the group has one.
    pub native_app_id: Option<String>,
    /// Indices into the input record slice, in input order.
    pub members: Vec<usize>,
}

impl ApplicationGroup {
    /// The member that represents the application in the user interface.
    ///
    /// Preference order: a user-facing member, then a member that is producing
    /// audio, then simply the first. Picking the *primary* member matters
    /// because it carries the name and icon the user recognises.
    pub fn representative(&self, records: &[SourceRecord]) -> usize {
        self.members
            .iter()
            .copied()
            .find(|&index| records[index].class == RecordClass::Primary)
            .or_else(|| self.members.iter().copied().find(|&i| records[i].is_outputting))
            .unwrap_or(self.members[0])
    }

    /// True when the group holds a user-facing application.
    pub fn is_application(&self, records: &[SourceRecord]) -> bool {
        self.members
            .iter()
            .any(|&index| records[index].class == RecordClass::Primary)
    }

    /// True when every member is a background helper and none is user-facing.
    pub fn is_helper_only(&self, records: &[SourceRecord]) -> bool {
        self.members
            .iter()
            .all(|&index| records[index].class == RecordClass::Helper)
    }

    /// True when any member currently renders audio.
    pub fn is_outputting(&self, records: &[SourceRecord]) -> bool {
        self.members.iter().any(|&index| records[index].is_outputting)
    }

    /// The stable channel id for this application on its platform.
    ///
    /// Built from the grouping key, so it survives every helper appearing and
    /// disappearing: only a record with no identity at all falls back to a pid.
    pub fn channel_id(&self, platform: Platform) -> String {
        format!("{}:{}", platform.as_str(), self.key)
    }

    /// Fold the per-member meter readings of this application into one reading.
    pub fn combine(&self, readings: &[MeterReading]) -> MeterReading {
        combine_readings(readings)
    }
}

/// Group normalized platform records into logical applications.
///
/// The function is pure: running it again after a process was created or
/// destroyed yields the new membership without any state to invalidate, and a
/// group whose members all exited simply stops being returned. Membership is
/// therefore always current, and one process leaving never removes another
/// application or another member of the same application.
pub fn group(records: &[SourceRecord], profile: &GroupingProfile) -> Vec<ApplicationGroup> {
    let by_pid: HashMap<u32, usize> = records
        .iter()
        .enumerate()
        .filter(|(_, record)| record.pid != 0)
        .map(|(index, record)| (record.pid, index))
        .collect();

    // An installation root that belongs to a known application lets a helper
    // which exposes no identity of its own land in that application instead of
    // opening a second strip keyed by a bare path.
    let identity_by_root = identity_by_root(records, profile);

    // Resolve each record's own key once; the owner/parent resolution reuses it.
    let own: Vec<Option<String>> = records
        .iter()
        .map(|record| own_key(record, profile, &identity_by_root))
        .collect();

    let mut groups: Vec<ApplicationGroup> = Vec::new();
    let mut slots: HashMap<String, usize> = HashMap::new();

    for index in 0..records.len() {
        let key = resolve(index, records, &by_pid, &own, profile);
        match slots.get(&key) {
            Some(&slot) => groups[slot].members.push(index),
            None => {
                slots.insert(key.clone(), groups.len());
                groups.push(ApplicationGroup {
                    key,
                    native_app_id: None,
                    members: vec![index],
                });
            }
        }
    }

    // The native identity is a property of the application, not of the record
    // that happened to be enumerated first. When the group was keyed by an
    // application identity (the common case) that identity is authoritative;
    // otherwise the representative member's own identity is the best evidence.
    for application in &mut groups {
        let representative = application.representative(records);
        application.native_app_id = match application.key.strip_prefix("app/") {
            Some(identity) => Some(identity.to_string()),
            None => records[representative].app_identity.clone(),
        };
    }

    groups
}

/// Map every installation root that belongs to a verified application onto that
/// application's key.
fn identity_by_root(
    records: &[SourceRecord],
    profile: &GroupingProfile,
) -> HashMap<String, String> {
    let mut map = HashMap::new();
    for record in records {
        let (Some(identity), Some(root)) = (record.app_identity.as_deref(), record.install_root.as_deref())
        else {
            continue;
        };
        let normalized = owning_identity(identity, profile.helper_identity_markers);
        let root = normalize_path(root);
        if !normalized.is_empty() && !root.is_empty() {
            map.entry(root)
                .or_insert_with(|| format!("app/{normalized}"));
        }
    }
    map
}

/// Build the wire-level [`AudioProcess`] for one logical application.
///
/// Shared by every platform adapter so macOS, Windows and Linux cannot drift:
/// the id is the stable channel id, the name and icon come from the
/// representative member (a user-facing process whenever the group has one) and
/// the underlying pids and sessions are carried along for the detail view.
///
/// Live volume and mute are deliberately left unset: on some platforms they are
/// a session property rather than an application property, so the adapter that
/// really controls them attaches them afterwards.
pub fn to_audio_process(
    application: &ApplicationGroup,
    records: &[SourceRecord],
    platform: Platform,
) -> AudioProcess {
    let representative = application.representative(records);
    let record = &records[representative];

    // Process names are only ever a display fallback; they never decide which
    // application a source is.
    let name = record
        .display_name
        .clone()
        .filter(|name| !name.is_empty())
        .or_else(|| record.process_name.clone().filter(|name| !name.is_empty()))
        .or_else(|| application.native_app_id.clone())
        .unwrap_or_else(|| format!("pid {}", record.pid));

    AudioProcess {
        id: application.channel_id(platform),
        name,
        pid: Some(record.pid),
        bundle_id: application.native_app_id.clone(),
        is_outputting: application.is_outputting(records),
        volume: None,
        muted: None,
        kind: if application.is_application(records) {
            ProcessKind::Application
        } else {
            ProcessKind::Helper
        },
        executable: record.executable.clone(),
        icon: record.icon.clone(),
        platform,
        native_app_id: application.native_app_id.clone(),
        process_ids: application
            .members
            .iter()
            .map(|&index| records[index].pid)
            .collect(),
        session_ids: application
            .members
            .iter()
            .filter_map(|&index| records[index].session_id.clone())
            .collect(),
    }
}

/// The maximum number of relationship hops before a chain is treated as
/// malformed. Real process trees are shallow; the bound exists purely so a
/// corrupt or hostile tree cannot make resolution loop.
const MAX_HOPS: usize = 64;

/// Resolve the grouping key of one record by walking verified relationships.
///
/// A helper is folded into the application it belongs to by following its
/// verified owner, and failing that its parent, transitively — so a helper of a
/// helper still reaches the top application and a multi-level process tree
/// cannot split into a stray strip. The walk stops at the first record that
/// carries no further verified relationship; that record's own identity (or, as
/// a last resort, its pid) becomes the key.
///
/// The walk is bounded and cycle safe. A malformed tree whose relationships
/// point back into the chain the walk already visited cannot loop forever: such
/// a record keeps its own identity instead of being merged with an unrelated
/// one, so a cycle never invents an application.
fn resolve(
    index: usize,
    records: &[SourceRecord],
    by_pid: &HashMap<u32, usize>,
    own: &[Option<String>],
    profile: &GroupingProfile,
) -> String {
    let mut visited: Vec<usize> = Vec::with_capacity(4);
    let mut current = index;
    loop {
        if visited.contains(&current) || visited.len() >= MAX_HOPS {
            // A cycle (or an implausibly deep chain): no verified application
            // can be reached, so the starting record stands alone.
            return standalone_key(&records[index], own, index);
        }
        visited.push(current);
        match link(current, records, by_pid, profile) {
            // Follow the relationship to its owner/parent.
            Some(next) => current = next,
            // The chain ends at a record that owns its identity.
            None => return standalone_key(&records[current], own, current),
        }
    }
}

/// The next record a process should be folded into, if any.
///
/// A non-primary process that a platform-verified *owner* is responsible for
/// follows that owner. This is what folds Safari's "Safari Graphics and Media"
/// WebKit helper into Safari even though the helper is re-parented to `launchd`.
/// A process the platform classified as a helper that carries no owner follows
/// its *parent*, so a helper is never a user source on its own. A primary,
/// user-facing process never follows anything: an application started from a
/// launcher must not be swallowed by the launcher.
fn link(
    index: usize,
    records: &[SourceRecord],
    by_pid: &HashMap<u32, usize>,
    profile: &GroupingProfile,
) -> Option<usize> {
    let record = &records[index];
    let follow = |pid: Option<u32>| {
        pid.and_then(|pid| by_pid.get(&pid).copied())
            .filter(|&slot| slot != index)
    };
    if profile.follow_owner_pid && record.class != RecordClass::Primary {
        if let Some(slot) = follow(record.owner_pid) {
            return Some(slot);
        }
    }
    if profile.follow_parent_pid && record.class == RecordClass::Helper {
        if let Some(slot) = follow(record.parent_pid) {
            return Some(slot);
        }
    }
    None
}

/// The key a record falls back to when no verified relationship applies: its own
/// identity, or, as a documented last resort, its pid.
///
/// The pid fallback is unstable across restarts and only ever applies to a
/// process that exposed no bundle id, no installation root and no executable.
fn standalone_key(record: &SourceRecord, own: &[Option<String>], index: usize) -> String {
    own[index]
        .clone()
        .unwrap_or_else(|| format!("pid/{}", record.pid))
}

/// The key derived from a record's own evidence, ignoring its neighbours.
fn own_key(
    record: &SourceRecord,
    profile: &GroupingProfile,
    identity_by_root: &HashMap<String, String>,
) -> Option<String> {
    if let Some(identity) = record.app_identity.as_deref() {
        let normalized = owning_identity(identity, profile.helper_identity_markers);
        if !normalized.is_empty() {
            return Some(format!("app/{normalized}"));
        }
    }
    if let Some(root) = record.install_root.as_deref() {
        let normalized = normalize_path(root);
        if !normalized.is_empty() {
            // A helper that shares an installation root with a verified
            // application belongs to that application, not to a bare path.
            if let Some(key) = identity_by_root.get(&normalized) {
                return Some(key.clone());
            }
            return Some(format!("root/{normalized}"));
        }
    }
    if let Some(executable) = record.executable.as_deref() {
        let normalized = normalize_path(executable);
        if !normalized.is_empty() {
            return Some(format!("exe/{normalized}"));
        }
    }
    None
}

/// Collapse a helper identity onto the application identity it belongs to.
///
/// macOS builds helper identities by appending a marker to the parent identity,
/// e.g. `com.google.Chrome.helper.renderer`. Cutting at the marker recovers the
/// application. An identity without a marker is returned unchanged, so applying
/// this to every identity is safe. A marker only counts at a boundary, so
/// `com.nvidia.gpudriver` is not mistaken for a `.gpu` helper.
pub fn owning_identity(identity: &str, markers: &[&str]) -> String {
    let trimmed = identity.trim();
    if trimmed.is_empty() || markers.is_empty() {
        return trimmed.to_string();
    }
    let lower = trimmed.to_ascii_lowercase();
    let mut cut = lower.len();
    for marker in markers {
        let marker = marker.to_ascii_lowercase();
        let mut from = 0;
        while let Some(offset) = lower[from..].find(&marker) {
            let index = from + offset;
            let after = index + marker.len();
            let at_boundary = after == lower.len()
                || lower[after..].starts_with(['.', '-', '_', '/']);
            if at_boundary {
                cut = cut.min(index);
                break;
            }
            from = index + 1;
        }
    }
    trimmed[..cut].to_string()
}

/// Normalize a path so the same application always produces the same key.
///
/// Separators are unified and case is folded: Windows paths are
/// case-insensitive and macOS's default volume is too, and the same application
/// must not split into two strips because one process reported `Program Files`
/// and another `program files`.
pub fn normalize_path(path: &str) -> String {
    let unified = path.trim().replace('\\', "/");
    let trimmed = unified.trim_end_matches('/');
    trimmed.to_ascii_lowercase()
}

/// Combine the per-member readings of one application into a single reading.
///
/// The result is the *maximum* per component, never a sum. Summing would invent
/// a level no single signal has; the members are independent signals of unknown
/// phase, so an energy-based sum would over-report as well. Taking the maximum
/// also guarantees that the same signal is never counted twice, because every
/// operating-system process appears in exactly one record.
///
/// When no member produced a level, the most user-actionable reason is kept, so
/// a missing permission is not hidden behind a generic "unavailable".
pub fn combine_readings(readings: &[MeterReading]) -> MeterReading {
    let mut acc: Option<MeterLevel> = None;
    for reading in readings {
        if let Some(level) = reading.level {
            acc = Some(match acc {
                Some(current) => MeterLevel {
                    peak: current.peak.max(level.peak),
                    rms: current.rms.max(level.rms),
                },
                None => level,
            });
        }
    }
    if let Some(level) = acc {
        return MeterReading::ok(level);
    }
    let status = readings
        .iter()
        .map(|reading| reading.status)
        .min_by_key(|status| status_rank(*status))
        .unwrap_or(MeterStatus::Unsupported);
    MeterReading::status(status)
}

/// Lower rank wins when no level is available.
fn status_rank(status: MeterStatus) -> u8 {
    match status {
        MeterStatus::Ok => 0,
        MeterStatus::NoPermission => 1,
        MeterStatus::Unavailable => 2,
        MeterStatus::Error => 3,
        MeterStatus::Unsupported => 4,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Build a record with the fields a test cares about.
    fn record(pid: u32) -> SourceRecord {
        SourceRecord {
            pid,
            ..SourceRecord::default()
        }
    }

    fn ids(applications: &[ApplicationGroup]) -> Vec<String> {
        let mut ids: Vec<String> =
            applications.iter().map(|a| a.key.clone()).collect();
        ids.sort();
        ids
    }

    /// Safari plus the WebKit helper CoreAudio reports as its own bundle.
    ///
    /// This is the reported bug: the helper is re-parented to `launchd` (ppid 1)
    /// and carries the bundle id `com.apple.WebKit.GPU`, which is not a suffix of
    /// `com.apple.Safari`. Only the responsible-pid relationship binds them.
    #[test]
    fn macos_responsible_pid_folds_a_webkit_helper_into_safari() {
        let records = vec![
            SourceRecord {
                pid: 100,
                app_identity: Some("com.apple.Safari".into()),
                install_root: Some("/Applications/Safari.app".into()),
                class: RecordClass::Primary,
                is_outputting: false,
                ..record(100)
            },
            SourceRecord {
                pid: 200,
                // Re-parented to launchd, so the parent chain is useless here.
                parent_pid: Some(1),
                owner_pid: Some(100),
                app_identity: Some("com.apple.WebKit.GPU".into()),
                install_root: Some("/Applications/Safari.app/Contents/XPCServices/x.xpc".into()),
                class: RecordClass::Helper,
                is_outputting: true,
                ..record(200)
            },
        ];
        let groups = group(&records, &GroupingProfile::MACOS);
        assert_eq!(groups.len(), 1, "Safari must appear exactly once");
        assert_eq!(groups[0].key, "app/com.apple.Safari");
        assert_eq!(groups[0].members.len(), 2);
        assert!(groups[0].is_application(&records));
        assert!(groups[0].is_outputting(&records));
        // The primary member represents the application, so the user sees
        // "Safari", not "Safari Graphics and Media".
        assert_eq!(groups[0].representative(&records), 0);
    }

    /// A WebKit helper that the platform could not attribute at all still lands
    /// in Safari through the shared installation root.
    #[test]
    fn macos_shared_install_root_folds_an_unattributed_helper() {
        let records = vec![
            SourceRecord {
                pid: 100,
                app_identity: Some("com.apple.Safari".into()),
                install_root: Some("/Applications/Safari.app".into()),
                class: RecordClass::Primary,
                ..record(100)
            },
            SourceRecord {
                pid: 200,
                app_identity: None,
                install_root: Some("/Applications/Safari.app".into()),
                class: RecordClass::Unknown,
                is_outputting: true,
                ..record(200)
            },
        ];
        let groups = group(&records, &GroupingProfile::MACOS);
        assert_eq!(groups.len(), 1);
        assert_eq!(groups[0].members.len(), 2);
    }

    /// Chrome renders through helpers whose identities are suffixes of the
    /// browser's, so the marker cut alone groups them.
    #[test]
    fn macos_helper_identity_markers_are_cut() {
        let records = vec![
            SourceRecord {
                pid: 10,
                app_identity: Some("com.google.Chrome".into()),
                class: RecordClass::Primary,
                ..record(10)
            },
            SourceRecord {
                pid: 11,
                app_identity: Some("com.google.Chrome.helper.renderer".into()),
                class: RecordClass::Helper,
                is_outputting: true,
                ..record(11)
            },
            SourceRecord {
                pid: 12,
                app_identity: Some("com.google.Chrome.helper.gpu".into()),
                class: RecordClass::Helper,
                ..record(12)
            },
        ];
        let groups = group(&records, &GroupingProfile::MACOS);
        assert_eq!(groups.len(), 1);
        assert_eq!(groups[0].key, "app/com.google.Chrome");
        assert_eq!(groups[0].members.len(), 3);
    }

    /// A marker inside a longer word must not truncate a legitimate identity.
    #[test]
    fn identity_markers_require_a_boundary() {
        assert_eq!(
            owning_identity("com.nvidia.gpudriver", &[".gpu"]),
            "com.nvidia.gpudriver"
        );
        assert_eq!(
            owning_identity("com.apple.WebKit.GPU", &[".gpu"]),
            "com.apple.WebKit"
        );
        assert_eq!(
            owning_identity("com.app.xrenderer", &[".renderer"]),
            "com.app.xrenderer"
        );
    }

    /// Different applications that happen to share a process name must never be
    /// merged, and a process name must never be an identity.
    #[test]
    fn similar_process_names_never_merge_applications() {
        let records = vec![
            SourceRecord {
                pid: 10,
                process_name: Some("helper".into()),
                app_identity: Some("com.vendor.One".into()),
                class: RecordClass::Primary,
                ..record(10)
            },
            SourceRecord {
                pid: 20,
                process_name: Some("helper".into()),
                app_identity: Some("com.vendor.Two".into()),
                class: RecordClass::Primary,
                ..record(20)
            },
        ];
        let groups = group(&records, &GroupingProfile::MACOS);
        assert_eq!(groups.len(), 2);

        // A record whose only evidence is a process name is not an application
        // identity, so it falls through to the documented pid fallback.
        let name_only = vec![SourceRecord {
            pid: 77,
            process_name: Some("helper".into()),
            ..record(77)
        }];
        let groups = group(&name_only, &GroupingProfile::MACOS);
        assert_eq!(groups[0].key, "pid/77");
    }

    /// Two unrelated applications with no identity at all stay separate when
    /// they run from different executables.
    #[test]
    fn distinct_executables_stay_separate() {
        let records = vec![
            SourceRecord {
                pid: 10,
                executable: Some("C:\\Games\\Alpha\\game.exe".into()),
                is_outputting: true,
                ..record(10)
            },
            SourceRecord {
                pid: 20,
                executable: Some("C:\\Games\\Beta\\game.exe".into()),
                ..record(20)
            },
        ];
        let groups = group(&records, &GroupingProfile::WINDOWS);
        assert_eq!(groups.len(), 2);
        assert_eq!(
            ids(&groups),
            vec![
                "exe/c:/games/alpha/game.exe".to_string(),
                "exe/c:/games/beta/game.exe".to_string()
            ]
        );
    }

    /// Two instances of the same executable are one application, even when the
    /// paths differ only in case or separator style.
    #[test]
    fn equivalent_executable_paths_merge() {
        let records = vec![
            SourceRecord {
                pid: 10,
                executable: Some("C:\\Apps\\Player\\player.exe".into()),
                ..record(10)
            },
            SourceRecord {
                pid: 20,
                executable: Some("c:/apps/player/player.exe".into()),
                is_outputting: true,
                ..record(20)
            },
        ];
        let groups = group(&records, &GroupingProfile::WINDOWS);
        assert_eq!(groups.len(), 1);
        assert_eq!(groups[0].members, vec![0, 1]);
    }

    /// A packaged (MSIX/UWP) application shares one package family name across
    /// all of its processes; a plain helper joins through the parent chain.
    #[test]
    fn windows_package_family_name_groups_every_process() {
        let records = vec![
            SourceRecord {
                pid: 10,
                app_identity: Some("Microsoft.ZuneMusic_8wekyb3d8bbwe".into()),
                class: RecordClass::Primary,
                ..record(10)
            },
            SourceRecord {
                pid: 11,
                app_identity: Some("Microsoft.ZuneMusic_8wekyb3d8bbwe".into()),
                class: RecordClass::Primary,
                is_outputting: true,
                ..record(11)
            },
            SourceRecord {
                pid: 12,
                parent_pid: Some(10),
                executable: Some("C:\\Program Files\\WindowsApps\\Music\\helper.exe".into()),
                class: RecordClass::Helper,
                is_outputting: true,
                ..record(12)
            },
        ];
        let groups = group(&records, &GroupingProfile::WINDOWS);
        assert_eq!(groups.len(), 1);
        assert_eq!(groups[0].key, "app/Microsoft.ZuneMusic_8wekyb3d8bbwe");
        assert_eq!(groups[0].members.len(), 3);
    }

    /// A helper without identity follows its parent, but a *primary* process
    /// never does — otherwise an application started from a launcher would be
    /// swallowed by the launcher.
    #[test]
    fn helpers_follow_their_parent_but_primary_apps_do_not() {
        let records = vec![
            SourceRecord {
                pid: 10,
                app_identity: Some("com.vendor.Launcher".into()),
                class: RecordClass::Primary,
                ..record(10)
            },
            SourceRecord {
                pid: 11,
                parent_pid: Some(10),
                class: RecordClass::Helper,
                is_outputting: true,
                ..record(11)
            },
            SourceRecord {
                pid: 12,
                parent_pid: Some(10),
                app_identity: Some("com.vendor.Game".into()),
                install_root: Some("/Applications/Game.app".into()),
                class: RecordClass::Primary,
                is_outputting: true,
                ..record(12)
            },
        ];
        let groups = group(&records, &GroupingProfile::MACOS);
        assert_eq!(groups.len(), 2);
        let launcher = groups.iter().find(|g| g.key.contains("Launcher")).unwrap();
        assert_eq!(launcher.members, vec![0, 1]);
        let game = groups.iter().find(|g| g.key.contains("Game")).unwrap();
        assert_eq!(game.members, vec![2]);
    }

    /// Membership is recomputed from scratch on every pass, so new helper
    /// processes join and dead ones disappear without disturbing the rest.
    #[test]
    fn grouping_tracks_process_lifecycle() {
        let topic = |pid: u32| SourceRecord {
            pid,
            app_identity: Some("com.spotify.client".into()),
            install_root: Some("/Applications/Spotify.app".into()),
            class: RecordClass::Primary,
            ..record(pid)
        };
        let helper = |pid: u32| SourceRecord {
            pid,
            owner_pid: Some(10),
            app_identity: Some("com.spotify.client.helper".into()),
            class: RecordClass::Helper,
            is_outputting: true,
            ..record(pid)
        };

        let before = vec![topic(10)];
        assert_eq!(group(&before, &GroupingProfile::MACOS)[0].members.len(), 1);

        let with_helper = vec![topic(10), helper(20)];
        let groups = group(&with_helper, &GroupingProfile::MACOS);
        assert_eq!(groups.len(), 1);
        assert_eq!(groups[0].members.len(), 2);

        // The helper exits; the application stays, with its identity intact.
        let after = vec![topic(10)];
        let groups = group(&after, &GroupingProfile::MACOS);
        assert_eq!(groups.len(), 1);
        assert_eq!(groups[0].key, "app/com.spotify.client");
        assert_eq!(groups[0].members, vec![0]);

        // Everything exits; nothing is left behind.
        assert!(group(&[], &GroupingProfile::MACOS).is_empty());
    }

    /// Two applications running the same executable under different identities
    /// must not merge, and pid reuse must not create a phantom application.
    #[test]
    fn identity_outranks_a_reused_pid() {
        let records = vec![
            SourceRecord {
                pid: 4242,
                app_identity: Some("com.vendor.First".into()),
                class: RecordClass::Primary,
                ..record(4242)
            },
            SourceRecord {
                pid: 4242,
                app_identity: Some("com.vendor.Second".into()),
                class: RecordClass::Primary,
                ..record(4242)
            },
        ];
        let groups = group(&records, &GroupingProfile::MACOS);
        assert_eq!(groups.len(), 2);
        assert!(groups
            .iter()
            .all(|group| group.channel_id(Platform::MacOs).starts_with("macos:app/")));
    }

    /// A channel id is built from the key, so it is stable while members churn.
    #[test]
    fn channel_ids_are_stable_across_member_churn() {
        let only_main = vec![SourceRecord {
            pid: 10,
            app_identity: Some("com.google.Chrome".into()),
            class: RecordClass::Primary,
            ..record(10)
        }];
        let with_helper = vec![
            SourceRecord {
                pid: 10,
                app_identity: Some("com.google.Chrome".into()),
                class: RecordClass::Primary,
                ..record(10)
            },
            SourceRecord {
                pid: 99,
                owner_pid: Some(10),
                app_identity: Some("com.google.Chrome.helper.renderer".into()),
                class: RecordClass::Helper,
                is_outputting: true,
                ..record(99)
            },
        ];
        let a = group(&only_main, &GroupingProfile::MACOS);
        let b = group(&with_helper, &GroupingProfile::MACOS);
        assert_eq!(
            a[0].channel_id(Platform::MacOs),
            b[0].channel_id(Platform::MacOs)
        );
        assert_eq!(a[0].channel_id(Platform::MacOs), "macos:app/com.google.Chrome");
    }

    /// Linux desktop identities group a browser the same way its bundle id does
    /// on macOS, and Flatpak/Snap identities are plain application identities.
    #[test]
    fn linux_desktop_and_sandbox_ids_group() {
        let records = vec![
            SourceRecord {
                pid: 10,
                app_identity: Some("org.mozilla.firefox".into()),
                class: RecordClass::Primary,
                ..record(10)
            },
            SourceRecord {
                pid: 11,
                parent_pid: Some(10),
                app_identity: Some("org.mozilla.firefox".into()),
                class: RecordClass::Primary,
                is_outputting: true,
                ..record(11)
            },
            SourceRecord {
                pid: 20,
                app_identity: Some("com.spotify.Client".into()),
                class: RecordClass::Primary,
                is_outputting: true,
                ..record(20)
            },
        ];
        let groups = group(&records, &GroupingProfile::LINUX);
        assert_eq!(groups.len(), 2);
        assert_eq!(ids(&groups), vec![
            "app/com.spotify.Client".to_string(),
            "app/org.mozilla.firefox".to_string()
        ]);
    }

    /// Peak and RMS aggregate by maximum: never a sum, never a double count.
    #[test]
    fn combined_levels_take_the_maximum_and_never_sum() {
        let readings = vec![
            MeterReading::ok(MeterLevel { peak: 0.5, rms: 0.25 }),
            MeterReading::ok(MeterLevel { peak: 0.8, rms: 0.1 }),
            MeterReading::ok(MeterLevel { peak: 0.2, rms: 0.4 }),
        ];
        let combined = combine_readings(&readings);
        assert_eq!(combined.status, MeterStatus::Ok);
        let level = combined.level.unwrap();
        assert!((level.peak - 0.8).abs() < f32::EPSILON);
        assert!((level.rms - 0.4).abs() < f32::EPSILON);
    }

    /// When no member produced a level, the most actionable reason survives.
    #[test]
    fn combined_status_prefers_the_actionable_reason() {
        let readings = vec![
            MeterReading::status(MeterStatus::Unsupported),
            MeterReading::status(MeterStatus::NoPermission),
            MeterReading::status(MeterStatus::Unavailable),
        ];
        assert_eq!(combine_readings(&readings).status, MeterStatus::NoPermission);

        // A single readable member always wins, even if its level is silence.
        let mixed = vec![
            MeterReading::status(MeterStatus::NoPermission),
            MeterReading::ok(MeterLevel::SILENT),
        ];
        let combined = combine_readings(&mixed);
        assert_eq!(combined.status, MeterStatus::Ok);
        assert_eq!(combined.level, Some(MeterLevel::SILENT));

        assert_eq!(
            combine_readings(&[]).status,
            MeterStatus::Unsupported,
            "no members means there is nothing this host could meter"
        );
    }

    /// A cycle in a malformed process tree terminates instead of hanging.
    #[test]
    fn cyclic_owner_chains_terminate() {
        let records = vec![
            SourceRecord {
                pid: 10,
                owner_pid: Some(20),
                parent_pid: Some(20),
                class: RecordClass::Helper,
                ..record(10)
            },
            SourceRecord {
                pid: 20,
                owner_pid: Some(10),
                parent_pid: Some(10),
                class: RecordClass::Helper,
                ..record(20)
            },
        ];
        let groups = group(&records, &GroupingProfile::MACOS);
        assert_eq!(groups.len(), 2);
        assert_eq!(ids(&groups), vec!["pid/10".to_string(), "pid/20".to_string()]);
    }
}
