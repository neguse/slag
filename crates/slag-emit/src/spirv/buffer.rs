//! Buffers, atomic instructions and barriers.

use super::emit::{Slot, View};
use super::func::{Body, Handle, Place};
use super::names::{capability, memory_semantics, op, scope, storage_class};
use super::types::vector;
use slag_base::{List, text};
use slag_ir::*;

impl Body<'_, '_> {
    /// The variable of a resource and its class.
    pub fn variable_of(&mut self, g: GlobalId) -> Option<(u32, u32)> {
        let stages = self.e.funcs[self.f].stages;
        match self.e.slot(g, stages) {
            Slot::Variable { id, class } => {
                self.touch(id, class);
                Some((id, class))
            }
            _ => None,
        }
    }
    /// The memory of a buffer, or a part of it at the given indices.
    pub fn inside(&mut self, h: &Handle, view: Option<View>, to: TypeId, path: &[u32]) -> Place {
        if let Some((base, class)) = self.buffer_in_heap(h, view) {
            return Place {
                base,
                class,
                to,
                path: List::from(path),
                nonuniform: false,
            };
        }
        let (base, class) = match view {
            None => self.variable_of(h.global).unwrap_or((0, 0)),
            Some(v) => {
                let (id, class) = self.e.view(h.global, v);
                self.touch(id, class);
                (id, class)
            }
        };
        let mut all = h.path.clone();
        all.extend_from_slice(path);
        Place {
            base,
            class,
            to,
            path: all,
            nonuniform: h.nonuniform,
        }
    }
    /// The memory of a buffer at the given indices, seen as what the buffer was declared with.
    pub fn contents(&mut self, h: &Handle, path: &[u32]) -> Place {
        self.inside(h, None, TypeId(0), path)
    }
    pub fn buffer(&mut self, i: &Inst, args: &[Val]) {
        if i.op == Op::Printf {
            return self.printf(args);
        }
        if i.op == Op::Barrier {
            return self.barrier(Barrier::from_bits(i.data));
        }
        if i.op == Op::Atomic {
            return self.atomic(i, args);
        }
        let Some(h) = self.handle(args[0]) else {
            return;
        };
        let (kind, _) = self.e.resource(self.e.m.globals[h.global].ty);
        let zero = self.e.int(0);
        let t = i
            .results
            .first()
            .map_or(Type::Void, |v| self.e.m.ty(self.b.values[v]));
        match (i.op, kind) {
            (
                Op::ConstPtr,
                Type::ConstantBuffer { elem, .. }
                | Type::ParameterBlock { elem, .. }
                | Type::StructuredBuffer { elem, .. },
            ) => {
                // Content that is not a struct has one around it.
                let wrapped = !matches!(self.e.m.ty(elem), Type::Struct(_));
                let path = if wrapped { &[zero][..] } else { &[] };
                let mut p = self.inside(&h, None, elem, path);
                if !wrapped && self.is_kept(i, &p) {
                    // The struct of a buffer is not the type that the same struct has elsewhere.
                    let ty = self.e.bound_type(h.global);
                    p.base = self.chain(p.base, p.class, ty, &p.path, p.nonuniform);
                    p.path.clear();
                }
                self.set_place(i, p);
            }
            (Op::BufPtr, Type::StructuredBuffer { elem, .. }) => {
                let index = self.index(args[1]);
                let p = self.inside(&h, None, elem, &[zero, index]);
                self.set_place(i, p);
            }
            (Op::BufLen, _) => {
                let content = self.inside(&h, None, TypeId(0), &[]);
                let ty = self.e.bound_type(h.global);
                let p = self.chain(content.base, content.class, ty, &content.path, h.nonuniform);
                let member = self.e.m.open_member(kind).unwrap_or(0);
                let n = self.op(op::ArrayLength, t, &[p, member]);
                let n = match kind {
                    Type::ByteBuffer { .. } => {
                        let four = self.integer(t, 4);
                        self.op(op::IMul, t, &[n, four])
                    }
                    _ => n,
                };
                self.set(i, 0, n);
            }
            (Op::BufCount, _) => {
                let step = i.data as i32;
                let old = self.count_up(&h, step);
                // An increment gives the number before it, a decrement the one after it.
                let r = if step < 0 {
                    let d = self.integer(t, step as i64);
                    self.op(op::IAdd, t, &[old, d])
                } else {
                    old
                };
                self.set(i, 0, r);
            }
            (Op::ByteLoad, _) => {
                let v = self.load_bytes(i, &h, args[1], t);
                self.set(i, 0, v);
            }
            (Op::ByteStore, _) => self.store_bytes(i, &h, args[1], args[2]),
            (Op::BytePtr, _) => {
                let Type::Ptr { to, .. } = t else { return };
                let to_type = self.e.m.ty(to);
                let size = match to_type {
                    Type::Scalar(s) if s.bits() >= 16 => s.bits() / 8,
                    Type::Vector(s, n @ (2 | 4)) if s.bits() >= 16 => s.bits() / 8 * n as u32,
                    _ => {
                        self.e
                            .unsupported("pointers to such parts of raw buffers in SPIR-V");
                        return;
                    }
                };
                let is_words = to_type == Type::Scalar(Scalar::U32);
                let view = (!is_words).then_some(View::Elements(to_type));
                let at = self.word(args[1], size.trailing_zeros());
                let p = self.inside(&h, view, to, &[zero, at]);
                self.set_place(i, p);
            }
            _ => {
                self.e
                    .internal(text!("`{}` has the wrong kind of buffer", i.op.name()));
            }
        }
    }
    /// Changes the hidden counter and gives its value from before.
    fn count_up(&mut self, h: &Handle, step: i32) -> u32 {
        let uint = Type::Scalar(Scalar::U32);
        let zero = self.e.int(0);
        let p = self.inside(h, Some(View::Counter), TypeId(0), &[zero, zero]);
        let ty = self.e.ty(uint);
        let p = self.chain(p.base, p.class, ty, &p.path, p.nonuniform);
        let words = [
            p,
            self.e.scope(Scope::Device),
            self.e.uint(memory_semantics::Relaxed),
            self.e.uint(step.unsigned_abs()),
        ];
        let op = if step < 0 {
            op::AtomicISub
        } else {
            op::AtomicIAdd
        };
        self.op(op, uint, &words)
    }

    // Raw buffers.

    /// The number of the element that a byte offset is in, for elements of `1 << shift` bytes.
    fn word(&mut self, offset: Val, shift: u32) -> u32 {
        if let Some(n) = self.const_int(offset) {
            return self.e.uint(n as u32 >> shift);
        }
        let t = self.type_of(offset);
        let uint = Type::Scalar(Scalar::U32);
        let v = self.id(offset);
        let v = self.convert(v, t, uint);
        let shift = self.e.uint(shift);
        self.op(op::ShiftRightLogical, uint, &[v, shift])
    }
    /// The word that is `k` words after the offset.
    fn word_at(&mut self, h: &Handle, offset: Val, start: u32, k: u32) -> u32 {
        let uint = Type::Scalar(Scalar::U32);
        let at = match self.const_int(offset) {
            Some(n) => self.e.uint((n as u32 >> 2) + k),
            None if k == 0 => start,
            None => {
                let k = self.e.uint(k);
                self.op(op::IAdd, uint, &[start, k])
            }
        };
        self.word_ptr(h, at)
    }
    /// The pointer to the word with the number that the id `at` gives.
    fn word_ptr(&mut self, h: &Handle, at: u32) -> u32 {
        let zero = self.e.int(0);
        let p = self.inside(h, None, TypeId(0), &[zero, at]);
        let ty = self.e.scalar(Scalar::U32);
        self.chain(p.base, p.class, ty, &p.path, p.nonuniform)
    }
    /// Where a narrow number starts: the pointer to its word, and the bit in it.
    fn narrow_at(&mut self, h: &Handle, offset: Val, byte: u32) -> (u32, u32) {
        let uint = Type::Scalar(Scalar::U32);
        if let Some(n) = self.const_int(offset) {
            // Addresses wrap around like those that the shader computes.
            let at = (n as u32).wrapping_add(byte);
            let word = self.e.uint(at >> 2);
            return (self.word_ptr(h, word), self.e.uint(8 * (at & 3)));
        }
        let t = self.type_of(offset);
        let v = self.id(offset);
        let v = self.convert(v, t, uint);
        let v = if byte == 0 {
            v
        } else {
            let k = self.e.uint(byte);
            self.op(op::IAdd, uint, &[v, k])
        };
        let (two, three) = (self.e.uint(2), self.e.uint(3));
        let at = self.op(op::ShiftRightLogical, uint, &[v, two]);
        let p = self.word_ptr(h, at);
        let bit = self.op(op::BitwiseAnd, uint, &[v, three]);
        (p, self.op(op::ShiftLeftLogical, uint, &[bit, three]))
    }
    fn load_bytes(&mut self, i: &Inst, h: &Handle, offset: Val, t: Type) -> u32 {
        let (Some(s), Some(n)) = (t.scalar(), t.width()) else {
            self.e.internal(text!(
                "`byte_load` gives something other than a scalar or a vector"
            ));
            return 0;
        };
        let uint = Type::Scalar(Scalar::U32);
        let one = Type::Scalar(s);
        let mut parts = List::new();
        if s.bits() < 32 {
            for k in 0..n {
                let (p, bit) = self.narrow_at(h, offset, k * s.bits() / 8);
                let w = self.load_word(i, p);
                let w = self.op(op::ShiftRightLogical, uint, &[w, bit]);
                let bits = Type::Scalar(s.unsigned());
                let v = self.op(op::UConvert, bits, &[w]);
                parts.push(self.bit_cast(v, bits, one));
            }
        } else {
            let start = self.word(offset, 2);
            for k in 0..n {
                let words = s.bits() / 32;
                let mut halves = List::new();
                for w in 0..words {
                    let p = self.word_at(h, offset, start, k * words + w);
                    halves.push(self.load_word(i, p));
                }
                if words == 2 {
                    let pair = vector(Scalar::U32, 2);
                    let both = self.op(op::CompositeConstruct, pair, &halves);
                    parts.push(self.op(op::Bitcast, one, &[both]));
                } else {
                    halves[0] = match (s, n) {
                        (Scalar::F32 | Scalar::I32, 1) => self.op(op::Bitcast, one, &halves),
                        _ => halves[0],
                    };
                    parts.push(halves[0]);
                }
            }
        }
        if n == 1 {
            return parts[0];
        }
        if s.bits() == 32 {
            // One conversion for the whole vector is enough.
            let words = vector(Scalar::U32, n);
            let v = self.op(op::CompositeConstruct, words, &parts);
            return self.bit_cast(v, words, t);
        }
        self.op(op::CompositeConstruct, t, &parts)
    }
    fn store_bytes(&mut self, i: &Inst, h: &Handle, offset: Val, value: Val) {
        let t = self.type_of(value);
        let (Some(s), Some(n)) = (t.scalar(), t.width()) else {
            self.e.internal(text!(
                "`byte_store` takes something other than a scalar or a vector"
            ));
            return;
        };
        let uint = Type::Scalar(Scalar::U32);
        let one = Type::Scalar(s);
        let v = self.id(value);
        if s.bits() < 32 {
            let device = self.e.scope(Scope::Device);
            let relaxed = self.e.uint(memory_semantics::Relaxed);
            for k in 0..n {
                let (p, bit) = self.narrow_at(h, offset, k * s.bits() / 8);
                let x = if n == 1 {
                    v
                } else {
                    self.op(op::CompositeExtract, one, &[v, k])
                };
                let bits = Type::Scalar(s.unsigned());
                let x = self.bit_cast(x, one, bits);
                let x = self.op(op::UConvert, uint, &[x]);
                let x = self.op(op::ShiftLeftLogical, uint, &[x, bit]);
                let ones = self.e.uint((1 << s.bits()) - 1);
                let mask = self.op(op::ShiftLeftLogical, uint, &[ones, bit]);
                let keep = self.op(op::Not, uint, &[mask]);
                // Another thread may write the rest of the word at the same time, so nothing of it may be written back.
                self.op(op::AtomicAnd, uint, &[p, device, relaxed, keep]);
                self.op(op::AtomicOr, uint, &[p, device, relaxed, x]);
            }
            return;
        }
        let start = self.word(offset, 2);
        let words = s.bits() / 32;
        for k in 0..n {
            let x = if n == 1 {
                v
            } else {
                self.op(op::CompositeExtract, one, &[v, k])
            };
            if words == 1 {
                let x = self.bit_cast(x, one, uint);
                let p = self.word_at(h, offset, start, k);
                self.store_word(i, p, x);
                continue;
            }
            let pair = self.op(op::Bitcast, vector(Scalar::U32, 2), &[x]);
            for w in 0..2 {
                let x = self.op(op::CompositeExtract, uint, &[pair, w]);
                let p = self.word_at(h, offset, start, 2 * k + w);
                self.store_word(i, p, x);
            }
        }
    }
    fn load_word(&mut self, i: &Inst, p: u32) -> u32 {
        let coherent = i.flags & flags::COHERENT != 0;
        let mut words = List::from([p]);
        words.append(&mut self.shared_access(storage_class::StorageBuffer, coherent, None, true));
        self.op(op::Load, Type::Scalar(Scalar::U32), &words)
    }
    fn store_word(&mut self, i: &Inst, p: u32, value: u32) {
        let coherent = i.flags & flags::COHERENT != 0;
        let mut words = List::from([p, value]);
        words.append(&mut self.shared_access(storage_class::StorageBuffer, coherent, None, false));
        self.stmt(op::Store, &words);
    }

    // Threads.

    fn atomic(&mut self, i: &Inst, args: &[Val]) {
        let p = self.place(args[0]);
        let t = self.e.m.ty(p.to);
        let ptr = self.pointer(&p);
        let values = self.ids(&args[1..]);
        let memory = match self.type_of(args[0]) {
            Type::Ptr {
                space: Space::Shared,
                ..
            } => memory_semantics::WorkgroupMemory,
            _ => memory_semantics::UniformMemory,
        };
        let id = self.atomic_op(i, ptr, t, memory, &values);
        self.set(i, 0, id);
    }
    /// An atomic instruction on a pointer to a scalar of the type `t`. `memory` names the kind of memory in it, for the order of accesses.
    pub fn atomic_op(&mut self, i: &Inst, ptr: u32, t: Type, memory: u32, values: &[u32]) -> u32 {
        let what = slag_ir::Atomic::from_bits(i.data);
        let is_scalar = matches!(t, Type::Scalar(_));
        let is_for_vectors = !matches!(
            what,
            slag_ir::Atomic::Load | slag_ir::Atomic::CompareExchange
        );
        let s = match t {
            Type::Scalar(s) => s,
            // The extension of NVIDIA can neither load these nor compare them.
            Type::Vector(Scalar::F16, 2 | 4) if is_for_vectors => {
                self.e.capability(capability::AtomicFloat16VectorNV);
                Scalar::F16
            }
            _ => {
                self.e
                    .unsupported("atomic instructions on anything but a scalar in SPIR-V");
                return 0;
            }
        };
        match s.bits() {
            64 if s.is_int() => self.e.capability(capability::Int64Atomics),
            32 | 64 | 16 if s.is_float() => {}
            32 => {}
            _ => {
                self.e.unsupported(format_args!(
                    "atomic instructions on {} in SPIR-V",
                    s.name()
                ));
                return 0;
            }
        }
        let scope = self.e.scope(Scope::from_bits(i.data >> 8));
        let order = |k| {
            use memory_semantics::*;
            match slag_ir::Atomic::order(i.data, k) {
                Order::Relaxed => Relaxed,
                Order::Acquire => Acquire | memory,
                Order::Release => Release | memory,
                Order::AcquireRelease => AcquireRelease | memory,
                Order::Sequential => SequentiallyConsistent | memory,
            }
        };
        let order_else = order(1);
        let order = self.e.uint(order(0));
        let float = s.is_float();
        let signed = s.is_signed();
        let mut values = List::from(values);
        let by_width = |half: u32, single: u32, double: u32| match s.bits() {
            16 => half,
            64 => double,
            _ => single,
        };
        let op = match what {
            slag_ir::Atomic::Load => op::AtomicLoad,
            slag_ir::Atomic::Store if is_scalar && !self.is_used(i) => {
                self.stmt(op::AtomicStore, &[ptr, scope, order, values[0]]);
                return 0;
            }
            slag_ir::Atomic::Store | slag_ir::Atomic::Exchange => op::AtomicExchange,
            slag_ir::Atomic::CompareExchange => {
                if float {
                    self.e.unsupported(
                        "comparing and exchanging floats in one instruction in SPIR-V",
                    );
                    return 0;
                }
                let order_else = self.e.uint(order_else);
                let words = [ptr, scope, order, order_else, values[0], values[1]];
                return self.op(op::AtomicCompareExchange, t, &words);
            }
            slag_ir::Atomic::Add | slag_ir::Atomic::Sub if float => {
                if is_scalar {
                    self.e.capability(by_width(
                        capability::AtomicFloat16AddEXT,
                        capability::AtomicFloat32AddEXT,
                        capability::AtomicFloat64AddEXT,
                    ));
                }
                if what == slag_ir::Atomic::Sub {
                    values[0] = self.op(op::FNegate, t, &values[..1]);
                }
                op::AtomicFAddEXT
            }
            slag_ir::Atomic::Min | slag_ir::Atomic::Max if float => {
                if is_scalar {
                    self.e.capability(by_width(
                        capability::AtomicFloat16MinMaxEXT,
                        capability::AtomicFloat32MinMaxEXT,
                        capability::AtomicFloat64MinMaxEXT,
                    ));
                }
                if what == slag_ir::Atomic::Min {
                    op::AtomicFMinEXT
                } else {
                    op::AtomicFMaxEXT
                }
            }
            slag_ir::Atomic::Add => op::AtomicIAdd,
            slag_ir::Atomic::Sub => op::AtomicISub,
            slag_ir::Atomic::And => op::AtomicAnd,
            slag_ir::Atomic::Or => op::AtomicOr,
            slag_ir::Atomic::Xor => op::AtomicXor,
            slag_ir::Atomic::Min if signed => op::AtomicSMin,
            slag_ir::Atomic::Min => op::AtomicUMin,
            slag_ir::Atomic::Max if signed => op::AtomicSMax,
            slag_ir::Atomic::Max => op::AtomicUMax,
        };
        let mut words = List::from([ptr, scope, order]);
        words.append(&mut values);
        self.op(op, t, &words)
    }
    fn barrier(&mut self, b: Barrier) {
        use memory_semantics::*;
        let mut order = 0;
        for (on, bit) in [
            (b.shared, WorkgroupMemory),
            (b.buffers, UniformMemory),
            (b.images, ImageMemory),
        ] {
            if on {
                order |= bit | AcquireRelease | self.e.barrier_order();
            }
        }
        let stages = self.e.funcs[self.f].stages;
        let memory = self.e.uint(if b.device {
            scope::Device
        } else if stages >> Stage::Hull as u32 & 1 != 0 {
            // Threads of a patch share no memory, and Vulkan does not let them name any.
            scope::Invocation
        } else {
            scope::Workgroup
        });
        if b.wave {
            // Before this version only groups and patches could wait.
            if !self.e.need((1, 3), "a barrier for the threads of a wave") {
                return;
            }
            let wave = self.e.scope(Scope::Subgroup);
            let order = self.e.uint(order);
            self.stmt(op::ControlBarrier, &[wave, wave, order]);
        } else if b.sync {
            let group = self.e.uint(scope::Workgroup);
            let order = self.e.uint(order);
            self.stmt(op::ControlBarrier, &[group, memory, order]);
        } else if order != 0 {
            let order = self.e.uint(order);
            self.stmt(op::MemoryBarrier, &[memory, order]);
        }
    }
    fn printf(&mut self, args: &[Val]) {
        const DEBUG_PRINTF: u32 = 1;
        let Some(Const::String(format)) = self.const_of(args[0]) else {
            self.e.internal(text!("`printf` has no format"));
            return;
        };
        let format = self.e.w.string(self.e.names.get(*format));
        let set = self.e.nonsemantic("NonSemantic.DebugPrintf");
        let mut words = List::from([set, DEBUG_PRINTF, format]);
        for &a in &args[1..] {
            // A text for `%s` is no value of the program, but one more string of the module.
            let word = match self.const_of(a) {
                Some(Const::String(text)) => self.e.w.string(self.e.names.get(*text)),
                _ => self.id(a),
            };
            words.push(word);
        }
        let void = self.e.ty(Type::Void);
        self.op_as(op::ExtInst, void, &words);
    }
}
