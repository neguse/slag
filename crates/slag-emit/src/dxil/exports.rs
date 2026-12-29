//! Functions that code outside of the module calls. A linker puts both together.
//!
//! That code can come from DXC, so these functions have the names and the types that DXC gives to the same functions in HLSL.
//! Numbers, vectors and matrices are passed by value, and everything else by its address.
//! What such an address leads to is read when the function starts and written when it ends, so the code in between need not know about it.

use super::build::{natural_alignment, stored};
use super::emit::{Emitter, Known};
use super::ir::{self as ll, Attribute, Cast, Ty, TyId, Value, attribute};
use super::linked::{Of, Passed, Spelled, linked_name};
use super::memory::{Cell, Place};
use super::mesh::Packed;
use slag_base::{Diag, List, Name, Text, list, text};
use slag_ir::*;

/// Where number `k` of a value is among those that lie in the memory of a caller.
fn place_in(t: Type, k: u32) -> u32 {
    match t {
        Type::Matrix {
            rows,
            cols,
            major: Major::Column,
            ..
        } => k % cols as u32 * rows as u32 + k / cols as u32,
        _ => k,
    }
}

impl Emitter<'_> {
    /// The parameters of the function: the types of their values, and whether the function gives something back in them.
    fn arguments(&self) -> List<(TypeId, bool)> {
        let params = self.b.params().iter().map(|v| self.b.values[v]);
        let params = params.map(|t| match self.m.ty(t) {
            Type::Ptr { to, .. } => (to, true),
            _ => (t, false),
        });
        params.collect()
    }
    /// Whether a value is passed by its address also where the function gives nothing back in it.
    fn is_large(&self, t: TypeId) -> bool {
        matches!(self.m.ty(t), Type::Array { .. } | Type::Struct(_))
    }

    // What the callers see.

    /// Gives an exported function the name and the type that its callers expect.
    fn declare_exported(&mut self) {
        const FUNCTION: u32 = u32::MAX;
        let result = self.func.result;
        let has_large_result = self.is_large(result);
        let mut params = List::new();
        let mut passed: List<Passed> = List::new();
        let mut attributes = List::new();
        if has_large_result {
            let ty = self.outer_type(result);
            params.push(self.out.ptr(ty, 0));
            let kinds = [
                attribute::NO_ALIAS,
                attribute::NO_CAPTURE,
                attribute::STRUCT_RET,
            ];
            attributes.push((1, List::from(kinds.map(Attribute::Kind))));
        }
        for (t, gives) in self.arguments() {
            let is_large = self.is_large(t);
            let ty = match gives || is_large {
                true => {
                    let ty = self.outer_type(t);
                    self.out.ptr(ty, 0)
                }
                false => self.passed_type(t),
            };
            params.push(ty);
            passed.push((self.spelled(t), gives));
            let mut kinds: List<Attribute> = List::new();
            match (gives, self.m.ty(t)) {
                (true, ty) => {
                    kinds.push(Attribute::Kind(attribute::NO_ALIAS));
                    kinds.push(Attribute::Kind(attribute::NO_CAPTURE));
                    if let (Some(s), false) = (ty.scalar(), is_large) {
                        let bytes = self.leaf_count(t) * stored(s).bits() as u64 / 8;
                        kinds.push(Attribute::Number(attribute::DEREFERENCEABLE, bytes));
                    }
                }
                (false, _) if is_large => {
                    kinds.push(Attribute::Kind(attribute::NO_CAPTURE));
                    kinds.push(Attribute::Kind(attribute::READ_ONLY));
                }
                // The register that holds a short number is longer than it.
                (false, Type::Scalar(s)) if s == Scalar::Bool || s.bits() < 32 && !s.is_float() => {
                    kinds.push(Attribute::Kind(match s.is_signed() {
                        true => attribute::S_EXT,
                        false => attribute::Z_EXT,
                    }));
                }
                _ => {}
            }
            if !kinds.is_empty() {
                attributes.push((params.len() as u32, kinds));
            }
        }
        let ret = match has_large_result || self.m.ty(result) == Type::Void {
            true => self.t.void,
            false => self.passed_type(result),
        };
        let mut own = list![Attribute::Kind(attribute::NO_UNWIND)];
        own.extend(super::emit::mode_for(self.options.denormals));
        attributes.push((FUNCTION, own));
        let name = linked_name(self.name, &self.spelled(result), &passed);
        let ty = self.out.add_type(Ty::Func {
            ret,
            params,
            varargs: false,
        });
        let f = &mut self.build.f;
        (f.name, f.ty) = (name, ty);
        f.ptr = self.out.ptr(ty, 0);
        f.attributes = self.out.attribute_set(attributes);
    }
    /// A type as the name of the function tells it.
    fn spelled(&self, t: TypeId) -> Spelled {
        let mut lengths = List::new();
        let mut one = t;
        while let Type::Array { elem, len, .. } = self.m.ty(one) {
            lengths.push(len);
            one = elem;
        }
        let of = match self.m.ty(one) {
            Type::Scalar(s) => Of::Number(s),
            Type::Vector(s, n) => Of::Vector(s, n as u32),
            Type::Matrix {
                scalar, rows, cols, ..
            } => Of::Matrix(scalar, rows as u32, cols as u32),
            Type::Struct(s) => Of::Struct(self.struct_name(s)),
            _ => Of::Nothing,
        };
        Spelled { lengths, of }
    }
    /// The name of a struct in the signatures of exported functions.
    fn struct_name(&self, s: StructId) -> Text {
        self.exported.structs.get(&s).cloned().unwrap_or_default()
    }
    /// The type of a value that is passed by value.
    fn passed_type(&mut self, t: TypeId) -> TyId {
        match self.m.ty(t) {
            Type::Vector(s, n) => self.vector_type(s, n as u32),
            Type::Scalar(s) => {
                let one = self.t.scalar(s);
                self.note_16(one);
                one
            }
            _ => self.outer_type(t),
        }
    }
    fn vector_type(&mut self, s: Scalar, n: u32) -> TyId {
        let one = self.t.scalar(s);
        self.note_16(one);
        self.out.add_type(Ty::Vector(n, one))
    }
    /// The type of the memory that the function shares with its callers.
    ///
    /// The linker takes two structs for the same type only when they have the same name.
    fn outer_type(&mut self, t: TypeId) -> TyId {
        let m = self.m;
        match m.ty(t) {
            Type::Struct(id) => {
                let fields = m.structs[id].fields.iter();
                let fields = fields.map(|f| self.outer_type(f.ty)).collect();
                let name = text!("struct.{}", self.struct_name(id));
                self.known_struct(&name, fields)
            }
            Type::Array { elem, len, .. } => {
                let elem = self.outer_type(elem);
                self.out.add_type(Ty::Array(len as u64, elem))
            }
            Type::Scalar(s) => {
                let one = self.t.scalar(stored(s));
                self.note_16(one);
                one
            }
            Type::Vector(s, n) => self.vector_type(stored(s), n as u32),
            Type::Matrix {
                scalar, rows, cols, ..
            } => {
                let name = match scalar {
                    Scalar::Bool => "bool",
                    Scalar::I8 => "int8_t",
                    Scalar::U8 => "uint8_t",
                    Scalar::I16 => "int16_t",
                    Scalar::U16 => "uint16_t",
                    Scalar::I32 => "int",
                    Scalar::U32 => "unsigned int",
                    Scalar::I64 => "long long",
                    Scalar::U64 => "unsigned long long",
                    Scalar::F64 => "double",
                    s if s.bits() == 16 => "half",
                    _ => "float",
                };
                let row = self.vector_type(scalar, cols as u32);
                let all = self.out.add_type(Ty::Array(rows as u64, row));
                self.known_struct(&text!("class.matrix.{name}.{rows}.{cols}"), list![all])
            }
            _ => {
                let what = text!("the exported function '{}' in DXIL", self.name);
                let help = "pass the numbers in it one by one";
                let d = Diag::unsupported(self.span(), what, help);
                self.report(d.here("it takes or gives something that is not made of numbers"));
                self.t.int
            }
        }
    }
    // What the function sees.

    /// Gives the parameters of an exported function their values.
    pub fn receive_arguments(&mut self) {
        self.loc = self.func.span.start;
        let arguments = self.arguments();
        self.declare_exported();
        if self.has_failed() {
            return;
        }
        let first = self.is_large(self.func.result) as u32;
        let params = self.b.params().iter().zip(&self.func.params);
        for ((k, (v, p)), (t, gives)) in (first..).zip(params).zip(arguments) {
            let arg = Value::Arg(k);
            if !gives {
                let leaves = match self.is_large(t) {
                    true => self.load_outer(arg, t),
                    false => self.take_apart(arg, t),
                };
                self.set_leaves(v, &leaves);
                continue;
            }
            // Other shaders want to see what goes to them in a form of its own.
            let own = match self.rays.sent.contains(&v) {
                true => Place::Packed(self.packed_variable(t, p.name)),
                false => Place::of_variable(self.make_variable(t, p.name)),
            };
            if p.mode != Mode::Out {
                let leaves = self.load_outer(arg, t);
                self.store_own(&own, t, &leaves);
            }
            self.set(v, Known::Place(own));
        }
        self.introduce(self.b.params());
    }
    /// Hands over what an exported function gives, and ends it.
    pub fn give_back(&mut self, result: &[Value]) {
        let t = self.func.result;
        let has_large_result = self.is_large(t);
        let first = has_large_result as u32;
        for ((k, v), (t, gives)) in (first..).zip(self.b.params().iter()).zip(self.arguments()) {
            if gives && let Some(own) = self.place(Val::value(v)) {
                let leaves = self.load_own(&own, t);
                self.store_outer(Value::Arg(k), t, &leaves);
            }
        }
        let mut given = List::new();
        if has_large_result {
            self.store_outer(Value::Arg(0), t, result);
        } else if self.m.ty(t) != Type::Void {
            given.push(self.put_together(t, result));
        }
        self.inst(ll::Op::Ret, self.t.void, &given, 0);
    }
    fn load_own(&mut self, own: &Place, t: TypeId) -> List<Value> {
        match own {
            Place::Packed(p) => self.load_packed(p, t),
            &Place::Memory { object, part, at } => self.load_memory(object, part, at, t),
            _ => List::new(),
        }
    }
    fn store_own(&mut self, own: &Place, t: TypeId, leaves: &[Value]) {
        match own {
            Place::Packed(p) => self.store_packed(p, t, leaves),
            &Place::Memory { object, part, at } => self.store_memory(object, part, at, t, leaves),
            _ => {}
        }
    }

    // Values that are passed by value.

    /// The numbers of a value that is one for LLVM.
    fn take_apart(&mut self, v: Value, t: TypeId) -> List<Value> {
        let ty = self.m.ty(t);
        let Some(s) = ty.scalar() else {
            return List::new();
        };
        let n = self.leaf_count(t) as u32;
        let all = match ty {
            Type::Scalar(_) => return list![v],
            Type::Vector(..) => v,
            // Nothing in DXIL takes a matrix apart but memory.
            _ => {
                let (all, whole) = self.matrix_memory(t);
                self.store_whole(whole, v, s);
                self.load_whole(all, s)
            }
        };
        self.numbers_of(all, n)
    }
    /// The value for LLVM that has these numbers.
    fn put_together(&mut self, t: TypeId, leaves: &[Value]) -> Value {
        let ty = self.m.ty(t);
        let Some(s) = ty.scalar() else {
            return self.undef(self.t.void);
        };
        if let (Type::Scalar(_), [v]) = (ty, leaves) {
            return *v;
        }
        let all = self.vector_of(self.t.scalar(s), leaves);
        if let Type::Vector(..) = ty {
            return all;
        }
        let (memory, whole) = self.matrix_memory(t);
        self.store_whole(memory, all, s);
        self.load_whole(whole, s)
    }
    /// A variable with the numbers of a matrix, row by row: its address as that of a vector, and as that of a matrix.
    fn matrix_memory(&mut self, t: TypeId) -> (Value, Value) {
        let class = self.outer_type(t);
        let s = self.m.ty(t).scalar().unwrap_or(Scalar::U32);
        let vector = self.vector_type(s, self.leaf_count(t) as u32);
        let all = self.allocate(vector, Name::NONE);
        let to = self.out.ptr(class, 0);
        (all, self.cast(Cast::Bitcast, all, to))
    }
    fn load_whole(&mut self, from: Value, s: Scalar) -> Value {
        let ty = match *self.out.ty(self.type_of(from)) {
            Ty::Ptr(to, _) => to,
            _ => self.t.int,
        };
        let i = self.raw(ll::Op::Load, ty, &[from], 0);
        self.build.f.insts[i].align = natural_alignment(self.out.ty(self.t.scalar(s)));
        Value::Inst(i)
    }
    fn store_whole(&mut self, to: Value, v: Value, s: Scalar) {
        let i = self.raw(ll::Op::Store, self.t.void, &[to, v], 0);
        self.build.f.insts[i].align = natural_alignment(self.out.ty(self.t.scalar(s)));
    }

    // Values in the memory of the callers.

    /// The numbers, vectors and matrices of a type, each with the way to it. Code reads and writes them as a whole.
    fn pieces(&mut self, p: &Packed, t: TypeId, out: &mut List<(Packed, TypeId)>) {
        let m = self.m;
        match m.ty(t) {
            Type::Struct(id) => {
                for (k, f) in (0..).zip(&m.structs[id].fields) {
                    let field = p.field(self.int(k));
                    self.pieces(&field, f.ty, out);
                }
            }
            Type::Array { elem, len, .. } => {
                for k in 0..len {
                    let one = p.field(self.int(k));
                    self.pieces(&one, elem, out);
                }
            }
            _ => out.push((p.clone(), t)),
        }
    }
    /// The address of a number, or of a vector or a matrix as that of a vector.
    fn piece_address(&mut self, p: &Packed, t: TypeId, s: Scalar) -> Value {
        let to = self.outer_type(t);
        let ptr = self.packed_part(p, to);
        match self.m.ty(t) {
            Type::Matrix { .. } => {
                let vector = self.vector_type(stored(s), self.leaf_count(t) as u32);
                let to = self.out.ptr(vector, 0);
                self.cast(Cast::Bitcast, ptr, to)
            }
            _ => ptr,
        }
    }
    fn load_outer(&mut self, from: Value, t: TypeId) -> List<Value> {
        let mut out = List::new();
        if self.scalars(t).is_empty() {
            return out;
        }
        let mut pieces = List::new();
        self.pieces(&Packed::new(from), t, &mut pieces);
        for (p, t) in pieces {
            let ty = self.m.ty(t);
            let Some(s) = ty.scalar() else { continue };
            let ptr = self.piece_address(&p, t, s);
            if let Type::Scalar(_) = ty {
                out.push(self.load_from(ptr, Cell::Number(s)));
                continue;
            }
            let n = self.leaf_count(t) as u32;
            let all = self.load_whole(ptr, stored(s));
            let numbers = self.numbers_of(all, n);
            for k in 0..n {
                let v = numbers[place_in(ty, k) as usize];
                out.push(self.narrow(Cell::Number(s), v));
            }
        }
        out
    }
    fn store_outer(&mut self, to: Value, t: TypeId, leaves: &[Value]) {
        let mut pieces = List::new();
        self.pieces(&Packed::new(to), t, &mut pieces);
        let mut rest = leaves;
        for (p, t) in pieces {
            let ty = self.m.ty(t);
            let n = self.leaf_count(t) as usize;
            let (Some(s), Some((own, others))) = (ty.scalar(), rest.split_at_checked(n)) else {
                continue;
            };
            rest = others;
            if own.iter().all(|&v| self.is_undef(v)) {
                continue;
            }
            let ptr = self.piece_address(&p, t, s);
            if let Type::Scalar(_) = ty {
                self.store_to(ptr, Cell::Number(s), own[0]);
                continue;
            }
            let mut numbers: List<Value> = own.into();
            for (k, &v) in (0..).zip(own) {
                numbers[place_in(ty, k) as usize] = self.widen(Cell::Number(s), v);
            }
            let v = self.vector_of(self.t.scalar(stored(s)), &numbers);
            self.store_whole(ptr, v, stored(s));
        }
    }
}
