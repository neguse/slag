//! Declares what hosts see, once as Rust items and once as data.
//!
//! The forms for other languages, such as `slag.h`, are made from the data, so they cannot differ from the code.

/// A type as C has it.
#[derive(Clone, Copy, Debug)]
pub enum Type {
    /// A number, `char`, `void`, or something that this interface declares.
    Named(&'static str),
    Pointer {
        to: &'static Type,
        is_const: bool,
    },
    Array(&'static Type, usize),
}

/// A name with its comment, one line after the other.
#[derive(Clone, Copy, Debug)]
pub struct Item {
    pub name: &'static str,
    pub about: &'static [&'static str],
}

#[derive(Debug)]
pub struct Record {
    pub item: Item,
    pub size: usize,
    pub fields: &'static [Field],
}

/// Sizes and offsets are those of the machine for which slag has been compiled.
#[derive(Debug)]
pub struct Field {
    pub item: Item,
    pub ty: Type,
    pub offset: usize,
}

#[derive(Debug)]
pub struct Constants {
    pub item: Item,
    pub ty: Type,
    pub values: &'static [(Item, i64)],
}

#[derive(Debug)]
pub struct Function {
    pub item: Item,
    pub arguments: &'static [(&'static str, Type)],
    /// Empty for functions that return nothing.
    pub result: &'static [Type],
}

/// Everything that hosts see.
pub struct Interface {
    pub constants: &'static [Constants],
    /// Objects of which hosts only have pointers.
    pub objects: &'static [Item],
    pub records: &'static [Record],
    pub functions: &'static [Function],
}

/// A Rust type that has a counterpart in C.
pub trait InC {
    const TYPE: Type;
}

macro_rules! named_in_c {
    ($($ty:ty = $name:literal)*) => {
        $(impl InC for $ty {
            const TYPE: Type = Type::Named($name);
        })*
    };
}

named_in_c! {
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
    const TYPE: Type = Type::Pointer {
        to: &T::TYPE,
        is_const: false,
    };
}

impl<T: InC> InC for *const T {
    const TYPE: Type = Type::Pointer {
        to: &T::TYPE,
        is_const: true,
    };
}

impl<T: InC, const N: usize> InC for [T; N] {
    const TYPE: Type = Type::Array(&T::TYPE, N);
}

macro_rules! item {
    ($name:ident $($doc:literal)*) => {
        $crate::decl::Item {
            name: stringify!($name),
            about: &[$($doc),*],
        }
    };
}
pub(crate) use item;

macro_rules! objects {
    ($($(#[doc = $doc:literal])* $name:ident)*) => {
        $(impl $crate::decl::InC for $crate::$name {
            const TYPE: $crate::decl::Type = $crate::decl::Type::Named(stringify!($name));
        })*
        const OBJECTS: &[$crate::decl::Item] = &[$($crate::decl::item!($name $($doc)*)),*];
    };
}
pub(crate) use objects;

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
                const TYPE: $crate::decl::Type = $crate::decl::Type::Named(stringify!($name));
            }
        )*
        pub const RECORDS: &[$crate::decl::Record] = &[$($crate::decl::Record {
            item: $crate::decl::item!($name $($doc)*),
            size: size_of::<$name>(),
            fields: &[$($crate::decl::Field {
                item: $crate::decl::item!($field $($about)*),
                ty: <$ty as $crate::decl::InC>::TYPE,
                offset: core::mem::offset_of!($name, $field),
            }),*],
        }),*];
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
                const TYPE: $crate::decl::Type = $crate::decl::Type::Named(stringify!($name));
            }
        )*
        pub const CONSTANTS: &[$crate::decl::Constants] = &[$($crate::decl::Constants {
            item: $crate::decl::item!($name $($doc)*),
            ty: <$int as $crate::decl::InC>::TYPE,
            values: &[$(($crate::decl::item!($value $($about)*), $number)),*],
        }),*];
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
        const FUNCTIONS: &[$crate::decl::Function] = &[$($crate::decl::Function {
            item: $crate::decl::item!($name $($doc)*),
            arguments: &[$((stringify!($arg), <$ty as $crate::decl::InC>::TYPE)),*],
            result: &[$(<$ret as $crate::decl::InC>::TYPE)?],
        }),*];
    };
}
pub(crate) use functions;
