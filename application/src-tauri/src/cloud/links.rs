//! External-link command.

use euterpe_core::net::cloud::CloudError;

/// Open an `http(s)` URL in the user's default browser.
///
/// The only URL EUTERPE hands to the OS is the payment-provider checkout page
/// returned by [`cloud_checkout`]. This is a system boundary, so anything that
/// is not `http(s)` is rejected rather than passed on.
#[tauri::command]
pub fn cloud_open_url(url: String) -> Result<(), CloudError> {
    let trimmed = url.trim();
    if !(trimmed.starts_with("https://") || trimmed.starts_with("http://")) {
        return Err(CloudError::Internal(
            "refusing to open a URL that is not http(s)".to_string(),
        ));
    }

    #[cfg(target_os = "macos")]
    let spawned = std::process::Command::new("open").arg(trimmed).spawn();
    #[cfg(target_os = "windows")]
    let spawned = std::process::Command::new("cmd")
        .args(["/C", "start", "", trimmed])
        .spawn();
    #[cfg(all(unix, not(target_os = "macos")))]
    let spawned = std::process::Command::new("xdg-open").arg(trimmed).spawn();

    spawned
        .map(|_| ())
        .map_err(|err| CloudError::Internal(format!("cannot open the browser: {err}")))
}
