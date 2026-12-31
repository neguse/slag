//! What a host puts into the parameters of a program, before and after the passes.
//!
//! The passes change where things are, but not what a place means to the source.
//! So every number has a name: the way from the parameter through the fields, and one index for all arrays on the way.
//! The name decides the value, and the two forms of a program get the same values at the names they share.

use super::eval::float_bits;
use slag_base::{Diags, Names};
use slag_interp::{Handle, Host};
use slag_ir::*;
use slag_layout::{LayoutId, Layouts, Shape, TypeLayout};
use std::collections::BTreeMap;

/// Elements of a structured buffer.
const ELEMENTS: usize = 40;
/// Bytes of a raw buffer.
const RAW: usize = 512;
/// Values of each type that a device pointer can lead to.
const HEAP: usize = 4;

/// A number in the memory of a buffer or parameter.
struct Leaf {
    name: String,
    index: u64,
    offset: usize,
    /// The number that the source sees, and the one that is stored.
    scalar: Scalar,
    stored: Scalar,
    /// For a device pointer: what it points to, in the source and in this program.
    to: Option<(TypeId, TypeId)>,
}

impl Leaf {
    fn width(&self) -> usize {
        self.stored.bits().div_ceil(8) as usize
    }
    fn value(&self) -> u64 {
        let h = hash(&self.name, self.index);
        match self.scalar {
            Scalar::Bool => h % 2,
            s if s.is_float() => float_bits(s, (h % 64) as f64 * 0.25 - 4.0),
            s => s.wrap(h % 16),
        }
    }
}

pub fn hash(name: &str, index: u64) -> u64 {
    let mut h = 14695981039346656037u64 ^ index.wrapping_mul(0x9E37_79B9_7F4A_7C15);
    for b in name.bytes() {
        h = (h ^ b as u64).wrapping_mul(1099511628211);
    }
    h ^ h >> 29
}

/// A number that the shader could write.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Number {
    /// What the source takes the bits for. For a raw buffer it does not say that, and `trace` holds the bits of numbers of any type.
    pub scalar: Option<Scalar>,
    pub bits: u64,
}

/// Everything that the shader could write, by name.
pub type Written = BTreeMap<(String, u64), Number>;

pub struct Bound {
    pub host: Host,
    /// Buffers to look at afterwards, with what is in them. Raw buffers have only a name.
    buffers: Vec<(Handle, Option<Vec<Leaf>>, String)>,
    /// What device pointers lead to: one buffer for each type of the source, and the distance between its values.
    heaps: BTreeMap<TypeId, (Handle, usize)>,
    /// The device pointers in all buffers. Another machine has addresses of its own.
    pub links: Vec<Link>,
}

/// A device pointer in a buffer.
pub struct Link {
    pub buffer: Handle,
    pub offset: usize,
    /// The buffer that it leads to, and how far into it.
    pub to: (Handle, usize),
}

impl Bound {
    fn new() -> Self {
        Bound {
            host: Host::new(),
            buffers: Vec::new(),
            heaps: BTreeMap::new(),
            links: Vec::new(),
        }
    }
    /// Makes a buffer with numbers in it.
    fn add(&mut self, size: usize, leaves: &[Leaf], heap: &Heap) -> Handle {
        let h = self.host.add_buffer(&vec![0; size]);
        self.write(h, leaves, heap);
        h
    }
    fn write(&mut self, h: Handle, leaves: &[Leaf], heap: &Heap) {
        let mut bytes = self.host.buffer(h).unwrap().bytes.to_vec();
        for (offset, to) in fill(self, &mut bytes, leaves, heap) {
            self.links.push(Link {
                buffer: h,
                offset,
                to,
            });
        }
        self.host.buffer_mut(h).unwrap().bytes[..].copy_from_slice(&bytes);
    }
    pub fn written(&self) -> Written {
        let mut out = Written::new();
        for (h, leaves, name) in &self.buffers {
            let bytes = &self.host.buffer(*h).unwrap().bytes;
            let Some(leaves) = leaves else {
                for (k, w) in bytes.chunks(4).enumerate() {
                    let word = Number {
                        scalar: None,
                        bits: u32::from_le_bytes(w.try_into().unwrap()) as u64,
                    };
                    out.insert((name.clone(), k as u64), word);
                }
                continue;
            };
            // The addresses differ between the two programs. What is behind them has names of its own.
            for l in leaves.iter().filter(|l| l.to.is_none()) {
                let mut word = [0; 8];
                word[..l.width()].copy_from_slice(&bytes[l.offset..l.offset + l.width()]);
                let mut bits = l.stored.wrap(u64::from_le_bytes(word));
                if l.scalar == Scalar::Bool {
                    bits = (bits != 0) as u64;
                }
                let scalar = (l.name != "trace").then_some(l.scalar);
                out.insert((l.name.clone(), l.index), Number { scalar, bits });
            }
        }
        out
    }
}

/// Gives the values that pointers lead to, for a type in the source and in this program: their buffer and the distance between them.
type Heap<'a> = dyn Fn(&mut Bound, (TypeId, TypeId)) -> (Handle, usize) + 'a;

/// Writes numbers. `heap` gives the place of the values that a device pointer can lead to.
/// Gives the places of the pointers, with the buffer that each leads to and how far into it.
fn fill(
    b: &mut Bound,
    bytes: &mut [u8],
    leaves: &[Leaf],
    heap: &Heap,
) -> Vec<(usize, (Handle, usize))> {
    let mut pointers = Vec::new();
    for l in leaves {
        let word = match l.to {
            None => l.value().to_le_bytes(),
            Some(to) => {
                let (h, step) = heap(b, to);
                let k = hash(&l.name, l.index) as usize % HEAP;
                pointers.push((l.offset, (h, k * step)));
                (b.host.address(h) + (k * step) as u64).to_le_bytes()
            }
        };
        bytes[l.offset..l.offset + l.width()].copy_from_slice(&word[..l.width()]);
    }
    pointers
}

fn raw_bytes(name: &str, index: u64) -> Vec<u8> {
    (0..RAW as u64 / 4)
        .flat_map(|k| raw_word(name, index, k).to_le_bytes())
        .collect()
}
/// One of the words in a raw buffer. `index` counts the buffers in an array.
pub fn raw_word(name: &str, index: u64, k: u64) -> u32 {
    (hash(name, index * 1000 + k) % 24) as u32
}

/// The program before the passes, which has the layout of a C compiler.
pub struct Source<'a> {
    pub m: &'a Module<Mono>,
    pub names: &'a Names,
    pub layouts: Layouts,
}

impl<'a> Source<'a> {
    pub fn new(m: &'a mut Module<Mono>, names: &'a mut Names) -> Self {
        let mut diags = Diags::new();
        let platform = Platform::new(Lang::Interp);
        let layouts = slag_layout::assign(m, &platform, names, &mut diags);
        Source { m, names, layouts }
    }
    pub fn bind(&self) -> Bound {
        let mut b = Bound::new();
        for (id, g) in self.m.globals.iter() {
            if g.kind != GlobalKind::Param {
                continue;
            }
            let layout = self.layouts.globals[id].layout;
            let size = self.size(layout);
            let mut bytes = vec![0; size.max(16)];
            let name = self.names.get(g.name).to_string();
            self.place(&mut b, &mut bytes, g.ty, layout, &name, 0, 0);
            b.host.set(id, 0, &bytes);
        }
        b
    }
    fn size(&self, l: LayoutId) -> usize {
        self.layouts.types[l].size().finite().unwrap() as usize
    }
    /// Writes a value into memory, and makes the buffers that it refers to.
    #[allow(clippy::too_many_arguments)]
    fn place(
        &self,
        b: &mut Bound,
        bytes: &mut [u8],
        ty: TypeId,
        layout: LayoutId,
        name: &str,
        index: u64,
        at: usize,
    ) {
        let mut leaves = Vec::new();
        self.leaves(ty, layout, name, index, at, &mut leaves);
        fill(b, bytes, &leaves, &|b, to| self.heap(b, to.0));
        self.resources(b, bytes, ty, layout, name, index, at);
    }
    /// The values that pointers to a type lead to.
    fn heap(&self, b: &mut Bound, to: TypeId) -> (Handle, usize) {
        if let Some(&found) = b.heaps.get(&to) {
            return found;
        }
        let layout = self
            .layouts
            .pointee(to, Space::Device, Origin::Same)
            .unwrap();
        let step = self.size(layout);
        let mut leaves = Vec::new();
        for k in 0..HEAP {
            self.leaves(to, layout, &heap_name(to), k as u64, k * step, &mut leaves);
        }
        self.new_heap(b, to, step, leaves, &|b, to| self.heap(b, to.0))
    }
    fn new_heap(
        &self,
        b: &mut Bound,
        to: TypeId,
        step: usize,
        leaves: Vec<Leaf>,
        heap: &Heap,
    ) -> (Handle, usize) {
        let h = b.host.add_buffer(&vec![0; (step * HEAP).max(16)]);
        // A value can lead to others of its own type, so the buffer is known before it is filled.
        b.heaps.insert(to, (h, step));
        b.write(h, &leaves, heap);
        b.buffers.push((h, Some(leaves), heap_name(to)));
        (h, step)
    }
    #[allow(clippy::too_many_arguments)]
    fn resources(
        &self,
        b: &mut Bound,
        bytes: &mut [u8],
        ty: TypeId,
        layout: LayoutId,
        name: &str,
        index: u64,
        at: usize,
    ) {
        let shape = &self.layouts.types[layout].shape;
        match (self.m.ty(ty), shape) {
            (Type::Struct(s), _) => {
                for (k, f) in self.m.structs[s].fields.iter().enumerate() {
                    let v = self.layouts.field(layout, k as u32).unwrap();
                    let at = at + v.bytes().finite().unwrap() as usize;
                    let name = format!("{name}.{}", self.names.get(f.name));
                    self.resources(b, bytes, f.ty, v.layout, &name, index, at);
                }
            }
            (Type::Array { elem, len, .. }, Shape::Array { elem: l, stride }) => {
                for k in 0..len as u64 {
                    let at = at + (k * stride) as usize;
                    self.resources(b, bytes, elem, *l, name, index * len as u64 + k, at);
                }
            }
            (
                Type::ConstantBuffer { elem, .. } | Type::ParameterBlock { elem, .. },
                Shape::Container { contents, .. },
            ) => {
                let mut inner = vec![0; self.size(contents.layout).max(16)];
                self.place(b, &mut inner, elem, contents.layout, name, index, 0);
                let h = b.host.add_buffer(&inner);
                bytes[at..at + 8].copy_from_slice(&h.0.to_le_bytes());
            }
            (Type::StructuredBuffer { elem, access, .. }, Shape::Buffer { elem: l }) => {
                let stride = self.size(*l);
                let mut leaves = Vec::new();
                for k in 0..ELEMENTS {
                    self.leaves(elem, *l, name, k as u64, k * stride, &mut leaves);
                }
                let h = b.add(stride * ELEMENTS, &leaves, &|b, to| self.heap(b, to.0));
                bytes[at..at + 8].copy_from_slice(&h.0.to_le_bytes());
                if access.writes() {
                    b.buffers.push((h, Some(leaves), name.to_string()));
                }
            }
            (Type::ByteBuffer { access }, _) => {
                let h = b.host.add_buffer(&raw_bytes(name, index));
                bytes[at..at + 8].copy_from_slice(&h.0.to_le_bytes());
                if access.writes() {
                    b.buffers.push((h, None, name.to_string()));
                }
            }
            _ => {}
        }
    }
    /// Lists the numbers of a value.
    fn leaves(
        &self,
        ty: TypeId,
        layout: LayoutId,
        name: &str,
        index: u64,
        at: usize,
        out: &mut Vec<Leaf>,
    ) {
        let TypeLayout { shape, rules, .. } = &self.layouts.types[layout];
        let width = |s: Scalar| match (s, rules) {
            (Scalar::Bool, Rules::C | Rules::Metal) => 1,
            (Scalar::Bool, _) => 4,
            _ => s.bits() as usize / 8,
        };
        let mut put = |s: Scalar, index, offset| {
            out.push(Leaf {
                name: name.to_string(),
                index,
                offset,
                scalar: s,
                stored: s,
                to: None,
            })
        };
        match self.m.ty(ty) {
            Type::Ptr { to, .. } => {
                put(Scalar::U64, index, at);
                out.last_mut().unwrap().to = Some((to, to));
            }
            Type::Scalar(s) => put(s, index, at),
            Type::Vector(s, n) => {
                for k in 0..n as usize {
                    put(s, index * n as u64 + k as u64, at + k * width(s));
                }
            }
            Type::Matrix {
                scalar,
                rows,
                cols,
                major,
            } => {
                let Shape::Matrix { stride, .. } = shape else {
                    panic!("{shape:?}")
                };
                for r in 0..rows as usize {
                    for c in 0..cols as usize {
                        let (line, k) = match major {
                            Major::Row => (r, c),
                            Major::Column => (c, r),
                        };
                        let n = (index * rows as u64 + r as u64) * cols as u64 + c as u64;
                        put(scalar, n, at + line * *stride as usize + k * width(scalar));
                    }
                }
            }
            Type::Array { elem, len, .. } => {
                let Shape::Array { elem: l, stride } = shape else {
                    panic!("{shape:?}")
                };
                for k in 0..len as u64 {
                    let at = at + (k * stride) as usize;
                    self.leaves(elem, *l, name, index * len as u64 + k, at, out);
                }
            }
            Type::Struct(s) => {
                for (k, f) in self.m.structs[s].fields.iter().enumerate() {
                    let v = self.layouts.field(layout, k as u32).unwrap();
                    let at = at + v.bytes().finite().unwrap() as usize;
                    let name = format!("{name}.{}", self.names.get(f.name));
                    self.leaves(f.ty, v.layout, &name, index, at, out);
                }
            }
            _ => {}
        }
    }

    // The program after the passes.

    /// Gives a program that came out of the passes the same values. Its types say where they are.
    pub fn bind_target(&self, new: &Module<Target>) -> Bound {
        let mut b = Bound::new();
        for (id, g) in new.globals.iter() {
            if g.kind != GlobalKind::Param {
                continue;
            }
            // On Metal more than one dot says which parts of the way to a resource are arrays.
            let words = self.names.get(g.name).split('.').filter(|w| !w.is_empty());
            let name = words.collect::<Vec<_>>().join(".");
            let (mut elem, mut n) = (g.ty, 1);
            while let Type::Array { elem: e, len, .. } = new.ty(elem) {
                (elem, n) = (e, n * len);
            }
            // Buffers with a length take 16 bytes in the memory of the interpreter, and those without one 8.
            let size = match new.ty(elem) {
                Type::ConstantBuffer { .. } | Type::ParameterBlock { .. } => 8,
                _ => 16,
            };
            for k in 0..n as u64 {
                let (h, leaves) = self.target_buffer(&mut b, new, elem, &name, k);
                b.host.bind(id, k as usize * size, h);
                if let Some(leaves) = leaves {
                    b.buffers.push((h, leaves, name.clone()));
                }
            }
        }
        b
    }
    /// Compares where the new program looks for the content of buffers with where the layouts of its target say that it is.
    /// The host only has the layouts, so `bind_target` would not notice a difference.
    pub fn check_places(&self, new: &Module<Target>) {
        for g in new.globals.as_slice() {
            let name = self.names.get(g.name);
            let mut all = self.m.globals.iter();
            let Some((id, old)) = all.find(|(_, g)| self.names.get(g.name) == name) else {
                continue;
            };
            let layout = &self.layouts.types[self.layouts.globals[id].layout].shape;
            let (from, layout) = match (self.m.ty(old.ty), layout) {
                (Type::ConstantBuffer { elem, .. }, Shape::Container { contents, .. }) => {
                    (elem, contents.layout)
                }
                (Type::StructuredBuffer { elem, .. }, Shape::Buffer { elem: l }) => (elem, *l),
                _ => continue,
            };
            let (Type::ConstantBuffer { elem, .. } | Type::StructuredBuffer { elem, .. }) =
                new.ty(g.ty)
            else {
                panic!("{name} is no buffer any more");
            };
            let (mut said, mut used) = (Vec::new(), Vec::new());
            self.leaves(from, layout, name, 0, 0, &mut said);
            self.stored(new, new.ty(elem), from, name, 0, 0, &mut used);
            let said: BTreeMap<_, _> = said
                .iter()
                .map(|l| ((&*l.name, l.index), l.offset))
                .collect();
            for l in &used {
                let there = said[&(&*l.name, l.index)];
                assert_eq!(l.offset, there, "{}[{}]", l.name, l.index);
            }
        }
    }
    #[allow(clippy::type_complexity)]
    fn target_buffer(
        &self,
        b: &mut Bound,
        new: &Module<Target>,
        ty: TypeId,
        name: &str,
        index: u64,
    ) -> (Handle, Option<Option<Vec<Leaf>>>) {
        match new.ty(ty) {
            Type::ConstantBuffer { elem, .. } | Type::ParameterBlock { elem, .. } => {
                let mut leaves = Vec::new();
                if name == "globalParams" {
                    let Type::Struct(s) = new.ty(elem) else {
                        panic!()
                    };
                    for f in &new.structs[s].fields {
                        let name = self.names.get(f.name);
                        let at = f.offset.unwrap() as usize;
                        self.stored(
                            new,
                            new.ty(f.ty),
                            self.global(name),
                            name,
                            0,
                            at,
                            &mut leaves,
                        );
                    }
                } else {
                    self.stored(
                        new,
                        new.ty(elem),
                        self.type_at(name),
                        name,
                        index,
                        0,
                        &mut leaves,
                    );
                }
                let size = size_of(new, elem).max(16);
                let h = b.add(size, &leaves, &|b, to| self.new_target(b, new, to));
                (h, None)
            }
            Type::StructuredBuffer {
                elem,
                access,
                rules,
                ..
            } => {
                let stride = stride_of(new, elem, rules);
                let old = self.type_at(name);
                let mut leaves = Vec::new();
                for k in 0..ELEMENTS {
                    self.stored(
                        new,
                        new.ty(elem),
                        old,
                        name,
                        k as u64,
                        k * stride,
                        &mut leaves,
                    );
                }
                let size = stride * ELEMENTS;
                let h = b.add(size, &leaves, &|b, to| self.new_target(b, new, to));
                (h, access.writes().then_some(Some(leaves)))
            }
            Type::ByteBuffer { access } => {
                let h = b.host.add_buffer(&raw_bytes(name, index));
                (h, access.writes().then_some(None))
            }
            t => panic!("{t:?}"),
        }
    }
    fn new_target(
        &self,
        b: &mut Bound,
        new: &Module<Target>,
        (old, to): (TypeId, TypeId),
    ) -> (Handle, usize) {
        if let Some(&found) = b.heaps.get(&old) {
            return found;
        }
        let step = size_of(new, to);
        let mut leaves = Vec::new();
        // A type without data is not in the new program at all.
        if self.has_data(old) {
            for k in 0..HEAP {
                let name = heap_name(old);
                self.stored(new, new.ty(to), old, &name, k as u64, k * step, &mut leaves);
            }
        }
        self.new_heap(b, old, step, leaves, &|b, to| self.new_target(b, new, to))
    }
    fn has_data(&self, t: TypeId) -> bool {
        match self.m.ty(t) {
            Type::Struct(s) => self.m.structs[s].fields.iter().any(|f| self.has_data(f.ty)),
            Type::Array { elem, len, .. } => len > 0 && self.has_data(elem),
            _ => true,
        }
    }
    /// The type in the source of a parameter.
    fn global(&self, name: &str) -> TypeId {
        let mut all = self.m.globals.iter();
        all.find(|(_, g)| self.names.get(g.name) == name)
            .unwrap_or_else(|| panic!("no parameter {name}"))
            .1
            .ty
    }
    /// The type in the source of what a name leads to. Arrays and buffers on the way are looked through.
    fn type_at(&self, name: &str) -> TypeId {
        let mut parts = name.split('.');
        let mut ty = self.global(parts.next().unwrap());
        let inside = |mut ty: TypeId, resource: bool| {
            loop {
                ty = match self.m.ty(ty) {
                    Type::Array { elem, .. } if resource => elem,
                    Type::ConstantBuffer { elem, .. }
                    | Type::ParameterBlock { elem, .. }
                    | Type::StructuredBuffer { elem, .. } => {
                        return elem;
                    }
                    _ => return ty,
                }
            }
        };
        for p in parts {
            ty = inside(ty, true);
            let Type::Struct(s) = self.m.ty(ty) else {
                panic!("{name}")
            };
            let mut fields = self.m.structs[s].fields.iter();
            ty = fields.find(|f| self.names.get(f.name) == p).unwrap().ty;
        }
        let holds = self.m.has_resource(ty);
        inside(ty, holds)
    }
    /// Lists the numbers of a value whose type says where they are. `old` is its type in the source.
    #[allow(clippy::too_many_arguments)]
    fn stored(
        &self,
        new: &Module<Target>,
        ty: Type,
        old: TypeId,
        name: &str,
        index: u64,
        at: usize,
        out: &mut Vec<Leaf>,
    ) {
        let width = |s: Scalar| s.bits().div_ceil(8) as usize;
        let fits = |s: Scalar, t: Scalar| match s {
            Scalar::Bool => matches!(t, Scalar::U8 | Scalar::U32),
            s => s == t,
        };
        let mut put = |scalar: Scalar, stored: Scalar, index, offset| {
            out.push(Leaf {
                name: name.to_string(),
                index,
                offset,
                scalar,
                stored,
                to: None,
            })
        };
        let old = self.m.ty(old);
        let ty = match old {
            Type::Scalar(_) | Type::Vector(..) | Type::Ptr { .. } => only_part(new, ty),
            _ => ty,
        };
        match (old, ty) {
            (Type::Ptr { to: from, .. }, Type::Ptr { to, .. }) => {
                put(Scalar::U64, Scalar::U64, index, at);
                out.last_mut().unwrap().to = Some((from, to));
            }
            (Type::Scalar(s), Type::Scalar(t)) if fits(s, t) => put(s, t, index, at),
            (Type::Vector(s, n), Type::Vector(t, m)) if fits(s, t) && n == m => {
                for k in 0..n as usize {
                    put(s, t, index * n as u64 + k as u64, at + k * width(t));
                }
            }
            (
                Type::Matrix {
                    scalar,
                    rows,
                    cols,
                    major,
                },
                _,
            ) => {
                let at_lines = elements(new, ty);
                let lines = if major == Major::Row { rows } else { cols };
                assert_eq!(at_lines.len(), lines as usize, "{name}");
                let t = at_lines[0].0.scalar().unwrap();
                assert!(fits(scalar, t));
                for r in 0..rows as usize {
                    for c in 0..cols as usize {
                        let (line, k) = match major {
                            Major::Row => (r, c),
                            Major::Column => (c, r),
                        };
                        let n = (index * rows as u64 + r as u64) * cols as u64 + c as u64;
                        put(scalar, t, n, at + at_lines[line].1 + k * width(t));
                    }
                }
            }
            (Type::Array { elem: old, len, .. }, _) => {
                let all = elements(new, ty);
                assert_eq!(all.len(), len as usize, "{name}");
                for (k, (elem, offset)) in all.into_iter().enumerate() {
                    let index = index * len as u64 + k as u64;
                    self.stored(new, elem, old, name, index, at + offset, out);
                }
            }
            (Type::Struct(o), Type::Struct(s)) => {
                for f in &new.structs[s].fields {
                    let old = self.m.structs[o].fields.iter();
                    let old = old.into_iter().find(|x| x.name == f.name).unwrap();
                    let at = at + f.offset.unwrap() as usize;
                    let name = format!("{name}.{}", self.names.get(f.name));
                    self.stored(new, new.ty(f.ty), old.ty, &name, index, at, out);
                }
            }
            (a, b) => panic!("{name}: {a:?} is stored as {b:?}"),
        }
    }
}

/// What is in the structs around a number, a vector or an address. An address of SPIR-V may only lead to such a struct.
fn only_part(m: &Module<Target>, mut ty: Type) -> Type {
    loop {
        ty = match ty {
            Type::Struct(s) => {
                let [f] = &m.structs[s].fields[..] else {
                    panic!("one value is stored as several");
                };
                m.ty(f.ty)
            }
            Type::Array { elem, len: 1, .. } => m.ty(elem),
            ty => return ty,
        }
    }
}

/// The elements of an array and where they are.
/// The immediate data of WGSL has a matrix or a struct in its place.
fn elements(m: &Module<Target>, ty: Type) -> Vec<(Type, usize)> {
    match ty {
        Type::Array { elem, len, stride } => {
            let all = 0..len as usize;
            all.map(|k| (m.ty(elem), k * stride as usize)).collect()
        }
        Type::Matrix {
            scalar, rows, cols, ..
        } => {
            let line = Type::Vector(scalar, cols);
            let stride = (cols as usize).next_power_of_two() * scalar.bits() as usize / 8;
            (0..rows as usize).map(|k| (line, k * stride)).collect()
        }
        Type::Struct(s) => {
            let fields = &m.structs[s].fields;
            // Behind an address of SPIR-V the array itself can be the only field of a struct.
            if let [f] = &fields[..]
                && let array @ Type::Array { .. } = m.ty(f.ty)
            {
                return elements(m, array);
            }
            let place = |f: &slag_ir::Field| (m.ty(f.ty), f.offset.unwrap() as usize);
            fields.iter().map(place).collect()
        }
        t => panic!("{t:?} has no elements"),
    }
}

fn heap_name(to: TypeId) -> String {
    format!("heap{}", to.0)
}

/// The bytes from one element of a structured buffer to the next.
fn stride_of(m: &Module<Target>, t: TypeId, rules: Rules) -> usize {
    let size = size_of(m, t);
    let is_wide = !matches!(
        rules,
        Rules::Scalar | Rules::C | Rules::D3dStructured | Rules::D3dConstant
    );
    match m.ty(t) {
        // A bare vector does not say its size, and with these rules three components take the place of four.
        Type::Vector(_, 3) if is_wide => size / 3 * 4,
        _ => size,
    }
}

fn size_of(m: &Module<Target>, t: TypeId) -> usize {
    match m.ty(t) {
        Type::Struct(s) => {
            let m = m.structs[s].memory.unwrap();
            m.size.next_multiple_of(m.align) as usize
        }
        Type::Ptr { .. } => 8,
        Type::Array { len, stride, .. } => len as usize * stride as usize,
        t => {
            let s = t.scalar().unwrap();
            s.bits().div_ceil(8) as usize * t.width().unwrap() as usize
        }
    }
}
