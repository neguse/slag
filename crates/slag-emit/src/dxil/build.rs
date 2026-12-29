//! Makes the instructions of one function.

use super::emit::Emitter;
use super::ir::{
    self as ll, Binary, BlockId, Cast, Const, Inst, InstId, Pred, Ty, TyId, Value, attribute, flag,
};
use super::ops;
use core::cmp::Ordering;
use slag_base::{List, Map, Table, float, list};
use slag_ir::Scalar;

/// What makes two instructions give the same value.
#[derive(Clone, PartialEq, Eq, Hash)]
struct Key {
    op: ll::Op,
    ty: TyId,
    args: List<Value>,
    flags: u8,
    precise: bool,
}

/// Everything that is known about the function that is being written.
pub struct Build {
    pub f: ll::Function,
    /// The block that gets the next instruction. There is none after a jump.
    pub block: Option<BlockId>,
    /// The blocks in the order in which they were begun, which is the order of the output.
    pub order: List<BlockId>,
    /// What has to run before everything else: variables, and handles that are needed in several places.
    prologue: List<InstId>,
    in_prologue: bool,
    /// Values that already exist, with the scope in which they do.
    seen: Map<Key, (Value, u32)>,
    /// The open scopes, innermost last. A value can be used again only inside of the scope that made it.
    scopes: List<u32>,
    /// Whether each scope is still open, by number.
    open: List<bool>,
    /// Attached to the instructions that are made now.
    pub precise: bool,
}

impl Build {
    pub fn new(f: ll::Function) -> Build {
        let mut b = Build {
            f,
            block: None,
            order: List::new(),
            prologue: List::new(),
            in_prologue: false,
            seen: Map::new(),
            scopes: list![0],
            open: list![true],
            precise: false,
        };
        let first = b.label();
        b.begin(first);
        b
    }
    /// A block that is filled later.
    pub fn label(&mut self) -> BlockId {
        self.f.blocks.push(List::new())
    }
    pub fn begin(&mut self, block: BlockId) {
        self.block = Some(block);
        self.order.push(block);
    }
    pub fn open_scope(&mut self) {
        self.scopes.push(self.open.len() as u32);
        self.open.push(true);
    }
    pub fn close_scope(&mut self) {
        if let Some(s) = self.scopes.pop() {
            self.open[s as usize] = false;
        }
    }
    /// The number of the innermost scope.
    pub fn scope(&self) -> u32 {
        self.scopes.last().copied().unwrap_or(0)
    }
    pub fn is_open(&self, scope: u32) -> bool {
        self.open.get(scope as usize) == Some(&true)
    }
    /// Puts the prologue in front and the blocks in their order.
    pub fn finish(mut self) -> ll::Function {
        let mut blocks: Table<BlockId, List<InstId>> = Table::new();
        let mut place: Map<BlockId, BlockId> = Map::new();
        for (n, &b) in self.order.iter().enumerate() {
            let mut insts = core::mem::take(&mut self.f.blocks[b]);
            if n == 0 {
                let mut all = core::mem::take(&mut self.prologue);
                all.append(&mut insts);
                insts = all;
            }
            place.insert(b, blocks.push(insts));
        }
        for a in self.f.args.iter_mut() {
            if let Value::Block(b) = a
                && let Some(&new) = place.get(b)
            {
                *b = new;
            }
        }
        self.f.blocks = blocks;
        self.f
    }
}

impl Emitter<'_> {
    // Constants.

    pub fn int(&mut self, n: u32) -> Value {
        self.out.int_const(32, n as u64)
    }
    pub fn byte(&mut self, n: u32) -> Value {
        self.out.int_const(8, n as u64)
    }
    pub fn bit(&mut self, b: bool) -> Value {
        self.out.int_const(1, b as u64)
    }
    pub fn undef(&mut self, t: TyId) -> Value {
        self.out.undef(t)
    }
    /// A constant with the bits of a scalar, as the IR has them.
    pub fn scalar(&mut self, s: Scalar, bits: u64) -> Value {
        let t = self.t.scalar(s);
        if !s.is_float() {
            return self
                .out
                .int_const(if s == Scalar::Bool { 1 } else { s.bits() }, bits);
        }
        let bits = if s.bits() == 64 {
            bits
        } else {
            bits & ((1 << s.bits()) - 1)
        };
        self.out.add_const(if bits == 0 {
            Const::Null(t)
        } else {
            Const::Float(t, bits)
        })
    }
    /// A number that every float type can hold.
    pub fn real(&mut self, s: Scalar, x: f64) -> Value {
        let bits = match s.bits() {
            16 => float::to_f16_bits(x) as u64,
            64 => x.to_bits(),
            _ => (x as f32).to_bits() as u64,
        };
        self.scalar(s, bits)
    }

    // Instructions.

    pub fn type_of(&self, v: Value) -> TyId {
        self.out.type_in(&self.build.f, v).unwrap_or(self.t.void)
    }
    fn bits_of(&self, v: Value) -> u32 {
        match self.out.ty(self.type_of(v)) {
            Ty::Int(n) => *n,
            Ty::Half => 16,
            Ty::Float => 32,
            Ty::Double => 64,
            _ => 0,
        }
    }
    /// Whether the instruction gives the same value wherever it stands.
    fn is_repeatable(&self, op: ll::Op) -> bool {
        match op {
            ll::Op::Binary(_)
            | ll::Op::Cast(_)
            | ll::Op::Cmp(_)
            | ll::Op::Select
            | ll::Op::Gep
            | ll::Op::ExtractValue(_)
            | ll::Op::ExtractElement
            | ll::Op::InsertElement => true,
            ll::Op::Call(f) => self.repeatable.contains(&f),
            _ => false,
        }
    }
    /// Adds an instruction, or finds an equal one that has already run.
    pub fn inst(&mut self, op: ll::Op, ty: TyId, args: &[Value], flags: u8) -> Value {
        if self.build.block.is_none() {
            // Nothing reaches this place, so nobody reads the value.
            return self.undef(ty);
        }
        let repeatable = self.is_repeatable(op) && !self.build.in_prologue;
        if !repeatable {
            return Value::Inst(self.raw(op, ty, args, flags));
        }
        let key = Key {
            op,
            ty,
            args: args.into(),
            flags,
            precise: self.build.precise,
        };
        if let Some(&(v, scope)) = self.build.seen.get(&key)
            && self.build.is_open(scope)
        {
            return v;
        }
        let v = Value::Inst(self.raw(op, ty, args, flags));
        self.build.seen.insert(key, (v, self.build.scope()));
        v
    }
    /// Notes that the program has numbers of 16 bits. Before shader model 6.2 they could have more bits than that.
    pub fn note_16(&mut self, t: TyId) {
        if t == self.t.half || t == self.t.short {
            self.need(2, "a type with 16 bits");
            self.native_16 = true;
        }
    }
    /// Adds an instruction in any case.
    pub fn raw(&mut self, op: ll::Op, ty: TyId, args: &[Value], flags: u8) -> InstId {
        self.note_16(ty);
        let start = self.build.f.args.len() as u32;
        self.build.f.args.extend_from_slice(args);
        let loc = self.place_of(self.loc);
        let i = self.build.f.insts.push(Inst {
            op,
            ty,
            args: (start, args.len() as u32),
            flags,
            align: 0,
            inner: None,
            loc,
        });
        if self.build.in_prologue {
            self.build.prologue.push(i);
        } else if let Some(b) = self.build.block {
            self.build.f.blocks[b].push(i);
        }
        if self.build.precise && matches!(op, ll::Op::Call(_)) && !self.build.in_prologue {
            let one = self.out.md_int(32, 1);
            let node = self.out.md_node(list![Some(one)]);
            let kind = self.out.kind("dx.precise");
            self.build.f.attached.push((i, kind, node));
        }
        i
    }
    /// Makes instructions that run before all others, whatever the current block is.
    pub fn in_prologue<T>(&mut self, make: impl FnOnce(&mut Self) -> T) -> T {
        let (was, block) = (self.build.in_prologue, self.build.block);
        self.build.in_prologue = true;
        self.build.block = Some(BlockId(0));
        let r = make(self);
        self.build.in_prologue = was;
        self.build.block = block;
        r
    }

    pub fn bin(&mut self, op: Binary, a: Value, b: Value) -> Value {
        let t = self.type_of(a);
        if let Ty::Int(bits) = *self.out.ty(t) {
            if let Some(v) = self.fold(op, bits, a, b) {
                return v;
            }
            return self.inst(ll::Op::Binary(op), t, &[a, b], 0);
        }
        // Without `precise`, Direct3D allows every algebra that is right for real numbers.
        let flags = if self.build.precise { 0 } else { flag::FAST };
        self.inst(ll::Op::Binary(op), t, &[a, b], flags)
    }
    /// Computes what is known, which is most of the arithmetic of addresses.
    fn fold(&mut self, op: Binary, bits: u32, a: Value, b: Value) -> Option<Value> {
        let (x, y) = (self.out.as_int(a), self.out.as_int(b));
        let ones = u64::MAX >> (64 - bits);
        match (op, x, y) {
            (Binary::Add | Binary::Or | Binary::Xor, Some(0), _) => return Some(b),
            (
                Binary::Add
                | Binary::Sub
                | Binary::Or
                | Binary::Xor
                | Binary::Shl
                | Binary::LShr
                | Binary::AShr,
                _,
                Some(0),
            ) => return Some(a),
            (Binary::Mul, Some(1), _) => return Some(b),
            (Binary::Mul, _, Some(1)) => return Some(a),
            (Binary::Mul | Binary::And, Some(0), _) => return Some(a),
            (Binary::Mul | Binary::And, _, Some(0)) => return Some(b),
            (Binary::And, _, Some(n)) if n == ones => return Some(a),
            _ => {}
        }
        let (x, y) = (x?, y?);
        let n = match op {
            Binary::Add => x.wrapping_add(y),
            Binary::Sub => x.wrapping_sub(y),
            Binary::Mul => x.wrapping_mul(y),
            Binary::And => x & y,
            Binary::Or => x | y,
            Binary::Xor => x ^ y,
            Binary::Shl if y < bits as u64 => x << y,
            Binary::LShr if y < bits as u64 => x >> y,
            _ => return None,
        };
        Some(self.out.int_const(bits, n))
    }
    pub fn cast(&mut self, op: Cast, v: Value, to: TyId) -> Value {
        if op == Cast::Bitcast && self.type_of(v) == to {
            return v;
        }
        if let (Some(n), Ty::Int(bits)) = (self.out.as_int(v), self.out.ty(to).clone()) {
            let from = self.bits_of(v);
            let known = match op {
                Cast::Trunc | Cast::ZExt => Some(n),
                Cast::SExt if from > 0 => Some(((n << (64 - from)) as i64 >> (64 - from)) as u64),
                _ => None,
            };
            if let Some(n) = known {
                return self.out.int_const(bits, n);
            }
        }
        // A number that only passes through a wide type must not ask the device for 64 bits.
        if op == Cast::Trunc
            && let Value::Inst(i) = v
            && let ll::Op::Cast(before @ (Cast::ZExt | Cast::SExt)) = self.build.f.insts[i].op
        {
            let own = self.build.f.args(i)[0];
            let bits = match self.out.ty(to) {
                Ty::Int(n) => *n,
                _ => 0,
            };
            return match self.bits_of(own).cmp(&bits) {
                Ordering::Equal => own,
                Ordering::Less => self.inst(ll::Op::Cast(before), to, &[own], 0),
                Ordering::Greater => self.inst(ll::Op::Cast(Cast::Trunc), to, &[own], 0),
            };
        }
        self.inst(ll::Op::Cast(op), to, &[v], 0)
    }
    /// Comparisons of floats get no flags, so that a program can look for values that are not numbers.
    pub fn cmp(&mut self, p: Pred, a: Value, b: Value) -> Value {
        let t = self.t.bit;
        self.inst(ll::Op::Cmp(p), t, &[a, b], 0)
    }
    pub fn select(&mut self, c: Value, a: Value, b: Value) -> Value {
        if a == b {
            return a;
        }
        match self.out.as_int(c) {
            Some(0) => return b,
            Some(_) => return a,
            None => {}
        }
        let t = self.type_of(a);
        self.inst(ll::Op::Select, t, &[c, a, b], 0)
    }
    pub fn not(&mut self, c: Value) -> Value {
        let yes = self.bit(true);
        self.bin(Binary::Xor, c, yes)
    }
    pub fn extract(&mut self, v: Value, field: u32) -> Value {
        let t = match self.out.ty(self.type_of(v)) {
            Ty::Struct { fields, .. } => fields.get(field as usize).copied(),
            _ => None,
        };
        let t = t.unwrap_or(self.t.void);
        self.inst(ll::Op::ExtractValue(field), t, &[v], 0)
    }
    /// Calls the function of an operation. Its number comes before the arguments.
    pub fn dx_call(&mut self, op: u16, of: TyId, args: &[Value]) -> Value {
        let (f, ret) = self.dx(op, of);
        let mut all = list![self.int(op as u32)];
        all.extend_from_slice(args);
        self.inst(ll::Op::Call(f), ret, &all, 0)
    }
    /// The same for operations on one kind of number.
    pub fn math(&mut self, op: u16, args: &[Value]) -> Value {
        let of = args.first().map_or(self.t.void, |&a| self.type_of(a));
        self.dx_call(op, of, args)
    }

    // Jumps.

    pub fn jump(&mut self, to: BlockId) {
        self.inst(ll::Op::Br, self.t.void, &[Value::Block(to)], 0);
        self.build.block = None;
    }
    /// Gives the instruction, to which hints can be attached.
    pub fn branch(&mut self, cond: Value, yes: BlockId, no: BlockId) -> Value {
        let args = [Value::Block(yes), Value::Block(no), cond];
        let v = self.inst(ll::Op::Br, self.t.void, &args, 0);
        self.build.block = None;
        v
    }
    /// A place where values from several blocks meet. The pairs can be given later with `set_phi`.
    pub fn phi(&mut self, ty: TyId, pairs: &[(Value, BlockId)]) -> InstId {
        let mut args = List::new();
        for &(v, b) in pairs {
            args.push(v);
            args.push(Value::Block(b));
        }
        self.raw(ll::Op::Phi, ty, &args, 0)
    }
    pub fn set_phi(&mut self, phi: InstId, pairs: &[(Value, BlockId)]) {
        let start = self.build.f.args.len() as u32;
        for &(v, b) in pairs {
            self.build.f.args.push(v);
            self.build.f.args.push(Value::Block(b));
        }
        self.build.f.insts[phi].args = (start, 2 * pairs.len() as u32);
    }
}

/// Whether a function of DXIL gives the same value in every place where a program can call it.
pub fn is_repeatable(row: &super::table::Row, attributes: &[ll::Attribute]) -> bool {
    attributes.contains(&ll::Attribute::Kind(attribute::READ_NONE))
        || matches!(row.name, "CBufferLoadLegacy" | "CreateHandle")
}

/// The alignment that memory of a type has, as `Inst::align` holds it.
pub fn natural_alignment(t: &Ty) -> u8 {
    match t {
        Ty::Int(8) => 1,
        Ty::Int(16) | Ty::Half => 2,
        Ty::Int(64) | Ty::Double => 4,
        _ => 3,
    }
}

/// The type of a scalar in memory of the shader. There are no single bits in memory.
pub fn stored(s: Scalar) -> Scalar {
    if s == Scalar::Bool { Scalar::U32 } else { s }
}

pub use ops::Common;
