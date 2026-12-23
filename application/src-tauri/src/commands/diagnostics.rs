//! Diagnostics commands.

use euterpe_core::diagnostics::DiagnosticsReport;
use tauri::State;

use crate::state::AppState;

/// Runtime counters.
#[tauri::command]
pub fn get_diagnostics(state: State<'_, AppState>) -> DiagnosticsReport {
    state.host.diagnostics_report()
}
