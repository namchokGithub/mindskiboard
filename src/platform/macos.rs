mod host;
mod tap;

use std::cell::{Cell, RefCell};
use std::ffi::c_void;
use std::ptr::NonNull;

use core_graphics::event::{CGEvent, CGEventFlags, EventField};
use core_graphics::event_source::{CGEventSource, CGEventSourceStateID};
use objc2_app_kit::NSWorkspace;
use objc2_foundation::NSString;

use super::{INJECTED_TAG, SecureInput};
use crate::keyboard::{Input, InputError, KeyEvent, Modifiers, Place};
pub use host::{
    apply_settings, backdrop_tint, configure_candidate_window, configure_quick_settings_window,
    configure_tray_menu_window, configure_tray_submenu_window, geometry, initialize, install_tray,
    is_click_outside_keyboard, is_click_outside_popovers, is_mouse_button_down, quit,
    reset_geometry, resize_by, set_always_on_top, set_backdrop, set_collapsed, set_opacity,
    set_remap_indicator, set_visible, set_window_size, system_is_dark, wanted_geometry,
};
pub use tap::{RemapHook, foreground_target_ok, start_remap_hook};

#[link(name = "ApplicationServices", kind = "framework")]
unsafe extern "C" {
    fn AXIsProcessTrusted() -> bool;
    fn CGSessionCopyCurrentDictionary() -> *const c_void;
    fn AXIsProcessTrustedWithOptions(options: *const c_void) -> bool;
    static kAXTrustedCheckOptionPrompt: *const c_void;
    fn AXUIElementCreateSystemWide() -> *mut c_void;
    fn AXUIElementCopyAttributeValue(
        element: *const c_void,
        attribute: *const c_void,
        value: *mut *mut c_void,
    ) -> i32;
}
#[link(name = "CoreFoundation", kind = "framework")]
unsafe extern "C" {
    fn CFRelease(value: *const c_void);
    fn CFDictionaryGetValue(dictionary: *const c_void, key: *const c_void) -> *const c_void;
    fn CFNumberGetValue(number: *const c_void, number_type: isize, value: *mut c_void) -> u8;
    fn CFDictionaryCreate(
        allocator: *const c_void,
        keys: *const *const c_void,
        values: *const *const c_void,
        count: isize,
        key_callbacks: *const c_void,
        value_callbacks: *const c_void,
    ) -> *const c_void;
    static kCFBooleanTrue: *const c_void;
    static kCFTypeDictionaryKeyCallBacks: u8;
    static kCFTypeDictionaryValueCallBacks: u8;
    fn CFEqual(left: *const c_void, right: *const c_void) -> u8;
}
#[link(name = "Carbon", kind = "framework")]
unsafe extern "C" {
    fn IsSecureEventInputEnabled() -> u8;
}

#[link(name = "CoreGraphics", kind = "framework")]
unsafe extern "C" {
    fn CGEventSourceKeyState(state_id: i32, key: u16) -> bool;
    fn CGEventSourceCounterForEventType(state_id: i32, event_type: u32) -> u32;
}

/// Whether a hardware mouse button went down since the last call. A quick tap
/// can start and end between two checks of the button state.
pub fn take_mouse_press() -> bool {
    thread_local! {
        static SEEN: Cell<u32> = const { Cell::new(0) };
    }
    // Left, right and other buttons down, counted by the HID system state.
    let presses = [1, 3, 25]
        .into_iter()
        // SAFETY: public synchronous query of an event count.
        .map(|kind| unsafe { CGEventSourceCounterForEventType(1, kind) })
        .fold(0, u32::wrapping_add);
    SEEN.replace(presses) != presses
}

/// Whether any non-modifier key is down on a hardware keyboard. Reads only a
/// yes/no state (never which key) and installs no key monitor.
pub fn is_physical_key_down() -> bool {
    // Virtual key codes 0x00-0x7F; 0x36-0x3F are modifiers and Fn.
    (0u16..0x80)
        .filter(|code| !(0x36..=0x3F).contains(code))
        // SAFETY: public synchronous hardware key-state query.
        .any(|code| unsafe { CGEventSourceKeyState(1, code) })
}

/// The page of Privacy & Security that lets the app type into other apps.
/// Newer versions of macOS gave Accessibility other names.
pub(crate) fn permission_page() -> &'static str {
    if objc2::available!(macos = 27.3) {
        "System & App Protection Override"
    } else if objc2::available!(macos = 27.0) {
        "Device Control and Data Access"
    } else {
        "Accessibility"
    }
}

/// At launch, asks macOS to show its Accessibility permission dialog when the
/// app is not trusted yet; macOS also adds the app (switched off) to the list.
/// Shown once per app identity. Key presses only check, never prompt.
pub(crate) fn request_accessibility() {
    // SAFETY: CF objects created and released here; the key and value are
    // immortal framework constants and the callbacks are CF's own.
    unsafe {
        if AXIsProcessTrusted() {
            return;
        }
        let keys = [kAXTrustedCheckOptionPrompt];
        let values = [kCFBooleanTrue];
        let options = CFDictionaryCreate(
            std::ptr::null(),
            keys.as_ptr(),
            values.as_ptr(),
            1,
            (&raw const kCFTypeDictionaryKeyCallBacks).cast(),
            (&raw const kCFTypeDictionaryValueCallBacks).cast(),
        );
        if options.is_null() {
            return;
        }
        AXIsProcessTrustedWithOptions(options);
        CFRelease(options);
    }
}

#[derive(Default)]
pub struct NativeInput {
    focused: RefCell<FocusTracker<Focus>>,
    /// Last readable focused element; numbers it for `Focus::Element`.
    elements: RefCell<FocusTracker<AxElement>>,
    /// PID resolved by the last `target()` call; key events are posted to it.
    pid: Cell<i32>,
}

/// Identity of the input target. Chromium/Electron apps often refuse
/// `AXFocusedUIElement` unless assistive technology is detected, so an AX
/// failure falls back to the frontmost app's PID instead of blocking input.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Focus {
    /// Generation of the element in `NativeInput::elements`.
    Element(u64),
    App(i32),
}

/// Returns a generation number that changes whenever the observed target changes.
struct FocusTracker<T> {
    current: Option<T>,
    generation: u64,
}

impl<T> Default for FocusTracker<T> {
    fn default() -> Self {
        Self {
            current: None,
            generation: 0,
        }
    }
}

impl<T> FocusTracker<T> {
    fn observe(&mut self, next: T, same: impl Fn(&T, &T) -> bool) -> u64 {
        if !self.current.as_ref().is_some_and(|old| same(old, &next)) {
            self.generation = self.generation.wrapping_add(1).max(1);
            self.current = Some(next);
        }
        self.generation
    }
}

struct AxElement(NonNull<c_void>);
impl Drop for AxElement {
    fn drop(&mut self) {
        // SAFETY: every AxElement owns a non-null +1 Create/Copy reference.
        unsafe {
            CFRelease(self.0.as_ptr());
        }
    }
}

/// The system-wide focused AX element, or `None` when the target app does not
/// expose it (for example Chromium without assistive technology enabled).
fn focused_element() -> Option<AxElement> {
    // SAFETY: public constructor returning a +1 reference owned by AxElement.
    let system = AxElement(NonNull::new(unsafe { AXUIElementCreateSystemWide() })?);
    let attribute = NSString::from_str("AXFocusedUIElement");
    let mut focused = std::ptr::null_mut();
    // SAFETY: system is live, NSString is toll-free bridged with CFString,
    // and output points to initialized pointer storage. Copy returns +1.
    let status = unsafe {
        AXUIElementCopyAttributeValue(
            system.0.as_ptr(),
            (&*attribute as *const NSString).cast(),
            &mut focused,
        )
    };
    if status != 0 {
        return None;
    }
    NonNull::new(focused).map(AxElement)
}

impl Input for NativeInput {
    fn shift_is_down(&self) -> bool {
        // SAFETY: public HID-state query; it does not install a key monitor.
        unsafe { CGEventSourceKeyState(1, 0x38) || CGEventSourceKeyState(1, 0x3c) }
    }
    fn physical_modifiers(&self) -> Modifiers {
        // SAFETY: public state queries; no monitor or global key capture.
        unsafe {
            Modifiers {
                shift: self.shift_is_down(),
                control: CGEventSourceKeyState(1, 0x3b) || CGEventSourceKeyState(1, 0x3e),
                alt: CGEventSourceKeyState(1, 0x3a) || CGEventSourceKeyState(1, 0x3d),
                meta: CGEventSourceKeyState(1, 0x37) || CGEventSourceKeyState(1, 0x36),
            }
        }
    }
    fn place(&self) -> Option<Place> {
        let target = self.target().ok()?;
        let field = match self.focused.borrow().current {
            Some(Focus::Element(field)) => Some(field),
            _ => None,
        };
        Some(Place {
            target,
            app: self.pid.get() as u64,
            field,
        })
    }
    fn target(&self) -> Result<u64, InputError> {
        let app = NSWorkspace::sharedWorkspace()
            .frontmostApplication()
            .ok_or(InputError::NoTarget)?;
        let pid = app.processIdentifier();
        if pid <= 0 || pid as u32 == std::process::id() {
            return Err(InputError::NoTarget);
        }
        self.pid.set(pid);
        // Compare the focused element, not just the PID: changing documents
        // within the same app must also stop a held-key repeat. Never read text.
        // Apps that hide the element fall back to PID: only app switches are detected.
        if !unsafe { AXIsProcessTrusted() } {
            return Err(InputError::PermissionDenied(permission_page()));
        }
        let focus = match focused_element() {
            Some(element) => Focus::Element(self.elements.borrow_mut().observe(
                element,
                // SAFETY: both are live CoreFoundation AX element objects.
                |a, b| unsafe { CFEqual(a.0.as_ptr(), b.0.as_ptr()) != 0 },
            )),
            None => Focus::App(pid),
        };
        Ok(self.focused.borrow_mut().observe(focus, Focus::eq))
    }

    fn send(&mut self, events: &[KeyEvent]) -> Result<(), InputError> {
        let pid = self.delivery_pid()?;
        let source = CGEventSource::new(CGEventSourceStateID::HIDSystemState)
            .map_err(|()| InputError::not_sent("cannot allocate event source"))?;
        // Allocate the entire stroke before posting any part of it.
        let native_events = events
            .iter()
            .map(|event| {
                let code = event.key.native_code();
                let native = CGEvent::new_keyboard_event(source.clone(), code, event.down)
                    .map_err(|()| InputError::not_sent("cannot allocate key event"))?;
                let mut flags = native.get_flags();
                for (active, flag) in [
                    (event.modifiers.shift, CGEventFlags::CGEventFlagShift),
                    (event.modifiers.control, CGEventFlags::CGEventFlagControl),
                    (event.modifiers.alt, CGEventFlags::CGEventFlagAlternate),
                    (event.modifiers.meta, CGEventFlags::CGEventFlagCommand),
                ] {
                    flags.set(flag, active);
                }
                native.set_flags(flags);
                native.set_integer_value_field(EventField::EVENT_SOURCE_USER_DATA, INJECTED_TAG);
                Ok(native)
            })
            .collect::<Result<Vec<_>, InputError>>()?;
        for event in native_events {
            // Posts physical key codes through the active OS input source, not Unicode.
            // Post to the target process, not the HID tap: a single click on this
            // non-activating panel briefly routes WindowServer keyboard input to
            // this app, which dropped HID-posted strokes. No delivery acknowledgement.
            event.post_to_pid(pid);
        }
        Ok(())
    }

    fn send_text(&mut self, text: &str) -> Result<(), InputError> {
        let pid = self.delivery_pid()?;
        let source = CGEventSource::new(CGEventSourceStateID::HIDSystemState)
            .map_err(|()| InputError::not_sent("cannot allocate event source"))?;
        // A keyboard event carries at most 20 UTF-16 units of Unicode text.
        let units: Vec<u16> = text.encode_utf16().collect();
        let mut chunks = Vec::new();
        let mut start = 0;
        while start < units.len() {
            let mut end = (start + MAX_UNICODE_UNITS).min(units.len());
            // Never split a surrogate pair across events.
            if end < units.len() && (0xD800..0xDC00).contains(&units[end - 1]) {
                end -= 1;
            }
            chunks.push(&units[start..end]);
            start = end;
        }
        // Allocate every event before posting any of them.
        let mut native_events = Vec::with_capacity(chunks.len() * 2);
        for chunk in chunks {
            for down in [true, false] {
                // Virtual key 0 is a placeholder; the attached string is the input.
                let native = CGEvent::new_keyboard_event(source.clone(), 0, down)
                    .map_err(|()| InputError::not_sent("cannot allocate text event"))?;
                // Physical modifiers must not turn text into a shortcut.
                native.set_flags(CGEventFlags::CGEventFlagNull);
                native.set_string_from_utf16_unchecked(chunk);
                native.set_integer_value_field(EventField::EVENT_SOURCE_USER_DATA, INJECTED_TAG);
                native_events.push(native);
            }
        }
        for event in native_events {
            event.post_to_pid(pid);
        }
        Ok(())
    }
}

/// `kCFNumberSInt32Type`.
const CF_NUMBER_SINT32: isize = 3;

/// Process that holds Secure Input, from the login session dictionary.
/// Reads one number only; never logged.
fn secure_input_owner() -> Option<i32> {
    let key = NSString::from_str("kCGSSessionSecureInputPID");
    // SAFETY: the session dictionary follows the Copy rule and is released
    // below; NSString is toll-free bridged to CFString; the value is read
    // into a local i32 only when it is a CFNumber the dictionary owns.
    unsafe {
        let session = CGSessionCopyCurrentDictionary();
        if session.is_null() {
            return None;
        }
        let value = CFDictionaryGetValue(session, (&*key as *const NSString).cast());
        let mut pid = 0i32;
        let ok = !value.is_null()
            && CFNumberGetValue(value, CF_NUMBER_SINT32, (&mut pid as *mut i32).cast()) != 0;
        CFRelease(session);
        (ok && pid > 0).then_some(pid)
    }
}

/// Secure Input as it affects `target`.
pub(crate) fn secure_input_for(target: Option<i32>) -> SecureInput {
    // SAFETY: Carbon query with no arguments; reads a global flag only.
    let enabled = unsafe { IsSecureEventInputEnabled() } != 0;
    let owner = if enabled { secure_input_owner() } else { None };
    super::secure_input(enabled, owner, target)
}

fn frontmost_pid() -> Option<i32> {
    NSWorkspace::sharedWorkspace()
        .frontmostApplication()
        .map(|app| app.processIdentifier())
}

/// Warning while another app holds Secure Input (the remap tap then sees no
/// physical keys). `None` when it is off or the frontmost app owns it.
pub fn secure_input_warning() -> Option<&'static str> {
    (secure_input_for(frontmost_pid()) == SecureInput::Elsewhere)
        .then_some(super::SECURE_INPUT_ELSEWHERE)
}

/// Whether the OS hides physical keys from the hook, whoever asked for it.
pub fn physical_keys_hidden() -> bool {
    secure_input_for(frontmost_pid()) != SecureInput::Off
}

/// Whether the frontmost app owns Secure Input; remapped output is dropped.
pub fn secure_input_active() -> bool {
    secure_input_for(frontmost_pid()) == SecureInput::Target
}

/// `CGEventKeyboardSetUnicodeString` limit per event.
const MAX_UNICODE_UNITS: usize = 20;

impl NativeInput {
    /// Checks permission, target and Secure Input before posting anything.
    fn delivery_pid(&self) -> Result<i32, InputError> {
        // Public OS queries; no prompt, global key monitor, or permission bypass.
        if !unsafe { AXIsProcessTrusted() } {
            return Err(InputError::PermissionDenied(permission_page()));
        }
        let pid = self.pid.get();
        if pid <= 0 {
            return Err(InputError::NoTarget);
        }
        // Only the app that owns Secure Input (its password field) is
        // protected; another app holding it does not block this target.
        if secure_input_for(Some(pid)) == SecureInput::Target {
            return Err(InputError::not_sent(
                "Secure Input is on in this app (for example a password field); input is disabled.",
            ));
        }
        Ok(pid)
    }
}

#[cfg(test)]
mod tests {
    use super::FocusTracker;

    #[test]
    fn same_target_keeps_generation_and_change_advances_it() {
        let mut tracker = FocusTracker::default();
        let same = |a: &i32, b: &i32| a == b;
        let first = tracker.observe(1, same);
        assert_eq!(tracker.observe(1, same), first);
        let second = tracker.observe(2, same);
        assert_ne!(second, first);
        assert_ne!(tracker.observe(1, same), second);
    }

    #[test]
    fn element_and_app_fallback_are_different_targets() {
        // Switching between AX element identity and PID fallback must stop a repeat.
        #[derive(PartialEq)]
        enum Focus {
            Element,
            App(i32),
        }
        let mut tracker = FocusTracker::default();
        let same = |a: &Focus, b: &Focus| a == b;
        let element = tracker.observe(Focus::Element, same);
        let app = tracker.observe(Focus::App(7), same);
        assert_ne!(app, element);
        assert_eq!(tracker.observe(Focus::App(7), same), app);
    }
}
