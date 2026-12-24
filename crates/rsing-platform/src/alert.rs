//! A message box of the system for errors that end the program. A player who
//! starts the game with a double-click sees no terminal.

/// Print the message and, on macOS and Windows, wait until the player has
/// closed a message box.
pub fn show(title: &str, message: &str) {
    eprintln!("{title}: {message}");
    imp::show(title, message);
}

#[cfg(target_os = "macos")]
mod imp {
    use std::ffi::{c_char, c_void, CString};
    use std::ptr::null;

    const UTF8: u32 = 0x0800_0100;
    const STOP_LEVEL: usize = 0;

    #[link(name = "CoreFoundation", kind = "framework")]
    extern "C" {
        fn CFStringCreateWithCString(
            allocator: *const c_void,
            text: *const c_char,
            encoding: u32,
        ) -> *const c_void;
        fn CFRelease(object: *const c_void);
        fn CFUserNotificationDisplayAlert(
            timeout: f64,
            flags: usize,
            icon: *const c_void,
            sound: *const c_void,
            localization: *const c_void,
            header: *const c_void,
            message: *const c_void,
            default_button: *const c_void,
            alternate_button: *const c_void,
            other_button: *const c_void,
            response: *mut usize,
        ) -> i32;
    }

    pub fn show(title: &str, message: &str) {
        let string = |text: &str| {
            let text = CString::new(text.replace('\0', " ")).unwrap_or_default();
            // SAFETY: the text ends with NUL and outlives the call, which copies it.
            unsafe { CFStringCreateWithCString(null(), text.as_ptr(), UTF8) }
        };
        let (title, message) = (string(title), string(message));
        if title.is_null() {
            return;
        }
        let mut response = 0;
        // SAFETY: null stands for the default of each optional argument, both
        // strings are released once after the alert is closed.
        unsafe {
            CFUserNotificationDisplayAlert(
                0.0,
                STOP_LEVEL,
                null(),
                null(),
                null(),
                title,
                message,
                null(),
                null(),
                null(),
                &mut response,
            );
            CFRelease(title);
            if !message.is_null() {
                CFRelease(message);
            }
        }
    }
}

#[cfg(windows)]
mod imp {
    use std::ffi::c_void;

    const ERROR_ICON: u32 = 0x10;
    const TO_FRONT: u32 = 0x1_0000;

    #[link(name = "user32")]
    extern "system" {
        fn MessageBoxW(owner: *mut c_void, text: *const u16, caption: *const u16, kind: u32)
            -> i32;
    }

    pub fn show(title: &str, message: &str) {
        let wide = |text: &str| -> Vec<u16> {
            text.replace('\0', " ").encode_utf16().chain([0]).collect()
        };
        let (title, message) = (wide(title), wide(message));
        // A thread of its own: the box handles window messages, which must not
        // reach the event loop that is just being stopped.
        let shown = std::thread::Builder::new().spawn(move || {
            // SAFETY: both texts end with NUL and live until the box is closed.
            unsafe {
                MessageBoxW(
                    std::ptr::null_mut(),
                    message.as_ptr(),
                    title.as_ptr(),
                    ERROR_ICON | TO_FRONT,
                )
            }
        });
        if let Ok(shown) = shown {
            let _ = shown.join();
        }
    }
}

#[cfg(not(any(target_os = "macos", windows)))]
mod imp {
    pub fn show(_title: &str, _message: &str) {}
}
