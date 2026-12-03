//! Minimal single-panel AppKit host for Slint's software renderer.
//! All AppKit objects and Slint callbacks stay on the main thread.
use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};

use objc2::rc::{Retained, autoreleasepool};
use objc2::{AnyThread, DefinedClass, MainThreadOnly, define_class, msg_send};
use objc2_app_kit::{
    NSApplication, NSApplicationActivationPolicy, NSBackingStoreType, NSBitmapImageRep,
    NSCompositingOperation, NSDeviceRGBColorSpace, NSEvent, NSEventMask, NSFloatingWindowLevel,
    NSPanel, NSView, NSWindowStyleMask,
};
use objc2_foundation::{
    MainThreadMarker, NSDate, NSDefaultRunLoopMode, NSObjectProtocol, NSPoint, NSRect, NSSize,
};
use slint::platform::software_renderer::{RepaintBufferType, SoftwareRenderer};
use slint::platform::{
    Platform, PointerEventButton, Renderer, WindowAdapter, WindowEvent, WindowProperties,
};
use slint::{LogicalPosition, LogicalSize, PhysicalSize, PlatformError, Rgb8Pixel, Window};

thread_local! { static QUIT: Cell<bool> = const { Cell::new(false) }; }

pub fn quit() {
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
    app.finishLaunching();
    QUIT.set(false);
    slint::platform::set_platform(Box::new(Host {
        app,
        adapter: RefCell::new(None),
        mtm,
    }))?;
    Ok(())
}

struct Host {
    app: Retained<NSApplication>,
    adapter: RefCell<Option<Rc<PanelAdapter>>>,
    mtm: MainThreadMarker,
}

impl Platform for Host {
    fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, PlatformError> {
        if self.adapter.borrow().is_some() {
            return Err("The PoC host supports one panel only".into());
        }
        let adapter = PanelAdapter::new(self.mtm)?;
        self.adapter.replace(Some(adapter.clone()));
        Ok(adapter)
    }

    fn run_event_loop(&self) -> Result<(), PlatformError> {
        while !QUIT.get() {
            autoreleasepool(|_| {
                slint::platform::update_timers_and_animations();
                if QUIT.get() {
                    return;
                }
                if let Some(adapter) = self.adapter.borrow().as_ref() {
                    adapter.sync_geometry();
                    if adapter.dirty.replace(false) && adapter.panel.isVisible() {
                        if let Some(view) = adapter.view.borrow().as_ref() {
                            view.setNeedsDisplay(true);
                            view.displayIfNeeded();
                        }
                    }
                }
                // Sleep in AppKit until an OS event or the next actual Slint timer.
                // No recurring timer is installed for an idle or hidden panel.
                let deadline = match slint::platform::duration_until_next_timer_update() {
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
                if let Some(event) = event {
                    self.app.sendEvent(&event);
                }
            });
        }
        Ok(())
    }
}

struct PanelAdapter {
    window: Window,
    renderer: SoftwareRenderer,
    panel: Retained<KeyboardPanel>,
    view: RefCell<Option<Retained<KeyboardView>>>,
    pixels: RefCell<Vec<Rgb8Pixel>>,
    dirty: Cell<bool>,
    size: Cell<PhysicalSize>,
    scale: Cell<f32>,
}

impl PanelAdapter {
    fn new(mtm: MainThreadMarker) -> Result<Rc<Self>, PlatformError> {
        let frame = NSRect::new(NSPoint::new(160.0, 160.0), NSSize::new(680.0, 240.0));
        // SAFETY: Main-thread allocation, valid AppKit frame/style; panel ownership
        // is retained by the adapter and released normally, never by close().
        let panel = { KeyboardPanel::new(mtm, frame) };
        unsafe {
            panel.setReleasedWhenClosed(false);
        }
        panel.setFloatingPanel(true);
        panel.setBecomesKeyOnlyIfNeeded(true);
        panel.setHidesOnDeactivate(false);
        panel.setLevel(NSFloatingWindowLevel);
        panel.setMovableByWindowBackground(true);
        panel.setAcceptsMouseMovedEvents(true);
        let adapter = Rc::new_cyclic(|weak: &Weak<Self>| Self {
            window: Window::new(weak.clone()),
            renderer: SoftwareRenderer::new_with_repaint_buffer_type(RepaintBufferType::NewBuffer),
            panel,
            view: RefCell::new(None),
            pixels: RefCell::new(Vec::new()),
            dirty: Cell::new(true),
            size: Cell::new(PhysicalSize::new(0, 0)),
            scale: Cell::new(0.0),
        });
        let view = KeyboardView::new(mtm, frame, Rc::downgrade(&adapter));
        adapter.panel.setContentView(Some(&view));
        adapter.view.replace(Some(view));
        adapter.sync_geometry();
        Ok(adapter)
    }

    fn sync_geometry(&self) {
        let scale = self.panel.backingScaleFactor() as f32;
        let bounds = self
            .panel
            .contentView()
            .expect("PoC panel has a content view")
            .bounds();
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

    fn draw(&self, view: &KeyboardView) {
        let size = self.size.get();
        let width = size.width as usize;
        let height = size.height as usize;
        if width == 0 || height == 0 {
            return;
        }
        let mut pixels = self.pixels.borrow_mut();
        pixels.resize(width * height, Rgb8Pixel::default());
        self.renderer.render(&mut pixels, width);
        // SAFETY: null planes asks AppKit to allocate width*height RGB pixels.
        // The explicit stride and sample count below match every write.
        let bitmap = unsafe {
            NSBitmapImageRep::initWithBitmapDataPlanes_pixelsWide_pixelsHigh_bitsPerSample_samplesPerPixel_hasAlpha_isPlanar_colorSpaceName_bytesPerRow_bitsPerPixel(
                NSBitmapImageRep::alloc(), std::ptr::null_mut(), width as isize, height as isize,
                8, 3, false, false, NSDeviceRGBColorSpace, (width * 3) as isize, 24,
            )
        };
        let Some(bitmap) = bitmap else {
            return;
        };
        let data = bitmap.bitmapData();
        if data.is_null() {
            return;
        }
        // SAFETY: bitmap owns this contiguous RGB allocation for the duration
        // of the draw; there is no other alias while bytes are being written.
        let bytes = unsafe { std::slice::from_raw_parts_mut(data, width * height * 3) };
        for (dst, pixel) in bytes.chunks_exact_mut(3).zip(pixels.iter()) {
            dst.copy_from_slice(&[pixel.r, pixel.g, pixel.b]);
        }
        // SAFETY: bitmap and rectangles are valid; no hint dictionary is passed.
        // Slint and this NSView use a top-left origin. Ask AppKit to respect it.
        unsafe {
            bitmap.drawInRect_fromRect_operation_fraction_respectFlipped_hints(
                view.bounds(),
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
            self.panel.orderFrontRegardless();
        } else {
            self.panel.orderOut(None);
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
    fn update_window_properties(&self, properties: WindowProperties<'_>) {
        // Size the panel to the Slint layout so content is never clipped.
        let preferred = properties.layout_constraints().preferred;
        if preferred.width <= 0.0 || preferred.height <= 0.0 {
            return;
        }
        let Some(view) = self.panel.contentView() else {
            return;
        };
        let current = view.bounds().size;
        if (current.width as f32 - preferred.width).abs() < 0.5
            && (current.height as f32 - preferred.height).abs() < 0.5
        {
            return;
        }
        self.panel
            .setContentSize(NSSize::new(preferred.width as f64, preferred.height as f64));
        self.sync_geometry();
    }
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
        #[unsafe(method(mouseDown:))]
        fn mouse_down(&self, event: &NSEvent) {
            if let Some(adapter) = self.ivars().upgrade() {
                let point = self.convertPoint_fromView(event.locationInWindow(), None);
                if point.y < 42.0 {
                    adapter.panel.performWindowDragWithEvent(event);
                } else {
                    adapter.pointer(self, event, Some(true));
                }
            }
        }
        #[unsafe(method(mouseUp:))]
        fn mouse_up(&self, event: &NSEvent) {
            if let Some(adapter) = self.ivars().upgrade() { adapter.pointer(self, event, Some(false)); }
        }
        #[unsafe(method(mouseDragged:))]
        fn mouse_dragged(&self, event: &NSEvent) {
            if let Some(adapter) = self.ivars().upgrade() { adapter.pointer(self, event, None); }
        }
        #[unsafe(method(mouseMoved:))]
        fn mouse_moved(&self, event: &NSEvent) {
            if let Some(adapter) = self.ivars().upgrade() { adapter.pointer(self, event, None); }
        }
        #[unsafe(method(drawRect:))]
        fn draw_rect(&self, _rect: NSRect) {
            if let Some(adapter) = self.ivars().upgrade() { adapter.draw(self); }
        }
    }
    unsafe impl NSObjectProtocol for KeyboardView {}
);

impl KeyboardView {
    fn new(mtm: MainThreadMarker, frame: NSRect, adapter: Weak<PanelAdapter>) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(adapter);
        // SAFETY: designated NSView initializer, main-thread instance and valid frame.
        unsafe { msg_send![super(this), initWithFrame: frame] }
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
    fn new(mtm: MainThreadMarker, frame: NSRect) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(());
        let style = NSWindowStyleMask::NonactivatingPanel | NSWindowStyleMask::Borderless;
        // SAFETY: designated NSPanel initializer with valid frame/style on main thread.
        unsafe {
            msg_send![super(this), initWithContentRect: frame, styleMask: style,
            backing: NSBackingStoreType::Buffered, defer: false]
        }
    }
}
