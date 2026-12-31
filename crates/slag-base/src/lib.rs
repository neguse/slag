//! The parts every other crate builds on.
//!
//! Session data lives in the containers of this crate because the host may set a limit on its size.
//! `Vec`, `Box` and `String` are not used directly outside this crate, so nothing escapes the count.
#![no_std]
#![forbid(unsafe_code)]

extern crate alloc;

pub mod diag;
pub mod digest;
pub mod float;
pub mod list;
pub mod map;
pub mod meter;
pub mod names;
pub mod place;
pub mod shared;
pub mod source;
pub mod table;
pub mod text;

pub use diag::{Code, Diag, Diags, Fix, Label, Note, Severity};
pub use list::{List, bytes_in};
pub use map::{Map, Set};
pub use meter::{Holder, Meter, Stop};
pub use names::{Name, Names};
pub use place::OncePerPlace;
pub use shared::Shared;
pub use source::{Loc, SourceId, Sources, Span};
pub use table::{Id, Range, Table};
pub use text::Text;

/// Formats into a [`Text`].
#[macro_export]
macro_rules! text {
    ($($arg:tt)*) => {{
        let mut t = $crate::Text::new();
        let _ = ::core::fmt::Write::write_fmt(&mut t, ::core::format_args!($($arg)*));
        t
    }};
}

/// Builds a [`List`] from its elements.
#[macro_export]
macro_rules! list {
    ($($item:expr),* $(,)?) => { $crate::List::from([$($item),*]) };
}

/// Defines a typed index.
#[macro_export]
macro_rules! id {
    ($($(#[$meta:meta])* $name:ident),* $(,)?) => {$(
        $(#[$meta])*
        #[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
        pub struct $name(pub u32);
        impl $crate::Id for $name {
            #[inline]
            fn new(index: usize) -> Self { $name(index as u32) }
            #[inline]
            fn index(self) -> usize { self.0 as usize }
        }
        impl ::core::fmt::Debug for $name {
            fn fmt(&self, f: &mut ::core::fmt::Formatter<'_>) -> ::core::fmt::Result {
                ::core::write!(f, "{}#{}", ::core::stringify!($name), self.0)
            }
        }
    )*};
}
