//! Constant, structured and raw buffers, and atomic instructions.

use super::emit::{Emitter, Known};
use super::ir::{self as ll, Binary, Cast, Pred, Rmw, Value};
use super::memory::{Offset, Place};
use super::resource::{Handle, kind};
use super::table::op;
use slag_base::{List, list, text};
use slag_ir::*;

/// Bytes that one instruction reads from a constant buffer.
const ROW: u32 = 16;

/// Where a group of numbers in memory is, what they are and how many.
type Group = (u32, Scalar, u32);

impl Emitter<'_> {
    // Constant buffers.

    /// Reads a scalar or a vector.
    pub fn load_constants(&mut self, buffer: &Handle, at: &Offset, t: TypeId) -> List<Value> {
        let mut out = List::new();
        for s in self.scalars(t) {
            let size = s.bits() / 8;
            let at = Offset {
                terms: at.terms.clone(),
                add: at.add.wrapping_add(size * out.len() as u32),
            };
            out.push(self.load_constant(buffer, &at, s));
        }
        out
    }
    fn load_constant(&mut self, buffer: &Handle, at: &Offset, s: Scalar) -> Value {
        let size = s.bits() / 8;
        let whole_rows = at.terms.iter().all(|&(_, stride)| stride % ROW == 0);
        if whole_rows {
            let rows = Offset {
                terms: at.terms.iter().map(|&(v, n)| (v, n / ROW)).collect(),
                add: at.add / ROW,
            };
            let row = self.bytes(&rows);
            let parts = self.load_row(buffer, row, s);
            return parts[(at.add % ROW / size) as usize];
        }
        // The position in the row is known only when the code runs.
        let at = self.bytes(at);
        let [four, rest, shift] = [4, ROW - 1, size.trailing_zeros()].map(|n| self.int(n));
        let row = self.bin(Binary::LShr, at, four);
        let parts = self.load_row(buffer, row, s);
        let k = self.bin(Binary::And, at, rest);
        let k = self.bin(Binary::LShr, k, shift);
        let mut v = parts[0];
        for (n, &p) in parts.iter().enumerate().skip(1) {
            let n = self.int(n as u32);
            let hit = self.cmp(Pred::Eq, k, n);
            v = self.select(hit, p, v);
        }
        v
    }

    /// All numbers of one type that a row holds.
    fn load_row(&mut self, buffer: &Handle, row: Value, s: Scalar) -> List<Value> {
        if self.record(buffer).kind != kind::TEXTURE_BUFFER {
            let ty = self.t.scalar(s);
            let row = self.dx_call(op::CBUFFER_LOAD_LEGACY, ty, &[buffer.value, row]);
            return (0..ROW * 8 / s.bits())
                .map(|n| self.extract(row, n))
                .collect();
        }
        // The rows of a texture buffer are texels of four integers.
        let int = self.t.int;
        let nothing = self.undef(int);
        let row = self.dx_call(op::BUFFER_LOAD, int, &[buffer.value, row, nothing]);
        let words = [0, 1, 2, 3].map(|n| self.extract(row, n));
        match s.bits() {
            32 => {
                let ty = self.t.scalar(s);
                let cast = |v| self.cast(Cast::Bitcast, v, ty);
                words.into_iter().map(cast).collect()
            }
            64 => list![
                self.join(s, words[0], words[1]),
                self.join(s, words[2], words[3])
            ],
            _ => {
                self.unsupported("numbers with 16 bits in texture buffers in DXIL");
                words.into()
            }
        }
    }

    // Structured and raw buffers.

    /// The numbers of a type that describes memory, from the first byte to the last.
    fn groups(&self, t: TypeId, at: u32, out: &mut List<Group>) {
        match self.m.ty(t) {
            Type::Array { elem, len, stride } => {
                for n in 0..len {
                    self.groups(elem, at.wrapping_add(n.wrapping_mul(stride)), out);
                }
            }
            Type::Struct(s) => {
                for f in &self.m.structs[s].fields {
                    self.groups(f.ty, at.wrapping_add(f.offset.unwrap_or(0)), out);
                }
            }
            t => {
                if let (Some(s), Some(n)) = (t.scalar(), t.width()) {
                    out.push((at, s, n));
                }
            }
        }
    }
    pub fn load_buffer(
        &mut self,
        buffer: &Handle,
        index: Option<Value>,
        at: &Offset,
        t: TypeId,
        align: Option<u32>,
    ) -> List<Value> {
        let mut groups = List::new();
        self.groups(t, 0, &mut groups);
        let mut out = List::new();
        for (more, s, n) in groups {
            let at = Offset {
                terms: at.terms.clone(),
                add: at.add.wrapping_add(more),
            };
            out.append(&mut self.load_numbers(buffer, index, &at, s, n, align));
        }
        out
    }
    pub fn store_buffer(
        &mut self,
        buffer: &Handle,
        index: Option<Value>,
        at: &Offset,
        t: TypeId,
        values: &[Value],
        align: Option<u32>,
    ) {
        let mut groups = List::new();
        self.groups(t, 0, &mut groups);
        let mut values = values.iter().copied();
        for (more, s, n) in groups {
            let at = Offset {
                terms: at.terms.clone(),
                add: at.add.wrapping_add(more),
            };
            let part: List<Value> = values.by_ref().take(n as usize).collect();
            self.store_numbers(buffer, index, &at, s, &part, align);
        }
    }
    /// The two numbers that name a place: element and byte in it, or only a byte.
    fn coordinates(&mut self, index: Option<Value>, at: &Offset) -> [Value; 2] {
        let bytes = self.bytes(at);
        match index {
            Some(i) => [i, bytes],
            None => [bytes, self.undef(self.t.int)],
        }
    }
    /// How numbers go through the instructions: as themselves, or 64 bits as pairs of integers.
    fn is_split(&self, s: Scalar) -> bool {
        s.bits() == 64 && self.minor < 3
    }
    fn alignment(&mut self, s: Scalar, align: Option<u32>) -> Value {
        self.int(align.unwrap_or(0).max(s.bits() / 8))
    }
    fn load_numbers(
        &mut self,
        buffer: &Handle,
        index: Option<Value>,
        at: &Offset,
        s: Scalar,
        n: u32,
        align: Option<u32>,
    ) -> List<Value> {
        if self.is_split(s) {
            let halves = self.load_words(buffer, index, at, 2 * n);
            return halves.chunks(2).map(|h| self.join(s, h[0], h[1])).collect();
        }
        let [a, b] = self.coordinates(index, at);
        let ty = self.t.scalar(s);
        let row = if self.minor < 2 && s.bits() == 32 {
            self.dx_call(op::BUFFER_LOAD, ty, &[buffer.value, a, b])
        } else {
            let (mask, align) = (self.byte((1 << n) - 1), self.alignment(s, align));
            self.dx_call(op::RAW_BUFFER_LOAD, ty, &[buffer.value, a, b, mask, align])
        };
        if let Some(rows) = &mut self.rows {
            rows.push(row);
        }
        (0..n).map(|k| self.extract(row, k)).collect()
    }
    /// Reads any count of numbers from a raw buffer.
    pub fn load_run(&mut self, buffer: &Handle, at: Val, s: Scalar, count: u32) -> List<Value> {
        let start = self.byte_offset(at);
        let mut out = List::new();
        for first in (0..count).step_by(4) {
            let at = Offset {
                terms: start.terms.clone(),
                add: start.add.wrapping_add(first * (s.bits() / 8)),
            };
            let n = (count - first).min(4);
            out.append(&mut self.load_numbers(buffer, None, &at, s, n, None));
        }
        out
    }
    /// Reads integers of 32 bits, of which one instruction gives four.
    fn load_words(
        &mut self,
        buffer: &Handle,
        index: Option<Value>,
        at: &Offset,
        count: u32,
    ) -> List<Value> {
        let mut out = List::new();
        for first in (0..count).step_by(4) {
            let at = Offset {
                terms: at.terms.clone(),
                add: at.add.wrapping_add(first * 4),
            };
            let n = (count - first).min(4);
            out.append(&mut self.load_numbers(buffer, index, &at, Scalar::U32, n, None));
        }
        out
    }
    pub fn store_numbers(
        &mut self,
        buffer: &Handle,
        index: Option<Value>,
        at: &Offset,
        s: Scalar,
        values: &[Value],
        align: Option<u32>,
    ) {
        if self.is_split(s) {
            let mut words = List::new();
            for &v in values {
                words.extend(self.split(s, v));
            }
            for (n, part) in words.chunks(4).enumerate() {
                let at = Offset {
                    terms: at.terms.clone(),
                    add: at.add.wrapping_add(16 * n as u32),
                };
                self.store_numbers(buffer, index, &at, Scalar::U32, part, None);
            }
            return;
        }
        let [a, b] = self.coordinates(index, at);
        let ty = self.t.scalar(s);
        let mut args = list![buffer.value, a, b];
        for k in 0..4 {
            args.push(match values.get(k) {
                // The validator refuses undefined values that are stored.
                Some(&v) if self.is_undef(v) => self.scalar(s, 0),
                Some(&v) => v,
                None => self.undef(ty),
            });
        }
        args.push(self.byte((1 << values.len()) - 1));
        if self.minor < 2 && s.bits() == 32 {
            self.dx_call(op::BUFFER_STORE, ty, &args);
        } else {
            args.push(self.alignment(s, align));
            self.dx_call(op::RAW_BUFFER_STORE, ty, &args);
        }
    }
    /// A number of 64 bits from its halves, low one first.
    pub fn join(&mut self, s: Scalar, low: Value, high: Value) -> Value {
        if s == Scalar::F64 {
            return self.dx_call(op::MAKE_DOUBLE, self.t.double, &[low, high]);
        }
        let long = self.t.long;
        let low = self.cast(Cast::ZExt, low, long);
        let high = self.cast(Cast::ZExt, high, long);
        let shift = self.out.int_const(64, 32);
        let high = self.bin(Binary::Shl, high, shift);
        self.bin(Binary::Or, low, high)
    }
    /// The halves of a number of 64 bits, low one first.
    pub fn split(&mut self, s: Scalar, v: Value) -> [Value; 2] {
        if s == Scalar::F64 {
            let pair = self.dx_call(op::SPLIT_DOUBLE, self.t.double, &[v]);
            return [self.extract(pair, 0), self.extract(pair, 1)];
        }
        let int = self.t.int;
        let shift = self.out.int_const(64, 32);
        let high = self.bin(Binary::LShr, v, shift);
        [
            self.cast(Cast::Trunc, v, int),
            self.cast(Cast::Trunc, high, int),
        ]
    }

    // Instructions of the IR.

    /// Writes the instructions on buffers.
    pub fn buffer_op(&mut self, i: &Inst, args: &[Val]) {
        let Some(&Known::Handle(h)) = self.known(args[0]) else {
            self.internal(text!("`{}` has no buffer", i.op.name()));
            return;
        };
        if i.flags & flags::COHERENT != 0 {
            self.record_mut(&h).coherent = true;
        }
        let result = i.results.first();
        let place = |e: &mut Self, index, at| {
            if let Some(r) = result {
                e.set(
                    r,
                    Known::Place(Place::Buffer {
                        buffer: h,
                        index,
                        at,
                    }),
                );
            }
        };
        match i.op {
            Op::ConstPtr => {
                if let Some(r) = result {
                    let p = Place::Constant {
                        buffer: h,
                        at: Offset::default(),
                    };
                    self.set(r, Known::Place(p));
                }
            }
            Op::BufPtr => {
                let index = self.index(args[1]);
                place(self, Some(index), Offset::default());
            }
            Op::BytePtr => {
                let at = self.byte_offset(args[1]);
                place(self, None, at);
            }
            Op::BufLen => {
                let no_level = self.undef(self.t.int);
                let size = self.dx_call(op::GET_DIMENSIONS, self.t.void, &[h.value, no_level]);
                let v = self.extract(size, 0);
                self.give(i, &[v]);
            }
            Op::BufCount => {
                let v = match i.data as i32 {
                    1 => self.count(&h, 1),
                    -1 => self.count(&h, -1),
                    n => {
                        self.unsupported(text!(
                            "a step of {n} for the counter of a buffer in DXIL"
                        ));
                        return;
                    }
                };
                self.give(i, &[v]);
            }
            Op::BufAppend => {
                let values = self.leaves(args[1]);
                let index = self.count(&h, 1);
                let t = self.type_id(args[1]);
                self.store_buffer(&h, Some(index), &Offset::default(), t, &values, None);
            }
            Op::BufConsume => {
                let index = self.count(&h, -1);
                if let Some(r) = result {
                    let t = self.b.values[r];
                    let v = self.load_buffer(&h, Some(index), &Offset::default(), t, None);
                    self.set_leaves(r, &v);
                }
            }
            Op::BufLoadStatus => {
                let (index, at) = match self.ty(args[0]) {
                    Type::StructuredBuffer { .. } => (Some(self.index(args[1])), Offset::default()),
                    _ => (None, self.byte_offset(args[1])),
                };
                if let Some(r) = result {
                    self.rows = Some(List::new());
                    let t = self.b.values[r];
                    let mut v = self.load_buffer(&h, index, &at, t, None);
                    let rows = self.rows.take().unwrap_or_default();
                    v.push(self.status_of(&rows));
                    self.give(i, &v);
                }
            }
            Op::ByteLoad => {
                let at = self.byte_offset(args[1]);
                if let Some(r) = result {
                    let t = self.b.values[r];
                    let v = self.load_buffer(&h, None, &at, t, promised(i.data));
                    self.set_leaves(r, &v);
                }
            }
            _ => {
                let at = self.byte_offset(args[1]);
                let values = self.leaves(args[2]);
                let t = self.type_id(args[2]);
                self.store_buffer(&h, None, &at, t, &values, promised(i.data));
            }
        }
    }
    fn byte_offset(&mut self, v: Val) -> Offset {
        let v = self.index(v);
        match self.out.as_int(v) {
            Some(n) => Offset {
                terms: List::new(),
                add: n as u32,
            },
            None => Offset {
                terms: list![(v, 1)],
                add: 0,
            },
        }
    }
    /// Moves the hidden counter of a buffer by one.
    fn count(&mut self, h: &Handle, step: i32) -> Value {
        self.record_mut(h).counter = true;
        let step = self.byte(step as u32);
        self.dx_call(op::BUFFER_UPDATE_COUNTER, self.t.void, &[h.value, step])
    }

    // Atomic instructions.

    pub fn atomic(&mut self, i: &Inst, args: &[Val]) {
        let Some(p) = self.place(args[0]) else { return };
        let kind = Atomic::from_bits(i.data);
        let (s, value) = self.atomic_operand(i, args.get(1));
        let compare = args.get(2).map(|&v| self.leaf(v));
        let v = match &p {
            Place::Memory { object, part, at } if !self.is_shared(*object) => {
                // Nobody else sees the memory, and the instructions refuse it.
                let old = self.load_scalar(*object, *part, *at);
                let new = self.change(kind, s, old, value, compare);
                self.store_scalar(*object, *part, *at, new);
                old
            }
            Place::Memory { .. } => {
                let Some(ptr) = self.shared_address(&p) else {
                    return;
                };
                self.shared_atomic(kind, s, ptr, value, compare)
            }
            // Only the memory of an amplification shader comes here, which is shared.
            Place::Packed(p) => {
                let ptr = self.packed_address(p, s);
                self.shared_atomic(kind, s, ptr, value, compare)
            }
            Place::Buffer { buffer, index, at } => {
                if i.flags & flags::COHERENT != 0 {
                    self.record_mut(buffer).coherent = true;
                }
                let [a, b] = self.coordinates(*index, at);
                let none = self.undef(self.t.int);
                self.bound_atomic(kind, s, buffer, [a, b, none], value, compare)
            }
            _ => {
                self.internal(text!(
                    "an atomic instruction on something that is only read"
                ));
                return;
            }
        };
        if !i.results.is_empty() {
            self.give(i, &[v]);
        }
    }
    /// What an atomic instruction leaves in memory.
    fn change(
        &mut self,
        kind: Atomic,
        s: Scalar,
        old: Value,
        v: Value,
        compare: Option<Value>,
    ) -> Value {
        match kind {
            Atomic::Load => old,
            Atomic::Store | Atomic::Exchange => v,
            Atomic::CompareExchange => match compare {
                Some(c) => {
                    let same = self.compare(Op::Eq, s, old, c);
                    self.select(same, v, old)
                }
                None => v,
            },
            Atomic::Add => self.bin(Binary::Add, old, v),
            Atomic::Sub => self.bin(Binary::Sub, old, v),
            Atomic::And => self.bin(Binary::And, old, v),
            Atomic::Or => self.bin(Binary::Or, old, v),
            Atomic::Xor => self.bin(Binary::Xor, old, v),
            Atomic::Min => self.min_max(s, false, old, v),
            Atomic::Max => self.min_max(s, true, old, v),
        }
    }
    /// The number that an atomic instruction works with, and its type.
    pub fn atomic_operand(&mut self, i: &Inst, v: Option<&Val>) -> (Scalar, Value) {
        match v {
            Some(&v) => (self.scalar_of(v).unwrap_or(Scalar::U32), self.leaf(v)),
            None => {
                // Nothing only loads. An operation that changes no bit does the same.
                let s = self.result_scalar(i);
                (s, self.scalar(s, 0))
            }
        }
    }
    /// Atomic instructions know only integers. Gives the value as one, and its type.
    fn as_integer(&mut self, kind: Atomic, s: Scalar, v: Value) -> (Value, Scalar) {
        if !s.is_float() {
            return (v, s);
        }
        let is_move = matches!(
            kind,
            Atomic::Load | Atomic::Store | Atomic::Exchange | Atomic::CompareExchange
        );
        if !is_move || s != Scalar::F32 {
            let (name, s) = (kind.name(), s.name());
            let what = text!("dxil has no atomic instruction '{name}' on {s}");
            self.exceeds(what, "give hlsl other code with '__target_switch'");
        }
        let int = self.t.int;
        (self.cast(Cast::Bitcast, v, int), Scalar::U32)
    }
    /// An instruction on something that the host binds, at up to three coordinates.
    pub fn bound_atomic(
        &mut self,
        kind: Atomic,
        s: Scalar,
        h: &Handle,
        at: [Value; 3],
        value: Value,
        compare: Option<Value>,
    ) -> Value {
        let (mut value, int) = self.as_integer(kind, s, value);
        if int.bits() == 64 {
            self.need(6, "an atomic instruction with 64 bits");
            self.record_mut(h).wide_atomics = true;
        } else if int.bits() != 32 {
            self.unsupported("atomic instructions with 16 bits in DXIL");
        }
        let ty = self.t.scalar(int);
        let [a, b, c] = at;
        let old = if let Some(compare) = compare {
            let (compare, _) = self.as_integer(kind, s, compare);
            let args = [h.value, a, b, c, compare, value];
            self.dx_call(op::ATOMIC_COMPARE_EXCHANGE, ty, &args)
        } else {
            let signed = int.is_signed();
            let number = match kind {
                Atomic::Add => 0,
                Atomic::Sub => {
                    let zero = self.scalar(int, 0);
                    value = self.bin(Binary::Sub, zero, value);
                    0
                }
                Atomic::And => 1,
                Atomic::Or | Atomic::Load => 2,
                Atomic::Xor => 3,
                Atomic::Min => 6 - 2 * signed as u32,
                Atomic::Max => 7 - 2 * signed as u32,
                Atomic::Exchange | Atomic::Store | Atomic::CompareExchange => 8,
            };
            let number = self.int(number);
            self.dx_call(op::ATOMIC_BIN_OP, ty, &[h.value, number, a, b, c, value])
        };
        if s == Scalar::F32 {
            return self.cast(Cast::Bitcast, old, self.t.float);
        }
        old
    }
    /// An instruction on `groupshared` memory, for which LLVM has its own.
    fn shared_atomic(
        &mut self,
        kind: Atomic,
        s: Scalar,
        ptr: Value,
        value: Value,
        compare: Option<Value>,
    ) -> Value {
        let (mut value, int) = self.as_integer(kind, s, value);
        if int.bits() == 64 {
            self.need(6, "an atomic instruction with 64 bits");
        } else if int.bits() != 32 {
            self.unsupported("atomic instructions with 16 bits in DXIL");
        }
        let ty = self.t.scalar(int);
        let mut ptr = ptr;
        if s.is_float() {
            let to = self.out.ptr(ty, ll::SHARED);
            ptr = self.cast(Cast::Bitcast, ptr, to);
        }
        let old = if let Some(compare) = compare {
            let (compare, _) = self.as_integer(kind, s, compare);
            let bit = self.t.bit;
            let pair = self.out.add_type(ll::Ty::Struct {
                name: "".into(),
                fields: list![ty, bit],
                packed: false,
            });
            let v = self.inst(ll::Op::CmpXchg, pair, &[ptr, compare, value], 0);
            self.extract(v, 0)
        } else {
            let signed = int.is_signed();
            let rmw = match kind {
                Atomic::Add => Rmw::Add,
                Atomic::Sub => {
                    let zero = self.scalar(int, 0);
                    value = self.bin(Binary::Sub, zero, value);
                    Rmw::Add
                }
                Atomic::And => Rmw::And,
                Atomic::Or | Atomic::Load => Rmw::Or,
                Atomic::Xor => Rmw::Xor,
                Atomic::Min if signed => Rmw::Min,
                Atomic::Min => Rmw::UMin,
                Atomic::Max if signed => Rmw::Max,
                Atomic::Max => Rmw::UMax,
                Atomic::Exchange | Atomic::Store | Atomic::CompareExchange => Rmw::Xchg,
            };
            self.inst(ll::Op::Rmw(rmw), ty, &[ptr, value], 0)
        };
        if s == Scalar::F32 {
            return self.cast(Cast::Bitcast, old, self.t.float);
        }
        old
    }
}

/// The alignment that the source promises for a raw buffer.
fn promised(data: u32) -> Option<u32> {
    (data != 0).then_some(data)
}
