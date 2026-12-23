//! Addresses in GLSL.
//!
//! A pointer is a reference to a block, and the only member of the block, `_data`, is what the pointer leads to.
//! Blocks can be announced before they are declared, but structs cannot.
//! That is enough for a struct that contains a pointer to itself.

use super::Emitter;
use super::expr::{Expr, Prec};
use super::memory::{Abi, Stored, round_up};
use crate::Length;
use slag_base::{List, Set, Text, text};
use slag_ir::*;

/// What leads from a pointer to its target.
const TARGET: &str = "._data";

/// The block for pointers to one type.
pub struct Reference {
    name: Text,
    is_announced: bool,
    is_declared: bool,
}

/// The target of a pointer.
pub fn target(pointer: &Expr, how: Stored) -> Expr {
    let target = match how.is_bare {
        true => pointer.clone(),
        false => Expr::new(text!("{}{TARGET}", pointer.primary()), Prec::Postfix),
    };
    target.stored(how)
}

/// The pointer that leads to a place, if the place is a whole target.
pub fn pointer_to(place: &Expr) -> Option<Text> {
    match place.stored.is_bare {
        true => Some(place.primary()),
        false => place.text.strip_suffix(TARGET).map(Text::from),
    }
}

impl Emitter<'_> {
    /// The type of pointers to a type.
    pub fn reference_name(&mut self, to: TypeId) -> Text {
        if let Some(r) = self.references.get_mut(&to) {
            let name = r.name.clone();
            if !r.is_declared && !r.is_announced {
                r.is_announced = true;
                self.announce(&name);
            }
            return name;
        }
        self.extension("GL_EXT_buffer_reference");
        // Only with this can pointers move.
        self.extension("GL_EXT_buffer_reference2");
        let name = self.block_name("BufferPointer", to);
        let waits = self.contains_open_struct(to);
        let r = Reference {
            name: name.clone(),
            is_announced: waits,
            is_declared: false,
        };
        self.references.insert(to, r);
        if waits {
            self.announce(&name);
            self.waiting.push(to);
        } else {
            self.declare_reference(to);
        }
        name
    }
    fn announce(&mut self, name: &str) {
        self.decls
            .push_str(&text!("layout(buffer_reference) buffer {name};\n\n"));
    }
    /// Declares the blocks whose target was not complete when they were first needed.
    pub fn finish_references(&mut self) {
        while let Some(to) = self.waiting.pop() {
            self.declare_reference(to);
        }
    }
    fn declare_reference(&mut self, to: TypeId) {
        if !self.enter("pointers to pointers") {
            return;
        }
        let how = self.device_target(to);
        let members = match self.m.ty(to) {
            Type::Void => "    uint _data;\n".into(),
            Type::Struct(s) if how.is_bare => self.block_fields(s, how.abi),
            _ => {
                if self.has_no_length(to) {
                    self.unsupported("a pointer to an array without a length inside of a struct inside of a struct in GLSL");
                }
                text!("    {};\n", self.declare(to, "_data", how))
            }
        };
        // Both words stand for the same bytes where they can be exchanged, and more hosts know the first one.
        let rules = match self.standard_size(to).is_some() {
            true => "std430",
            false => {
                self.extension("GL_EXT_scalar_block_layout");
                "scalar"
            }
        };
        // A step goes over the size of the block, rounded up to this number.
        let align = self.scalar_align(to);
        let name = self.references[&to].name.clone();
        self.decls.push_str(&text!(
            "layout(buffer_reference, {rules}, buffer_reference_align = {align}) buffer {name}\n{{\n{members}}};\n\n"
        ));
        if let Some(r) = self.references.get_mut(&to) {
            r.is_declared = true;
        }
        self.leave();
    }
    /// Whether a type cannot be declared yet, because it has a struct in it whose fields are just being written.
    fn contains_open_struct(&self, t: TypeId) -> bool {
        let mut seen: Set<StructId> = Set::new();
        let mut todo = List::from([t]);
        while let Some(t) = todo.pop() {
            match self.m.ty(t) {
                Type::Array { elem, .. }
                | Type::LateArray { elem, .. }
                | Type::RuntimeArray { elem, .. } => todo.push(elem),
                Type::Struct(s) if !seen.contains(&s) => {
                    seen.insert(s);
                    if self
                        .forms
                        .get(&(s, Abi::Scalar))
                        .is_some_and(|f| f.open.is_some())
                    {
                        return true;
                    }
                    todo.extend(self.m.structs[s].fields.iter().map(|f| f.ty));
                }
                _ => {}
            }
        }
        false
    }
    /// The size and alignment of a type under the rules of storage buffers, if these put everything where it is.
    fn standard_size(&mut self, t: TypeId) -> Option<(u32, u32)> {
        let bytes = |s: Scalar| s.bits().max(8) / 8;
        Some(match self.m.ty(t) {
            Type::Vector(s, n) => {
                let whole = if n == 3 { 4 } else { n as u32 };
                (bytes(s) * n as u32, bytes(s) * whole)
            }
            Type::Array { elem, len, stride } => {
                let (size, align) = self.standard_size(elem)?;
                (round_up(size, align) == stride).then(|| (stride.saturating_mul(len), align))?
            }
            Type::LateArray { elem, stride, .. } | Type::RuntimeArray { elem, stride } => {
                let (size, align) = self.standard_size(elem)?;
                (round_up(size, align) == stride).then_some((0, align))?
            }
            Type::Struct(s) => {
                if let Some(&known) = self.standard.get(&s) {
                    return known;
                }
                let found = self.standard_struct(s);
                self.standard.insert(s, found);
                found?
            }
            Type::Ptr { .. } => (8, 8),
            t => {
                let size = t.scalar().map_or(4, bytes);
                (size, size)
            }
        })
    }
    fn standard_struct(&mut self, s: StructId) -> Option<(u32, u32)> {
        let m = self.m;
        let def = &m.structs[s];
        let (mut end, mut align) = (0, 1);
        for f in def.fields.iter() {
            let (size, own) = self.standard_size(f.ty)?;
            if f.offset != Some(round_up(end, own)) {
                return None;
            }
            end = round_up(end, own).saturating_add(size);
            align = align.max(own);
        }
        let size = round_up(end, align);
        (def.memory?.size == size).then_some((size, align))
    }
    /// The alignment of the largest number in a type.
    fn scalar_align(&self, t: TypeId) -> u32 {
        let mut t = t;
        while let Some((elem, _)) = Length::of(self.m.ty(t)) {
            t = elem;
        }
        match self.m.ty(t) {
            Type::Struct(s) => self.m.structs[s].memory.map_or(4, |m| m.align),
            Type::Ptr { .. } => 8,
            t => t.scalar().map_or(4, |s| s.bits().max(8) / 8),
        }
    }
    /// The fields of a struct that ends with an array without a length, which only a block can do.
    fn block_fields(&mut self, s: StructId, abi: Abi) -> Text {
        let name = self.struct_name(s, abi);
        let head = text!("struct {name}\n{{\n");
        let Some(at) = self.decls.rfind(&*head) else {
            return Text::new();
        };
        // Declaring the struct ends with its own text, after everything that it needs.
        let fields = self.decls[at + head.len()..].trim_end_matches("};\n\n");
        let fields = Text::from(fields);
        self.decls.truncate(at);
        fields
    }
    /// A step over blocks that end with an array without a length. The language has none, because it does not know their size.
    pub fn step_over_block(&mut self, pointer: Text, by: &Expr, index: Type, ty: Type) -> Expr {
        let Type::Ptr { to, .. } = ty else {
            return Expr::atom("0");
        };
        let size = match self.m.ty(to) {
            Type::Struct(s) => self.m.structs[s].memory.map_or(0, |m| m.size),
            _ => 0,
        };
        let number = self.shape_name(Type::Scalar(Scalar::U64));
        // The sign has to spread over all bits before the number is taken as one without a sign.
        let by = match index.scalar() {
            Some(s) if s.is_signed() => {
                let wide = self.shape_name(Type::Scalar(Scalar::I64));
                Expr::call(&wide, core::slice::from_ref(&by.text))
            }
            _ => by.clone(),
        };
        let name = self.reference_name(to);
        let how = self.device_target(to);
        let at = text!(
            "{number}({pointer}) + {number}({}) * {number}({size})",
            by.text
        );
        target(&Expr::call(&name, &[at]), how)
    }
    /// Whether a struct has an array without a length somewhere inside, though not as a field of its own.
    fn has_no_length(&self, t: TypeId) -> bool {
        let mut t = t;
        while let Type::Struct(s) = self.m.ty(t) {
            // Only the last field can be one.
            let Some(f) = self.m.structs[s].fields.last() else {
                return false;
            };
            if let Type::RuntimeArray { .. } = self.m.ty(f.ty) {
                return true;
            }
            t = f.ty;
        }
        false
    }
    /// How the target of a pointer is laid out.
    pub fn reference_target(&self, to: TypeId) -> Stored {
        let ends_open = |s: StructId| {
            let last = self.m.structs[s].fields.last();
            last.is_some_and(|f| matches!(self.m.ty(f.ty), Type::RuntimeArray { .. }))
        };
        Stored {
            is_bare: matches!(self.m.ty(to), Type::Struct(s) if ends_open(s)),
            ..Stored::new(Abi::Scalar)
        }
    }
}
