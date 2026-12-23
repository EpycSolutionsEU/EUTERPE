//! Mixer profile commands.

use euterpe_core::config::{ChannelSetting, Profile};
use euterpe_core::net::ChannelCommand;
use tauri::State;

use crate::state::AppState;

use super::err_str;

/// Saved mixer profiles.
#[tauri::command]
pub fn get_profiles(state: State<'_, AppState>) -> Vec<Profile> {
    state.host.config().profiles
}

/// Capture the current mixer state as a named profile.
#[tauri::command]
pub fn save_profile(state: State<'_, AppState>, name: String) -> Result<Vec<Profile>, String> {
    state.host.refresh().map_err(err_str)?;
    let channels = state.host.channels();
    let settings: Vec<ChannelSetting> = channels
        .iter()
        .map(|channel| ChannelSetting {
            channel: channel.id.clone(),
            gain_db: channel.gain_db,
            muted: channel.muted,
            solo: channel.solo,
            routes: channel.routes.clone(),
        })
        .collect();
    let profile = Profile {
        name: name.clone(),
        channels: settings,
    };
    state
        .host
        .update_config(|config| match config.profiles.iter_mut().find(|p| p.name == name) {
            Some(existing) => *existing = profile,
            None => config.profiles.push(profile),
        })
        .map_err(err_str)?;
    Ok(state.host.config().profiles)
}

/// Apply a saved profile to the mixer.
#[tauri::command]
pub fn apply_profile(state: State<'_, AppState>, name: String) -> Result<(), String> {
    let profile = state
        .host
        .config()
        .profiles
        .into_iter()
        .find(|p| p.name == name)
        .ok_or_else(|| format!("no profile named {name}"))?;
    state.host.refresh().map_err(err_str)?;
    for setting in profile.channels {
        let _ = state
            .host
            .apply_channel_command(&setting.channel, &ChannelCommand::SetGainDb { gain_db: setting.gain_db });
        let _ = state
            .host
            .apply_channel_command(&setting.channel, &ChannelCommand::SetMute { muted: setting.muted });
        let _ = state
            .host
            .apply_channel_command(&setting.channel, &ChannelCommand::SetSolo { solo: setting.solo });
        if !setting.routes.is_empty() {
            let _ = state.host.apply_channel_command(
                &setting.channel,
                &ChannelCommand::SetRoutes { routes: setting.routes },
            );
        }
    }
    Ok(())
}

/// Delete a saved profile.
#[tauri::command]
pub fn delete_profile(state: State<'_, AppState>, name: String) -> Result<Vec<Profile>, String> {
    state
        .host
        .update_config(|config| config.profiles.retain(|p| p.name != name))
        .map_err(err_str)?;
    Ok(state.host.config().profiles)
}
