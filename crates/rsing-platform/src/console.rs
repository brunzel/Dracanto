//! Answers to the command line.

/// Print a text where the command was typed. A Windows program with a window has
/// no console of its own: it borrows the one it was started from, and without one
/// it shows a message box. Mistakes go to the error output.
pub fn tell(title: &str, text: &str, mistake: bool) {
    #[cfg(windows)]
    if !attach(mistake) {
        return crate::alert::show(title, text);
    }
    let _ = title;
    if mistake {
        eprintln!("{text}");
    } else {
        println!("{text}");
    }
}

/// Whether the text has a place to go: a console, a file or another program.
#[cfg(windows)]
fn attach(mistake: bool) -> bool {
    use std::ffi::c_void;

    const PARENT: u32 = -1i32 as u32;

    #[link(name = "kernel32")]
    extern "system" {
        fn GetStdHandle(which: u32) -> *mut c_void;
        fn AttachConsole(process: u32) -> i32;
    }

    // The error output or the output of this program.
    let output = if mistake { -12i32 } else { -11 };
    // SAFETY: both functions take plain numbers. The handle is only looked at.
    unsafe { takes_text(GetStdHandle(output as u32)) || AttachConsole(PARENT) != 0 }
}

/// Whether a handle is a console, a file or another program. The taskbar and
/// shortcuts hand over the number of a monitor in the place of the output.
#[cfg(windows)]
fn takes_text(output: *mut std::ffi::c_void) -> bool {
    #[link(name = "kernel32")]
    extern "system" {
        fn GetFileType(file: *mut std::ffi::c_void) -> u32;
    }

    // SAFETY: the function answers 0 for a handle that is none.
    let kind = || unsafe { GetFileType(output) };
    !output.is_null() && output as isize != -1 && kind() != 0
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;
    use std::os::windows::io::AsRawHandle;

    #[test]
    fn the_number_of_a_monitor_is_no_output() {
        let monitor = 0x1_0001 as *mut std::ffi::c_void;
        assert!(!takes_text(monitor));
        assert!(!takes_text(std::ptr::null_mut()));
        let program = std::env::current_exe().unwrap();
        let file = std::fs::File::open(program).unwrap();
        assert!(takes_text(file.as_raw_handle()));
    }
}
