//! Addresses, loads and stores.
//!
//! The memory of the shader itself is one array for each scalar that a type has outside of arrays, because DXIL allows no array of arrays.
//! `struct { float3 a; int b[4]; } x[10]` is an array of 30 floats and one of 40 integers.

use super::build::{natural_alignment, stored};
use super::emit::{Emitter, Known};
use super::ir::{self as ll, Binary, Cast, Const as LlConst, Pred, Ty, TyId, Value};
use super::mesh::{Given, Packed};
use super::resource::{Handle, one_of};
use slag_base::{Diag, List, Map, Name, Text, text};
use slag_ir::*;

/// The most scalars in one variable.
const MAX_NUMBERS: u64 = 1 << 20;
/// Up to so many elements, a choice costs less than memory.
const MAX_CHOICE: usize = 4;

/// The long arrays among the values of which some code reads an element that is known only when it runs, with their lengths.
pub fn indexed(m: &Module<Target>, b: &Body<Target>) -> Map<ValueId, usize> {
    let mut out = Map::new();
    for (_, i) in b.insts.iter().filter(|(_, i)| i.op == Op::Elem) {
        if let [whole, index] = *b.args.slice(i.args)
            && let (Some(v), Some(_)) = (whole.as_value(), index.as_value())
            && let Type::Array { len, .. } = m.ty(b.values[v])
            && len as usize > MAX_CHOICE
        {
            out.insert(v, len as usize);
        }
    }
    out
}

/// What an element of memory holds.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Cell {
    Number(Scalar),
    /// A cooperative matrix, whose numbers have no addresses.
    Matrix(TyId),
}

/// One array of a variable.
#[derive(Clone, Copy, Debug)]
pub struct Part {
    pub cell: Cell,
    pub len: u32,
    pub ptr: Value,
    /// The type of the array, or of the scalar if there is only one.
    pub ty: TyId,
}

#[derive(Clone, Debug)]
pub struct Object {
    pub parts: List<Part>,
    pub space: u32,
}

/// `base * mult + add` counts the scalars, or the groups of scalars that are not yet told apart.
#[derive(Clone, Copy, Debug)]
pub struct Index {
    base: Option<Value>,
    mult: u32,
    add: u32,
}

impl Index {
    const START: Index = Index {
        base: None,
        mult: 0,
        add: 0,
    };
    /// Element `n` of `len` that each of the former elements has.
    fn step(self, len: u32, n: u32) -> Index {
        Index {
            base: self.base,
            mult: self.mult.wrapping_mul(len),
            add: self.add.wrapping_mul(len).wrapping_add(n),
        }
    }
}

/// A number of bytes: a constant and products of values and constants.
#[derive(Clone, Default, Debug)]
pub struct Offset {
    pub terms: List<(Value, u32)>,
    pub add: u32,
}

/// Where an address points.
#[derive(Clone, Debug)]
pub enum Place {
    /// Memory of the shader. `part` is the first array that belongs to the type of the place.
    Memory {
        object: u32,
        part: u32,
        at: Index,
    },
    Constant {
        buffer: Handle,
        at: Offset,
    },
    /// An element of a structured buffer, or a raw buffer without an index.
    Buffer {
        buffer: Handle,
        index: Option<Value>,
        at: Offset,
    },
    /// One of several resources in a global.
    Bound {
        global: GlobalId,
        index: Value,
        nonuniform: bool,
    },
    /// What a mesh shader gives.
    Given(Given),
    /// What an amplification shader sends to a mesh shader.
    Packed(Packed),
}

impl Place {
    /// All of a variable, given by its object.
    pub fn of_variable(object: u32) -> Place {
        Place::Memory {
            object,
            part: 0,
            at: Index::START,
        }
    }
}

impl Emitter<'_> {
    // Making memory.

    /// The arrays that a type needs, each with what an element holds and the length.
    fn parts_of(&mut self, t: TypeId, count: u64, out: &mut List<(Cell, u64)>) {
        match self.m.ty(t) {
            Type::Array { elem, len, .. } => {
                self.parts_of(elem, count.saturating_mul(len as u64), out);
            }
            Type::Struct(s) => {
                let m = self.m;
                for f in &m.structs[s].fields {
                    self.parts_of(f.ty, count, out);
                }
            }
            Type::RayQuery { .. } => out.push((Cell::Number(Scalar::U32), count)),
            Type::CoopMat { .. } => {
                let ty = self.leaf_types(t);
                out.extend(ty.first().map(|&t| (Cell::Matrix(t), count)));
            }
            ty => {
                if let Some(s) = ty.scalar() {
                    let count = count.saturating_mul(self.leaf_count(t));
                    out.push((Cell::Number(s), count));
                }
            }
        }
    }
    /// Whether cooperative matrices are in a type.
    fn has_matrices(&mut self, t: TypeId) -> bool {
        let mut parts = List::new();
        self.parts_of(t, 1, &mut parts);
        parts.iter().any(|p| matches!(p.0, Cell::Matrix(_)))
    }
    fn part_count(&mut self, t: TypeId) -> u32 {
        let mut parts = List::new();
        self.parts_of(t, 1, &mut parts);
        parts.len() as u32
    }
    fn layout(&mut self, t: TypeId) -> List<(Cell, u32)> {
        let mut parts = List::new();
        self.parts_of(t, 1, &mut parts);
        let all = parts.iter().fold(0, |n: u64, p| n.saturating_add(p.1));
        if all > MAX_NUMBERS {
            self.unsupported("variables with so many numbers in DXIL");
            return List::new();
        }
        parts.iter().map(|&(s, n)| (s, n as u32)).collect()
    }
    pub fn cell_type(&self, c: Cell) -> TyId {
        match c {
            Cell::Number(s) => self.t.scalar(stored(s)),
            Cell::Matrix(t) => t,
        }
    }
    fn memory_type(&mut self, c: Cell, len: u32) -> TyId {
        let t = self.cell_type(c);
        // The size of the variable depends on it, even if no instruction touches a single number.
        self.note_16(t);
        match len {
            1 => t,
            _ => self.out.add_type(Ty::Array(len as u64, t)),
        }
    }
    /// What memory holds before anybody writes to it.
    fn nothing(&mut self, cell: Cell) -> Value {
        match cell {
            Cell::Number(s) => self.scalar(stored(s), 0),
            Cell::Matrix(t) => self.undef(t),
        }
    }
    /// The memory for one variable of the function.
    pub fn allocate(&mut self, ty: TyId, name: Name) -> Value {
        let ptr = self.out.ptr(ty, 0);
        let one = self.int(1);
        let align = self.size_of(ty).1.trailing_zeros() as u8 + 1;
        let i = self.in_prologue(|e| e.raw(ll::Op::Alloca, ptr, &[one], 0));
        let inst = &mut self.build.f.insts[i];
        inst.inner = Some(ty);
        inst.align = align;
        if self.options.lines.is_some() && name != Name::NONE {
            self.name_value(Value::Inst(i), self.name_of(name));
        }
        Value::Inst(i)
    }
    /// A variable of each thread, with undefined content.
    pub fn make_variable(&mut self, t: TypeId, name: Name) -> u32 {
        if let Some(count) = self.hits_in(t) {
            return self.make_hits(count, name);
        }
        let mut parts = List::new();
        for (cell, len) in self.layout(t) {
            let ty = self.memory_type(cell, len);
            parts.push(Part {
                cell,
                len,
                ptr: self.allocate(ty, name),
                ty,
            });
        }
        self.objects.push(Object { parts, space: 0 });
        let object = self.objects.len() as u32 - 1;
        if self.query_count(t) > super::emit::MAX_LEAVES {
            self.unsupported("so many ray queries in one variable in DXIL");
            return object;
        }
        let mut queries = List::new();
        self.queries_in(t, 0, Index::START, &mut queries);
        self.in_prologue(|e| {
            for (part, at, flags) in queries {
                let number = e.new_query(flags);
                e.store_scalar(object, part, at, number);
            }
        });
        object
    }
    /// Where each query of a type is, with the flags that belong to its type.
    fn queries_in(&mut self, t: TypeId, part: u32, at: Index, out: &mut List<(u32, Index, u32)>) {
        match self.m.ty(t) {
            Type::Array { elem, len, .. } => {
                // The type of most arrays has none, and it can be long.
                if self.query_count(elem) > 0 {
                    for n in 0..len {
                        self.queries_in(elem, part, at.step(len, n), out);
                    }
                }
            }
            Type::Struct(s) => {
                let mut part = part;
                let m = self.m;
                for f in &m.structs[s].fields {
                    self.queries_in(f.ty, part, at, out);
                    part += self.part_count(f.ty);
                }
            }
            Type::RayQuery { flags } => out.push((part, at, flags)),
            _ => {}
        }
    }
    fn query_count(&self, t: TypeId) -> u64 {
        match self.m.ty(t) {
            Type::Array { elem, len, .. } => self.query_count(elem).saturating_mul(len as u64),
            Type::Struct(s) => {
                let fields = self.m.structs[s].fields.iter();
                fields.fold(0, |n: u64, f| n.saturating_add(self.query_count(f.ty)))
            }
            t => matches!(t, Type::RayQuery { .. }) as u64,
        }
    }
    /// The memory of a global that is not a resource.
    fn global_memory(&mut self, id: GlobalId) -> u32 {
        if let Some(&o) = self.globals.get(&id) {
            return o;
        }
        let g = &self.m.globals[id];
        let object = match g.kind {
            GlobalKind::Shared => self.shared(g),
            // Only an instruction can fill a matrix.
            GlobalKind::Const if !self.has_matrices(g.ty) => {
                let name = self.name_of(g.name);
                self.table(g.ty, g.init, &name, true)
            }
            // Its value lasts from one call of the function to the next.
            GlobalKind::Static if self.entry.is_none() => self.lasting(g),
            GlobalKind::Const | GlobalKind::Static => {
                let object = self.make_variable(g.ty, g.name);
                if self.hits_in(g.ty).is_some() {
                    self.in_prologue(|e| e.empty_hits(object));
                }
                if let Some(c) = g.init {
                    let mut leaves = List::new();
                    self.constant(c, super::emit::MAX_LEAVES, &mut leaves);
                    self.in_prologue(|e| e.store_memory(object, 0, Index::START, g.ty, &leaves));
                }
                object
            }
            _ => {
                self.internal(text!("a global of this kind has no memory in DXIL"));
                self.objects.push(Object {
                    parts: List::new(),
                    space: 0,
                });
                self.objects.len() as u32 - 1
            }
        };
        self.globals.insert(id, object);
        object
    }
    /// A variable of the module, which all exported functions share. The linker gives one to each shader that calls them.
    fn lasting(&mut self, g: &Global) -> u32 {
        let name = self.name_of(g.name);
        if self.has_matrices(g.ty) || self.hits_in(g.ty).is_some() {
            let what = text!("the 'static' variable '{name}' in an exported function in DXIL");
            let help = "pass it to the function as a parameter";
            let d = Diag::unsupported(self.span(), what, help);
            self.report(d.here(text!("'{name}' holds more than numbers")));
        }
        self.table(g.ty, g.init, &name, false)
    }
    fn shared(&mut self, g: &Global) -> u32 {
        let mut parts = List::new();
        let layout = self.layout(g.ty);
        let many = layout.len() > 1;
        for (n, (cell, len)) in layout.into_iter().enumerate() {
            let ty = self.memory_type(cell, len);
            let init = self.undef(ty);
            let mut name = self.name_of(g.name);
            if many {
                name.push_str(&text!(".{n}"));
            }
            let v = self.variable(name, ty, cell, ll::SHARED, false, init, ll::EXTERNAL);
            parts.push(Part {
                cell,
                len,
                ptr: v,
                ty,
            });
        }
        self.objects.push(Object {
            parts,
            space: ll::SHARED,
        });
        self.objects.len() as u32 - 1
    }
    #[allow(clippy::too_many_arguments)]
    fn variable(
        &mut self,
        name: Text,
        ty: TyId,
        cell: Cell,
        space: u32,
        constant: bool,
        init: Value,
        linkage: u32,
    ) -> Value {
        let ptr = self.out.ptr(ty, space);
        let align = natural_alignment(self.out.ty(self.cell_type(cell)));
        Value::Var(self.out.vars.push(ll::Var {
            name,
            ty,
            ptr,
            space,
            constant,
            init: Some(init),
            linkage,
            align,
            unnamed_addr: linkage == ll::INTERNAL,
        }))
    }
    /// Memory that holds these numbers when the program starts. Constants are there because a value can index them.
    fn table(&mut self, t: TypeId, init: Option<ConstId>, name: &str, constant: bool) -> u32 {
        let layout = self.layout(t);
        if layout.is_empty() {
            // It has no numbers, or too many, which has been reported. Then even a list of their places would fill the memory.
            self.objects.push(Object {
                parts: List::new(),
                space: 0,
            });
            return self.objects.len() as u32 - 1;
        }
        let mut leaves = List::new();
        if let Some(c) = init {
            self.constant(c, MAX_NUMBERS, &mut leaves);
        }
        let mut contents: List<List<Value>> = List::new();
        for &(cell, len) in &layout {
            let zero = self.nothing(cell);
            contents.push(List::from_iter((0..len).map(|_| zero)));
        }
        let mut places = List::new();
        self.visit(t, 0, Index::START, &mut places);
        for (&(part, at), &v) in places.iter().zip(&leaves) {
            let v = self.in_table(layout[part as usize].0, v);
            if let Some(slot) = contents[part as usize].get_mut(at.add as usize) {
                *slot = v;
            }
        }
        let mut parts = List::new();
        let many = layout.len() > 1;
        for (n, ((cell, len), content)) in layout.into_iter().zip(contents).enumerate() {
            let ty = self.memory_type(cell, len);
            let init = self.whole_table(ty, cell, content);
            let mut name: Text = name.into();
            if many {
                name.push_str(&text!(".{n}"));
            }
            let v = self.variable(name, ty, cell, 0, constant, init, ll::INTERNAL);
            parts.push(Part {
                cell,
                len,
                ptr: v,
                ty,
            });
        }
        self.objects.push(Object { parts, space: 0 });
        self.objects.len() as u32 - 1
    }
    /// A number as a table has it.
    ///
    /// LLVM writes tables with holes in another way, which some programs that read DXIL do not know.
    fn in_table(&mut self, cell: Cell, v: Value) -> Value {
        if self.is_undef(v) {
            return self.nothing(cell);
        }
        self.widen(cell, v)
    }
    fn whole_table(&mut self, ty: TyId, cell: Cell, content: List<Value>) -> Value {
        let zero = self.nothing(cell);
        if content.len() == 1 {
            content[0]
        } else if content.iter().all(|&v| v == zero) {
            self.out.add_const(LlConst::Null(ty))
        } else {
            self.out.add_const(LlConst::Aggregate(ty, content))
        }
    }

    // Addresses.

    pub fn global_of(&self, v: Val) -> Option<GlobalId> {
        match v.operand() {
            Operand::Const(c) => match self.m.consts.get(c) {
                Const::Global(g) => Some(*g),
                _ => None,
            },
            Operand::Value(_) => None,
        }
    }
    /// The arrays of a variable of the shader. Nothing if the address leads to a part of one.
    pub fn whole_memory(&mut self, v: Val) -> Option<List<Part>> {
        let Some(Place::Memory { object, part, at }) = self.place(v) else {
            return None;
        };
        let parts = self.objects[object as usize].parts.clone();
        let all = parts.iter().fold(0, |n: u64, p| n + p.len as u64);
        let is_start = part == 0 && at.base.is_none() && at.add == 0;
        // The first element begins at the same place as the whole array.
        (is_start && all == self.leaf_count(self.target_of(v))).then_some(parts)
    }
    /// The type that an address points to.
    pub fn target_of(&self, v: Val) -> TypeId {
        if let Some(g) = self.global_of(v) {
            return self.m.globals[g].ty;
        }
        match self.ty(v) {
            Type::Ptr { to, .. } => to,
            _ => TypeId(0),
        }
    }
    pub fn place(&mut self, v: Val) -> Option<Place> {
        if let Some(g) = self.global_of(v) {
            let global = &self.m.globals[g];
            if one_of(self.m, global.ty).0.is_resource() {
                let index = self.int(0);
                return Some(Place::Bound {
                    global: g,
                    index,
                    nonuniform: false,
                });
            }
            if let Some(p) = self.sent_payload(g) {
                return Some(Place::Packed(p));
            }
            return Some(Place::of_variable(self.global_memory(g)));
        }
        if let Some(Known::Place(p)) = self.known(v) {
            return Some(p.clone());
        }
        self.internal(text!("an operand that should be an address is not one"));
        None
    }
    fn set_place(&mut self, i: &Inst, p: Place) {
        if let Some(r) = i.results.first() {
            self.set(r, Known::Place(p));
        }
    }
    pub fn var(&mut self, i: &Inst) {
        let Some(r) = i.results.first() else { return };
        let Type::Ptr { to, .. } = self.m.ty(self.b.values[r]) else {
            return;
        };
        if self.rays.sent.contains(&r) {
            let p = self.packed_variable(to, Name(i.data));
            self.set_place(i, Place::Packed(p));
            return;
        }
        let object = self.make_variable(to, Name(i.data));
        if self.hits_in(to).is_some() && !self.rays.filled.contains(&r) {
            self.empty_hits(object);
        }
        self.set_place(i, Place::of_variable(object));
    }
    pub fn field_ptr(&mut self, i: &Inst, args: &[Val]) {
        let Some(mut p) = self.place(args[0]) else {
            return;
        };
        let m = self.m;
        let Type::Struct(s) = m.ty(self.target_of(args[0])) else {
            return;
        };
        let fields = &m.structs[s].fields;
        match &mut p {
            Place::Memory { part, .. } => {
                for f in &fields[..i.data as usize] {
                    *part += self.part_count(f.ty);
                }
            }
            Place::Constant { at, .. } | Place::Buffer { at, .. } => {
                at.add = at
                    .add
                    .wrapping_add(fields[i.data as usize].offset.unwrap_or(0));
            }
            Place::Given(g) => {
                for f in &fields[..i.data as usize] {
                    g.first = g.first.wrapping_add(self.leaf_count(f.ty) as u32);
                }
            }
            Place::Packed(p) => *p = p.field(self.int(i.data)),
            Place::Bound { .. } => {}
        }
        self.set_place(i, p);
    }
    pub fn elem_ptr(&mut self, i: &Inst, args: &[Val]) {
        let Some(mut p) = self.place(args[0]) else {
            return;
        };
        let index = self.index(args[1]);
        let whole = self.m.ty(self.target_of(args[0]));
        let (len, stride) = match whole {
            Type::Array { len, stride, .. } => (len, stride),
            Type::RuntimeArray { stride, .. } => (0, stride),
            Type::Vector(s, n) => (n as u32, s.bits() / 8),
            Type::Matrix { rows, .. } => (rows as u32, 0),
            _ => (1, 0),
        };
        match &mut p {
            Place::Given(g) => {
                let size = self.leaf_count(self.target_of(args[0])) as u32;
                self.step_given(g, size / len.max(1), len, index);
            }
            Place::Packed(p) => self.step_packed(p, whole, index),
            Place::Memory { at, .. } => *at = self.step(*at, len, index),
            Place::Constant { at, .. } | Place::Buffer { at, .. } => match self.out.as_int(index) {
                Some(n) => at.add = at.add.wrapping_add((n as u32).wrapping_mul(stride)),
                None => at.terms.push((index, stride)),
            },
            Place::Bound {
                index: to,
                nonuniform,
                ..
            } => {
                *to = index;
                *nonuniform = self.nonuniform.contains(&index);
            }
        }
        self.set_place(i, p);
    }
    fn step(&mut self, at: Index, len: u32, index: Value) -> Index {
        if let Some(n) = self.out.as_int(index) {
            return at.step(len, n as u32);
        }
        // The part that is a constant stays apart, so that neighbours can share the rest.
        let next = at.step(len, 0);
        let base = match next.base {
            None => index,
            Some(_) => {
                let before = self.number(Index { add: 0, ..next });
                self.bin(Binary::Add, before, index)
            }
        };
        Index {
            base: Some(base),
            mult: 1,
            add: next.add,
        }
    }
    fn number(&mut self, at: Index) -> Value {
        let add = self.int(at.add);
        match at.base {
            None => add,
            Some(b) => {
                let mult = self.int(at.mult);
                let v = self.bin(Binary::Mul, b, mult);
                self.bin(Binary::Add, v, add)
            }
        }
    }
    /// The bytes of an offset as a value.
    pub fn bytes(&mut self, at: &Offset) -> Value {
        let mut sum = self.int(0);
        for &(v, stride) in &at.terms {
            let stride = self.int(stride);
            let v = self.bin(Binary::Mul, v, stride);
            sum = self.bin(Binary::Add, sum, v);
        }
        let add = self.int(at.add);
        self.bin(Binary::Add, sum, add)
    }

    // Memory of the shader.

    /// Where each scalar of a value is, in the order of the scalars.
    fn visit(&mut self, t: TypeId, part: u32, at: Index, out: &mut List<(u32, Index)>) {
        match self.m.ty(t) {
            Type::Array { elem, len, .. } => {
                for n in 0..len {
                    self.visit(elem, part, at.step(len, n), out);
                }
            }
            Type::Struct(s) => {
                let mut part = part;
                let m = self.m;
                for f in &m.structs[s].fields {
                    self.visit(f.ty, part, at, out);
                    part += self.part_count(f.ty);
                }
            }
            ty => {
                let n = self.leaf_count(t) as u32;
                if ty.scalar().is_some() {
                    out.extend((0..n).map(|k| (part, at.step(n, k))));
                }
            }
        }
    }
    /// The address of one element of a variable that has only one array.
    pub fn element_address(&mut self, object: u32, n: u32) -> Value {
        self.address(object, 0, Index::START.step(1, n)).0
    }
    /// The address of one scalar or matrix.
    pub fn address(&mut self, object: u32, part: u32, at: Index) -> (Value, Cell) {
        let o = &self.objects[object as usize];
        let space = o.space;
        let Some(&p) = o.parts.get(part as usize) else {
            return (Value::Arg(0), Cell::Number(Scalar::U32));
        };
        if p.len == 1 {
            return (p.ptr, p.cell);
        }
        let index = self.number(at);
        let zero = self.int(0);
        let elem = match *self.out.ty(p.ty) {
            Ty::Array(_, elem) => elem,
            _ => p.ty,
        };
        let ptr = self.out.ptr(elem, space);
        let v = self.inst(ll::Op::Gep, ptr, &[p.ptr, zero, index], 0);
        if let Value::Inst(i) = v {
            self.build.f.insts[i].inner = Some(p.ty);
        }
        (v, p.cell)
    }
    pub fn load_scalar(&mut self, object: u32, part: u32, at: Index) -> Value {
        let (ptr, cell) = self.address(object, part, at);
        self.load_from(ptr, cell)
    }
    pub fn load_from(&mut self, ptr: Value, cell: Cell) -> Value {
        let ty = self.cell_type(cell);
        let align = natural_alignment(self.out.ty(ty));
        let i = self.raw(ll::Op::Load, ty, &[ptr], 0);
        self.build.f.insts[i].align = align;
        self.narrow(cell, Value::Inst(i))
    }
    pub fn store_scalar(&mut self, object: u32, part: u32, at: Index, v: Value) {
        let (ptr, cell) = self.address(object, part, at);
        self.store_to(ptr, cell, v);
    }
    pub fn store_to(&mut self, ptr: Value, cell: Cell, v: Value) {
        let v = self.widen(cell, v);
        let ty = self.cell_type(cell);
        let align = natural_alignment(self.out.ty(ty));
        let i = self.raw(ll::Op::Store, self.t.void, &[ptr, v], 0);
        self.build.f.insts[i].align = align;
    }
    /// A `bool` as it is in memory.
    pub fn widen(&mut self, cell: Cell, v: Value) -> Value {
        match cell {
            Cell::Number(Scalar::Bool) => {
                let int = self.t.int;
                self.cast(Cast::ZExt, v, int)
            }
            _ => v,
        }
    }
    pub fn narrow(&mut self, cell: Cell, v: Value) -> Value {
        match cell {
            Cell::Number(Scalar::Bool) => {
                let zero = self.int(0);
                self.cmp(Pred::Ne, v, zero)
            }
            _ => v,
        }
    }
    pub fn load_memory(&mut self, object: u32, part: u32, at: Index, t: TypeId) -> List<Value> {
        let mut leaves = List::new();
        if self.leaf_count(t) > super::emit::MAX_LEAVES {
            self.unsupported("values with so many numbers in DXIL");
            return leaves;
        }
        let mut places = List::new();
        self.visit(t, part, at, &mut places);
        for (part, at) in places {
            leaves.push(self.load_scalar(object, part, at));
        }
        leaves
    }
    pub fn store_memory(&mut self, object: u32, part: u32, at: Index, t: TypeId, leaves: &[Value]) {
        let mut places = List::new();
        self.visit(t, part, at, &mut places);
        for (&(part, at), &v) in places.iter().zip(leaves) {
            // An undefined value changes nothing that a program could rely on.
            if !self.is_undef(v) {
                self.store_scalar(object, part, at, v);
            }
        }
    }
    pub fn is_undef(&self, v: Value) -> bool {
        matches!(v, Value::Const(c) if matches!(self.out.constant(c), LlConst::Undef(_)))
    }

    // Loads and stores of the IR.

    pub fn load(&mut self, i: &Inst, from: Val) {
        let Some(r) = i.results.first() else { return };
        let t = self.b.values[r];
        let Some(p) = self.place(from) else { return };
        match p {
            Place::Bound {
                global,
                index,
                nonuniform,
            } => {
                if let Some(h) = self.handle(global, index, nonuniform) {
                    self.set(r, Known::Handle(h));
                }
            }
            Place::Memory { object, part, at } => {
                let leaves = self.load_memory(object, part, at, t);
                self.set_leaves(r, &leaves);
            }
            Place::Given(_) => {
                self.unsupported("reading what a mesh shader gives in DXIL");
            }
            Place::Packed(p) => {
                let v = self.load_packed(&p, t);
                self.set_leaves(r, &v);
            }
            Place::Constant { buffer, at } => {
                let v = self.load_constants(&buffer, &at, t);
                self.set_leaves(r, &v);
            }
            Place::Buffer { buffer, index, at } => {
                let told = MemoryUse::from_bits(i.data);
                let v = self.load_buffer(&buffer, index, &at, t, told.align);
                self.set_leaves(r, &v);
            }
        }
    }
    pub fn store(&mut self, i: &Inst, args: &[Val]) {
        let leaves = self.leaves(args[1]);
        let t = self.target_of(args[0]);
        match self.place(args[0]) {
            Some(Place::Memory { object, part, at }) => {
                self.store_memory(object, part, at, t, &leaves);
            }
            Some(Place::Given(g)) => self.give_part(g, &leaves),
            Some(Place::Packed(p)) => self.store_packed(&p, t, &leaves),
            Some(Place::Buffer { buffer, index, at }) => {
                let told = MemoryUse::from_bits(i.data);
                self.store_buffer(&buffer, index, &at, t, &leaves, told.align);
            }
            Some(_) => self.internal(text!("a store to something that is only read")),
            None => {}
        }
    }
    pub fn store_swizzle(&mut self, i: &Inst, args: &[Val]) {
        let leaves = self.leaves(args[1]);
        let Some(p) = self.place(args[0]) else { return };
        let whole = self.m.ty(self.target_of(args[0]));
        let (Some(s), Some(n)) = (whole.scalar(), whole.width()) else {
            return;
        };
        for (c, &v) in Swizzle(i.data).iter().zip(&leaves) {
            match &p {
                Place::Memory { object, part, at } => {
                    self.store_scalar(*object, *part, at.step(n, c), v);
                }
                Place::Given(g) => {
                    let mut g = *g;
                    g.first = g.first.wrapping_add(c);
                    self.give_part(g, &[v]);
                }
                Place::Packed(p) => {
                    let mut p = p.clone();
                    let c = self.int(c);
                    self.step_packed(&mut p, whole, c);
                    let ptr = self.packed_address(&p, s);
                    self.store_to(ptr, Cell::Number(s), v);
                }
                Place::Buffer { buffer, index, at } => {
                    let mut at = at.clone();
                    at.add = at.add.wrapping_add(c * (s.bits() / 8));
                    self.store_numbers(buffer, *index, &at, s, &[v], None);
                }
                _ => self.internal(text!("a store to something that is only read")),
            }
        }
    }
    /// Whether other threads see the memory.
    pub fn is_shared(&self, object: u32) -> bool {
        self.objects[object as usize].space == ll::SHARED
    }
    /// The address of a scalar in memory that threads share, for an atomic instruction.
    pub fn shared_address(&mut self, p: &Place) -> Option<Value> {
        match *p {
            Place::Memory { object, part, at } => Some(self.address(object, part, at).0),
            _ => None,
        }
    }
    /// The address of the first element of an array.
    pub fn first_address(&mut self, v: Val) -> Option<Value> {
        let Some(Place::Memory { object, part, at }) = self.place(v) else {
            return None;
        };
        let Type::Array { len, .. } = self.m.ty(self.target_of(v)) else {
            return Some(self.address(object, part, at).0);
        };
        Some(self.address(object, part, at.step(len, 0)).0)
    }

    // Values that are indexed by a value.

    /// `values` has `len` elements of equal size. Gives the one with the number `index`.
    pub fn choose(
        &mut self,
        source: Option<ValueId>,
        values: &[Value],
        len: usize,
        index: Value,
    ) -> List<Value> {
        let size = values.len().checked_div(len).unwrap_or(0);
        if let Some(n) = self.out.as_int(index) {
            let n = n as usize;
            return match values
                .get(n.saturating_mul(size)..n.saturating_add(1).saturating_mul(size))
            {
                Some(l) => l.into(),
                None => values
                    .iter()
                    .take(size)
                    .map(|&v| self.type_of(v))
                    .collect::<List<TyId>>()
                    .iter()
                    .map(|&t| self.unset(t))
                    .collect(),
            };
        }
        let is_number = |v: &Value| !self.matrices.contains_key(&self.type_of(*v));
        if len <= MAX_CHOICE && values.iter().all(is_number) {
            let mut out: List<Value> = values[(len - 1) * size..].into();
            for n in (0..len - 1).rev() {
                let number = self.int(n as u32);
                let hit = self.cmp(Pred::Eq, index, number);
                for (k, v) in out.iter_mut().enumerate() {
                    *v = self.select(hit, values[n * size + k], *v);
                }
            }
            return out;
        }
        let object = self.spill(source, values, len, size);
        let mut out = List::new();
        let at = Index {
            base: Some(index),
            mult: 1,
            add: 0,
        };
        for k in 0..size {
            out.push(self.load_scalar(object, k as u32, at));
        }
        out
    }
    /// Memory with one array for each scalar of an element.
    pub fn spill(
        &mut self,
        source: Option<ValueId>,
        values: &[Value],
        len: usize,
        size: usize,
    ) -> u32 {
        let all_constant = values.iter().all(|v| matches!(v, Value::Const(_)));
        if all_constant {
            if let Some(&o) = self.tables.get(&List::from(values)) {
                return o;
            }
        } else if let Some(s) = source
            && let Some(&(_, o)) = self.spills.iter().find(|(v, _)| *v == s)
        {
            return o;
        }
        let mut parts = List::new();
        for k in 0..size {
            let cell = self.cell_from(self.type_of(values[k]));
            let ty = self.memory_type(cell, len as u32);
            let ptr = if all_constant {
                let content: List<Value> = (0..len)
                    .map(|n| self.in_table(cell, values[n * size + k]))
                    .collect();
                let init = self.whole_table(ty, cell, content);
                let name = text!("table.{}", self.out.vars.len());
                self.variable(name, ty, cell, 0, true, init, ll::INTERNAL)
            } else {
                let ptr = self.out.ptr(ty, 0);
                let one = self.int(1);
                let i = self.in_prologue(|e| e.raw(ll::Op::Alloca, ptr, &[one], 0));
                let align = natural_alignment(self.out.ty(self.cell_type(cell)));
                let inst = &mut self.build.f.insts[i];
                inst.inner = Some(ty);
                inst.align = align;
                Value::Inst(i)
            };
            parts.push(Part {
                cell,
                len: len as u32,
                ptr,
                ty,
            });
        }
        self.objects.push(Object { parts, space: 0 });
        let object = self.objects.len() as u32 - 1;
        if all_constant {
            self.tables.insert(values.into(), object);
            return object;
        }
        for n in 0..len {
            for k in 0..size {
                let v = values[n * size + k];
                if !self.is_undef(v) {
                    self.store_scalar(object, k as u32, Index::START.step(len as u32, n as u32), v);
                }
            }
        }
        if let Some(s) = source {
            self.spills.push((s, object));
        }
        object
    }
    /// What memory for a value of the type holds. The sign of a scalar does not matter there.
    fn cell_from(&self, t: TyId) -> Cell {
        if self.matrices.contains_key(&t) {
            return Cell::Matrix(t);
        }
        Cell::Number(match self.out.ty(t) {
            Ty::Int(1) => Scalar::Bool,
            Ty::Int(16) => Scalar::U16,
            Ty::Int(64) => Scalar::U64,
            Ty::Half => Scalar::F16,
            Ty::Float => Scalar::F32,
            Ty::Double => Scalar::F64,
            _ => Scalar::U32,
        })
    }
}
