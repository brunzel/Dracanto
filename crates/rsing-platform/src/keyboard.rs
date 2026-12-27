//! What is printed on the keys. The program names keys by their place on a US
//! keyboard, but players look for the sign on their own one. macOS and Windows
//! tell it for every key; elsewhere only a key press does.

/// The key that a MacBook calls "delete" is Backspace; it has no other one.
pub const BACKSPACE_IS_DELETE: bool = cfg!(target_os = "macos");

/// What the key writes without modifiers on the keyboard layout that is set
/// now, a dead key its accent. `scancode` is the number of the key in this
/// system, as winit's `to_scancode` gives it.
///
/// On macOS only the main thread may ask; others get `None`.
pub fn printed(scancode: u32) -> Option<char> {
    imp::printed(scancode).filter(|sign| !sign.is_control() && !sign.is_whitespace())
}

/// Let a held letter write itself again. Otherwise macOS offers accents after
/// a moment, and what is chosen there does not reach the program. Accents typed
/// with a dead key work. Call it before the first window opens.
pub fn repeat_letters() {
    imp::repeat_letters();
}

#[cfg(target_os = "macos")]
mod imp {
    use std::ffi::{c_char, c_void};

    const DISPLAY: u16 = 3;
    const NO_DEAD_KEYS: u32 = 1;
    const ISO: u32 = u32::from_be_bytes(*b"ISO ");
    /// The key left of the 1, and the additional key of ISO keyboards.
    const BACKQUOTE: u16 = 0x32;
    const ISO_SECTION: u16 = 0x0a;

    extern "C" {
        fn pthread_main_np() -> i32;
    }

    #[link(name = "Foundation", kind = "framework")]
    extern "C" {}

    #[link(name = "objc")]
    extern "C" {
        fn objc_getClass(name: *const c_char) -> *const c_void;
        fn sel_registerName(name: *const c_char) -> *const c_void;
        fn objc_msgSend();
    }

    #[link(name = "CoreFoundation", kind = "framework")]
    extern "C" {
        static kCFBooleanFalse: *const c_void;
        static kCFTypeDictionaryKeyCallBacks: c_void;
        static kCFTypeDictionaryValueCallBacks: c_void;
        fn CFStringCreateWithCString(
            allocator: *const c_void,
            text: *const c_char,
            encoding: u32,
        ) -> *const c_void;
        fn CFDictionaryCreate(
            allocator: *const c_void,
            keys: *const *const c_void,
            values: *const *const c_void,
            count: isize,
            key_callbacks: *const c_void,
            value_callbacks: *const c_void,
        ) -> *const c_void;
        fn CFDataGetBytePtr(data: *const c_void) -> *const c_void;
        fn CFRelease(object: *const c_void);
    }

    #[link(name = "Carbon", kind = "framework")]
    extern "C" {
        static kTISPropertyUnicodeKeyLayoutData: *const c_void;
        fn TISCopyCurrentKeyboardLayoutInputSource() -> *const c_void;
        fn TISGetInputSourceProperty(source: *const c_void, key: *const c_void) -> *const c_void;
        fn LMGetKbdType() -> u8;
        fn KBGetLayoutType(keyboard: i16) -> u32;
        fn UCKeyTranslate(
            layout: *const c_void,
            key: u16,
            action: u16,
            modifiers: u32,
            keyboard: u32,
            options: u32,
            dead_keys: *mut u32,
            room: usize,
            length: *mut usize,
            text: *mut u16,
        ) -> i32;
    }

    /// Only for this run of the program: nothing is written to its defaults, and
    /// what the player has set in the system wins.
    pub fn repeat_letters() {
        const UTF8: u32 = 0x0800_0100;
        // SAFETY: `objc_msgSend` is called with the signatures of the methods
        // `+standardUserDefaults` and `-registerDefaults:`. The dictionary is a
        // valid NSDictionary, which the receiver copies, and both created
        // objects are released once.
        unsafe {
            let ask: extern "C" fn(*const c_void, *const c_void) -> *const c_void =
                std::mem::transmute(objc_msgSend as *const c_void);
            let tell: extern "C" fn(*const c_void, *const c_void, *const c_void) =
                std::mem::transmute(objc_msgSend as *const c_void);
            let class = objc_getClass(c"NSUserDefaults".as_ptr());
            if class.is_null() {
                return;
            }
            let defaults = ask(class, sel_registerName(c"standardUserDefaults".as_ptr()));
            let null = std::ptr::null();
            let name = c"ApplePressAndHoldEnabled".as_ptr();
            let key = CFStringCreateWithCString(null, name, UTF8);
            if defaults.is_null() || key.is_null() {
                return;
            }
            let values = CFDictionaryCreate(
                null,
                &key,
                &kCFBooleanFalse,
                1,
                &kCFTypeDictionaryKeyCallBacks,
                &kCFTypeDictionaryValueCallBacks,
            );
            if !values.is_null() {
                let register = sel_registerName(c"registerDefaults:".as_ptr());
                tell(defaults, register, values);
                CFRelease(values);
            }
            CFRelease(key);
        }
    }

    pub fn printed(scancode: u32) -> Option<char> {
        let mut key = u16::try_from(scancode).ok()?;
        let mut text = [0u16; 4];
        let mut length = 0;
        // SAFETY: the input sources belong to the main thread, which is checked
        // first. `source` is released once, after its data was read for the last
        // time, and the text has the room that is named.
        let status = unsafe {
            if pthread_main_np() == 0 {
                return None;
            }
            let source = TISCopyCurrentKeyboardLayoutInputSource();
            if source.is_null() {
                return None;
            }
            let data = TISGetInputSourceProperty(source, kTISPropertyUnicodeKeyLayoutData);
            let keyboard = LMGetKbdType();
            // On ISO keyboards the two keys have changed their numbers.
            if key == BACKQUOTE && KBGetLayoutType(i16::from(keyboard)) == ISO {
                key = ISO_SECTION;
            }
            let status = if data.is_null() {
                -1
            } else {
                UCKeyTranslate(
                    CFDataGetBytePtr(data),
                    key,
                    DISPLAY,
                    0,
                    u32::from(keyboard),
                    NO_DEAD_KEYS,
                    &mut 0,
                    text.len(),
                    &mut length,
                    text.as_mut_ptr(),
                )
            };
            CFRelease(source);
            status
        };
        let text = text.get(..length).filter(|_| status == 0)?;
        char::decode_utf16(text.iter().copied()).next()?.ok()
    }
}

#[cfg(target_os = "windows")]
mod imp {
    use std::ffi::c_void;

    const SCANCODE_TO_KEY: u32 = 3;
    const KEY_TO_SIGN: u32 = 2;

    #[link(name = "user32")]
    extern "system" {
        fn GetKeyboardLayout(thread: u32) -> *mut c_void;
        fn MapVirtualKeyExW(code: u32, kind: u32, layout: *mut c_void) -> u32;
    }

    pub fn repeat_letters() {}

    pub fn printed(scancode: u32) -> Option<char> {
        // SAFETY: both take and return plain values; the layout is not owned.
        let sign = unsafe {
            let layout = GetKeyboardLayout(0);
            let key = MapVirtualKeyExW(scancode, SCANCODE_TO_KEY, layout);
            MapVirtualKeyExW(key, KEY_TO_SIGN, layout)
        };
        // The highest bit marks a dead key. Letters are capital ones.
        char::from_u32(sign & 0xffff)?.to_lowercase().next()
    }
}

#[cfg(not(any(target_os = "macos", target_os = "windows")))]
mod imp {
    pub fn repeat_letters() {}

    pub fn printed(_scancode: u32) -> Option<char> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Tests run beside the main thread, where macOS would stop the program.
    #[test]
    fn asking_is_safe_on_every_thread() {
        for scancode in [0, 0x1e, 0x32, 0xe01c, u32::MAX] {
            let sign = printed(scancode);
            assert!(sign.is_none_or(|sign| !sign.is_control()));
            if !cfg!(target_os = "windows") {
                assert_eq!(sign, None);
            }
        }
    }
}
