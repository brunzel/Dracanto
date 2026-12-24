//! Keeps the display on while a song runs: singing needs no key or mouse
//! input, so the system would otherwise turn the screen off. Implemented on
//! macOS and Windows; Linux keeps its own idle policy.

/// Holds the display on between `set(true)` and `set(false)` or drop.
#[derive(Default)]
pub struct DisplayAwake {
    wanted: bool,
    hold: Option<imp::Hold>,
}

impl DisplayAwake {
    /// Cheap enough to call every frame: only a change reaches the system.
    pub fn set(&mut self, wanted: bool) {
        if self.wanted == wanted {
            return;
        }
        self.wanted = wanted;
        self.hold = if wanted { imp::Hold::new() } else { None };
    }

    /// Whether display sleep was requested to be off (on any system).
    pub fn wanted(&self) -> bool {
        self.wanted
    }
}

#[cfg(target_os = "macos")]
mod imp {
    use std::ffi::{c_char, c_void};

    const UTF8: u32 = 0x0800_0100;
    const LEVEL_ON: u32 = 255;

    #[link(name = "CoreFoundation", kind = "framework")]
    extern "C" {
        fn CFStringCreateWithCString(
            allocator: *const c_void,
            text: *const c_char,
            encoding: u32,
        ) -> *const c_void;
        fn CFRelease(object: *const c_void);
    }

    #[link(name = "IOKit", kind = "framework")]
    extern "C" {
        fn IOPMAssertionCreateWithName(
            kind: *const c_void,
            level: u32,
            name: *const c_void,
            id: *mut u32,
        ) -> i32;
        fn IOPMAssertionRelease(id: u32) -> i32;
    }

    /// An IOKit power assertion. The system also drops it when the process ends.
    pub struct Hold(u32);

    impl Hold {
        pub fn new() -> Option<Self> {
            let mut id = 0;
            // SAFETY: both strings are NUL-terminated constants, released here
            // after the call that copies them; `id` outlives the call.
            let status = unsafe {
                let create = |text: &std::ffi::CStr| {
                    CFStringCreateWithCString(std::ptr::null(), text.as_ptr(), UTF8)
                };
                let kind = create(c"PreventUserIdleDisplaySleep");
                let name = create(c"Dracanto: song in progress");
                let status = if kind.is_null() || name.is_null() {
                    -1
                } else {
                    IOPMAssertionCreateWithName(kind, LEVEL_ON, name, &mut id)
                };
                for text in [kind, name] {
                    if !text.is_null() {
                        CFRelease(text);
                    }
                }
                status
            };
            if status != 0 {
                eprintln!("[display] cannot keep the display on (error {status:#x})");
                return None;
            }
            Some(Hold(id))
        }
    }

    impl Drop for Hold {
        fn drop(&mut self) {
            // SAFETY: `self.0` is an assertion this process created and owns.
            unsafe { IOPMAssertionRelease(self.0) };
        }
    }
}

#[cfg(target_os = "windows")]
mod imp {
    const ES_CONTINUOUS: u32 = 0x8000_0000;
    const ES_SYSTEM_REQUIRED: u32 = 0x0000_0001;
    const ES_DISPLAY_REQUIRED: u32 = 0x0000_0002;

    #[link(name = "kernel32")]
    extern "system" {
        fn SetThreadExecutionState(flags: u32) -> u32;
    }

    /// The execution state of one thread, so it must be released on the thread
    /// that requested it: the raw pointer keeps this type from being sent. The
    /// system also drops the state when the thread ends.
    pub struct Hold(std::marker::PhantomData<*const ()>);

    impl Hold {
        pub fn new() -> Option<Self> {
            let flags = ES_CONTINUOUS | ES_SYSTEM_REQUIRED | ES_DISPLAY_REQUIRED;
            // SAFETY: takes flags by value and only changes the calling thread.
            if unsafe { SetThreadExecutionState(flags) } == 0 {
                eprintln!("[display] cannot keep the display on");
                return None;
            }
            Some(Hold(std::marker::PhantomData))
        }
    }

    impl Drop for Hold {
        fn drop(&mut self) {
            // SAFETY: as in `new`; without further flags the thread needs
            // neither the display nor the system.
            unsafe { SetThreadExecutionState(ES_CONTINUOUS) };
        }
    }
}

#[cfg(not(any(target_os = "macos", target_os = "windows")))]
mod imp {
    pub struct Hold;

    impl Hold {
        pub fn new() -> Option<Self> {
            None
        }
    }
}

#[cfg(all(test, target_os = "macos"))]
mod tests {
    use super::*;

    #[test]
    fn the_system_lists_the_assertion_only_while_it_is_held() {
        let listed = || {
            let output = std::process::Command::new("pmset")
                .args(["-g", "assertions"])
                .output()
                .unwrap();
            let own = format!("pid {}(", std::process::id());
            String::from_utf8_lossy(&output.stdout)
                .lines()
                .any(|line| line.contains(&own) && line.contains("Dracanto: song in progress"))
        };
        let mut awake = DisplayAwake::default();
        assert!(!listed());
        awake.set(true);
        awake.set(true);
        assert!(listed());
        awake.set(false);
        assert!(!listed());
        awake.set(true);
        assert!(listed());
        drop(awake);
        assert!(!listed());
    }
}
