//! Minimal single-panel AppKit host for Slint's software renderer.
//! All AppKit objects and Slint callbacks stay on the main thread.
use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};
use std::time::{Duration, Instant};

use objc2::rc::{Retained, autoreleasepool};
use objc2::{AnyThread, ClassType, DefinedClass, MainThreadOnly, define_class, msg_send, sel};
use objc2_app_kit::{
    NSAppearance, NSAppearanceCustomization, NSAppearanceNameAqua, NSAppearanceNameDarkAqua,
    NSApplication, NSApplicationActivationPolicy,
    NSApplicationDidChangeScreenParametersNotification, NSAutoresizingMaskOptions,
    NSBackingStoreType, NSBitmapImageRep, NSCellImagePosition, NSColor, NSCompositingOperation,
    NSCursor, NSCursorFrameResizeDirections, NSCursorFrameResizePosition, NSDeviceRGBColorSpace,
    NSEvent, NSEventMask, NSFloatingWindowLevel, NSImage, NSNormalWindowLevel, NSPanel, NSScreen,
    NSStatusBar, NSStatusItem, NSTrackingArea, NSTrackingAreaOptions, NSVariableStatusItemLength,
    NSView, NSVisualEffectBlendingMode, NSVisualEffectMaterial, NSVisualEffectState,
    NSVisualEffectView, NSWindowStyleMask,
};
use objc2_foundation::{
    MainThreadMarker, NSData, NSDate, NSDefaultRunLoopMode, NSNotification, NSNotificationCenter,
    NSObject, NSObjectProtocol, NSPoint, NSRect, NSSize, NSString,
};
use slint::platform::software_renderer::{
    PhysicalRegion, PremultipliedRgbaColor, RepaintBufferType, SoftwareRenderer,
};
use slint::platform::{Platform, PointerEventButton, Renderer, WindowAdapter, WindowEvent};
use slint::{LogicalPosition, LogicalSize, PhysicalSize, PlatformError, Window};

use crate::config::{
    COLLAPSED_HEIGHT, Edges, Geometry, MAX_HEIGHT, MAX_WIDTH, MIN_HEIGHT, MIN_WIDTH, Settings,
};
use crate::platform::placement::Placement;
use crate::platform::{Backdrop, CANDIDATE_GAP, CANDIDATE_PANEL, Rect, TrayAction, panel_origin};

/// Corner radius of the keyboard window while the blur is shown.
const GLASS_RADIUS: f64 = 16.0;

type TrayCallback = Box<dyn Fn(TrayAction)>;

struct TrayState {
    item: Retained<NSStatusItem>,
    _target: Retained<TrayTarget>,
}

thread_local! {
    static QUIT: Cell<bool> = const { Cell::new(false) };
    static PANEL: RefCell<Weak<PanelAdapter>> = const { RefCell::new(Weak::new()) };
    static LATEST_SECONDARY: RefCell<Weak<PanelAdapter>> = const { RefCell::new(Weak::new()) };
    static QUICK_PANEL: RefCell<Weak<PanelAdapter>> = const { RefCell::new(Weak::new()) };
    static TRAY_PANEL: RefCell<Weak<PanelAdapter>> = const { RefCell::new(Weak::new()) };
    static SUBMENU_PANEL: RefCell<Weak<PanelAdapter>> = const { RefCell::new(Weak::new()) };
    static CANDIDATE_PANEL_ADAPTER: RefCell<Weak<PanelAdapter>> = const { RefCell::new(Weak::new()) };
    static TRAY_CALLBACK: RefCell<Option<TrayCallback>> = const { RefCell::new(None) };
    static TRAY_STATE: RefCell<Option<TrayState>> = const { RefCell::new(None) };
}

pub fn apply_settings(settings: &Settings) {
    PANEL.with_borrow(|weak| {
        if let Some(adapter) = weak.upgrade() {
            adapter.placement.set(Placement::new(settings.geometry));
            adapter.restore_placement();
            adapter.panel.setAlphaValue(settings.opacity);
            adapter.panel.setFloatingPanel(settings.always_on_top);
            adapter.panel.setLevel(if settings.always_on_top {
                NSFloatingWindowLevel
            } else {
                NSNormalWindowLevel
            });
            if settings.always_on_top {
                adapter.panel.orderFrontRegardless();
            }
        }
    });
}
pub fn set_always_on_top(always_on_top: bool) {
    PANEL.with_borrow(|weak| {
        if let Some(adapter) = weak.upgrade() {
            adapter.panel.setFloatingPanel(always_on_top);
            adapter.panel.setLevel(if always_on_top {
                NSFloatingWindowLevel
            } else {
                NSNormalWindowLevel
            });
            if always_on_top {
                adapter.panel.orderFrontRegardless();
            }
        }
    });
}
pub fn set_collapsed(collapsed: bool, expanded_height: f64) {
    PANEL.with_borrow(|weak| {
        if let Some(adapter) = weak.upgrade() {
            adapter.change_geometry(|current| {
                if collapsed {
                    current.collapse_bottom_left(COLLAPSED_HEIGHT)
                } else {
                    current.expand_bottom_left(expanded_height.clamp(MIN_HEIGHT, MAX_HEIGHT))
                }
            });
        }
    });
}
pub fn geometry() -> Option<Geometry> {
    PANEL.with_borrow(|weak| weak.upgrade().map(|adapter| adapter.geometry()))
}
/// The place and size the user chose; differs from `geometry` while a screen
/// is missing or too small.
pub fn wanted_geometry() -> Option<Geometry> {
    PANEL.with_borrow(|weak| {
        weak.upgrade().map(|adapter| {
            adapter.finish_drag();
            adapter.placement.get().wanted()
        })
    })
}
pub fn set_opacity(opacity: f64) {
    PANEL.with_borrow(|weak| {
        if let Some(adapter) = weak.upgrade() {
            adapter.panel.setAlphaValue(opacity.clamp(0.3, 1.0));
        }
    });
}
pub fn resize_by(factor: f64) {
    PANEL.with_borrow(|weak| {
        if let Some(adapter) = weak.upgrade() {
            adapter.change_geometry(|current| Geometry {
                width: (current.width * factor).clamp(MIN_WIDTH, MAX_WIDTH),
                height: (current.height * factor).clamp(MIN_HEIGHT, MAX_HEIGHT),
                ..current
            });
        }
    });
}
pub fn set_window_size(width: f64, height: f64) {
    PANEL.with_borrow(|weak| {
        if let Some(adapter) = weak.upgrade() {
            adapter.change_geometry(|current| Geometry {
                width: width.clamp(MIN_WIDTH, MAX_WIDTH),
                height: height.clamp(MIN_HEIGHT, MAX_HEIGHT),
                ..current
            });
        }
    });
}
/// Shows the system blur behind the main keyboard, or hides it for `None`.
/// Reduce Transparency is handled by AppKit, which then draws a solid color.
pub fn set_backdrop(backdrop: Option<Backdrop>) {
    PANEL.with_borrow(|weak| {
        let Some(adapter) = weak.upgrade() else {
            return;
        };
        let blur = adapter.blur.borrow();
        let Some(blur) = blur.as_ref() else {
            return;
        };
        if let Some(backdrop) = backdrop {
            // SAFETY: both names are immutable constants owned by AppKit.
            let name = unsafe {
                match backdrop {
                    Backdrop::Light => NSAppearanceNameAqua,
                    Backdrop::Dark => NSAppearanceNameDarkAqua,
                }
            };
            blur.setAppearance(NSAppearance::appearanceNamed(name).as_deref());
        }
        let shown = backdrop.is_some();
        blur.setHidden(!shown);
        adapter.panel.setOpaque(!shown);
        let color = if shown {
            NSColor::clearColor()
        } else {
            NSColor::windowBackgroundColor()
        };
        adapter.panel.setBackgroundColor(Some(&color));
        let radius = if shown { GLASS_RADIUS } else { 0.0 };
        round_layer(blur, radius);
        if let Some(view) = adapter.view.borrow().as_ref() {
            round_layer(view, radius);
        }
        adapter.panel.invalidateShadow();
        adapter.dirty.set(true);
    });
}

/// Whether macOS shows apps in dark mode.
pub fn system_is_dark() -> bool {
    // The dark appearances are named `…DarkAqua`, also with more contrast.
    MainThreadMarker::new().is_some_and(|mtm| {
        NSApplication::sharedApplication(mtm)
            .effectiveAppearance()
            .name()
            .to_string()
            .contains("Dark")
    })
}

/// How much of the theme background covers the blur.
pub fn backdrop_tint() -> f32 {
    PANEL.with_borrow(|weak| {
        let shown = weak.upgrade().is_some_and(|adapter| {
            let blur = adapter.blur.borrow();
            blur.as_ref().is_some_and(|blur| !blur.isHidden())
        });
        if shown { 0.3 } else { 1.0 }
    })
}

fn round_layer(view: &NSView, radius: f64) {
    view.setWantsLayer(true);
    // SAFETY: after `setWantsLayer(true)`, `view.layer` is an AppKit-owned CALayer;
    // `setCornerRadius:` (CGFloat/f64) and `setMasksToBounds:` (bool) are standard selectors.
    unsafe {
        let layer: *mut objc2::runtime::AnyObject = msg_send![view, layer];
        if !layer.is_null() {
            let _: () = msg_send![layer, setCornerRadius: radius];
            let _: () = msg_send![layer, setMasksToBounds: true];
        }
    }
}

fn apply_rounded_corners(adapter: &PanelAdapter, radius: f64) {
    adapter.panel.setOpaque(false);
    adapter
        .panel
        .setBackgroundColor(Some(&NSColor::clearColor()));
    if let Some(view) = adapter.view.borrow().as_ref() {
        round_layer(view, radius);
    }
}

pub fn configure_quick_settings_window() {
    let quick = QUICK_PANEL.with_borrow_mut(|slot| {
        if let Some(existing) = slot.upgrade() {
            return Some(existing);
        }
        let latest = LATEST_SECONDARY.with_borrow(|weak| weak.upgrade())?;
        *slot = Rc::downgrade(&latest);
        Some(latest)
    });
    let Some(quick) = quick else {
        return;
    };
    let size = NSSize::new(288.0, 436.0);
    quick.panel.setContentMinSize(size);
    quick.panel.setContentMaxSize(size);
    quick.panel.setFloatingPanel(true);
    quick.panel.setLevel(NSFloatingWindowLevel);
    apply_rounded_corners(&quick, 12.0);
    if let Some(main_geo) = geometry() {
        let desired = Geometry {
            x: main_geo.x + main_geo.width - size.width,
            y: main_geo.y + main_geo.height + 8.0,
            width: size.width,
            height: size.height,
        };
        quick.set_geometry(desired);
    } else {
        let cur = quick.geometry();
        quick.set_geometry(Geometry {
            width: size.width,
            height: size.height,
            ..cur
        });
    }
    quick.panel.orderFrontRegardless();
}
pub fn configure_tray_menu_window() {
    let Some(mtm) = MainThreadMarker::new() else {
        return;
    };
    let tray_panel = TRAY_PANEL.with_borrow_mut(|slot| {
        if let Some(existing) = slot.upgrade() {
            return Some(existing);
        }
        let latest = LATEST_SECONDARY.with_borrow(|weak| weak.upgrade())?;
        *slot = Rc::downgrade(&latest);
        Some(latest)
    });
    let Some(tray_panel) = tray_panel else {
        return;
    };
    let size = NSSize::new(248.0, 356.0);
    tray_panel.title_drag.set(false);
    tray_panel.panel.setContentMinSize(size);
    tray_panel.panel.setContentMaxSize(size);
    tray_panel.panel.setFloatingPanel(true);
    tray_panel.panel.setLevel(NSFloatingWindowLevel);
    apply_rounded_corners(&tray_panel, 12.0);
    let anchor = TRAY_STATE.with_borrow(|slot| {
        let state = slot.as_ref()?;
        let button = state.item.button(mtm)?;
        let win = button.window()?;
        Some(win.frame())
    });
    if let Some(btn_frame) = anchor {
        let desired = Geometry {
            x: btn_frame.origin.x + btn_frame.size.width - size.width,
            y: btn_frame.origin.y - size.height - 4.0,
            width: size.width,
            height: size.height,
        };
        tray_panel.set_geometry(desired);
    } else {
        let cur = tray_panel.geometry();
        tray_panel.set_geometry(Geometry {
            width: size.width,
            height: size.height,
            ..cur
        });
    }
    tray_panel.panel.orderFrontRegardless();
}

/// Tray submenu flyout: same panel setup as the tray menu, placed to its left
/// with the first row level with the hovered row (`row_y` from the menu top).
pub fn configure_tray_submenu_window(height: f64, row_y: f64) {
    let flyout = SUBMENU_PANEL.with_borrow_mut(|slot| {
        if let Some(existing) = slot.upgrade() {
            return Some(existing);
        }
        let latest = LATEST_SECONDARY.with_borrow(|weak| weak.upgrade())?;
        *slot = Rc::downgrade(&latest);
        Some(latest)
    });
    let Some(flyout) = flyout else {
        return;
    };
    let size = NSSize::new(200.0, height);
    flyout.title_drag.set(false);
    flyout.panel.setContentMinSize(size);
    flyout.panel.setContentMaxSize(size);
    flyout.panel.setFloatingPanel(true);
    flyout.panel.setLevel(NSFloatingWindowLevel);
    apply_rounded_corners(&flyout, 12.0);
    let menu = TRAY_PANEL.with_borrow(|weak| {
        weak.upgrade().map(|a| {
            let screen_left = a.panel.screen().map_or(0.0, |s| s.visibleFrame().origin.x);
            (a.panel.frame(), screen_left)
        })
    });
    if let Some((menu, screen_left)) = menu {
        // Cocoa y grows upward: the flyout's top sits `row_y - 8` below the
        // menu's top, so its first row (8px padding) meets the hovered row.
        let top = menu.origin.y + menu.size.height - (row_y - 8.0);
        // Open to the left; with no room there, open to the right.
        let left = menu.origin.x - size.width - 4.0;
        flyout.set_geometry(Geometry {
            x: if left < screen_left {
                menu.origin.x + menu.size.width + 4.0
            } else {
                left
            },
            y: (top - size.height).max(menu.origin.y),
            width: size.width,
            height: size.height,
        });
    }
    flyout.panel.orderFrontRegardless();
}

/// Floating candidate panel: no title bar, on the screen with the focused window.
pub fn configure_candidate_window() {
    let Some(mtm) = MainThreadMarker::new() else {
        return;
    };
    let candidates = CANDIDATE_PANEL_ADAPTER.with_borrow_mut(|slot| {
        if let Some(existing) = slot.upgrade() {
            return Some(existing);
        }
        let latest = LATEST_SECONDARY.with_borrow(|weak| weak.upgrade())?;
        latest.title_drag.set(false);
        *slot = Rc::downgrade(&latest);
        Some(latest)
    });
    let Some(candidates) = candidates else {
        return;
    };
    let (width, height) = CANDIDATE_PANEL;
    let size = NSSize::new(width, height);
    candidates.panel.setContentMinSize(size);
    candidates.panel.setContentMaxSize(size);
    candidates.panel.setFloatingPanel(true);
    candidates.panel.setLevel(NSFloatingWindowLevel);
    apply_rounded_corners(&candidates, 10.0);
    // Cocoa y grows upward from the bottom of the first screen.
    let top = NSScreen::screens(mtm)
        .iter()
        .next()
        .map_or(0.0, |screen| screen.frame().size.height);
    if let Some(screen) = NSScreen::mainScreen(mtm) {
        let frame = screen.visibleFrame();
        let work = Rect {
            x: frame.origin.x,
            y: top - frame.origin.y - frame.size.height,
            width: frame.size.width,
            height: frame.size.height,
        };
        let (x, y) = panel_origin(work, width, height, CANDIDATE_GAP);
        candidates.set_geometry(Geometry {
            x,
            y: top - y - height,
            width,
            height,
        });
    }
    candidates.panel.orderFrontRegardless();
}

fn point_in_rect(pt: NSPoint, rect: NSRect) -> bool {
    pt.x >= rect.origin.x
        && pt.x <= rect.origin.x + rect.size.width
        && pt.y >= rect.origin.y
        && pt.y <= rect.origin.y + rect.size.height
}

pub fn is_mouse_button_down() -> bool {
    NSEvent::pressedMouseButtons() != 0
}

/// Whether a mouse button is down, or was pressed since the last call, outside
/// the keyboard and candidate panels.
pub fn is_click_outside_keyboard() -> bool {
    let pressed = crate::platform::take_mouse_press();
    if !pressed && !is_mouse_button_down() {
        return false;
    }
    let pt = NSEvent::mouseLocation();
    let inside = |weak: &Weak<PanelAdapter>| {
        weak.upgrade()
            .is_some_and(|a| a.panel.isVisible() && point_in_rect(pt, a.panel.frame()))
    };
    !PANEL.with_borrow(inside) && !CANDIDATE_PANEL_ADAPTER.with_borrow(inside)
}

pub fn is_click_outside_popovers() -> bool {
    if !is_mouse_button_down() {
        return false;
    }
    let pt = NSEvent::mouseLocation();
    let in_quick = QUICK_PANEL.with_borrow(|weak| {
        weak.upgrade()
            .is_some_and(|a| a.panel.isVisible() && point_in_rect(pt, a.panel.frame()))
    });
    if in_quick {
        return false;
    }
    let in_tray = TRAY_PANEL.with_borrow(|weak| {
        weak.upgrade()
            .is_some_and(|a| a.panel.isVisible() && point_in_rect(pt, a.panel.frame()))
    });
    if in_tray {
        return false;
    }
    let in_flyout = SUBMENU_PANEL.with_borrow(|weak| {
        weak.upgrade()
            .is_some_and(|a| a.panel.isVisible() && point_in_rect(pt, a.panel.frame()))
    });
    if in_flyout {
        return false;
    }
    // Exclude the Menu Bar status button so clicking it lets trayClicked: toggle cleanly.
    let in_status_btn = MainThreadMarker::new().is_some_and(|mtm| {
        TRAY_STATE.with_borrow(|slot| {
            slot.as_ref()
                .and_then(|s| s.item.button(mtm))
                .and_then(|b| b.window())
                .is_some_and(|w| point_in_rect(pt, w.frame()))
        })
    });
    if in_status_btn {
        return false;
    }
    // Exclude the bottom-right `⋯` Quick Settings button on MainWindow.
    let in_more_btn = PANEL.with_borrow(|weak| {
        weak.upgrade().is_some_and(|a| {
            let f = a.panel.frame();
            let more = NSRect::new(
                NSPoint::new(f.origin.x + f.size.width - 42.0, f.origin.y),
                NSSize::new(42.0, 42.0),
            );
            a.panel.isVisible() && point_in_rect(pt, more)
        })
    });
    !in_more_btn
}
pub fn reset_geometry() {
    PANEL.with_borrow(|weak| {
        if let Some(adapter) = weak.upgrade() {
            adapter.change_geometry(|_| Geometry::default());
        }
    });
}

pub fn set_visible(visible: bool) {
    PANEL.with_borrow(|weak| {
        if let Some(adapter) = weak.upgrade() {
            if visible {
                adapter.bring_to_front();
            } else {
                adapter.panel.orderOut(None);
            }
        }
    });
}

const TRAY_ICON_PNG: &[u8] = include_bytes!("../../logo-64x64.png");
const APP_ICON_PNG: &[u8] = include_bytes!("../../logo-128x128.png");

fn image_from_png(bytes: &[u8], point_size: Option<f64>) -> Option<Retained<NSImage>> {
    let data = NSData::with_bytes(bytes);
    let image = NSImage::initWithData(NSImage::alloc(), &data)?;
    if let Some(side) = point_size {
        image.setSize(NSSize::new(side, side));
    }
    Some(image)
}

pub fn install_tray(on_action: impl Fn(TrayAction) + 'static) -> Result<(), String> {
    let mtm = MainThreadMarker::new().ok_or("AppKit menu bar must run on the main thread")?;
    TRAY_CALLBACK.with_borrow_mut(|slot| *slot = Some(Box::new(on_action)));
    TRAY_STATE.with_borrow_mut(|slot| {
        if slot.is_some() {
            return;
        }
        let bar = NSStatusBar::systemStatusBar();
        let item = bar.statusItemWithLength(NSVariableStatusItemLength);
        let target = TrayTarget::new(mtm);
        if let Some(button) = item.button(mtm) {
            if let Some(icon) = image_from_png(TRAY_ICON_PNG, Some(18.0)) {
                button.setImage(Some(&icon));
                button.setTitle(&NSString::from_str(""));
            } else {
                button.setTitle(&NSString::from_str("⌨"));
            }
            // SAFETY: target is a live main-thread TrayTarget with matching selector.
            unsafe {
                button.setTarget(Some(&target));
                button.setAction(Some(sel!(trayClicked:)));
            }
            // Left and right click both open the tray menu, as on Windows.
            button.sendActionOn(NSEventMask::LeftMouseUp | NSEventMask::RightMouseUp);
        }
        *slot = Some(TrayState {
            item,
            _target: target,
        });
    });
    Ok(())
}

/// Physical Keyboard Remapping indicator: the menu bar item shows the active
/// language code (for example "KO") beside the logo while remapping is on.
pub fn set_remap_indicator(code: Option<&str>) {
    let Some(mtm) = MainThreadMarker::new() else {
        return;
    };
    TRAY_STATE.with_borrow(|slot| {
        let Some(button) = slot.as_ref().and_then(|state| state.item.button(mtm)) else {
            return;
        };
        // The logo stays; the code stands beside it.
        button.setImagePosition(NSCellImagePosition::ImageLeft);
        let icon = image_from_png(TRAY_ICON_PNG, Some(18.0));
        button.setImage(icon.as_deref());
        let title = match (code, icon.is_some()) {
            (Some(code), _) => code,
            (None, true) => "",
            (None, false) => "⌨",
        };
        button.setTitle(&NSString::from_str(title));
        let tip = match code {
            Some(code) => format!("MindsKiBoard: physical keyboard remapping ({code})"),
            None => "MindsKiBoard".into(),
        };
        button.setToolTip(Some(&NSString::from_str(&tip)));
    });
}

pub fn quit() {
    TRAY_STATE.with_borrow_mut(|slot| {
        if let Some(state) = slot.take() {
            NSStatusBar::systemStatusBar().removeStatusItem(&state.item);
        }
    });
    QUIT.set(true);
}

pub fn initialize() -> Result<(), Box<dyn std::error::Error>> {
    let mtm = MainThreadMarker::new().ok_or("AppKit must run on the main thread")?;
    let app = NSApplication::sharedApplication(mtm);
    if app.activationPolicy() != NSApplicationActivationPolicy::Accessory
        && !app.setActivationPolicy(NSApplicationActivationPolicy::Accessory)
    {
        return Err(format!("cannot select accessory activation policy (current: {:?}); launch from a macOS GUI login session", app.activationPolicy()).into());
    }
    // Never activate the app or make the panel key on launch/show.
    if let Some(icon) = image_from_png(APP_ICON_PNG, None) {
        // SAFETY: valid retained NSImage on the main thread.
        unsafe { app.setApplicationIconImage(Some(&icon)) };
    }
    app.finishLaunching();
    super::request_accessibility();
    QUIT.set(false);
    slint::platform::set_platform(Box::new(Host {
        app,
        adapters: RefCell::new(Vec::new()),
        mtm,
    }))?;
    Ok(())
}

struct Host {
    app: Retained<NSApplication>,
    adapters: RefCell<Vec<Rc<PanelAdapter>>>,
    mtm: MainThreadMarker,
}

/// Closures posted from other threads by `slint::invoke_from_event_loop`
/// (the physical remap hook thread). Run on the main thread by the loop.
static PROXY_QUEUE: std::sync::Mutex<Vec<Box<dyn FnOnce() + Send>>> =
    std::sync::Mutex::new(Vec::new());
/// `NSEventTypeApplicationDefined`.
const APPLICATION_DEFINED_EVENT: usize = 15;

struct Proxy;

impl slint::platform::EventLoopProxy for Proxy {
    fn quit_event_loop(&self) -> Result<(), slint::EventLoopError> {
        self.invoke_from_event_loop(Box::new(|| QUIT.set(true)))
    }
    fn invoke_from_event_loop(
        &self,
        event: Box<dyn FnOnce() + Send>,
    ) -> Result<(), slint::EventLoopError> {
        PROXY_QUEUE
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .push(event);
        // Wake `nextEventMatchingMask` with an application-defined event.
        // NSApplication documents postEvent:atStart: as callable from subthreads.
        autoreleasepool(|_| {
            // SAFETY: class messages with the documented argument types; the
            // event is autoreleased in this pool after being posted.
            unsafe {
                let event: *mut objc2::runtime::AnyObject = msg_send![
                    objc2::class!(NSEvent),
                    otherEventWithType: APPLICATION_DEFINED_EVENT,
                    location: NSPoint::new(0.0, 0.0),
                    modifierFlags: 0usize,
                    timestamp: 0.0f64,
                    windowNumber: 0isize,
                    context: std::ptr::null_mut::<objc2::runtime::AnyObject>(),
                    subtype: 0i16,
                    data1: 0isize,
                    data2: 0isize
                ];
                if event.is_null() {
                    return;
                }
                let app: *mut objc2::runtime::AnyObject =
                    msg_send![objc2::class!(NSApplication), sharedApplication];
                let _: () = msg_send![app, postEvent: event, atStart: false];
            }
        });
        Ok(())
    }
}

fn run_posted_closures() {
    let posted = std::mem::take(&mut *PROXY_QUEUE.lock().unwrap_or_else(|e| e.into_inner()));
    for closure in posted {
        closure();
    }
}

impl Platform for Host {
    fn new_event_loop_proxy(&self) -> Option<Box<dyn slint::platform::EventLoopProxy>> {
        Some(Box::new(Proxy))
    }

    fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, PlatformError> {
        let is_main = self.adapters.borrow().is_empty();
        let adapter = PanelAdapter::new(self.mtm, is_main)?;
        self.adapters.borrow_mut().push(adapter.clone());
        Ok(adapter)
    }

    fn run_event_loop(&self) -> Result<(), PlatformError> {
        while !QUIT.get() {
            autoreleasepool(|_| {
                slint::platform::update_timers_and_animations();
                if QUIT.get() {
                    return;
                }
                let adapters: Vec<_> = self.adapters.borrow().clone();
                let mut frame: Option<Duration> = None;
                for adapter in adapters {
                    adapter.sync_geometry();
                    adapter.finish_drag();
                    // Events during an animation do not add frames to it.
                    let now = Instant::now();
                    if let Some(wait) = adapter
                        .next_frame
                        .get()
                        .and_then(|next| next.checked_duration_since(now))
                        .filter(|wait| !wait.is_zero() && adapter.panel.isVisible())
                    {
                        frame = Some(frame.map_or(wait, |frame| frame.min(wait)));
                        continue;
                    }
                    let was_animating = adapter.next_frame.take().is_some();
                    // A hidden panel stays dirty until it is shown: Slint asks
                    // for no further redraw until this one is drawn.
                    if adapter.panel.isVisible()
                        && adapter.dirty.replace(false)
                        && let Some(view) = adapter.view.borrow().as_ref()
                    {
                        adapter.render_changes(view);
                        view.displayIfNeeded();
                        // Draw until the last frame reports no animation.
                        if adapter.window.has_active_animations() {
                            adapter.dirty.set(true);
                            adapter.next_frame.set(Some(now + FRAME));
                            let wait = FRAME.saturating_sub(now.elapsed());
                            frame = Some(frame.map_or(wait, |frame| frame.min(wait)));
                        } else if was_animating {
                            // Drawing only the changes can leave single pixels
                            // at moving edges: finish with a whole image.
                            adapter.rendered.set(None);
                            adapter.dirty.set(true);
                            frame = Some(Duration::ZERO);
                        }
                    }
                }
                // Sleep in AppKit until an OS event, the next actual Slint timer
                // or the next frame of a running animation. No recurring timer is
                // installed for an idle or hidden panel.
                let timer = slint::platform::duration_until_next_timer_update();
                let deadline = match timer.into_iter().chain(frame).min() {
                    Some(delay) => NSDate::dateWithTimeIntervalSinceNow(delay.as_secs_f64()),
                    None => NSDate::distantFuture(),
                };
                // SAFETY: NSDefaultRunLoopMode is a system-owned immutable constant.
                let event = self.app.nextEventMatchingMask_untilDate_inMode_dequeue(
                    NSEventMask::Any,
                    Some(&deadline),
                    unsafe { NSDefaultRunLoopMode },
                    true,
                );
                // An animation starts at Slint's current time, which stood still
                // during the sleep.
                slint::platform::update_timers_and_animations();
                if let Some(event) = event {
                    self.app.sendEvent(&event);
                }
                run_posted_closures();
            });
        }
        Ok(())
    }
}

/// Time between two frames of an animation.
const FRAME: Duration = Duration::from_millis(16);

struct PanelAdapter {
    is_main: bool,
    /// The top 36px drags the window (main keyboard, Settings, Quick
    /// Settings). Menus have no title bar: their first row must stay clickable.
    title_drag: Cell<bool>,
    window: Window,
    renderer: SoftwareRenderer,
    panel: Retained<KeyboardPanel>,
    view: RefCell<Option<Retained<KeyboardView>>>,
    /// System blur behind the main keyboard; hidden unless a theme uses it.
    blur: RefCell<Option<Retained<NSVisualEffectView>>>,
    /// The last image. Slint draws only what changed into it.
    pixels: RefCell<Vec<PremultipliedRgbaColor>>,
    /// Size and scale of `pixels`, or none when the whole window must be drawn.
    rendered: Cell<Option<(PhysicalSize, f32)>>,
    dirty: Cell<bool>,
    /// While an animation runs: when to draw again.
    next_frame: Cell<Option<Instant>>,
    size: Cell<PhysicalSize>,
    scale: Cell<f32>,
    observer: RefCell<Option<Retained<DisplayObserver>>>,
    /// The edges being dragged, with the pointer and window at the start.
    resizing: Cell<Option<(Edges, NSPoint, Geometry)>>,
    /// Where the user put the main keyboard.
    placement: Cell<Placement>,
    /// The user holds the title bar or an edge. AppKit reports no mouse up
    /// after a title bar drag.
    dragging: Cell<bool>,
    /// Whether the pointer shows a resize cursor.
    edge_cursor: Cell<bool>,
}

impl PanelAdapter {
    fn new(mtm: MainThreadMarker, is_main: bool) -> Result<Rc<Self>, PlatformError> {
        let frame = if is_main {
            NSRect::new(NSPoint::new(160.0, 160.0), NSSize::new(820.0, 310.0))
        } else {
            NSRect::new(NSPoint::new(220.0, 220.0), NSSize::new(720.0, 480.0))
        };
        // SAFETY: Main-thread allocation, valid AppKit frame/style; panel ownership
        // is retained by the adapter and released normally, never by close().
        let panel = KeyboardPanel::new_borderless(mtm, frame, !is_main);
        unsafe {
            panel.setReleasedWhenClosed(false);
        }
        panel.setFloatingPanel(true);
        panel.setBecomesKeyOnlyIfNeeded(true);
        panel.setHidesOnDeactivate(false);
        panel.setLevel(NSFloatingWindowLevel);
        panel.setMovableByWindowBackground(false);
        panel.setAcceptsMouseMovedEvents(true);
        if !is_main {
            panel.setTitle(&NSString::from_str("MindsKiBoard Settings"));
            panel.center();
        }
        let adapter = Rc::new_cyclic(|weak: &Weak<Self>| Self {
            is_main,
            title_drag: Cell::new(true),
            window: Window::new(weak.clone()),
            renderer: SoftwareRenderer::new_with_repaint_buffer_type(RepaintBufferType::NewBuffer),
            panel,
            view: RefCell::new(None),
            blur: RefCell::new(None),
            pixels: RefCell::new(Vec::new()),
            rendered: Cell::new(None),
            dirty: Cell::new(true),
            next_frame: Cell::new(None),
            size: Cell::new(PhysicalSize::new(0, 0)),
            scale: Cell::new(0.0),
            observer: RefCell::new(None),
            resizing: Cell::new(None),
            placement: Cell::new(Placement::new(Geometry::default())),
            dragging: Cell::new(false),
            edge_cursor: Cell::new(false),
        });
        let bounds = NSRect::new(NSPoint::new(0.0, 0.0), frame.size);
        let fill = NSAutoresizingMaskOptions::ViewWidthSizable
            | NSAutoresizingMaskOptions::ViewHeightSizable;
        let view = KeyboardView::new(mtm, bounds, Rc::downgrade(&adapter));
        view.setAutoresizingMask(fill);
        if is_main {
            // The blur must be a sibling below the keyboard: a subview would
            // cover it.
            let blur = NSVisualEffectView::initWithFrame(NSVisualEffectView::alloc(mtm), bounds);
            blur.setAutoresizingMask(fill);
            blur.setBlendingMode(NSVisualEffectBlendingMode::BehindWindow);
            blur.setMaterial(NSVisualEffectMaterial::HUDWindow);
            // The panel is never key, which would otherwise turn the blur off.
            blur.setState(NSVisualEffectState::Active);
            blur.setHidden(true);
            let container = NSView::initWithFrame(NSView::alloc(mtm), bounds);
            container.addSubview(&blur);
            container.addSubview(&view);
            adapter.panel.setContentView(Some(&container));
            adapter.blur.replace(Some(blur));
        } else {
            adapter.panel.setContentView(Some(&view));
        }
        if is_main {
            adapter
                .panel
                .setContentMaxSize(NSSize::new(MAX_WIDTH, MAX_HEIGHT));
            let observer = DisplayObserver::new(mtm, Rc::downgrade(&adapter));
            // SAFETY: observer lives with the adapter, has the declared selector,
            // receives notifications on the main AppKit thread, and unregisters on drop.
            unsafe {
                NSNotificationCenter::defaultCenter().addObserver_selector_name_object(
                    &observer,
                    sel!(screenParametersChanged:),
                    Some(NSApplicationDidChangeScreenParametersNotification),
                    None,
                );
            }
            adapter.observer.replace(Some(observer));
            PANEL.with_borrow_mut(|weak| *weak = Rc::downgrade(&adapter));
        } else {
            adapter.panel.setContentMinSize(NSSize::new(240.0, 200.0));
            LATEST_SECONDARY.with_borrow_mut(|weak| *weak = Rc::downgrade(&adapter));
        }
        adapter.view.replace(Some(view));
        adapter.sync_geometry();
        Ok(adapter)
    }

    fn geometry(&self) -> Geometry {
        let frame = self.panel.frame();
        Geometry {
            x: frame.origin.x,
            y: frame.origin.y,
            width: frame.size.width,
            height: frame.size.height,
        }
    }
    fn set_geometry(&self, geometry: Geometry) {
        let screens: Vec<_> = NSScreen::screens(self.panel.mtm())
            .iter()
            .map(|screen| {
                let frame = screen.visibleFrame();
                Geometry {
                    x: frame.origin.x,
                    y: frame.origin.y,
                    width: frame.size.width,
                    height: frame.size.height,
                }
            })
            .collect();
        let geometry = geometry.fit(&screens);
        // On an unusually small screen allow the panel to fit the available area.
        let (min_w, min_h) = if self.is_main {
            (MIN_WIDTH, MIN_HEIGHT)
        } else {
            (240.0, 200.0)
        };
        self.panel.setContentMinSize(NSSize::new(
            min_w.min(geometry.width),
            min_h.min(geometry.height),
        ));
        let frame = NSRect::new(
            NSPoint::new(geometry.x, geometry.y),
            NSSize::new(geometry.width, geometry.height),
        );
        if self.panel.frame() != frame {
            self.panel.setFrame_display(frame, true);
        }
        self.sync_geometry();
    }

    /// Runs a command that moves or resizes the main keyboard.
    fn change_geometry(&self, change: impl Fn(Geometry) -> Geometry) {
        self.finish_drag();
        let mut placement = self.placement.get();
        self.set_geometry(placement.change(self.geometry(), change));
        placement.shown(self.geometry());
        self.placement.set(placement);
    }

    /// Puts the main keyboard where the user wants it, as far as the screens
    /// allow. macOS may have moved it when a screen went away.
    fn restore_placement(&self) {
        self.finish_drag();
        let mut placement = self.placement.get();
        self.set_geometry(placement.wanted());
        placement.shown(self.geometry());
        self.placement.set(placement);
    }

    /// Takes over the place of the window once a drag has ended.
    fn finish_drag(&self) {
        if self.dragging.get() && !is_mouse_button_down() {
            self.dragging.set(false);
            let mut placement = self.placement.get();
            placement.dragged(self.geometry());
            self.placement.set(placement);
        }
    }

    /// The edges of the main keyboard under the pointer.
    fn edges_at(&self, view: &KeyboardView, event: &NSEvent) -> Option<Edges> {
        if !self.is_main {
            return None;
        }
        let point = view.convertPoint_fromView(event.locationInWindow(), None);
        let size = view.bounds().size;
        let collapsed = size.height <= COLLAPSED_HEIGHT;
        crate::platform::resize_edges(point.x, point.y, size.width, size.height, collapsed)
    }

    /// Follows the pointer in screen coordinates: the window moves under it.
    /// Returns `false` when no edge is held.
    fn resize_to_pointer(&self) -> bool {
        let Some((edges, from, start)) = self.resizing.get() else {
            return false;
        };
        let pointer = NSEvent::mouseLocation();
        let ceiling = self.panel.screen().map_or(f64::MAX, |screen| {
            let area = screen.visibleFrame();
            area.origin.y + area.size.height
        });
        let next = start.drag_edges(edges, pointer.x - from.x, pointer.y - from.y, ceiling);
        self.panel.setFrame_display(
            NSRect::new(
                NSPoint::new(next.x, next.y),
                NSSize::new(next.width, next.height),
            ),
            true,
        );
        true
    }

    /// Shows a resize cursor over an edge and the arrow again after it.
    fn update_cursor(&self, edges: Option<Edges>) {
        if edges.is_none() && !self.edge_cursor.get() {
            return;
        }
        self.edge_cursor.set(edges.is_some());
        edges
            .map_or_else(NSCursor::arrowCursor, resize_cursor)
            .set();
    }

    fn sync_geometry(&self) {
        let scale = self.panel.backingScaleFactor() as f32;
        let Some(view) = self.panel.contentView() else {
            return;
        };
        let bounds = view.bounds();
        let logical = LogicalSize::new(bounds.size.width as f32, bounds.size.height as f32);
        let physical = logical.to_physical(scale);
        if self.scale.replace(scale) != scale {
            self.window.dispatch_event(WindowEvent::ScaleFactorChanged {
                scale_factor: scale,
            });
            self.dirty.set(true);
        }
        if self.size.replace(physical) != physical {
            self.window
                .dispatch_event(WindowEvent::Resized { size: logical });
            self.dirty.set(true);
        }
    }

    /// Draws what changed since the last frame and marks only that part of the
    /// view: a pressed key must not cost a redraw of the whole window.
    fn render_changes(&self, view: &KeyboardView) {
        let current = Some((self.size.get(), self.scale.get()));
        if self.rendered.replace(current) != current {
            self.render(RepaintBufferType::NewBuffer);
            view.setNeedsDisplay(true);
            return;
        }
        let scale = f64::from(self.scale.get());
        for (origin, size) in self.render(RepaintBufferType::ReusedBuffer).iter() {
            view.setNeedsDisplayInRect(NSRect::new(
                NSPoint::new(f64::from(origin.x) / scale, f64::from(origin.y) / scale),
                NSSize::new(
                    f64::from(size.width) / scale,
                    f64::from(size.height) / scale,
                ),
            ));
        }
    }

    fn render(&self, buffer: RepaintBufferType) -> PhysicalRegion {
        let size = self.size.get();
        let (width, height) = (size.width as usize, size.height as usize);
        if width == 0 || height == 0 {
            return PhysicalRegion::default();
        }
        let mut pixels = self.pixels.borrow_mut();
        pixels.resize(width * height, PremultipliedRgbaColor::default());
        self.renderer.set_repaint_buffer_type(buffer);
        self.renderer.render(&mut pixels, width)
    }

    /// Copies the parts of the image that AppKit asks for to the screen.
    fn draw(&self, view: &KeyboardView) {
        if self.rendered.get() != Some((self.size.get(), self.scale.get())) {
            // AppKit draws before the event loop did, for example while
            // resizing. The event loop then draws the whole window once more.
            self.render(RepaintBufferType::NewBuffer);
            self.rendered.set(None);
            self.dirty.set(true);
        }
        let mut rects = std::ptr::null();
        let mut count = 0;
        // SAFETY: called from drawRect: with valid out pointers. AppKit owns the
        // returned array, which stays valid until drawRect: returns.
        let rects = unsafe {
            view.getRectsBeingDrawn_count(&mut rects, &mut count);
            if rects.is_null() || count <= 0 {
                return;
            }
            std::slice::from_raw_parts(rects, count as usize)
        };
        for rect in rects {
            self.draw_part(*rect);
        }
    }

    fn draw_part(&self, rect: NSRect) {
        let size = self.size.get();
        let scale = f64::from(self.scale.get());
        // Whole pixels around the rectangle, inside the window.
        let left = (rect.origin.x * scale).floor().max(0.0) as usize;
        let top = (rect.origin.y * scale).floor().max(0.0) as usize;
        let right = ((rect.origin.x + rect.size.width) * scale).ceil() as usize;
        let bottom = ((rect.origin.y + rect.size.height) * scale).ceil() as usize;
        let width = right.min(size.width as usize).saturating_sub(left);
        let height = bottom.min(size.height as usize).saturating_sub(top);
        if width == 0 || height == 0 {
            return;
        }
        // SAFETY: null planes asks AppKit to allocate width*height RGBA pixels.
        // The explicit stride and sample count below match every write.
        let bitmap = unsafe {
            NSBitmapImageRep::initWithBitmapDataPlanes_pixelsWide_pixelsHigh_bitsPerSample_samplesPerPixel_hasAlpha_isPlanar_colorSpaceName_bytesPerRow_bitsPerPixel(
                NSBitmapImageRep::alloc(), std::ptr::null_mut(), width as isize, height as isize,
                8, 4, true, false, NSDeviceRGBColorSpace, (width * 4) as isize, 32,
            )
        };
        let Some(bitmap) = bitmap else {
            return;
        };
        let data = bitmap.bitmapData();
        if data.is_null() {
            return;
        }
        // SAFETY: bitmap owns this contiguous RGBA allocation for the duration
        // of the draw; there is no other alias while bytes are being written.
        let bytes = unsafe { std::slice::from_raw_parts_mut(data, width * height * 4) };
        let pixels = self.pixels.borrow();
        let lines = pixels.chunks_exact(size.width as usize).skip(top);
        for (to, from) in bytes.chunks_exact_mut(width * 4).zip(lines) {
            let from = &from[left..left + width];
            for (dst, pixel) in to.as_chunks_mut::<4>().0.iter_mut().zip(from) {
                *dst = [pixel.red, pixel.green, pixel.blue, pixel.alpha];
            }
        }
        // SAFETY: bitmap and rectangles are valid; no hint dictionary is passed.
        // Slint and this NSView use a top-left origin. Ask AppKit to respect it.
        unsafe {
            bitmap.drawInRect_fromRect_operation_fraction_respectFlipped_hints(
                NSRect::new(
                    NSPoint::new(left as f64 / scale, top as f64 / scale),
                    NSSize::new(width as f64 / scale, height as f64 / scale),
                ),
                NSRect::new(
                    NSPoint::new(0.0, 0.0),
                    NSSize::new(width as f64, height as f64),
                ),
                NSCompositingOperation::Copy,
                1.0,
                true,
                None,
            );
        }
    }

    fn pointer(&self, view: &KeyboardView, event: &NSEvent, down: Option<bool>) {
        let point = view.convertPoint_fromView(event.locationInWindow(), None);
        let position = LogicalPosition::new(point.x as f32, point.y as f32);
        let event = match down {
            Some(true) => WindowEvent::PointerPressed {
                position,
                button: PointerEventButton::Left,
            },
            Some(false) => WindowEvent::PointerReleased {
                position,
                button: PointerEventButton::Left,
            },
            None => WindowEvent::PointerMoved { position },
        };
        self.window.dispatch_event(event);
    }
    fn scroll(&self, view: &KeyboardView, event: &NSEvent) {
        let point = view.convertPoint_fromView(event.locationInWindow(), None);
        // A wheel without precise deltas counts lines; Slint uses 60 px a line.
        let unit = if event.hasPreciseScrollingDeltas() {
            1.0
        } else {
            60.0
        };
        self.window.dispatch_event(WindowEvent::PointerScrolled {
            position: LogicalPosition::new(point.x as f32, point.y as f32),
            delta_x: (event.scrollingDeltaX() * unit) as f32,
            delta_y: (event.scrollingDeltaY() * unit) as f32,
        });
    }
    fn bring_to_front(&self) {
        if self.panel.level() == NSNormalWindowLevel {
            // Temporarily bump to floating level so WindowServer promotes an
            // unpinned NonactivatingPanel above the active app without stealing
            // focus, then restore normal level so other apps can cover it again.
            self.panel.setLevel(NSFloatingWindowLevel);
            self.panel.orderFrontRegardless();
            self.panel.setLevel(NSNormalWindowLevel);
        } else {
            self.panel.orderFrontRegardless();
        }
    }
}

fn resize_cursor(edges: Edges) -> Retained<NSCursor> {
    let position = match (edges.left, edges.right, edges.top, edges.bottom) {
        (true, _, true, _) => NSCursorFrameResizePosition::TopLeft,
        (_, true, true, _) => NSCursorFrameResizePosition::TopRight,
        (true, _, _, true) => NSCursorFrameResizePosition::BottomLeft,
        (_, true, _, true) => NSCursorFrameResizePosition::BottomRight,
        (true, _, _, _) => NSCursorFrameResizePosition::Left,
        (_, true, _, _) => NSCursorFrameResizePosition::Right,
        (_, _, true, _) => NSCursorFrameResizePosition::Top,
        _ => NSCursorFrameResizePosition::Bottom,
    };
    let selector = sel!(frameResizeCursorFromPosition:inDirections:);
    if NSCursor::class().responds_to(selector) {
        return NSCursor::frameResizeCursorFromPosition_inDirections(
            position,
            NSCursorFrameResizeDirections::All,
        );
    }
    // Before macOS 15 there is no public diagonal cursor.
    #[allow(deprecated)]
    if edges.left || edges.right {
        NSCursor::resizeLeftRightCursor()
    } else {
        NSCursor::resizeUpDownCursor()
    }
}

impl WindowAdapter for PanelAdapter {
    fn window(&self) -> &Window {
        &self.window
    }
    fn renderer(&self) -> &dyn Renderer {
        &self.renderer
    }
    fn size(&self) -> PhysicalSize {
        self.size.get()
    }
    fn request_redraw(&self) {
        self.dirty.set(true);
    }
    fn set_visible(&self, visible: bool) -> Result<(), PlatformError> {
        if visible {
            self.set_geometry(self.geometry());
            self.bring_to_front();
        } else {
            self.panel.orderOut(None);
            // AppKit sends no exit for a window ordered out under the pointer;
            // without it Slint keeps hover state into the next show.
            self.window.dispatch_event(WindowEvent::PointerExited);
            // The candidate panel's image holds typed text; the next show
            // draws the window again anyway.
            self.pixels.replace(Vec::new());
            self.rendered.set(None);
        }
        self.dirty.set(true);
        Ok(())
    }
    fn set_size(&self, size: slint::WindowSize) {
        let size = size.to_logical(self.panel.backingScaleFactor() as f32);
        self.panel
            .setContentSize(NSSize::new(size.width as f64, size.height as f64));
        self.sync_geometry();
    }
    // AppKit owns the resizable point geometry. Slint preferred sizes must not
    // reset it when a key label or status property changes.
}

define_class!(
    // SAFETY: all declared selectors match NSView's signatures; Weak never
    // outlives a native owner and avoids a panel/view/adapter retain cycle.
    #[unsafe(super(NSView))]
    #[thread_kind = MainThreadOnly]
    #[ivars = Weak<PanelAdapter>]
    struct KeyboardView;

    impl KeyboardView {
        #[unsafe(method(isFlipped))]
        fn flipped(&self) -> bool { true }
        #[unsafe(method(acceptsFirstResponder))]
        fn accepts_first_responder(&self) -> bool { false }
        #[unsafe(method(needsPanelToBecomeKey))]
        fn needs_panel_to_become_key(&self) -> bool { false }
        #[unsafe(method(acceptsFirstMouse:))]
        fn accepts_first_mouse(&self, _event: Option<&NSEvent>) -> bool { true }
        #[unsafe(method(viewDidChangeEffectiveAppearance))]
        fn effective_appearance_changed(&self) {
            // Every panel has such a view; one report is enough.
            if self.ivars().upgrade().is_some_and(|adapter| adapter.is_main) {
                crate::platform::system_look_changed();
            }
        }
        #[unsafe(method(mouseDown:))]
        fn mouse_down(&self, event: &NSEvent) {
            if let Some(adapter) = self.ivars().upgrade() {
                adapter.bring_to_front();
                // Every press starts over: a hidden window gets no mouse up.
                let edges = adapter.edges_at(self, event);
                adapter.resizing.set(
                    edges.map(|edges| (edges, NSEvent::mouseLocation(), adapter.geometry())),
                );
                if edges.is_some() {
                    adapter.dragging.set(true);
                    return;
                }
                let point = self.convertPoint_fromView(event.locationInWindow(), None);
                let width = self.bounds().size.width;
                let right_reserved = if adapter.is_main { 104.0 } else { 44.0 };
                if adapter.title_drag.get()
                    && crate::platform::is_title_drag_point(point.x, point.y, width, right_reserved)
                {
                    adapter.dragging.set(true);
                    adapter.panel.performWindowDragWithEvent(event);
                } else {
                    adapter.pointer(self, event, Some(true));
                }
            }
        }
        #[unsafe(method(mouseUp:))]
        fn mouse_up(&self, event: &NSEvent) {
            if let Some(adapter) = self.ivars().upgrade() {
                if adapter.resize_to_pointer() {
                    adapter.resizing.set(None);
                    adapter.panel.invalidateShadow();
                } else {
                    adapter.pointer(self, event, Some(false));
                }
            }
        }
        #[unsafe(method(mouseDragged:))]
        fn mouse_dragged(&self, event: &NSEvent) {
            if let Some(adapter) = self.ivars().upgrade() && !adapter.resize_to_pointer() {
                adapter.pointer(self, event, None);
            }
        }
        #[unsafe(method(mouseMoved:))]
        fn mouse_moved(&self, event: &NSEvent) {
            if let Some(adapter) = self.ivars().upgrade() {
                adapter.update_cursor(adapter.edges_at(self, event));
                adapter.pointer(self, event, None);
            }
        }
        #[unsafe(method(scrollWheel:))]
        fn scroll_wheel(&self, event: &NSEvent) {
            if let Some(adapter) = self.ivars().upgrade() { adapter.scroll(self, event); }
        }
        #[unsafe(method(mouseExited:))]
        fn mouse_exited(&self, _event: &NSEvent) {
            if let Some(adapter) = self.ivars().upgrade() {
                if adapter.resizing.get().is_none() {
                    adapter.update_cursor(None);
                }
                adapter.window.dispatch_event(WindowEvent::PointerExited);
            }
        }
        #[unsafe(method(setFrameSize:))]
        fn set_frame_size(&self, size: NSSize) {
            // SAFETY: forward the original NSView selector with its exact signature.
            unsafe { let _: () = msg_send![super(self), setFrameSize: size]; }
            if let Some(adapter) = self.ivars().upgrade() {
                adapter.sync_geometry();
                self.setNeedsDisplay(true);
            }
        }
        #[unsafe(method(viewDidChangeBackingProperties))]
        fn backing_changed(&self) {
            // SAFETY: forward the NSView lifecycle notification to its superclass.
            unsafe { let _: () = msg_send![super(self), viewDidChangeBackingProperties]; }
            if let Some(adapter) = self.ivars().upgrade() { adapter.sync_geometry(); }
        }
        #[unsafe(method(drawRect:))]
        fn draw_rect(&self, _rect: NSRect) {
            if let Some(adapter) = self.ivars().upgrade() { adapter.sync_geometry(); adapter.draw(self); }
        }
    }
    unsafe impl NSObjectProtocol for KeyboardView {}
);

impl KeyboardView {
    fn new(mtm: MainThreadMarker, frame: NSRect, adapter: Weak<PanelAdapter>) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(adapter);
        // SAFETY: designated NSView initializer, main-thread instance and valid frame.
        let view: Retained<Self> = unsafe { msg_send![super(this), initWithFrame: frame] };
        // Panels never become key and the app stays inactive, so AppKit sends
        // mouse moves and exits only through a tracking area (hover).
        let options = NSTrackingAreaOptions::MouseEnteredAndExited
            | NSTrackingAreaOptions::MouseMoved
            | NSTrackingAreaOptions::ActiveAlways
            | NSTrackingAreaOptions::InVisibleRect;
        // SAFETY: main-thread allocation; the view owns the area and outlives
        // it; InVisibleRect makes AppKit ignore and update the rect.
        let area = unsafe {
            NSTrackingArea::initWithRect_options_owner_userInfo(
                NSTrackingArea::alloc(),
                frame,
                options,
                Some(&view),
                None,
            )
        };
        view.addTrackingArea(&area);
        view
    }
}

define_class!(
    // SAFETY: selectors have NSWindow signatures and execute only on the main thread.
    #[unsafe(super(NSPanel))]
    #[thread_kind = MainThreadOnly]
    struct KeyboardPanel;
    impl KeyboardPanel {
        #[unsafe(method(canBecomeKeyWindow))]
        fn can_become_key(&self) -> bool { false }
        #[unsafe(method(canBecomeMainWindow))]
        fn can_become_main(&self) -> bool { false }
    }
    unsafe impl NSObjectProtocol for KeyboardPanel {}
);

impl KeyboardPanel {
    /// `resizable`: AppKit may resize it. The main keyboard does that itself,
    /// with the same edges and limits as on Windows.
    fn new_borderless(mtm: MainThreadMarker, frame: NSRect, resizable: bool) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(());
        let mut style = NSWindowStyleMask::NonactivatingPanel | NSWindowStyleMask::Borderless;
        if resizable {
            style |= NSWindowStyleMask::Resizable;
        }
        // SAFETY: designated NSPanel initializer with valid frame/style on main thread.
        unsafe {
            msg_send![super(this), initWithContentRect: frame, styleMask: style,
            backing: NSBackingStoreType::Buffered, defer: false]
        }
    }
}

define_class!(
    // SAFETY: notification selector has one NSNotification argument and runs on
    // the main thread. The weak reference does not retain the panel adapter.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[ivars = Weak<PanelAdapter>]
    struct DisplayObserver;
    impl DisplayObserver {
        #[unsafe(method(screenParametersChanged:))]
        fn screens_changed(&self, _notification: &NSNotification) {
            if let Some(adapter) = self.ivars().upgrade() { adapter.restore_placement(); }
        }
    }
    unsafe impl NSObjectProtocol for DisplayObserver {}
);
impl DisplayObserver {
    fn new(mtm: MainThreadMarker, adapter: Weak<PanelAdapter>) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(adapter);
        // SAFETY: main-thread NSObject designated initializer.
        unsafe { msg_send![super(this), init] }
    }
}

define_class!(
    // SAFETY: selectors have standard NSMenuItem action signatures on the main thread.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    struct TrayTarget;
    impl TrayTarget {
        #[unsafe(method(trayClicked:))]
        fn tray_clicked(&self, _sender: Option<&NSObject>) {
            dispatch_tray_action(TrayAction::ToggleMenu);
        }
    }
    unsafe impl NSObjectProtocol for TrayTarget {}
);

impl TrayTarget {
    fn new(mtm: MainThreadMarker) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(());
        // SAFETY: main-thread NSObject designated initializer.
        unsafe { msg_send![super(this), init] }
    }
}

fn dispatch_tray_action(action: TrayAction) {
    TRAY_CALLBACK.with_borrow(|slot| {
        if let Some(callback) = slot.as_ref() {
            callback(action);
        }
    });
}
impl Drop for PanelAdapter {
    fn drop(&mut self) {
        if let Some(observer) = self.observer.get_mut().take() {
            // SAFETY: unregister before releasing our last retained observer.
            unsafe {
                NSNotificationCenter::defaultCenter().removeObserver(&observer);
            }
        }
    }
}
