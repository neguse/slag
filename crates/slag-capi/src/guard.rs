//! Keeps panics away from the host.

use std::cell::RefCell;
use std::panic::{AssertUnwindSafe, catch_unwind, set_hook, take_hook};
use std::sync::Once;

thread_local! {
    /// What the panic said, as long as this thread is inside slag.
    ///
    /// The place of a panic is known only to the hook, so this is the way from there to the function that the host called.
    static DEFECT: RefCell<Option<String>> = const { RefCell::new(None) };
}

/// The hook of the standard library writes to the standard error of the host, and reads the environment and files.
/// Panics that do not come from slag still go to the hook that was there before.
fn install_hook() {
    static ONCE: Once = Once::new();
    // The hook cannot be changed while a panic is on its way through the host.
    if std::thread::panicking() {
        return;
    }
    ONCE.call_once(|| {
        let before = take_hook();
        set_hook(Box::new(move |info| {
            let is_ours = DEFECT.with(|d| match &mut *d.borrow_mut() {
                Some(text) => {
                    *text = info.to_string();
                    true
                }
                None => false,
            });
            if !is_ours {
                before(info);
            }
        }));
    });
}

/// Gives the text of the panic if there is one.
pub fn guarded<R>(f: impl FnOnce() -> R) -> Result<R, String> {
    install_hook();
    let outer = DEFECT.replace(Some(String::new()));
    let result = catch_unwind(AssertUnwindSafe(f));
    let what = DEFECT.replace(outer);
    result.map_err(|_| what.unwrap_or_default())
}

/// The text of the panic that is going on, with a NUL byte at the end.
///
/// Only for WebAssembly, where a panic cannot be caught, so nothing changes the text afterwards.
pub fn last_defect() -> *const u8 {
    DEFECT.with(|d| match &mut *d.borrow_mut() {
        Some(text) => {
            text.push('\0');
            text.as_ptr()
        }
        None => c"".as_ptr().cast(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_panic_becomes_a_text_with_its_place() {
        let r: Result<(), String> = guarded(|| panic!("two tables disagree"));
        let text = r.unwrap_err();
        assert!(text.contains("two tables disagree"), "{text}");
        assert!(text.contains("guard.rs"), "{text}");
        assert_eq!(guarded(|| 1), Ok(1));
    }
}
