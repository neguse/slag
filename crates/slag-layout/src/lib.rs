//! Where data and resources go: offsets, bindings, and the reflection that tells the host about them.
//!
//! There is one calculation for each question. Passes, emitters, the interpreter and reflection all use its answer.
#![no_std]
#![forbid(unsafe_code)]

use slag_base::{Diags, Id, List, Names, Table, id};
use slag_ir::{BindClass, Binding, Expanded, GlobalId, Module, Platform, Rules, TypeId};

id!(LayoutId);

/// The kinds of space that a type can take up.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum Class {
    /// Bytes of a buffer.
    Bytes,
    /// Numbers of one binding class.
    Bind(BindClass),
    /// Whole descriptor sets or register spaces.
    Set,
    /// Locations between stages.
    Input,
    Output,
}

/// How much of one class something takes up, or where it starts.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Use {
    pub class: Class,
    /// `u32::MAX` for an array whose length only the host knows.
    pub count: u32,
}

/// A place inside a parent, for one class.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Offset {
    pub class: Class,
    pub index: u32,
    pub set: u32,
}

#[derive(Clone, PartialEq, Debug)]
pub struct VarLayout {
    pub layout: LayoutId,
    /// Relative to the parent. For a global these are its bindings.
    pub offsets: List<Offset>,
}

#[derive(Clone, PartialEq, Debug)]
pub enum Shape {
    /// A scalar, vector or resource.
    Leaf,
    Struct(List<VarLayout>),
    /// `strides` says how far apart the elements are in each class.
    Array {
        elem: LayoutId,
        strides: List<Use>,
    },
    /// A constant buffer or parameter block: what it binds for itself, and its contents.
    Container {
        own: List<Offset>,
        contents: VarLayout,
    },
}

/// The layout of a type under one set of rules.
#[derive(Clone, PartialEq, Debug)]
pub struct TypeLayout {
    pub ty: TypeId,
    pub rules: Rules,
    pub uses: List<Use>,
    /// Alignment in bytes, for what is stored in buffers.
    pub align: u32,
    pub shape: Shape,
}

/// All layouts of a module for one platform.
#[derive(Clone, Default, Debug)]
pub struct Layouts {
    pub types: Table<LayoutId, TypeLayout>,
    pub globals: Table<GlobalId, VarLayout>,
}

/// Decides every offset and binding, writes the bindings into the globals, and reports conflicts between explicit ones.
pub fn assign<P: Expanded>(
    module: &mut Module<P>,
    platform: &Platform,
    names: &Names,
    diags: &mut Diags,
) -> Layouts {
    let _ = (module, platform, names, diags);
    todo!()
}

impl Layouts {
    /// The binding of the resource that is reached from a global through these fields. Arrays do not count as steps.
    pub fn binding(&self, global: GlobalId, path: &[u32]) -> List<Binding> {
        let _ = (global.index(), path);
        todo!()
    }
}
