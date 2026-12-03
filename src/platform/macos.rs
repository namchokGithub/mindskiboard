mod host;

use std::cell::RefCell;
use std::ffi::c_void;
use std::ptr::NonNull;

use core_graphics::event::{CGEvent, CGEventFlags, CGEventTapLocation};
use core_graphics::event_source::{CGEventSource, CGEventSourceStateID};
use objc2_app_kit::NSWorkspace;
use objc2_foundation::NSString;

use crate::keyboard::{Input, InputError, Key, KeyEvent};
pub use host::{initialize, quit};

#[link(name = "ApplicationServices", kind = "framework")]
unsafe extern "C" {
    fn AXIsProcessTrusted() -> bool;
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
    fn CFEqual(left: *const c_void, right: *const c_void) -> u8;
}
#[link(name = "Carbon", kind = "framework")]
unsafe extern "C" {
    fn IsSecureEventInputEnabled() -> u8;
}

#[link(name = "CoreGraphics", kind = "framework")]
unsafe extern "C" {
    fn CGEventSourceKeyState(state_id: i32, key: u16) -> bool;
}

#[derive(Default)]
pub struct NativeInput {
    focused: RefCell<(Option<AxElement>, u64)>,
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

impl Input for NativeInput {
    fn shift_is_down(&self) -> bool {
        // SAFETY: public HID-state query; it does not install a key monitor.
        unsafe { CGEventSourceKeyState(1, 0x38) || CGEventSourceKeyState(1, 0x3c) }
    }
    fn target(&self) -> Result<u64, InputError> {
        let app = NSWorkspace::sharedWorkspace()
            .frontmostApplication()
            .ok_or(InputError::NoTarget)?;
        let pid = app.processIdentifier();
        if pid <= 0 || pid as u32 == std::process::id() {
            return Err(InputError::NoTarget);
        }
        // Compare the focused element, not just the PID: changing documents
        // within the same app must also stop a held-key repeat. Never read text.
        if !unsafe { AXIsProcessTrusted() } {
            return Err(InputError::PermissionDenied);
        }
        let system = AxElement(
            NonNull::new(unsafe { AXUIElementCreateSystemWide() }).ok_or(InputError::NoTarget)?,
        );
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
            return Err(InputError::NoTarget);
        }
        let focused = AxElement(NonNull::new(focused).ok_or(InputError::NoTarget)?);
        let mut previous = self.focused.borrow_mut();
        let same = previous.0.as_ref().is_some_and(|old| {
            // SAFETY: both are live CoreFoundation AX element objects.
            unsafe { CFEqual(old.0.as_ptr(), focused.0.as_ptr()) != 0 }
        });
        if !same {
            previous.1 = previous.1.wrapping_add(1).max(1);
            previous.0 = Some(focused);
        }
        Ok(previous.1)
    }

    fn send(&mut self, events: &[KeyEvent]) -> Result<(), InputError> {
        // Public OS queries; no prompt, global key monitor, or permission bypass.
        if !unsafe { AXIsProcessTrusted() } {
            return Err(InputError::PermissionDenied);
        }
        if unsafe { IsSecureEventInputEnabled() } != 0 {
            return Err(InputError::not_sent(
                "Secure Input is enabled; input is disabled.",
            ));
        }
        let source = CGEventSource::new(CGEventSourceStateID::HIDSystemState)
            .map_err(|()| InputError::not_sent("cannot allocate event source"))?;
        // Allocate the entire stroke before posting any part of it.
        let native_events = events
            .iter()
            .map(|event| {
                let code = match event.key {
                    Key::A => 0x00,
                    Key::Backspace => 0x33,
                    Key::Enter => 0x24,
                    Key::Space => 0x31,
                    Key::Shift => 0x38,
                };
                let native = CGEvent::new_keyboard_event(source.clone(), code, event.down)
                    .map_err(|()| InputError::not_sent("cannot allocate key event"))?;
                let mut flags = native.get_flags();
                if event.shifted {
                    flags.insert(CGEventFlags::CGEventFlagShift);
                }
                native.set_flags(flags);
                Ok(native)
            })
            .collect::<Result<Vec<_>, InputError>>()?;
        for event in native_events {
            // Posts physical key codes through the active OS input source, not Unicode.
            // CGEventPost provides no delivery acknowledgement from the target/IME.
            event.post(CGEventTapLocation::HID);
        }
        Ok(())
    }
}
