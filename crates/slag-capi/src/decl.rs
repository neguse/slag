//! Declares what hosts see, for Rust and as text for `slag.h`.
//!
//! The header is made from the same declarations as the code, so the two cannot differ.

/// A type that has a name in C.
pub trait InC {
    const IS_POINTER: bool = false;
    /// The declaration of something with this type. `name` may already have a star before it or brackets after it.
    fn declare(name: &str) -> String;
}

/// The stars stand at the type, and not at the name.
fn joined(before: &str, name: &str) -> String {
    let space = match name.chars().next() {
        None | Some('*') => "",
        _ => " ",
    };
    format!("{before}{space}{name}")
}

macro_rules! names_in_c {
    ($($ty:ty = $name:literal)*) => {
        $(impl InC for $ty {
            fn declare(name: &str) -> String {
                joined($name, name)
            }
        })*
    };
}

names_in_c! {
    core::ffi::c_char = "char"
    core::ffi::c_void = "void"
    usize = "size_t"
    i32 = "int32_t"
    u32 = "uint32_t"
    i64 = "int64_t"
    u64 = "uint64_t"
    f32 = "float"
    f64 = "double"
}

impl<T: InC> InC for *mut T {
    const IS_POINTER: bool = true;
    fn declare(name: &str) -> String {
        T::declare(&joined("*", name))
    }
}

impl<T: InC> InC for *const T {
    const IS_POINTER: bool = true;
    fn declare(name: &str) -> String {
        match T::IS_POINTER {
            true => T::declare(&joined("const*", name)),
            false => format!("const {}", T::declare(&joined("*", name))),
        }
    }
}

impl<T: InC, const N: usize> InC for [T; N] {
    fn declare(name: &str) -> String {
        T::declare(&format!("{name}[{N}]"))
    }
}

/// Writes the lines of a Rust comment as one of C.
pub fn comment(out: &mut String, indent: &str, lines: &[&str]) {
    if lines.is_empty() {
        return;
    }
    let text: Vec<&str> = lines.iter().map(|l| l.trim()).collect();
    let next = format!("\n{indent}   ");
    let text = text.join(&next).replace('`', "'");
    out.push_str(&format!("{indent}/* {text} */\n"));
}

pub fn function(out: &mut String, lines: &[&str], arguments: &[String], declare: Declare) {
    comment(out, "", lines);
    let arguments = match arguments {
        [] => "void".to_string(),
        a => a.join(", "),
    };
    out.push_str(&declare(&arguments));
    out.push_str(";\n\n");
}

/// Makes the declaration of a function from the text of its arguments.
type Declare<'a> = &'a dyn Fn(&str) -> String;

macro_rules! opaque {
    ($($(#[doc = $doc:literal])* $name:ident)*) => {
        $(impl $crate::decl::InC for $crate::$name {
            fn declare(name: &str) -> String {
                $crate::decl::named(stringify!($name), name)
            }
        })*
        pub fn opaque_types(out: &mut String) {
            $(
                $crate::decl::comment(out, "", &[$($doc),*]);
                let name = stringify!($name);
                out.push_str(&format!("typedef struct {name} {name};\n\n"));
            )*
        }
    };
}
pub(crate) use opaque;

pub fn named(ty: &str, name: &str) -> String {
    joined(ty, name)
}

/// Structs. The host fills some of them in, and slag the others.
macro_rules! records {
    ($($(#[doc = $doc:literal])* $name:ident {
        $($(#[doc = $about:literal])* $field:ident: $ty:ty,)*
    })*) => {
        $(
            $(#[doc = $doc])*
            #[repr(C)]
            #[derive(Clone, Copy)]
            pub struct $name {
                $($(#[doc = $about])* pub $field: $ty,)*
            }
            impl $crate::decl::InC for $name {
                fn declare(name: &str) -> String {
                    $crate::decl::named(stringify!($name), name)
                }
            }
        )*
        pub fn records(out: &mut String) {
            $(
                $crate::decl::comment(out, "", &[$($doc),*]);
                out.push_str(concat!("struct ", stringify!($name), " {\n"));
                $(
                    $crate::decl::comment(out, "\t", &[$($about),*]);
                    // `type` is a word of Rust but not of C.
                    let name = stringify!($field).trim_start_matches("r#");
                    let field = <$ty as $crate::decl::InC>::declare(name);
                    out.push_str(&format!("\t{field};\n"));
                )*
                out.push_str("};\n\n");
            )*
        }
        /// Structs can point to each other, so their names come first.
        pub fn record_names(out: &mut String) {
            $(
                let name = stringify!($name);
                out.push_str(&format!("typedef struct {name} {name};\n"));
            )*
            out.push('\n');
        }
    };
}
pub(crate) use records;

/// Numbers with names. In Rust each kind is a type of its own, whose value may be one that is not in the list.
macro_rules! constants {
    ($($(#[doc = $doc:literal])* $name:ident: $int:ty {
        $($(#[doc = $about:literal])* $value:ident = $number:literal,)*
    })*) => {
        $(
            $(#[doc = $doc])*
            #[repr(transparent)]
            #[derive(Clone, Copy, PartialEq, Eq, Debug)]
            pub struct $name(pub $int);
            $($(#[doc = $about])* pub const $value: $name = $name($number);)*
            impl $crate::decl::InC for $name {
                fn declare(name: &str) -> String {
                    $crate::decl::named(stringify!($name), name)
                }
            }
        )*
        pub fn constants(out: &mut String) {
            $(
                $crate::decl::comment(out, "", &[$($doc),*]);
                let ty = <$int as $crate::decl::InC>::declare(stringify!($name));
                out.push_str(&format!("typedef {ty};\nenum {{\n"));
                $(
                    $crate::decl::comment(out, "\t", &[$($about),*]);
                    let (value, number) = (stringify!($value), $number);
                    out.push_str(&format!("\t{value} = {number},\n"));
                )*
                out.push_str("};\n\n");
            )*
        }
    };
}
pub(crate) use constants;

/// Functions that C can call.
macro_rules! functions {
    ($($(#[doc = $doc:literal])* fn $name:ident($($arg:ident: $ty:ty),* $(,)?) $(-> $ret:ty)? $body:block)*) => {
        $(
            $(#[doc = $doc])*
            #[doc = ""]
            #[doc = "# Safety"]
            #[doc = ""]
            #[doc = "Pointers have to be as the comments in `slag.h` say."]
            #[unsafe(no_mangle)]
            pub unsafe extern "C" fn $name($($arg: $ty),*) $(-> $ret)? $body
        )*
        fn functions(out: &mut String) {
            $(
                let arguments: Vec<String> =
                    vec![$(<$ty as $crate::decl::InC>::declare(stringify!($arg))),*];
                $crate::decl::function(out, &[$($doc),*], &arguments, &|a: &str| {
                    let call = format!("{}({a})", stringify!($name));
                    $(return <$ret as $crate::decl::InC>::declare(&call);)?
                    #[allow(unreachable_code)]
                    $crate::decl::named("void", &call)
                });
            )*
        }
    };
}
pub(crate) use functions;
