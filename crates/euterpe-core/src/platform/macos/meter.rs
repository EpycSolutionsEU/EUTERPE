//! Live level metering backed by real device capture.
//!
//! `cpal::Stream` is `!Send`, so every stream is created and owned by a single
//! dedicated worker thread. Callers only ever see an `Arc<Mutex<MeterLevel>>`
//! that the audio callback writes into, which keeps the public API `Send+Sync`.
//!
//! Levels are never synthesised: when a stream cannot be opened (missing
//! permission, device busy, unsupported format) no stream is started at all.
//! Callers that need to distinguish "no signal" from "no meter" are served by
//! the status-aware [`crate::audio::types::MeterReading`] wrapper in the
//! backend, which reports the failure instead of a fabricated zero.

use std::collections::HashMap;
use std::sync::Arc;
use std::sync::mpsc::{Sender, channel};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use parking_lot::Mutex;

use crate::audio::types::{Direction, MeterLevel};

/// A shared, atomically updated level cell.
pub type LevelCell = Arc<Mutex<MeterLevel>>;

enum Command {
    /// Start (or reuse) a meter for a device.
    Start {
        key: String,
        device_name: String,
        direction: Direction,
        cell: LevelCell,
    },
    /// Stop and release a meter.
    Stop { key: String },
}

/// Owns the metering worker and hands out shared level cells.
pub struct MeterManager {
    tx: Option<Sender<Command>>,
    cells: Mutex<HashMap<String, LevelCell>>,
}

impl MeterManager {
    /// Spawn the metering worker thread.
    pub fn new() -> Self {
        let (tx, rx) = channel::<Command>();
        std::thread::Builder::new()
            .name("euterpe-meter".into())
            .spawn(move || worker_loop(rx))
            .ok();
        MeterManager {
            tx: Some(tx),
            cells: Mutex::new(HashMap::new()),
        }
    }

    /// Build the map key for a device meter.
    pub fn key(device_id: &str, direction: Direction) -> String {
        format!("{}::{}", direction.label(), device_id)
    }

    /// Ensure a meter exists for the device and return its level cell.
    pub fn ensure(&self, device_id: &str, device_name: &str, direction: Direction) -> LevelCell {
        let key = Self::key(device_id, direction);
        let mut cells = self.cells.lock();
        if let Some(cell) = cells.get(&key) {
            return cell.clone();
        }
        let cell: LevelCell = Arc::new(Mutex::new(MeterLevel::SILENT));
        cells.insert(key.clone(), cell.clone());
        if let Some(tx) = &self.tx {
            let _ = tx.send(Command::Start {
                key,
                device_name: device_name.to_string(),
                direction,
                cell: cell.clone(),
            });
        }
        cell
    }

    /// Read the current level for a device without creating a new stream.
    pub fn read(&self, device_id: &str, direction: Direction) -> Option<MeterLevel> {
        let key = Self::key(device_id, direction);
        self.cells.lock().get(&key).map(|c| *c.lock())
    }

    /// Release every meter.
    pub fn stop_all(&self) {
        let mut cells = self.cells.lock();
        if let Some(tx) = &self.tx {
            for key in cells.keys() {
                let _ = tx.send(Command::Stop { key: key.clone() });
            }
        }
        cells.clear();
    }
}

impl Default for MeterManager {
    fn default() -> Self {
        Self::new()
    }
}

fn worker_loop(rx: std::sync::mpsc::Receiver<Command>) {
    let mut streams: HashMap<String, cpal::Stream> = HashMap::new();
    while let Ok(command) = rx.recv() {
        match command {
            Command::Start {
                key,
                device_name,
                direction,
                cell,
            } => {
                if streams.contains_key(&key) {
                    continue;
                }
                match open_stream(&device_name, direction, cell) {
                    Ok(stream) => {
                        streams.insert(key, stream);
                    }
                    Err(err) => {
                        tracing::warn!(
                            device = %device_name,
                            direction = direction.label(),
                            "metering stream unavailable: {err}"
                        );
                    }
                }
            }
            Command::Stop { key } => {
                streams.remove(&key);
            }
        }
    }
}

fn find_device(host: &cpal::Host, name: &str, direction: Direction) -> Option<cpal::Device> {
    let devices = match direction {
        Direction::Input => host.input_devices(),
        Direction::Output => host.output_devices(),
    };
    let devices = devices.ok()?;
    for device in devices {
        let matches = device
            .description()
            .map(|description| description.name() == name)
            .unwrap_or(false);
        if matches {
            return Some(device);
        }
    }
    None
}

fn open_stream(
    device_name: &str,
    direction: Direction,
    cell: LevelCell,
) -> Result<cpal::Stream, String> {
    let host = cpal::default_host();
    let device = find_device(&host, device_name, direction)
        .ok_or_else(|| format!("device '{device_name}' not found via cpal"))?;

    match direction {
        Direction::Input => {
            let supported = device
                .default_input_config()
                .map_err(|e| format!("no default input config: {e}"))?;
            let config: cpal::StreamConfig = supported.clone().into();
            let stream = device
                .build_input_stream(
                    config,
                    move |data: &[f32], _| {
                        write_level(&cell, data, supported.channels());
                    },
                    |err| tracing::warn!("input meter error: {err}"),
                    None,
                )
                .map_err(|e| format!("build_input_stream failed: {e}"))?;
            stream.play().map_err(|e| format!("play failed: {e}"))?;
            Ok(stream)
        }
        // A render/capture stream cannot reveal what a physical output endpoint
        // is playing: filling one with silence and reporting the result would
        // fabricate a level. Output metering is served exclusively by real
        // process taps, so this path is not offered at all.
        Direction::Output => Err(
            "output endpoints are not meterable through a render stream".into(),
        ),
    }
}

fn write_level(cell: &LevelCell, data: &[f32], channels: u16) {
    if data.is_empty() {
        return;
    }
    // Samples are interleaved, so reduce every frame to one peak and one
    // mean-square value. This measures stereo and multichannel streams as a
    // whole instead of collapsing to (or reading only) the first channel.
    let channels = channels.max(1) as usize;
    let mut peak = 0.0f32;
    let mut sum_sq = 0.0f64;
    for frame in data.chunks(channels) {
        let mut frame_peak = 0.0f32;
        for &sample in frame {
            let magnitude = sample.abs();
            if magnitude > frame_peak {
                frame_peak = magnitude;
            }
            sum_sq += (sample as f64) * (sample as f64);
        }
        if frame_peak > peak {
            peak = frame_peak;
        }
    }
    let rms = (sum_sq / data.len() as f64).sqrt() as f32;
    let mut level = cell.lock();
    // Fast attack, slow release: keeps the meter readable without strobing.
    level.peak = if peak > level.peak {
        peak
    } else {
        level.peak * 0.82 + peak * 0.18
    };
    level.rms = level.rms * 0.6 + rms * 0.4;
}
