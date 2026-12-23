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
use std::sync::OnceLock;

use base64::Engine as _;
use objc2::rc::autoreleasepool;
use objc2::AnyThread as _;
use objc2_app_kit::{
    NSApplicationActivationOptions, NSApplicationActivationPolicy, NSBitmapImageFileType,
    NSBitmapImageRep, NSBitmapImageRepPropertyKey, NSCompositingOperation, NSDeviceRGBColorSpace,
    NSGraphicsContext, NSRunningApplication,
};
use objc2_foundation::{NSDictionary, NSInteger, NSPoint, NSRect, NSSize, NSString};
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
    /// Full executable path, shown as secondary detail and used as a stable
    /// identity fallback by the grouping engine.
    pub executable: Option<String>,
    /// Full path of the enclosing `.app` bundle, the installation root shared by
    /// an application and all of its helper processes.
    pub bundle_path: Option<String>,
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
        Some(from_app(&app))
    })
}

/// Read AppKit metadata for a running application addressed by its bundle id.
///
/// Audio is often rendered by a helper process that has no
/// `NSRunningApplication` of its own, while the application it belongs to does.
/// The mixer uses this to show the real application name and icon for a group
/// of process objects, and to recognise that a group of bundled processes is a
/// user application rather than a background service.
pub fn meta_for_bundle(bundle_id: &str) -> Option<AppMeta> {
    let _guard = APPKIT.lock();
    autoreleasepool(|_| {
        let identifier = NSString::from_str(bundle_id);
        let apps = NSRunningApplication::runningApplicationsWithBundleIdentifier(&identifier);
        let app = apps.firstObject()?;
        Some(from_app(&app))
    })
}

/// Bring a running application to the foreground by process id.
///
/// Returns `false` when AppKit does not know the pid (most helper processes and
/// daemons have no `NSRunningApplication` of their own) or when it declines the
/// request, for example for a background-only agent. Activation is best effort:
/// AppKit documents that it may be denied and never guarantees the application
/// actually becomes active, so a `true` result means the request was accepted,
/// not that the window is already front-most.
pub fn activate(pid: u32) -> bool {
    let _guard = APPKIT.lock();
    autoreleasepool(|_| {
        let Some(app) = NSRunningApplication::runningApplicationWithProcessIdentifier(pid as i32)
        else {
            return false;
        };
        // No activation options: `ActivateIgnoringOtherApps` is deprecated and a
        // no-op on macOS 14+, where the system itself arbitrates which app may
        // come forward. A plain request is the honest one to send.
        app.activateWithOptions(NSApplicationActivationOptions(0))
    })
}

/// Build the shared metadata view from a running application.
fn from_app(app: &NSRunningApplication) -> AppMeta {
    let localized_name = app.localizedName().map(|name| name.to_string());
    let bundle_id = app.bundleIdentifier().map(|id| id.to_string());
    let executable = app
        .executableURL()
        .and_then(|url| url.path())
        .map(|path| path.to_string());
    let activation = Some(match app.activationPolicy() {
        NSApplicationActivationPolicy::Regular => Activation::Regular,
        NSApplicationActivationPolicy::Accessory => Activation::Accessory,
        NSApplicationActivationPolicy::Prohibited => Activation::Prohibited,
        _ => Activation::Regular,
    });
    // The enclosing `.app` bundle is the installation root: the application and
    // every helper it launches share it, which is what lets the grouping engine
    // fold an unattributed helper back into its application.
    let bundle_path = app
        .bundleURL()
        .and_then(|url| url.path())
        .map(|path| path.to_string());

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
                    let icon = encode_icon(app);
                    icon_cache().lock().insert(key, icon.clone());
                    icon
                }
            }
        }
        None => None,
    };

    AppMeta {
        localized_name,
        bundle_id,
        executable,
        bundle_path,
        icon,
        activation,
    }
}

/// Pixel edge length application icons are rendered at before encoding.
///
/// macOS application icons ship at up to 1024x1024. PNG- and base64-encoding
/// them at that size produced multi-megabyte `data:` payloads per icon, which
/// dominated the first snapshot and every later one. The mixer draws icons at
/// roughly 24 px, so a 64 px render is indistinguishable and far cheaper to
/// encode and to hand to the webview.
const ICON_EDGE: NSInteger = 64;

/// Encode an application's icon as a `data:image/png;base64,...` URI.
fn encode_icon(app: &NSRunningApplication) -> Option<String> {
    let image = app.icon()?;
    let source = image.size();
    if source.width <= 0.0 || source.height <= 0.0 {
        return None;
    }

    // Redraw the icon into a small bitmap rep. A null `planes` pointer lets
    // AppKit allocate the backing store.
    // SAFETY: `planes` is null, the geometry is a positive pixel size and
    // `NSDeviceRGBColorSpace` is a valid colour space name.
    let target = unsafe {
        NSBitmapImageRep::initWithBitmapDataPlanes_pixelsWide_pixelsHigh_bitsPerSample_samplesPerPixel_hasAlpha_isPlanar_colorSpaceName_bytesPerRow_bitsPerPixel(
            NSBitmapImageRep::alloc(),
            std::ptr::null_mut(),
            ICON_EDGE,
            ICON_EDGE,
            8,
            4,
            true,
            false,
            NSDeviceRGBColorSpace,
            0,
            0,
        )
    }?;

    let context = NSGraphicsContext::graphicsContextWithBitmapImageRep(&target)?;
    NSGraphicsContext::setCurrentContext(Some(&context));
    let bounds = NSRect::new(
        NSPoint::new(0.0, 0.0),
        NSSize::new(ICON_EDGE as f64, ICON_EDGE as f64),
    );
    let whole = NSRect::new(NSPoint::new(0.0, 0.0), source);
    image.drawInRect_fromRect_operation_fraction(
        bounds,
        whole,
        NSCompositingOperation::SourceOver,
        1.0,
    );
    context.flushGraphics();
    NSGraphicsContext::setCurrentContext(None);

    let properties: objc2::rc::Retained<
        NSDictionary<NSBitmapImageRepPropertyKey, objc2::runtime::AnyObject>,
    > = NSDictionary::new();
    // SAFETY: `target` is a valid bitmap image representation and an empty
    // property dictionary is accepted by the encoder.
    let png = unsafe {
        target.representationUsingType_properties(NSBitmapImageFileType::PNG, &properties)
    }?;
    let encoded = base64::engine::general_purpose::STANDARD.encode(png.to_vec());
    Some(format!("data:image/png;base64,{encoded}"))
}
