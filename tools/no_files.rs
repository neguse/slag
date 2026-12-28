//! Stands in for the functions of the system that open files and read the environment, in the libraries that `tools/package.py` puts together.
//!
//! slag never calls them, but the standard library of Rust does when it describes a panic, which slag never asks it to do.
//! With these in their place, the library cannot touch any file, whatever happens in it.
//! An application for iOS also does not have to tell Apple why it calls `fstat`.
#![no_std]

use core::ffi::{c_char, c_int, c_void};
use core::ptr::null_mut;

const ENOENT: c_int = 2;

unsafe extern "C" {
    #[cfg_attr(target_vendor = "apple", link_name = "__error")]
    #[cfg_attr(target_os = "android", link_name = "__errno")]
    #[cfg_attr(target_os = "linux", link_name = "__errno_location")]
    fn errno() -> *mut c_int;
}

/// Says that there is nothing. Callers try again and again if an interruption stands there from before.
fn nothing<T>(answer: T) -> T {
    // SAFETY: the system gives each thread a number of its own.
    unsafe { *errno() = ENOENT };
    answer
}

macro_rules! none {
    ($($name:ident -> $ty:ty = $answer:expr;)*) => {
        $(
            /// Its arguments do not matter, and so they are not named.
            #[unsafe(no_mangle)]
            extern "C" fn $name() -> $ty {
                nothing($answer)
            }
        )*
    };
}

none! {
    open -> c_int = -1;
    open64 -> c_int = -1;
    stat -> c_int = -1;
    stat64 -> c_int = -1;
    fstat -> c_int = -1;
    fstat64 -> c_int = -1;
    statx -> c_int = -1;
    read -> isize = -1;
    lseek -> i64 = -1;
    lseek64 -> i64 = -1;
    readlink -> isize = -1;
    realpath -> *mut c_char = null_mut();
    getcwd -> *mut c_char = null_mut();
    getenv -> *mut c_char = null_mut();
    opendir -> *mut c_void = null_mut();
    readdir -> *mut c_void = null_mut();
    readdir64 -> *mut c_void = null_mut();
    dirfd -> c_int = -1;
    closedir -> c_int = -1;
    close -> c_int = -1;
    mmap -> *mut c_void = usize::MAX as *mut c_void;
    mmap64 -> *mut c_void = usize::MAX as *mut c_void;
    munmap -> c_int = -1;
}
