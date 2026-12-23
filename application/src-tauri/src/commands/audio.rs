//! Local audio commands: snapshots, channels, meters and mixer controls.

use euterpe_core::audio::types::MeterReading;
use euterpe_core::host::channel_from_wire;
use euterpe_core::net::ChannelCommand;
use euterpe_core::{AudioSnapshot, ChannelId, Direction, MixerChannel};
use tauri::State;

use crate::state::AppState;

use super::err_str;

// Every command below calls into the operating system's audio stack: the
// CoreAudio HAL, AppKit icon rendering (macOS) or WASAPI session enumeration
// (Windows). Those calls block, and on a cold cache (the first snapshot of a
// session, before application icons are rendered) they can take seconds. Tauri
// runs a synchronous command inline on the UI thread, so a blocking command
// freezes the window; `(async)` dispatches the work to the runtime's thread
// pool instead and leaves the UI thread free to paint.

/// A full snapshot of this machine's audio state.
#[tauri::command(async)]
pub fn get_snapshot(state: State<'_, AppState>) -> Result<AudioSnapshot, String> {
    state.host.snapshot().map_err(err_str)
}

/// Re-enumerate devices/processes and return a fresh snapshot.
#[tauri::command(async)]
pub fn refresh_snapshot(state: State<'_, AppState>) -> Result<AudioSnapshot, String> {
    state.host.refresh().map_err(err_str)?;
    state.host.snapshot().map_err(err_str)
}

/// The mixer channel list, rebuilt from live host state.
#[tauri::command(async)]
pub fn get_channels(state: State<'_, AppState>) -> Result<Vec<MixerChannel>, String> {
    state.host.refresh().map_err(err_str)
}

/// A live level reading for an endpoint, with a status that explains when no
/// level can be produced (unsupported, unavailable, permission or error).
#[tauri::command(async)]
pub fn get_meter(
    state: State<'_, AppState>,
    device_id: String,
    direction: Direction,
) -> Result<MeterReading, String> {
    state.host.backend().meter(&device_id, direction).map_err(err_str)
}

/// Live level readings for several mixer sources in one call.
///
/// The readings come back in the order the sources were given. Serving them
/// together lets the backend do what the sources have in common once instead of
/// once per source — macOS re-reads and regroups the whole CoreAudio process
/// list to resolve one application — which is what keeps a fast meter poll
/// affordable.
#[tauri::command(async)]
pub fn get_channel_meters(
    state: State<'_, AppState>,
    sources: Vec<ChannelId>,
) -> Result<Vec<MeterReading>, String> {
    state.host.backend().meter_many(&sources).map_err(err_str)
}

/// Set the system output master volume (0.0..=1.0).
#[tauri::command]
pub fn set_master_volume(state: State<'_, AppState>, volume: f32) -> Result<(), String> {
    state.host.set_master_volume(volume).map_err(err_str)
}

/// Set the system output master mute.
#[tauri::command]
pub fn set_master_mute(state: State<'_, AppState>, muted: bool) -> Result<(), String> {
    state.host.set_master_mute(muted).map_err(err_str)
}

/// Set the volume of a specific endpoint.
#[tauri::command]
pub fn set_device_volume(
    state: State<'_, AppState>,
    id: String,
    direction: Direction,
    volume: f32,
) -> Result<(), String> {
    state.host.set_device_volume(&id, direction, volume).map_err(err_str)
}

/// Set the mute state of a specific endpoint.
#[tauri::command]
pub fn set_device_mute(
    state: State<'_, AppState>,
    id: String,
    direction: Direction,
    muted: bool,
) -> Result<(), String> {
    state.host.set_device_mute(&id, direction, muted).map_err(err_str)
}

/// Set the volume of a single application.
///
/// Applying a per-application volume (and a boost above 100% in particular)
/// builds a Core Audio process tap and a private render aggregate device on
/// first use, which blocks for a perceptible moment. `(async)` keeps that work
/// off the UI thread so the window does not freeze while the engine starts.
#[tauri::command(async)]
pub fn set_process_volume(state: State<'_, AppState>, id: String, volume: f32) -> Result<(), String> {
    state.host.set_process_volume(&id, volume).map_err(err_str)
}

/// Set the mute state of a single application.
///
/// Like [`set_process_volume`], the first write for an application starts the
/// tap/aggregate render path, so the work is dispatched off the UI thread.
#[tauri::command(async)]
pub fn set_process_mute(state: State<'_, AppState>, id: String, muted: bool) -> Result<(), String> {
    state.host.set_process_mute(&id, muted).map_err(err_str)
}

/// Bring an application's window to the foreground.
///
/// The id is the same application channel id that volume and mute address.
/// Resolving it re-enumerates the process list and the activation itself uses
/// AppKit, both of which block, so the work is dispatched off the UI thread.
/// Only a backend that advertises `process_activation` succeeds; elsewhere the
/// call returns an honest unsupported error.
#[tauri::command(async)]
pub fn activate_process(state: State<'_, AppState>, id: String) -> Result<(), String> {
    state.host.activate_process(&id).map_err(err_str)
}

/// Actively connect a wireless endpoint (Bluetooth or Apple Continuity) and
/// make it the system default. Only ever called from an explicit user action;
/// platforms whose operating system owns the connection report it as
/// unsupported.
#[tauri::command(async)]
pub fn connect_device(
    state: State<'_, AppState>,
    direction: Direction,
    id: String,
) -> Result<(), String> {
    state
        .host
        .backend()
        .connect_device(direction, &id)
        .map_err(err_str)
}

/// Apply a mixer-level command (gain, mute, solo, routing) to a channel.
#[tauri::command]
pub fn apply_channel_command(
    state: State<'_, AppState>,
    channel: String,
    command: ChannelCommand,
) -> Result<(), String> {
    let id = channel_from_wire(&channel).map_err(err_str)?;
    state.host.apply_channel_command(&id, &command).map_err(err_str)
}
