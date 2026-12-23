//! slag as a WebAssembly module.
//!
//! The module exports the functions of `slag.h` and those here, and imports nothing.
//! `js/slag.js` makes objects for JavaScript out of them.
//! It learns from [`slag_wasm_interface`] where the fields of the structs are, so it needs no list of its own.
//!
//! In WebAssembly a panic cannot be caught. It ends in a trap, after which the memory can still be read but nothing can be called any more.
//! JavaScript then reads the text of the panic and starts a new instance.

#[cfg(feature = "editor")]
mod editor;
mod types;

pub use types::typescript;

use slag_capi::INTERFACE;
use slag_capi::decl::Type;
use std::alloc::{Layout, alloc_zeroed, dealloc};
use std::sync::OnceLock;

/// Large enough for everything that crosses the border.
const ALIGN: usize = 8;

/// Memory for arguments, full of zeros. NULL if there is none left.
#[unsafe(no_mangle)]
pub extern "C" fn slag_wasm_allocate(size: usize) -> *mut u8 {
    match Layout::from_size_align(size.max(1), ALIGN) {
        Ok(l) => unsafe { alloc_zeroed(l) },
        Err(_) => core::ptr::null_mut(),
    }
}

/// # Safety
/// The memory came from [`slag_wasm_allocate`] with the same size.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn slag_wasm_free(at: *mut u8, size: usize) {
    if let Ok(l) = Layout::from_size_align(size.max(1), ALIGN) {
        unsafe { dealloc(at, l) }
    }
}

/// The structs, constants and functions of `slag.h` as JSON that ends with a NUL byte.
#[unsafe(no_mangle)]
pub extern "C" fn slag_wasm_interface() -> *const u8 {
    static MADE: OnceLock<String> = OnceLock::new();
    MADE.get_or_init(|| interface() + "\0").as_ptr()
}

/// The text of the panic that has stopped the module, with a NUL byte at the end.
#[unsafe(no_mangle)]
pub extern "C" fn slag_wasm_defect() -> *const u8 {
    slag_capi::last_defect()
}

/// A type in one word: stars for pointers before the name, and the length of an array after it.
fn word(ty: &Type) -> String {
    match ty {
        Type::Named(n) => n.to_string(),
        Type::Pointer { to, is_const } => {
            let star = if *is_const { "*" } else { "&" };
            format!("{star}{}", word(to))
        }
        Type::Array(of, len) => format!("{}[{len}]", word(of)),
    }
}

/// Nothing in it needs an escape, because all of it are names.
fn interface() -> String {
    let list = |all: Vec<String>| format!("[{}]", all.join(","));
    let mut constants = Vec::new();
    for c in INTERFACE.constants {
        let values = types::values(c).into_iter();
        let values = list(values.map(|(n, v)| format!("[\"{n}\",{v}]")).collect());
        constants.push(format!("\"{}\":{values}", c.item.name));
    }
    let mut records = Vec::new();
    for r in INTERFACE.records {
        let fields = r.fields.iter().map(|f| {
            let name = types::name_of_field(f.item.name);
            format!("[\"{name}\",{},\"{}\"]", f.offset, word(&f.ty))
        });
        let fields = list(fields.collect());
        let (name, size) = (r.item.name, r.size);
        records.push(format!(
            "\"{name}\":{{\"size\":{size},\"fields\":{fields}}}"
        ));
    }
    let mut functions = Vec::new();
    for f in INTERFACE.functions {
        let arguments = f.arguments.iter().map(|(_, t)| format!("\"{}\"", word(t)));
        let arguments = list(arguments.collect());
        let result = f.result.first().map_or("void".to_string(), word);
        functions.push(format!("\"{}\":[{arguments},\"{result}\"]", f.item.name));
    }
    #[cfg(feature = "editor")]
    functions.extend(editor::functions());
    format!(
        "{{\"constants\":{{{}}},\"records\":{{{}}},\"functions\":{{{}}}}}",
        constants.join(","),
        records.join(","),
        functions.join(",")
    )
}
