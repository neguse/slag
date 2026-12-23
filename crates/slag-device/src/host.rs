//! What pages and applications call. `web/device.js` is the other side.
//!
//! In WebAssembly a panic ends the module, so the host runs one case after the other and starts a new instance if one of them fails.

use crate::{Bundle, heap};
use std::cell::RefCell;

thread_local! {
    static BUNDLE: RefCell<Bundle> = RefCell::default();
    static TEXT: RefCell<String> = RefCell::default();
}

/// Memory for the bundle.
#[unsafe(no_mangle)]
pub extern "C" fn slag_device_allocate(size: usize) -> *mut u8 {
    Box::into_raw(vec![0u8; size].into_boxed_slice()).cast()
}

/// Reads the bundle, frees its memory, and gives the number of cases. It is 0 if the bytes are not a bundle.
///
/// # Safety
/// The memory came from [`slag_device_allocate`] with the same size.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn slag_device_open(at: *mut u8, size: usize) -> usize {
    let bytes = unsafe { Box::from_raw(std::ptr::slice_from_raw_parts_mut(at, size)) };
    let bundle = Bundle::read(&bytes).unwrap_or_default();
    let count = bundle.cases.len();
    BUNDLE.set(bundle);
    count
}

fn give(text: String) -> *const u8 {
    TEXT.with(|t| {
        *t.borrow_mut() = text + "\0";
        t.borrow().as_ptr()
    })
}

/// Runs a case. The text says what is different, and is empty if nothing is. It ends with a NUL byte.
#[unsafe(no_mangle)]
pub extern "C" fn slag_device_run(index: usize) -> *const u8 {
    heap::start_measuring();
    give(BUNDLE.with(|b| b.borrow().differences(index).join(", ")))
}

/// The command line of a case.
#[unsafe(no_mangle)]
pub extern "C" fn slag_device_name(index: usize) -> *const u8 {
    give(BUNDLE.with(|b| b.borrow().cases[index].args.join(" ")))
}

/// What a case prints here, for a person who looks for a difference.
#[unsafe(no_mangle)]
pub extern "C" fn slag_device_show(index: usize) -> *const u8 {
    let (out, error) = BUNDLE.with(|b| b.borrow().show(index));
    give(String::from_utf8_lossy(&out).into_owned() + &error)
}

/// The largest amount of memory that was in use during the last case.
#[unsafe(no_mangle)]
pub extern "C" fn slag_device_heap() -> usize {
    heap::largest()
}
