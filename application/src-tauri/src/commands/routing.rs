//! Output routing commands.

use euterpe_core::Direction;
use tauri::State;

use crate::state::AppState;

use super::err_str;

/// Route a single application's output to a chosen output endpoint.
///
/// Offered only where the backend advertises `per_process_routing`; elsewhere
/// the host returns an honest unsupported error rather than pretending a route
/// was applied.
#[tauri::command]
pub fn set_process_route(state: State<'_, AppState>, id: String, device: String) -> Result<(), String> {
    state.host.set_process_route(&id, &device).map_err(err_str)
}

/// Switch the system default endpoint for a direction.
#[tauri::command]
pub fn set_default_device(
    state: State<'_, AppState>,
    direction: Direction,
    id: String,
) -> Result<(), String> {
    state.host.set_default_device(direction, &id).map_err(err_str)
}
