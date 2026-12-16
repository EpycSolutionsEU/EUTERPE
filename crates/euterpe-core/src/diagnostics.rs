//! Runtime diagnostics and counters surfaced by the Diagnostics view.
//!
//! Counters are cheap atomics so they can be bumped from audio callbacks and
//! network tasks without locking.

use std::sync::atomic::{AtomicU64, Ordering};

use serde::{Deserialize, Serialize};

/// Live counters for the running process.
#[derive(Debug, Default)]
pub struct Diagnostics {
    started_at_ms: AtomicU64,
    snapshots_taken: AtomicU64,
    remote_commands_applied: AtomicU64,
    remote_commands_rejected: AtomicU64,
    control_frames_in: AtomicU64,
    control_frames_out: AtomicU64,
    audio_packets_in: AtomicU64,
    audio_packets_out: AtomicU64,
    audio_packets_lost: AtomicU64,
    audio_packets_out_of_order: AtomicU64,
    meter_streams_opened: AtomicU64,
    backend_errors: AtomicU64,
}

impl Diagnostics {
    /// Create a counter set, stamping the start time.
    pub fn new() -> Self {
        let diagnostics = Diagnostics::default();
        diagnostics
            .started_at_ms
            .store(crate::audio::types::now_ms() as u64, Ordering::Relaxed);
        diagnostics
    }

    /// Increment a counter selected by name.
    pub fn bump(&self, counter: Counter) {
        self.counter(counter).fetch_add(1, Ordering::Relaxed);
    }

    /// Add a delta to a counter.
    pub fn add(&self, counter: Counter, delta: u64) {
        self.counter(counter).fetch_add(delta, Ordering::Relaxed);
    }

    fn counter(&self, counter: Counter) -> &AtomicU64 {
        match counter {
            Counter::SnapshotsTaken => &self.snapshots_taken,
            Counter::RemoteCommandsApplied => &self.remote_commands_applied,
            Counter::RemoteCommandsRejected => &self.remote_commands_rejected,
            Counter::ControlFramesIn => &self.control_frames_in,
            Counter::ControlFramesOut => &self.control_frames_out,
            Counter::AudioPacketsIn => &self.audio_packets_in,
            Counter::AudioPacketsOut => &self.audio_packets_out,
            Counter::AudioPacketsLost => &self.audio_packets_lost,
            Counter::AudioPacketsOutOfOrder => &self.audio_packets_out_of_order,
            Counter::MeterStreamsOpened => &self.meter_streams_opened,
            Counter::BackendErrors => &self.backend_errors,
        }
    }

    /// Produce an immutable snapshot for the UI.
    pub fn snapshot(&self) -> DiagnosticsReport {
        DiagnosticsReport {
            uptime_ms: crate::audio::types::now_ms() as u64
                - self.started_at_ms.load(Ordering::Relaxed),
            snapshots_taken: self.snapshots_taken.load(Ordering::Relaxed),
            remote_commands_applied: self.remote_commands_applied.load(Ordering::Relaxed),
            remote_commands_rejected: self.remote_commands_rejected.load(Ordering::Relaxed),
            control_frames_in: self.control_frames_in.load(Ordering::Relaxed),
            control_frames_out: self.control_frames_out.load(Ordering::Relaxed),
            audio_packets_in: self.audio_packets_in.load(Ordering::Relaxed),
            audio_packets_out: self.audio_packets_out.load(Ordering::Relaxed),
            audio_packets_lost: self.audio_packets_lost.load(Ordering::Relaxed),
            audio_packets_out_of_order: self.audio_packets_out_of_order.load(Ordering::Relaxed),
            meter_streams_opened: self.meter_streams_opened.load(Ordering::Relaxed),
            backend_errors: self.backend_errors.load(Ordering::Relaxed),
        }
    }
}

/// Names of the available counters.
#[derive(Debug, Clone, Copy)]
pub enum Counter {
    /// Audio snapshots produced.
    SnapshotsTaken,
    /// Remote commands successfully applied.
    RemoteCommandsApplied,
    /// Remote commands rejected (unauthorised or failed).
    RemoteCommandsRejected,
    /// Control frames received.
    ControlFramesIn,
    /// Control frames sent.
    ControlFramesOut,
    /// Audio datagrams received.
    AudioPacketsIn,
    /// Audio datagrams sent.
    AudioPacketsOut,
    /// Audio datagrams detected as lost.
    AudioPacketsLost,
    /// Audio datagrams received out of order.
    AudioPacketsOutOfOrder,
    /// Metering streams opened.
    MeterStreamsOpened,
    /// Backend errors observed.
    BackendErrors,
}

/// Immutable diagnostics snapshot.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiagnosticsReport {
    /// Process uptime in milliseconds.
    pub uptime_ms: u64,
    /// Audio snapshots produced.
    pub snapshots_taken: u64,
    /// Remote commands applied.
    pub remote_commands_applied: u64,
    /// Remote commands rejected.
    pub remote_commands_rejected: u64,
    /// Control frames received.
    pub control_frames_in: u64,
    /// Control frames sent.
    pub control_frames_out: u64,
    /// Audio datagrams received.
    pub audio_packets_in: u64,
    /// Audio datagrams sent.
    pub audio_packets_out: u64,
    /// Audio datagrams lost.
    pub audio_packets_lost: u64,
    /// Audio datagrams out of order.
    pub audio_packets_out_of_order: u64,
    /// Metering streams opened.
    pub meter_streams_opened: u64,
    /// Backend errors observed.
    pub backend_errors: u64,
}
