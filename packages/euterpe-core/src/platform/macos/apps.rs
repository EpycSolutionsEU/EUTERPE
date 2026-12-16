//! AppKit-backed application metadata: localised names, icons, activation.
//!
//! The CoreAudio HAL only exposes a process object's pid and bundle id. To show
//! what a user actually recognises — the localised application name and the
//! application icon — this module asks AppKit's `NSRunningApplication`.
//!
//! AppKit is not thread safe, so every call is serialised behind one mutex, and
//! icons are cached per bundle id because the mixer re-enumerates sources
//! frequently and re-encoding a PNG on every pass would be wasteful.

use std::collections::HashMap;
use std::path::Path;
use std::sync::OnceLock;

use base64::Engine as _;
use objc2::rc::autoreleasepool;
use objc2_app_kit::{
    NSApplicationActivationPolicy, NSBitmapImageFileType, NSBitmapImageRep,
    NSBitmapImageRepPropertyKey, NSRunningApplication,
};
use objc2_foundation::NSDictionary;
use parking_lot::Mutex;

/// How an application presents itself to the user, from AppKit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Activation {
    /// A normal foreground application with a Dock icon.
    Regular,
    /// An agent application without a Dock icon (menu bar utilities).
    Accessory,
    /// A background-only process that cannot activate.
    Prohibited,
}

/// Application metadata read from AppKit for one process.
#[derive(Debug, Clone, Default)]
pub struct AppMeta {
    /// Localised, user-facing application name.
    pub localized_name: Option<String>,
    /// Bundle identifier.
    pub bundle_id: Option<String>,
    /// Executable file name, shown only as secondary detail.
    pub executable: Option<String>,
    /// `data:image/png;base64,...` icon.
    pub icon: Option<String>,
    /// Activation policy.
    pub activation: Option<Activation>,
}

/// Serialises AppKit access: the framework's objects are not thread safe.
static APPKIT: Mutex<()> = Mutex::new(());
/// Encoded icons keyed by bundle id (or executable name when there is none).
static ICONS: OnceLock<Mutex<HashMap<String, Option<String>>>> = OnceLock::new();

fn icon_cache() -> &'static Mutex<HashMap<String, Option<String>>> {
    ICONS.get_or_init(|| Mutex::new(HashMap::new()))
}

/// Read AppKit metadata for a process, if AppKit knows about it.
///
/// Returns `None` for processes AppKit does not track (most daemons and XPC
/// services), which is itself a useful signal when classifying sources.
pub fn meta(pid: u32) -> Option<AppMeta> {
    let _guard = APPKIT.lock();
    autoreleasepool(|_| {
        let app = NSRunningApplication::runningApplicationWithProcessIdentifier(pid as i32)?;

        let localized_name = app.localizedName().map(|name| name.to_string());
        let bundle_id = app.bundleIdentifier().map(|id| id.to_string());
        let executable = app
            .executableURL()
            .and_then(|url| url.path())
            .map(|path| path.to_string())
            .and_then(|path| {
                Path::new(&path)
                    .file_name()
                    .map(|name| name.to_string_lossy().into_owned())
            });
        let activation = Some(match app.activationPolicy() {
            NSApplicationActivationPolicy::Regular => Activation::Regular,
            NSApplicationActivationPolicy::Accessory => Activation::Accessory,
            NSApplicationActivationPolicy::Prohibited => Activation::Prohibited,
            _ => Activation::Regular,
        });

        // Cache icons under the bundle id, falling back to the executable name.
        // The cache guard is scoped tightly so it is released before encoding; a
        // guard kept alive across `encode_icon` would self-deadlock on the
        // second `icon_cache().lock()` below (the mutex is not re-entrant).
        let icon = match bundle_id.clone().or_else(|| executable.clone()) {
            Some(key) => {
                let cached = { icon_cache().lock().get(&key).cloned() };
                match cached {
                    Some(cached) => cached,
                    None => {
                        let icon = encode_icon(&app);
                        icon_cache().lock().insert(key, icon.clone());
                        icon
                    }
                }
            }
            None => None,
        };

        Some(AppMeta {
            localized_name,
            bundle_id,
            executable,
            icon,
            activation,
        })
    })
}

/// Encode an application's icon as a `data:image/png;base64,...` URI.
fn encode_icon(app: &NSRunningApplication) -> Option<String> {
    let image = app.icon()?;
    let tiff = image.TIFFRepresentation()?;
    let rep = NSBitmapImageRep::imageRepWithData(&tiff)?;
    let properties: objc2::rc::Retained<
        NSDictionary<NSBitmapImageRepPropertyKey, objc2::runtime::AnyObject>,
    > = NSDictionary::new();
    // SAFETY: `rep` is a valid bitmap image representation and an empty property
    // dictionary is accepted by the encoder.
    let png = unsafe {
        rep.representationUsingType_properties(NSBitmapImageFileType::PNG, &properties)
    }?;
    let encoded = base64::engine::general_purpose::STANDARD.encode(png.to_vec());
    Some(format!("data:image/png;base64,{encoded}"))
}
