//! Functions of system libraries that may be missing. They are looked up when
//! the first camera is wanted: an import in the program file would keep the game
//! from starting on a Windows without its media libraries.

use std::ffi::{c_void, CStr};

/// The addresses of all functions, given as library and name, or `None` if one
/// is missing.
pub(super) fn addresses<const N: usize>(
    functions: [(&CStr, &CStr); N],
    mut find: impl FnMut(&CStr, &CStr) -> *const c_void,
) -> Option<[*const c_void; N]> {
    let found = functions.map(|(library, name)| find(library, name));
    found
        .iter()
        .all(|address| !address.is_null())
        .then_some(found)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_missing_library_means_that_none_is_used() {
        let functions = [(c"plat", c"Start"), (c"mf", c"List"), (c"plat", c"Stop")];
        let address = std::ptr::dangling::<c_void>();
        let without = |missing: &'static CStr| {
            addresses(functions, move |library, name| {
                if library == missing || name == missing {
                    std::ptr::null()
                } else {
                    address
                }
            })
        };
        assert_eq!(without(c"nothing"), Some([address; 3]));
        assert_eq!(without(c"mf"), None, "a whole library");
        assert_eq!(without(c"Stop"), None, "a single function");
    }
}
