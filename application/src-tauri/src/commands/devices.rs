//! Virtual audio device management commands.

use euterpe_core::{InstallTarget, VirtualDeviceStatus};
use tauri::State;

use crate::state::AppState;

use super::err_str;

/// The state of the optional EUTERPE virtual audio device.
///
/// The device is a real, separately installed CoreAudio driver. This reports
/// exactly which situation applies — not installed, install available,
/// installing, installed and available, installed but disabled, or faulty — so
/// the interface never shows a device that is not actually installed.
#[tauri::command(async)]
pub fn get_virtual_device(state: State<'_, AppState>) -> VirtualDeviceStatus {
    state.host.virtual_device()
}

/// Download the virtual-device driver package from the EUTERPE release.
///
/// The archive is stored, and extracted, inside the application-support
/// directory. A failure (no asset for this platform, no network) is reported
/// verbatim and recorded, so the interface can show what actually happened.
#[tauri::command(async)]
pub async fn download_virtual_device(state: State<'_, AppState>) -> Result<VirtualDeviceStatus, String> {
    let host = state.host.clone();
    match euterpe_core::virtual_device::download_latest().await {
        Ok(downloaded) => {
            host.set_driver_stored_version(downloaded.version).map_err(err_str)?;
            Ok(host.virtual_device())
        }
        Err(err) => {
            let _ = host.set_driver_error(err.to_string());
            Err(err_str(err))
        }
    }
}

/// Install the virtual-device driver for the chosen scope.
///
/// When no package has been downloaded yet one is fetched first. Installing
/// system-wide asks the operating system for administrator rights; the user
/// scope never does. A cancelled prompt is reported, never treated as success.
#[tauri::command(async)]
pub async fn install_virtual_device(
    state: State<'_, AppState>,
    target: InstallTarget,
) -> Result<VirtualDeviceStatus, String> {
    let host = state.host.clone();
    if !euterpe_core::virtual_device::supports_target(target) {
        return Err(format!(
            "the virtual audio device cannot be installed for the {} scope on this platform",
            target.as_str()
        ));
    }
    let extracted = match ensure_driver_package(&host).await {
        Ok(path) => path,
        Err(err) => {
            let _ = host.set_driver_error(err.to_string());
            return Err(err_str(err));
        }
    };
    let version = host.virtual_device_config().stored_version;
    match euterpe_core::virtual_device::install(&extracted, target) {
        Ok(path) => {
            host.set_driver_installed(path, target, version).map_err(err_str)?;
            Ok(host.virtual_device())
        }
        Err(err) => {
            let _ = host.set_driver_error(err.to_string());
            Err(err_str(err))
        }
    }
}

/// Remove a previously installed virtual-device driver.
#[tauri::command(async)]
pub async fn uninstall_virtual_device(state: State<'_, AppState>) -> Result<VirtualDeviceStatus, String> {
    let host = state.host.clone();
    let target = host.virtual_device_config().install_target;
    match euterpe_core::virtual_device::uninstall(target) {
        Ok(()) => {
            host.clear_driver_installed().map_err(err_str)?;
            Ok(host.virtual_device())
        }
        Err(err) => {
            let _ = host.set_driver_error(err.to_string());
            Err(err_str(err))
        }
    }
}

/// Directory the driver package is extracted into, downloading it if needed.
async fn ensure_driver_package(
    host: &euterpe_core::Host,
) -> euterpe_core::Result<std::path::PathBuf> {
    let extracted = euterpe_core::virtual_device::extracted_dir();
    if extracted.exists() {
        return Ok(extracted);
    }
    let downloaded = euterpe_core::virtual_device::download_latest().await?;
    let _ = host.set_driver_stored_version(downloaded.version);
    Ok(downloaded.extracted)
}
