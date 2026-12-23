//! Counts how much memory is in use, because the limits of phones are low.

use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

struct Counting;

static USED: AtomicUsize = AtomicUsize::new(0);
static LARGEST: AtomicUsize = AtomicUsize::new(0);

#[global_allocator]
static COUNTING: Counting = Counting;

fn grew(by: usize) {
    let used = USED.fetch_add(by, Relaxed) + by;
    LARGEST.fetch_max(used, Relaxed);
}

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        grew(l.size());
        unsafe { System.alloc(l) }
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        USED.fetch_sub(l.size(), Relaxed);
        unsafe { System.dealloc(p, l) }
    }
    unsafe fn alloc_zeroed(&self, l: Layout) -> *mut u8 {
        grew(l.size());
        unsafe { System.alloc_zeroed(l) }
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, size: usize) -> *mut u8 {
        grew(size);
        USED.fetch_sub(l.size(), Relaxed);
        unsafe { System.realloc(p, l, size) }
    }
}

/// Starts to look for the largest amount of memory in use. Gives what is in use now.
pub fn start_measuring() -> usize {
    let used = USED.load(Relaxed);
    LARGEST.store(used, Relaxed);
    used
}

/// The largest amount of memory that has been in use since then.
pub fn largest() -> usize {
    LARGEST.load(Relaxed)
}
