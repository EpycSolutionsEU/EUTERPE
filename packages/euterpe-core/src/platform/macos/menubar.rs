//! Native macOS menu bar mixer.
//!
//! The mixer has to stay reachable while the main window is closed or
//! minimised, so this module builds a real AppKit `NSStatusItem` with its own
//! `NSPopover`. The popover is *not* the React frontend rendered small: it is
//! native AppKit (labels, sliders, buttons and progress indicators) created and
//! driven from Rust.
//!
//! All state comes from the same [`Host`] the main application uses, so the
//! menu bar and the window can never disagree. Nothing is fabricated: a control
//! is only enabled when the backend reports the matching capability, and a live
//! level is only shown when a real measurement is available (silence otherwise).

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::os::raw::c_void;
use std::sync::Arc;
use std::time::Duration;

use base64::Engine as _;
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, NSObject};
use objc2::{define_class, msg_send, sel, AnyThread, DefinedClass, MainThreadOnly};
use objc2_app_kit::{
    NSApplication, NSButton, NSButtonType, NSCellImagePosition, NSControl, NSImage, NSImageScaling,
    NSImageView, NSPopover, NSPopoverBehavior, NSProgressIndicator, NSProgressIndicatorStyle,
    NSSlider, NSStatusBar, NSStatusBarButton, NSStatusItem, NSTextField, NSVariableStatusItemLength,
    NSView, NSViewController,
};
use objc2_foundation::{
    ns_string, MainThreadMarker, NSData, NSInteger, NSObjectProtocol, NSPoint, NSRect, NSRectEdge,
    NSRunLoop, NSRunLoopCommonModes, NSSize, NSString, NSTimer, NSUInteger,
};
use parking_lot::Mutex;

use crate::audio::mixer::{ChannelId, DeviceRef};
use crate::audio::types::{AudioDevice, AudioSnapshot, Direction, ProcessKind};
use crate::error::{EuterpeError, Result};
use crate::host::Host;

/// Width of the popover in points.
const POPOVER_WIDTH: f32 = 340.0;
/// Height of a single mixer row in points.
const ROW_HEIGHT: f32 = 44.0;
/// How many applications are listed before a summary line is shown instead.
const MAX_APP_ROWS: usize = 7;

// Keeps the one controller alive for the lifetime of the main thread.
//
// The controller is a main-thread-only AppKit object, so it cannot live in the
// `Send + Sync` application state. A thread-local slot owns it instead, which
// also guarantees the status item is not deallocated behind AppKit's back.
thread_local! {
    static CONTROLLER: RefCell<Option<Retained<MixerController>>> = const { RefCell::new(None) };
}

/// Install the menu bar mixer.
///
/// Must be called on the main thread (for example from Tauri's `setup` hook).
/// Calling it more than once is harmless: the existing controller is kept.
pub fn install(host: Arc<Host>) -> Result<()> {
    let Some(mtm) = MainThreadMarker::new() else {
        return Err(EuterpeError::Backend(
            "the menu bar mixer can only be installed on the main thread".into(),
        ));
    };
    CONTROLLER.with(|slot| {
        if slot.borrow().is_some() {
            return Ok(());
        }
        let controller = MixerController::install(host, mtm)?;
        *slot.borrow_mut() = Some(controller);
        Ok(())
    })
}

/// One row rendered in the popover.
struct Row {
    /// The channel this row controls.
    channel: ChannelId,
    /// The application name (updated on refresh).
    name_label: Retained<NSTextField>,
    /// The live level bar.
    level_bar: Retained<NSProgressIndicator>,
    /// The volume slider.
    slider: Option<Retained<NSSlider>>,
    /// The mute toggle.
    mute_button: Option<Retained<NSButton>>,
    /// Last known mute state, used to toggle.
    muted: Cell<bool>,
}

/// A row description computed from live host state before it is drawn.
struct Descriptor {
    /// Channel identity.
    channel: ChannelId,
    /// Display name.
    name: String,
    /// Fallback SF Symbol when the channel has no icon.
    symbol: &'static str,
    /// Application icon as a `data:` URI, when available.
    icon: Option<String>,
    /// Current volume, when known.
    volume: Option<f32>,
    /// Current mute state, when known.
    muted: Option<bool>,
    /// Whether the volume slider is functional on this backend.
    volume_enabled: bool,
    /// Whether the mute toggle is functional on this backend.
    mute_enabled: bool,
}

/// The complete popover content for one refresh.
struct Panel {
    /// Rows in display order.
    descriptors: Vec<Descriptor>,
    /// A trailing explanatory line, when something cannot be shown.
    note: Option<String>,
}

/// Work computed on the worker thread and handed to the main thread.
///
/// Every host query — CoreAudio enumeration and AppKit application lookups —
/// runs off the main thread, because those calls can block (for example while
/// the system fetches another application's icon). The main thread only applies
/// the finished data to AppKit.
struct Ready {
    /// The full panel, present only on ticks that recomputed the channel set.
    panel: Option<Panel>,
    /// Peak level per channel, in the same order as the last computed panel.
    levels: Vec<f32>,
}

/// Controllers held by the status item for the process lifetime.
struct MixerIvars {
    /// The audio host shared with the main application.
    host: Arc<Host>,
    /// The status item. Retained so AppKit keeps showing it.
    _status_item: Retained<NSStatusItem>,
    /// The clickable status bar button.
    button: Retained<NSStatusBarButton>,
    /// The popover holding the mixer.
    popover: Retained<NSPopover>,
    /// The popover's view controller.
    view_controller: Retained<NSViewController>,
    /// The currently displayed rows.
    rows: RefCell<Vec<Row>>,
    /// The newest work computed by the worker thread, taken by the timer.
    shared: Arc<Mutex<Option<Ready>>>,
}

define_class!(
    // SAFETY: `NSObject` imposes no subclassing requirements and the controller
    // intentionally does not implement `Drop`.
    #[unsafe(super = NSObject)]
    #[thread_kind = MainThreadOnly]
    #[ivars = MixerIvars]
    struct MixerController;

    // SAFETY: `NSObjectProtocol` has no safety requirements.
    unsafe impl NSObjectProtocol for MixerController {}

    impl MixerController {
        /// Show or hide the mixer popover when the status icon is clicked.
        #[unsafe(method(togglePopover:))]
        fn toggle_popover(&self, _sender: &NSObject) {
            self.toggle();
        }

        /// A volume slider changed.
        #[unsafe(method(volumeChanged:))]
        fn volume_changed(&self, sender: &NSControl) {
            self.apply_volume(sender.tag() as usize, sender.doubleValue() as f32);
        }

        /// A mute toggle was clicked.
        #[unsafe(method(muteToggled:))]
        fn mute_toggled(&self, sender: &NSControl) {
            self.toggle_mute(sender.tag() as usize);
        }

        /// Periodic refresh of levels and, less often, of the channel list.
        #[unsafe(method(tick:))]
        fn tick(&self, _timer: &NSTimer) {
            self.on_tick();
        }
    }
);

impl MixerController {
    /// Create the status item, the popover and the first content.
    fn install(host: Arc<Host>, mtm: MainThreadMarker) -> Result<Retained<Self>> {
        let status_bar = NSStatusBar::systemStatusBar();
        let status_item = status_bar.statusItemWithLength(NSVariableStatusItemLength);
        let button = status_item.button(mtm).ok_or_else(|| {
            EuterpeError::Backend("macOS returned a status item without a button".into())
        })?;

        if let Some(image) = symbol_image("slider.horizontal.3") {
            // Template images follow the menu bar's light/dark appearance.
            image.setTemplate(true);
            button.setImage(Some(&image));
        }
        button.setToolTip(Some(&NSString::from_str("EUTERPE mixer")));

        let popover = NSPopover::new(mtm);
        popover.setBehavior(NSPopoverBehavior::Transient);
        popover.setAnimates(true);

        let view_controller = NSViewController::new(mtm);
        // A placeholder view; `build_ui` replaces it with the real content.
        view_controller.setView(&empty_view(120.0, mtm));
        popover.setContentViewController(Some(&view_controller));

        let shared: Arc<Mutex<Option<Ready>>> = Arc::new(Mutex::new(None));
        let this = Self::alloc(mtm).set_ivars(MixerIvars {
            host,
            _status_item: status_item,
            button,
            popover,
            view_controller,
            rows: RefCell::new(Vec::new()),
            shared: shared.clone(),
        });
        // SAFETY: `NSObject`'s `init` has the expected signature.
        let controller: Retained<Self> = unsafe { msg_send![super(this), init] };

        // SAFETY: the controller is a live object implementing the action
        // selectors declared above and outlives the status item.
        unsafe {
            controller
                .ivars()
                .button
                .setTarget(Some(AsRef::<AnyObject>::as_ref(&*controller)));
            controller
                .ivars()
                .button
                .setAction(Some(sel!(togglePopover:)));
        }

        // Draw the empty panel immediately so the popover is valid, then let the
        // worker thread fill in real data. Nothing that queries CoreAudio or
        // AppKit may run here: this is the main thread during application
        // startup, and a blocking query would prevent the window from opening.
        controller.build_ui(&Panel {
            descriptors: Vec::new(),
            note: None,
        });
        let host = controller.ivars().host.clone();
        std::thread::Builder::new()
            .name("euterpe-menubar".into())
            .spawn(move || worker(host, shared))
            .ok();
        controller.start_timer();
        Ok(controller)
    }

    /// Start the periodic refresh timer on the main run loop.
    fn start_timer(&self) {
        // SAFETY: `self` is a live object implementing `tick:`; the timer is
        // retained by the run loop after being added.
        let timer = unsafe {
            NSTimer::timerWithTimeInterval_target_selector_userInfo_repeats(
                0.25,
                AsRef::<AnyObject>::as_ref(self),
                sel!(tick:),
                None,
                true,
            )
        };
        // Common modes keep the timer firing while the slider is being dragged.
        // SAFETY: both arguments are valid live objects.
        unsafe { NSRunLoop::mainRunLoop().addTimer_forMode(&timer, NSRunLoopCommonModes) };
    }

    /// Open the popover, or close it when it is already visible.
    fn toggle(&self) {
        let iv = self.ivars();
        if iv.popover.isShown() {
            iv.popover.close();
            return;
        }
        // Bring the application to the front first. Clicking the status item of
        // an inactive app would otherwise only activate it, so the first click
        // appeared to do nothing and the transient popover did not dismiss on an
        // outside click until the app was active. Activating here fixes both.
        NSApplication::sharedApplication(self.mtm()).activate();
        // The worker thread keeps the content current, so opening never has to
        // query the host on the main thread.
        let bounds = iv.button.bounds();
        iv.popover.showRelativeToRect_ofView_preferredEdge(
            bounds,
            &iv.button,
            NSRectEdge::MaxY,
        );
    }

    /// Apply the newest data the worker thread produced.
    ///
    /// Only AppKit work happens here; every host query already ran on the
    /// worker, so the main thread can never be blocked by CoreAudio or AppKit
    /// lookups.
    fn on_tick(&self) {
        let ready = self.ivars().shared.lock().take();
        let Some(ready) = ready else {
            return;
        };
        if let Some(panel) = ready.panel {
            let unchanged = {
                let rows = self.ivars().rows.borrow();
                rows.len() == panel.descriptors.len()
                    && rows
                        .iter()
                        .zip(panel.descriptors.iter())
                        .all(|(row, descriptor)| row.channel == descriptor.channel)
            };
            if unchanged {
                self.apply_state(&panel.descriptors);
            } else {
                self.build_ui(&panel);
            }
        }
        let rows = self.ivars().rows.borrow();
        for (row, peak) in rows.iter().zip(ready.levels.iter()) {
            row.level_bar.setDoubleValue(f64::from(*peak));
        }
    }

    /// Build the popover content view for a panel.
    fn build_ui(&self, panel: &Panel) {
        let iv = self.ivars();
        let mtm = self.mtm();

        let pad_top = 10.0f32;
        let header_h = 20.0f32;
        let rows_top = pad_top + header_h + 4.0;
        let row_h = ROW_HEIGHT;
        let note_h = if panel.note.is_some() { 22.0 } else { 0.0 };
        let total = rows_top + row_h * panel.descriptors.len() as f32 + note_h + 10.0;

        let content = empty_view(total, mtm);

        let header = NSTextField::labelWithString(ns_string!("EUTERPE Mixer"), mtm);
        header.setFrame(frame_from_top(total, pad_top, header_h, 12.0, POPOVER_WIDTH - 24.0));
        content.addSubview(&header);

        let mut rows = Vec::with_capacity(panel.descriptors.len());
        for (index, descriptor) in panel.descriptors.iter().enumerate() {
            let top = rows_top + index as f32 * row_h;
            rows.push(self.build_row(&content, mtm, descriptor, index, total, top, row_h));
        }

        if let Some(note) = &panel.note {
            let top = rows_top + row_h * panel.descriptors.len() as f32 + 2.0;
            let label = NSTextField::labelWithString(&NSString::from_str(note), mtm);
            label.setFrame(frame_from_top(total, top, 18.0, 12.0, POPOVER_WIDTH - 24.0));
            content.addSubview(&label);
        }

        iv.view_controller.setView(&content);
        iv.popover
            .setContentSize(NSSize::new(f64::from(POPOVER_WIDTH), f64::from(total)));
        *iv.rows.borrow_mut() = rows;
    }

    /// Build one mixer row and wire its callbacks up to the controller.
    #[allow(clippy::too_many_arguments)]
    fn build_row(
        &self,
        content: &NSView,
        mtm: MainThreadMarker,
        descriptor: &Descriptor,
        index: usize,
        total: f32,
        top: f32,
        row_h: f32,
    ) -> Row {
        let icon_size = 24.0f32;

        // Application icon, or an SF Symbol fallback for system strips.
        let image = descriptor
            .icon
            .as_deref()
            .and_then(image_from_data_uri)
            .or_else(|| symbol_image(descriptor.symbol));
        let icon_view = match &image {
            Some(image) => NSImageView::imageViewWithImage(image, mtm),
            None => NSImageView::new(mtm),
        };
        icon_view.setImageScaling(NSImageScaling::ScaleProportionallyDown);
        icon_view.setFrame(frame_from_top(
            total,
            top + (row_h - icon_size) / 2.0,
            icon_size,
            12.0,
            icon_size,
        ));
        content.addSubview(&icon_view);

        // Channel name.
        let name_label = NSTextField::labelWithString(&NSString::from_str(&descriptor.name), mtm);
        name_label.setFrame(frame_from_top(total, top + 13.0, 18.0, 44.0, 112.0));
        content.addSubview(&name_label);

        // Live level meter fed from real capture/tap measurements.
        let level_bar = NSProgressIndicator::new(mtm);
        level_bar.setIndeterminate(false);
        level_bar.setStyle(NSProgressIndicatorStyle::Bar);
        level_bar.setMinValue(0.0);
        level_bar.setMaxValue(1.0);
        level_bar.setDisplayedWhenStopped(true);
        level_bar.setDoubleValue(0.0);
        level_bar.setFrame(frame_from_top(total, top + 18.0, 8.0, 164.0, 52.0));
        content.addSubview(&level_bar);

        // Volume slider. It stays visible but disabled when the backend cannot
        // write the value, so the control is never merely decorative.
        let slider = NSSlider::new(mtm);
        slider.setMinValue(0.0);
        slider.setMaxValue(1.0);
        slider.setContinuous(true);
        slider.setEnabled(descriptor.volume_enabled);
        slider.setDoubleValue(f64::from(descriptor.volume.unwrap_or(1.0)));
        slider.setTag(index as NSInteger);
        slider.setFrame(frame_from_top(total, top + 10.0, 24.0, 224.0, 76.0));
        // SAFETY: `self` is a live object implementing `volumeChanged:` and
        // outlives the slider.
        unsafe {
            slider.setTarget(Some(AsRef::<AnyObject>::as_ref(self)));
            slider.setAction(Some(sel!(volumeChanged:)));
        }
        content.addSubview(&slider);

        // Mute toggle, drawn as a speaker symbol.
        let mute_button = NSButton::new(mtm);
        mute_button.setButtonType(NSButtonType::MomentaryPushIn);
        mute_button.setBordered(false);
        mute_button.setImagePosition(NSCellImagePosition::ImageOnly);
        mute_button.setEnabled(descriptor.mute_enabled);
        set_mute_image(&mute_button, descriptor.muted.unwrap_or(false));
        mute_button.setTag(index as NSInteger);
        mute_button.setFrame(frame_from_top(total, top + 10.0, 24.0, 306.0, 22.0));
        // SAFETY: `self` is a live object implementing `muteToggled:` and
        // outlives the button.
        unsafe {
            mute_button.setTarget(Some(AsRef::<AnyObject>::as_ref(self)));
            mute_button.setAction(Some(sel!(muteToggled:)));
        }
        content.addSubview(&mute_button);

        Row {
            channel: descriptor.channel.clone(),
            name_label,
            level_bar,
            slider: Some(slider),
            mute_button: Some(mute_button),
            muted: Cell::new(descriptor.muted.unwrap_or(false)),
        }
    }

    /// Update an existing panel in place (levels, volume, mute, names).
    fn apply_state(&self, descriptors: &[Descriptor]) {
        let iv = self.ivars();
        let rows = iv.rows.borrow();
        for (row, descriptor) in rows.iter().zip(descriptors.iter()) {
            row.name_label.setStringValue(&NSString::from_str(&descriptor.name));
            if let Some(slider) = &row.slider {
                slider.setEnabled(descriptor.volume_enabled);
                slider.setDoubleValue(f64::from(descriptor.volume.unwrap_or(1.0)));
            }
            if let Some(button) = &row.mute_button {
                button.setEnabled(descriptor.mute_enabled);
                let muted = descriptor.muted.unwrap_or(false);
                if row.muted.replace(muted) != muted {
                    set_mute_image(button, muted);
                }
            }
        }
    }

    /// Apply a slider change to the operating system.
    fn apply_volume(&self, index: usize, value: f32) {
        let iv = self.ivars();
        let Some(channel) = iv.rows.borrow().get(index).map(|row| row.channel.clone()) else {
            return;
        };
        let volume = value.clamp(0.0, 1.0);
        let result = match &channel {
            ChannelId::LocalSystem => iv.host.set_master_volume(volume),
            ChannelId::LocalDevice(device) => {
                iv.host.set_device_volume(&device.id, device.direction, volume)
            }
            ChannelId::LocalApplication(id) => iv.host.set_process_volume(id, volume),
            _ => Ok(()),
        };
        if let Err(err) = result {
            tracing::warn!("menu bar volume change failed: {err}");
        }
    }

    /// Flip the mute state of a row and write it to the operating system.
    fn toggle_mute(&self, index: usize) {
        let iv = self.ivars();
        let Some((channel, muted)) =
            iv.rows.borrow().get(index).map(|row| (row.channel.clone(), row.muted.get()))
        else {
            return;
        };
        let target = !muted;
        let result = match &channel {
            ChannelId::LocalSystem => iv.host.set_master_mute(target),
            ChannelId::LocalDevice(device) => {
                iv.host.set_device_mute(&device.id, device.direction, target)
            }
            ChannelId::LocalApplication(id) => iv.host.set_process_mute(id, target),
            _ => Ok(()),
        };
        match result {
            Ok(()) => {
                if let Some(row) = iv.rows.borrow().get(index) {
                    row.muted.set(target);
                    if let Some(button) = &row.mute_button {
                        set_mute_image(button, target);
                    }
                }
            }
            Err(err) => tracing::warn!("menu bar mute change failed: {err}"),
        }
    }
}

/// Background worker: query the host off the main thread and publish the
/// resulting panel and levels for the timer to apply.
///
/// The channel set is recomputed about once a second; levels are refreshed on
/// every pass. This mirrors the former main-thread cadence, but no CoreAudio or
/// AppKit call ever runs on the main thread, so the application cannot be
/// blocked while enumerating devices, processes or application icons.
fn worker(host: Arc<Host>, shared: Arc<Mutex<Option<Ready>>>) {
    let mut channels: Vec<ChannelId> = Vec::new();
    let mut tick: u32 = 0;
    loop {
        std::thread::sleep(Duration::from_millis(250));
        let panel = if tick.is_multiple_of(4) {
            let panel = compute_panel(&host);
            channels = panel
                .descriptors
                .iter()
                .map(|descriptor| descriptor.channel.clone())
                .collect();
            Some(panel)
        } else {
            None
        };
        let backend = host.backend();
        let levels: Vec<f32> = channels
            .iter()
            .map(|channel| {
                backend
                    .meter_source(channel)
                    .ok()
                    .and_then(|reading| reading.level)
                    .map(|level| level.peak.clamp(0.0, 1.0))
                    .unwrap_or(0.0)
            })
            .collect();
        tick = tick.wrapping_add(1);
        *shared.lock() = Some(Ready { panel, levels });
    }
}

/// Compute the popover rows from live host state.
///
/// Runs on the worker thread; it only produces plain data and never touches
/// AppKit.
fn compute_panel(host: &Host) -> Panel {
    // Refresh the mixer so device/process changes are picked up.
    let _ = host.refresh();
    let capabilities = host.capabilities();
    let snapshot = host.snapshot().ok();
    let channels = host.channels();

    let mut descriptors = Vec::new();

    // The system mix is always the first strip.
    descriptors.push(Descriptor {
        channel: ChannelId::LocalSystem,
        name: "System Output".to_string(),
        symbol: "speaker.wave.2",
        icon: None,
        volume: snapshot.as_ref().and_then(|s| s.master_volume),
        muted: snapshot.as_ref().and_then(|s| s.master_muted),
        volume_enabled: capabilities.master_volume,
        mute_enabled: capabilities.device_mute,
    });

    for direction in [Direction::Output, Direction::Input] {
        let Some(device) = default_device(&snapshot, direction) else {
            continue;
        };
        descriptors.push(Descriptor {
            channel: ChannelId::LocalDevice(DeviceRef {
                id: device.id.clone(),
                direction,
            }),
            name: format!("{} ({})", device.name, direction.label()),
            symbol: match direction {
                Direction::Input => "mic",
                Direction::Output => "hifispeaker",
            },
            icon: None,
            volume: device.volume,
            muted: device.muted,
            volume_enabled: capabilities.device_volume,
            mute_enabled: capabilities.device_mute,
        });
    }

    // Per-application strips, keeping the same helper filtering the main mixer
    // uses so daemons never masquerade as sources.
    let process_state: HashMap<String, (Option<f32>, Option<bool>)> = snapshot
        .as_ref()
        .map(|s| {
            s.processes
                .iter()
                .map(|p| (p.id.clone(), (p.volume, p.muted)))
                .collect()
        })
        .unwrap_or_default();

    let applications: Vec<_> = channels
        .iter()
        .filter(|channel| {
            matches!(channel.id, ChannelId::LocalApplication(_))
                && channel.kind == ProcessKind::Application
        })
        .collect();

    for channel in applications.iter().take(MAX_APP_ROWS) {
        let ChannelId::LocalApplication(id) = &channel.id else {
            continue;
        };
        let (volume, muted) = process_state.get(id).copied().unwrap_or((None, None));
        descriptors.push(Descriptor {
            channel: channel.id.clone(),
            name: channel.name.clone(),
            symbol: "waveform",
            icon: channel.icon.clone(),
            volume,
            muted,
            volume_enabled: capabilities.per_process_volume,
            mute_enabled: capabilities.per_process_mute,
        });
    }

    let note = if !capabilities.process_enumeration {
        Some("Per-application control needs macOS 14.2 or newer".to_string())
    } else if applications.len() > MAX_APP_ROWS {
        Some(format!(
            "and {} more — open EUTERPE for the full mixer",
            applications.len() - MAX_APP_ROWS
        ))
    } else {
        None
    };

    Panel { descriptors, note }
}

/// The default endpoint for a direction, when the snapshot provides one.
fn default_device(
    snapshot: &Option<AudioSnapshot>,
    direction: Direction,
) -> Option<&AudioDevice> {
    let snapshot = snapshot.as_ref()?;
    let id = match direction {
        Direction::Input => snapshot.default_input.as_ref()?,
        Direction::Output => snapshot.default_output.as_ref()?,
    };
    snapshot
        .devices
        .iter()
        .find(|device| device.direction == direction && &device.id == id)
}

/// An empty, correctly sized content view.
fn empty_view(height: f32, mtm: MainThreadMarker) -> Retained<NSView> {
    NSView::initWithFrame(
        NSView::alloc(mtm),
        NSRect::new(
            NSPoint::new(0.0, 0.0),
            NSSize::new(f64::from(POPOVER_WIDTH), f64::from(height)),
        ),
    )
}

/// A frame whose `top` edge sits `top` points below the view's top edge.
///
/// AppKit's default coordinate origin is bottom-left, so rows are laid out from
/// the top down by subtracting from the total height.
fn frame_from_top(total: f32, top: f32, height: f32, x: f32, width: f32) -> NSRect {
    NSRect::new(
        NSPoint::new(f64::from(x), f64::from(total - top - height)),
        NSSize::new(f64::from(width), f64::from(height)),
    )
}

/// Load an SF Symbol, when the running macOS provides it.
fn symbol_image(name: &str) -> Option<Retained<NSImage>> {
    NSImage::imageWithSystemSymbolName_accessibilityDescription(
        &NSString::from_str(name),
        None,
    )
}

/// Decode a `data:image/png;base64,...` URI into an image.
fn image_from_data_uri(uri: &str) -> Option<Retained<NSImage>> {
    let encoded = uri.strip_prefix("data:image/png;base64,")?;
    let bytes = base64::engine::general_purpose::STANDARD.decode(encoded).ok()?;
    if bytes.is_empty() {
        return None;
    }
    // SAFETY: `bytes` is a valid, non-empty buffer for the duration of the call
    // and `NSData` copies it.
    let data = unsafe {
        NSData::dataWithBytes_length(bytes.as_ptr().cast::<c_void>(), bytes.len() as NSUInteger)
    };
    NSImage::initWithData(NSImage::alloc(), &data)
}

/// Point a mute button at the right speaker symbol for its state.
fn set_mute_image(button: &NSButton, muted: bool) {
    let name = if muted {
        "speaker.slash.fill"
    } else {
        "speaker.wave.2.fill"
    };
    if let Some(image) = symbol_image(name) {
        button.setImage(Some(&image));
    }
}
