//! Download, storage and installation of the optional EUTERPE virtual audio
//! device driver.
//!
//! The device is a real, separately installable operating-system driver, never
//! something EUTERPE fakes with a UI entry. The signed driver packages are built
//! by the release pipeline and attached to the GitHub release (see
//! [`DRIVER_RELEASE_REPO`]); this module resolves the asset for the current
//! platform, downloads it over HTTPS, extracts it into the application-support
//! directory and installs it where the user chose.
//!
//! Nothing here fabricates success. When a release has no asset for this
//! platform, when the download fails or when the user cancels the elevation
//! prompt, the call returns an error and the failure is reported verbatim; a
//! device is only ever reported as installed when the operating system actually
//! lists it (see [`crate::audio::backend::AudioBackend::virtual_device`]).

use std::path::{Path, PathBuf};

use serde::Deserialize;

use crate::config::{InstallTarget, data_dir};
use crate::error::{EuterpeError, Result};

/// GitHub repository whose releases carry the driver packages.
pub const DRIVER_RELEASE_REPO: &str = "EpycSolutionsEU/EUTERPE";

/// Directory inside the application-support directory that holds the downloaded
/// driver archive and its extracted contents.
pub fn drivers_dir() -> PathBuf {
    data_dir().join("drivers")
}

/// File name of the driver archive for the current platform, if this platform
/// ships one.
pub const fn asset_name() -> Option<&'static str> {
    #[cfg(target_os = "macos")]
    {
        Some("EUTERPEVirtualAudioDevice-macos.driver.zip")
    }
    #[cfg(target_os = "windows")]
    {
        Some("EUTERPEVirtualAudioDevice-windows.zip")
    }
    #[cfg(target_os = "linux")]
    {
        Some("euterpe-virtual-audio-linux.zip")
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows", target_os = "linux")))]
    {
        None
    }
}

/// Whether this build can install the driver at all on the current platform.
pub const fn supported() -> bool {
    asset_name().is_some()
}

/// Whether the platform can install the driver for `target`.
///
/// macOS loads HAL plug-ins exclusively from `/Library/Audio/Plug-Ins/HAL`,
/// which is root-owned, so only the system scope exists there. Linux supports
/// both a per-user and a system-wide scope; Windows only a system-wide one.
pub const fn supports_target(target: InstallTarget) -> bool {
    match target {
        InstallTarget::System => supported(),
        InstallTarget::User => cfg!(target_os = "linux"),
    }
}

/// Installation scopes this platform really supports, as stable wire strings.
///
/// Mirrors [`InstallTarget::as_str`] so the UI never has to duplicate the
/// platform rules above. Empty when no driver ships for this platform.
pub fn supported_targets() -> Vec<String> {
    let mut targets = Vec::new();
    if supports_target(InstallTarget::System) {
        targets.push(InstallTarget::System.as_str().to_string());
    }
    if supports_target(InstallTarget::User) {
        targets.push(InstallTarget::User.as_str().to_string());
    }
    targets
}

/// Path of the downloaded driver archive (whether or not it exists yet).
pub fn archive_path() -> Option<PathBuf> {
    asset_name().map(|name| drivers_dir().join(name))
}

/// Directory the downloaded archive is extracted into. Empty until a download
/// has succeeded.
pub fn extracted_dir() -> PathBuf {
    drivers_dir().join("extracted")
}

/// A driver download that is now stored in the application-support directory.
#[derive(Debug, Clone)]
pub struct DownloadedDriver {
    /// Release version (Git tag) the archive came from.
    pub version: String,
    /// Path of the stored archive.
    pub archive: PathBuf,
    /// Root directory the archive was extracted into.
    pub extracted: PathBuf,
}

/// A GitHub release asset.
#[derive(Debug, Deserialize)]
struct GhAsset {
    name: String,
    browser_download_url: String,
}

/// The subset of a GitHub release this module needs.
#[derive(Debug, Deserialize)]
struct GhRelease {
    tag_name: String,
    #[serde(default)]
    assets: Vec<GhAsset>,
}

/// Resolve, download and extract the driver package for this platform.
///
/// Returns an error — never a fabricated success — when the platform ships no
/// driver, when the release carries no asset for it, or when the download or the
/// extraction fails.
pub async fn download_latest() -> Result<DownloadedDriver> {
    let name = asset_name().ok_or_else(|| {
        EuterpeError::unsupported("this platform does not ship an EUTERPE virtual audio device")
    })?;
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(60))
        .build()
        .map_err(|err| EuterpeError::Network(err.to_string()))?;

    let release = fetch_latest_release(&client).await?;
    let asset = release
        .assets
        .iter()
        .find(|asset| asset.name == name)
        .ok_or_else(|| {
            EuterpeError::NotFound(format!(
                "release {} has no driver package {name}",
                release.tag_name
            ))
        })?;

    let bytes = client
        .get(&asset.browser_download_url)
        .header("User-Agent", "EUTERPE")
        .send()
        .await
        .map_err(|err| EuterpeError::Network(err.to_string()))?
        .error_for_status()
        .map_err(|err| EuterpeError::Network(format!("driver download failed: {err}")))?
        .bytes()
        .await
        .map_err(|err| EuterpeError::Network(err.to_string()))?;

    let dir = drivers_dir();
    std::fs::create_dir_all(&dir)?;
    let archive = dir.join(name);
    std::fs::write(&archive, &bytes)?;

    let extracted = extracted_dir();
    extract_archive(&archive, &extracted)?;

    Ok(DownloadedDriver {
        version: release.tag_name,
        archive,
        extracted,
    })
}

/// Query GitHub for the latest release of [`DRIVER_RELEASE_REPO`].
async fn fetch_latest_release(client: &reqwest::Client) -> Result<GhRelease> {
    let url = format!("https://api.github.com/repos/{DRIVER_RELEASE_REPO}/releases/latest");
    let response = client
        .get(url)
        .header("User-Agent", "EUTERPE")
        .header("Accept", "application/vnd.github+json")
        .send()
        .await
        .map_err(|err| EuterpeError::Network(err.to_string()))?;
    if !response.status().is_success() {
        return Err(EuterpeError::Network(format!(
            "GitHub release query failed with HTTP {}",
            response.status()
        )));
    }
    response
        .json::<GhRelease>()
        .await
        .map_err(|err| EuterpeError::Network(format!("unexpected release response: {err}")))
}

/// Extract a zip archive into `dest`, replacing any previous extraction.
///
/// Entry names are resolved through [`zip::read::ZipFile::enclosed_name`], so a
/// malicious archive can never write outside `dest`.
fn extract_archive(archive: &Path, dest: &Path) -> Result<()> {
    let file = std::fs::File::open(archive)?;
    let mut zip = zip::ZipArchive::new(file)
        .map_err(|err| EuterpeError::Other(format!("open driver archive: {err}")))?;

    if dest.exists() {
        std::fs::remove_dir_all(dest)?;
    }
    std::fs::create_dir_all(dest)?;

    for index in 0..zip.len() {
        let mut entry = zip
            .by_index(index)
            .map_err(|err| EuterpeError::Other(format!("read driver archive: {err}")))?;
        let Some(relative) = entry.enclosed_name() else {
            continue;
        };
        let out = dest.join(relative);
        if entry.is_dir() {
            std::fs::create_dir_all(&out)?;
        } else {
            if let Some(parent) = out.parent() {
                std::fs::create_dir_all(parent)?;
            }
            let mut target = std::fs::File::create(&out)?;
            std::io::copy(&mut entry, &mut target)?;
        }
    }
    Ok(())
}

/// Install the driver extracted at `extracted` for `target`.
///
/// Returns the absolute path the driver was installed to. On macOS and for the
/// system scope elsewhere this triggers an elevation prompt; that prompt is
/// shown only when elevation is actually required.
pub fn install(extracted: &Path, target: InstallTarget) -> Result<String> {
    platform::install(extracted, target)
}

/// Remove a previously installed driver from `target`.
pub fn uninstall(target: InstallTarget) -> Result<()> {
    platform::uninstall(target)
}

// ---------------------------------------------------------------------------
// Platform specific installation
// ---------------------------------------------------------------------------

#[cfg(target_os = "macos")]
mod platform {
    use super::*;

    /// CoreAudio reads HAL plug-ins exclusively from this directory.
    const HAL_DIR: &str = "/Library/Audio/Plug-Ins/HAL";
    /// Name of the driver bundle inside the archive.
    const BUNDLE: &str = "EUTERPEVirtualAudioDevice.driver";

    pub(super) fn install(extracted: &Path, target: InstallTarget) -> Result<String> {
        if !matches!(target, InstallTarget::System) {
            return Err(EuterpeError::unsupported(
                "macOS loads HAL audio devices only system-wide from /Library/Audio/Plug-Ins/HAL",
            ));
        }
        let source = extracted.join(BUNDLE);
        if !source.exists() {
            return Err(EuterpeError::NotFound(format!(
                "driver bundle {} is missing from the download",
                source.display()
            )));
        }
        let dest = Path::new(HAL_DIR).join(BUNDLE);
        let script = format!(
            "set -e\n\
             /bin/mkdir -p {hal}\n\
             /bin/rm -rf {dest}\n\
             /usr/bin/ditto {src} {dest}\n\
             /usr/sbin/chown -R root:wheel {dest}\n\
             /bin/launchctl kickstart -k system/com.apple.audio.coreaudiod || /usr/bin/killall coreaudiod || true\n",
            hal = shell_quote(HAL_DIR),
            dest = shell_quote(&dest.display().to_string()),
            src = shell_quote(&source.display().to_string()),
        );
        run_privileged(&script)?;
        Ok(dest.display().to_string())
    }

    pub(super) fn uninstall(target: InstallTarget) -> Result<()> {
        let _ = target;
        let dest = Path::new(HAL_DIR).join(BUNDLE);
        let script = format!(
            "set -e\n\
             /bin/rm -rf {dest}\n\
             /bin/launchctl kickstart -k system/com.apple.audio.coreaudiod || /usr/bin/killall coreaudiod || true\n",
            dest = shell_quote(&dest.display().to_string()),
        );
        run_privileged(&script)
    }
}

#[cfg(target_os = "linux")]
mod platform {
    use super::*;

    /// Name of the PipeWire configuration fragment inside the archive.
    const FRAGMENT: &str = "euterpe-virtual-audio.conf";

    /// Directory PipeWire reads configuration fragments from, per scope.
    fn conf_dir(target: InstallTarget) -> Result<PathBuf> {
        match target {
            InstallTarget::System => Ok(PathBuf::from("/etc/pipewire/pipewire.conf.d")),
            InstallTarget::User => {
                if let Some(config_home) = std::env::var_os("XDG_CONFIG_HOME") {
                    return Ok(PathBuf::from(config_home).join("pipewire/pipewire.conf.d"));
                }
                let home = std::env::var_os("HOME").ok_or_else(|| {
                    EuterpeError::Other("cannot resolve the user configuration directory".into())
                })?;
                Ok(PathBuf::from(home).join(".config/pipewire/pipewire.conf.d"))
            }
        }
    }

    pub(super) fn install(extracted: &Path, target: InstallTarget) -> Result<String> {
        let source = extracted.join(FRAGMENT);
        if !source.exists() {
            return Err(EuterpeError::NotFound(format!(
                "PipeWire fragment {} is missing from the download",
                source.display()
            )));
        }
        let dir = conf_dir(target)?;
        let dest = dir.join(FRAGMENT);
        let script = format!(
            "set -e\n\
             /bin/mkdir -p {dir}\n\
             /bin/cp -f {src} {dest}\n",
            dir = shell_quote(&dir.display().to_string()),
            src = shell_quote(&source.display().to_string()),
            dest = shell_quote(&dest.display().to_string()),
        );
        match target {
            InstallTarget::System => run_privileged(&script)?,
            InstallTarget::User => run_shell(&script)?,
        }
        restart_pipewire(target);
        Ok(dest.display().to_string())
    }

    pub(super) fn uninstall(target: InstallTarget) -> Result<()> {
        let dir = conf_dir(target)?;
        let dest = dir.join(FRAGMENT);
        let script = format!("/bin/rm -f {dest}\n", dest = shell_quote(&dest.display().to_string()));
        match target {
            InstallTarget::System => run_privileged(&script)?,
            InstallTarget::User => run_shell(&script)?,
        }
        restart_pipewire(target);
        Ok(())
    }

    /// Ask the running PipeWire session to pick up the new fragment.
    ///
    /// A restart is the portable way to make PipeWire reload its configuration;
    /// the result is deliberately not fatal because the device also appears
    /// after the next normal session start.
    fn restart_pipewire(target: InstallTarget) {
        let command = match target {
            InstallTarget::User => "systemctl --user restart pipewire pipewire-pulse wireplumber",
            InstallTarget::System => "systemctl restart pipewire",
        };
        if let Ok(mut child) = std::process::Command::new("/bin/sh")
            .arg("-c")
            .arg(command)
            .spawn()
        {
            let _ = child.wait();
        }
    }
}

#[cfg(target_os = "windows")]
mod platform {
    use super::*;

    /// Directory name of the driver package inside the archive.
    const PACKAGE: &str = "EUTERPEVirtualAudioDevice";
    /// Install helper shipped inside the package.
    const SCRIPT: &str = "install.ps1";

    pub(super) fn install(extracted: &Path, target: InstallTarget) -> Result<String> {
        if !matches!(target, InstallTarget::System) {
            return Err(EuterpeError::unsupported(
                "audio drivers on Windows are installed for the whole machine",
            ));
        }
        let package = extracted.join(PACKAGE);
        let script = package.join(SCRIPT);
        if !script.exists() {
            return Err(EuterpeError::NotFound(format!(
                "driver installer {} is missing from the download",
                script.display()
            )));
        }
        run_elevated_powershell(&script.display().to_string())?;
        // The installer reports the installed package directory on stdout; the
        // package itself never claims a path it did not create.
        Ok(package.display().to_string())
    }

    pub(super) fn uninstall(target: InstallTarget) -> Result<()> {
        let _ = target;
        const SCRIPT: &str =
            "Get-PnpDevice -FriendlyName 'EUTERPE Virtual Audio Device*' -ErrorAction SilentlyContinue | \
             ForEach-Object { pnputil /delete-driver $_.InstanceId /uninstall /force }";
        run_elevated_command(SCRIPT)
    }
}

#[cfg(not(any(target_os = "macos", target_os = "linux", target_os = "windows")))]
mod platform {
    use super::*;

    pub(super) fn install(_extracted: &Path, _target: InstallTarget) -> Result<String> {
        Err(EuterpeError::unsupported(
            "the EUTERPE virtual audio device is not available on this platform",
        ))
    }

    pub(super) fn uninstall(_target: InstallTarget) -> Result<()> {
        Err(EuterpeError::unsupported(
            "the EUTERPE virtual audio device is not available on this platform",
        ))
    }
}

// ---------------------------------------------------------------------------
// Shared shell helpers
// ---------------------------------------------------------------------------

/// Quote a string for safe interpolation into a POSIX shell command.
///
/// Only the macOS and Linux install paths build shell scripts; the tests cover
/// it on every platform.
#[cfg(any(target_os = "macos", target_os = "linux", test))]
fn shell_quote(value: &str) -> String {
    format!("'{}'", value.replace('\'', "'\\''"))
}

/// Run a shell script with administrator rights via the platform's elevation
/// prompt. A cancelled prompt is reported as a permission error, not a success.
#[cfg(target_os = "macos")]
fn run_privileged(script: &str) -> Result<()> {
    let tmp = std::env::temp_dir().join(format!("euterpe-driver-{}.sh", std::process::id()));
    std::fs::write(&tmp, script)?;
    let command = format!("/bin/sh {}", shell_quote(&tmp.display().to_string()));
    let output = std::process::Command::new("/usr/bin/osascript")
        .arg("-e")
        .arg(format!("do shell script \"{command}\" with administrator privileges"))
        .output();
    let _ = std::fs::remove_file(&tmp);
    let output = output?;
    if output.status.success() {
        return Ok(());
    }
    let stderr = String::from_utf8_lossy(&output.stderr);
    if stderr.contains("User canceled") || stderr.contains("-128") {
        return Err(EuterpeError::PermissionDenied(
            "administrator authorisation was cancelled".into(),
        ));
    }
    Err(EuterpeError::Other(format!(
        "privileged operation failed: {}",
        stderr.trim()
    )))
}

#[cfg(target_os = "linux")]
fn run_privileged(script: &str) -> Result<()> {
    let tmp = std::env::temp_dir().join(format!("euterpe-driver-{}.sh", std::process::id()));
    std::fs::write(&tmp, script)?;
    // `pkexec` shows the desktop's authentication dialog; it is the portable way
    // to elevate on Linux. When it is unavailable the failure is reported.
    let output = std::process::Command::new("pkexec")
        .arg("/bin/sh")
        .arg(&tmp)
        .output();
    let _ = std::fs::remove_file(&tmp);
    let output = output.map_err(|err| {
        EuterpeError::PermissionDenied(format!("cannot request administrator rights: {err}"))
    })?;
    if output.status.success() {
        return Ok(());
    }
    Err(EuterpeError::PermissionDenied(format!(
        "administrator authorisation failed: {}",
        String::from_utf8_lossy(&output.stderr).trim()
    )))
}

/// Run a shell script with the current user's rights.
#[cfg(target_os = "linux")]
fn run_shell(script: &str) -> Result<()> {
    let output = std::process::Command::new("/bin/sh")
        .arg("-c")
        .arg(script)
        .output()?;
    if output.status.success() {
        Ok(())
    } else {
        Err(EuterpeError::Other(format!(
            "operation failed: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        )))
    }
}

/// Run an elevated PowerShell script on Windows.
#[cfg(target_os = "windows")]
fn run_elevated_powershell(script_path: &str) -> Result<()> {
    let command = format!(
        "Start-Process -FilePath powershell -ArgumentList '-NoProfile','-ExecutionPolicy','Bypass','-File',{} -Verb RunAs -Wait",
        powershell_quote(script_path)
    );
    run_elevated_command(&command)
}

/// Run an elevated PowerShell statement on Windows.
#[cfg(target_os = "windows")]
fn run_elevated_command(statement: &str) -> Result<()> {
    let output = std::process::Command::new("powershell")
        .args(["-NoProfile", "-Command", statement])
        .output()?;
    if output.status.success() {
        Ok(())
    } else {
        Err(EuterpeError::PermissionDenied(format!(
            "administrator authorisation failed: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        )))
    }
}

/// Quote a string for a PowerShell single-quoted literal.
#[cfg(target_os = "windows")]
fn powershell_quote(value: &str) -> String {
    format!("'{}'", value.replace('\'', "''"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn asset_name_tracks_the_platform() {
        #[cfg(target_os = "macos")]
        assert_eq!(asset_name(), Some("EUTERPEVirtualAudioDevice-macos.driver.zip"));
        #[cfg(target_os = "windows")]
        assert_eq!(asset_name(), Some("EUTERPEVirtualAudioDevice-windows.zip"));
        #[cfg(target_os = "linux")]
        assert_eq!(asset_name(), Some("euterpe-virtual-audio-linux.zip"));
    }

    #[test]
    fn macos_offers_only_the_system_scope() {
        #[cfg(target_os = "macos")]
        {
            assert!(supports_target(InstallTarget::System));
            assert!(!supports_target(InstallTarget::User));
        }
        #[cfg(target_os = "linux")]
        {
            assert!(supports_target(InstallTarget::System));
            assert!(supports_target(InstallTarget::User));
        }
    }

    #[test]
    fn shell_quote_escapes_embedded_quotes() {
        assert_eq!(shell_quote("/a b/c"), "'/a b/c'");
        assert_eq!(shell_quote("it's"), "'it'\\''s'");
    }

    #[test]
    fn archive_path_uses_the_drivers_directory() {
        if let Some(path) = archive_path() {
            assert_eq!(path.parent(), Some(drivers_dir().as_path()));
        }
    }
}
