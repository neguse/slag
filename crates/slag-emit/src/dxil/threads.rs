//! Operations between the threads of a wave, barriers, and values that the hardware defines.

use super::emit::Emitter;
use super::ir::{Binary, Value};
use super::table::op;
use crate::instead;
use slag_base::{List, list, text};
use slag_ir::*;

/// The bits of `dx.op.barrier`.
mod mode {
    pub const SYNC: u32 = 1;
    pub const MEMORY_OF_ALL: u32 = 2;
    pub const MEMORY_OF_GROUP: u32 = 4;
    pub const SHARED: u32 = 8;
}

impl Emitter<'_> {
    /// Writes the instructions between threads.
    pub fn thread_op(&mut self, i: &Inst, args: &[Val]) {
        match i.op {
            Op::Wave => {
                if let Some(out) = self.wave(i, args) {
                    self.give(i, &out);
                }
            }
            Op::Barrier => self.barrier(Barrier::from_bits(i.data)),
            Op::Discard => {
                let always = self.bit(true);
                self.dx_call(op::DISCARD, self.t.void, &[always]);
            }
            Op::SystemValue => {
                let Some(&s) = System::ALL.get(i.data as usize) else {
                    self.internal(text!("a system value has the unknown number {}", i.data));
                    return;
                };
                let t = self.result_type(i);
                let v = self.system_value(s, t);
                self.give(i, &v);
            }
            Op::IsHelper => {
                let bit = self.t.bit;
                let v = self.dx_call(op::IS_HELPER_LANE, bit, &[]);
                self.give(i, &[v]);
            }
            Op::TargetSamples => {
                let n = self.dx_call(op::RENDER_TARGET_GET_SAMPLE_COUNT, self.t.void, &[]);
                self.give(i, &[n]);
            }
            Op::SamplePosition => {
                let sample = self.index(args[0]);
                let void = self.t.void;
                let p = self.dx_call(op::RENDER_TARGET_GET_SAMPLE_POSITION, void, &[sample]);
                let p = [0, 1].map(|k| self.extract(p, k));
                self.give(i, &p);
            }
            _ => {}
        }
    }
    fn barrier(&mut self, b: Barrier) {
        let mut bits = 0;
        // The threads of a wave run together, so they never have to wait for each other.
        if b.sync && !b.wave {
            bits |= mode::SYNC;
        }
        if b.shared {
            bits |= mode::SHARED;
        }
        if b.buffers || b.images {
            bits |= if b.device {
                mode::MEMORY_OF_ALL
            } else {
                mode::MEMORY_OF_GROUP
            };
        }
        if bits == 0 {
            return;
        }
        if bits == mode::SYNC {
            // Threads that wait need some memory to wait for.
            bits |= mode::SHARED;
        }
        if !self.can_share() {
            if bits & (mode::SYNC | mode::SHARED) != 0 {
                self.unsupported(
                    "a barrier between the threads of a group in a shader that has none in DXIL",
                );
            }
            bits = mode::MEMORY_OF_ALL;
        }
        let bits = self.int(bits);
        self.dx_call(op::BARRIER, self.t.void, &[bits]);
    }
    fn wave(&mut self, i: &Inst, args: &[Val]) -> Option<List<Value>> {
        let w = Wave::from_bits(i.data);
        if w.is_of_quad() && self.stage() == Some(Stage::Compute) && self.setup().fours.is_some() {
            // The first shader models let any four threads form a quad, but the program names them.
            self.need(6, "choosing the threads of a quad in a compute shader");
        }
        let to = self.result_scalar(i);
        let void = self.t.void;
        let a = match args.first() {
            Some(&v) => self.leaves(v),
            None => List::new(),
        };
        let s = args
            .first()
            .and_then(|&v| self.scalar_of(v))
            .unwrap_or(Scalar::U32);
        let kind_of_number = (!s.is_float() && !s.is_signed()) as u32;
        if w.combination().is_some() || w == Wave::PrefixCountTrue {
            // A second operand names the threads that take part: a mask, or the size of clusters.
            match args.get(1).map(|&m| self.ty(m)) {
                None => {}
                Some(Type::Vector(..)) => {
                    let mask = self.leaves(args[1]);
                    return self.partial_wave(w, s, &a, &mask);
                }
                Some(_) => {
                    let what = text!("wave operation '{}' within clusters", w.name());
                    let help = "use the function for masks, such as 'WaveMultiPrefixSum', with one mask for each cluster";
                    self.absent(what, help);
                    return None;
                }
            }
        }
        let one = |e: &mut Self, op, args: &[Value], from| {
            let v = e.dx_call(op, void, args);
            Some(list![e.convert(from, to, v)])
        };
        match w {
            Wave::IsFirstLane => one(self, op::WAVE_IS_FIRST_LANE, &[], Scalar::Bool),
            Wave::LaneCount => one(self, op::WAVE_GET_LANE_COUNT, &[], Scalar::U32),
            Wave::LaneIndex => one(self, op::WAVE_GET_LANE_INDEX, &[], Scalar::U32),
            Wave::AnyTrue => one(self, op::WAVE_ANY_TRUE, &a, Scalar::Bool),
            Wave::AllTrue => one(self, op::WAVE_ALL_TRUE, &a, Scalar::Bool),
            Wave::CountTrue => one(self, op::WAVE_ALL_BIT_COUNT, &a, Scalar::U32),
            Wave::PrefixCountTrue => one(self, op::WAVE_PREFIX_BIT_COUNT, &a, Scalar::U32),
            Wave::QuadAny | Wave::QuadAll => {
                let all = self.byte((w == Wave::QuadAll) as u32);
                let v = self.dx_call(op::QUAD_VOTE, self.t.bit, &[a[0], all]);
                Some(list![self.convert(Scalar::Bool, to, v)])
            }
            Wave::Ballot => {
                let words = self.dx_call(op::WAVE_ACTIVE_BALLOT, void, &a);
                Some(self.words(i, words, None))
            }
            Wave::Match => {
                // Two threads match when every number does.
                let mut all = None;
                for &v in &a {
                    let words = self.math(op::WAVE_MATCH, &[v]);
                    all = Some(self.words(i, words, all));
                }
                all
            }
            Wave::AllEqual => {
                let each: List<Value> = a
                    .iter()
                    .map(|&v| {
                        let ty = self.type_of(v);
                        let v = self.dx_call(op::WAVE_ACTIVE_ALL_EQUAL, ty, &[v]);
                        self.convert(Scalar::Bool, to, v)
                    })
                    .collect();
                if self.result_type(i).width() == Some(1) {
                    let mut v = each[0];
                    for &x in &each[1..] {
                        v = self.bin(Binary::And, v, x);
                    }
                    return Some(list![v]);
                }
                Some(each)
            }
            Wave::Sum | Wave::Product | Wave::Min | Wave::Max => {
                let number = match w {
                    Wave::Sum => 0,
                    Wave::Product => 1,
                    Wave::Min => 2,
                    _ => 3,
                };
                Some(self.each_number(op::WAVE_ACTIVE_OP, &a, &[number, kind_of_number]))
            }
            Wave::And | Wave::Or | Wave::Xor => {
                let number = match w {
                    Wave::And => 0,
                    Wave::Or => 1,
                    _ => 2,
                };
                if s.is_int() {
                    return Some(self.each_number(op::WAVE_ACTIVE_BIT, &a, &[number]));
                }
                self.lacks(w, s)
            }
            Wave::PrefixSum => Some(self.each_number(op::WAVE_PREFIX_OP, &a, &[0, kind_of_number])),
            Wave::PrefixProduct => {
                Some(self.each_number(op::WAVE_PREFIX_OP, &a, &[1, kind_of_number]))
            }
            Wave::InclusiveSum | Wave::InclusiveProduct => {
                let is_product = w == Wave::InclusiveProduct;
                let kinds = [is_product as u32, kind_of_number];
                let before = self.each_number(op::WAVE_PREFIX_OP, &a, &kinds);
                Some(self.with_own(w, &before, &a))
            }
            Wave::PrefixAnd
            | Wave::PrefixOr
            | Wave::PrefixXor
            | Wave::InclusiveAnd
            | Wave::InclusiveOr
            | Wave::InclusiveXor => {
                // The operation exists only for sets of threads, and all of them are a set as well.
                let all = self.bit(true);
                let mask = self.dx_call(op::WAVE_ACTIVE_BALLOT, void, &[all]);
                let mask: List<Value> = (0..4).map(|k| self.extract(mask, k)).collect();
                self.partial_wave(w, s, &a, &mask)
            }
            Wave::PrefixMin | Wave::PrefixMax | Wave::InclusiveMin | Wave::InclusiveMax => {
                self.lacks(w, s)
            }
            Wave::Rotate => {
                let help = "compute the number of the lane, and read from it with 'WaveReadLaneAt'";
                self.absent("rotation within a wave", help);
                None
            }
            Wave::ReadFirst => Some(self.each_number(op::WAVE_READ_LANE_FIRST, &a, &[])),
            Wave::ReadLane | Wave::Shuffle | Wave::QuadReadLane => {
                let lane = self.index(*args.get(1)?);
                let op = match w {
                    Wave::QuadReadLane => op::QUAD_READ_LANE_AT,
                    _ => op::WAVE_READ_LANE_AT,
                };
                Some(a.iter().map(|&v| self.math(op, &[v, lane])).collect())
            }
            Wave::QuadReadX | Wave::QuadReadY | Wave::QuadReadDiagonal => {
                let number = match w {
                    Wave::QuadReadX => 0,
                    Wave::QuadReadY => 1,
                    _ => 2,
                };
                if s == Scalar::Bool {
                    // There is no version for single bits.
                    let wide: List<Value> =
                        a.iter().map(|&v| self.convert(s, Scalar::U32, v)).collect();
                    let read = self.each_number(op::QUAD_OP, &wide, &[number]);
                    return Some(
                        read.iter()
                            .map(|&v| self.convert(Scalar::U32, s, v))
                            .collect(),
                    );
                }
                Some(self.each_number(op::QUAD_OP, &a, &[number]))
            }
        }
    }
    /// An operation that counts only the threads of a set. Shader model 6.5 has it for the threads before the own one.
    fn partial_wave(
        &mut self,
        w: Wave,
        s: Scalar,
        a: &[Value],
        mask: &[Value],
    ) -> Option<List<Value>> {
        if w == Wave::PrefixCountTrue {
            let mut args = list![a[0]];
            args.extend_from_slice(mask);
            return Some(list![self.dx_call(
                op::WAVE_MULTI_PREFIX_BIT_COUNT,
                self.t.void,
                &args
            )]);
        }
        let number = match w {
            Wave::PrefixSum | Wave::InclusiveSum => 0,
            Wave::PrefixAnd | Wave::InclusiveAnd => 1,
            Wave::PrefixOr | Wave::InclusiveOr => 2,
            Wave::PrefixXor | Wave::InclusiveXor => 3,
            Wave::PrefixProduct | Wave::InclusiveProduct => 4,
            _ => return self.lacks(w, s),
        };
        if s == Scalar::Bool || s.is_float() && matches!(number, 1..=3) {
            return self.lacks(w, s);
        }
        let kinds = [number, (!s.is_float() && !s.is_signed()) as u32].map(|n| self.byte(n));
        let mut before = List::new();
        for &v in a {
            let mut args = list![v];
            args.extend_from_slice(mask);
            args.extend_from_slice(&kinds);
            before.push(self.math(op::WAVE_MULTI_PREFIX_OP, &args));
        }
        Some(match w.combination().map(|c| c.part) {
            Some(Part::UpTo) => self.with_own(w, &before, a),
            _ => before,
        })
    }
    /// Adds the value of the own thread to those of the threads before it.
    fn with_own(&mut self, w: Wave, before: &[Value], own: &[Value]) -> List<Value> {
        let pairs = before.iter().zip(own);
        pairs
            .map(|(&x, &y)| match w {
                Wave::InclusiveSum => self.add(x, y),
                Wave::InclusiveProduct => self.mul(x, y),
                Wave::InclusiveAnd => self.bin(Binary::And, x, y),
                Wave::InclusiveOr => self.bin(Binary::Or, x, y),
                _ => self.bin(Binary::Xor, x, y),
            })
            .collect()
    }
    fn lacks(&mut self, w: Wave, s: Scalar) -> Option<List<Value>> {
        let what = text!("wave operation '{}' for '{}'", w.name(), s.name());
        self.absent(what, instead::NOTHING);
        None
    }
    /// Calls an operation for each number, with constants behind it.
    fn each_number(&mut self, op: u16, a: &[Value], more: &[u32]) -> List<Value> {
        let more: List<Value> = more.iter().map(|&n| self.byte(n)).collect();
        a.iter()
            .map(|&v| {
                let mut args = list![v];
                args.extend_from_slice(&more);
                self.math(op, &args)
            })
            .collect()
    }
    /// Takes a mask of threads apart, and keeps only the bits that `other` has as well.
    fn words(&mut self, i: &Inst, mask: Value, other: Option<List<Value>>) -> List<Value> {
        let to = self.result_scalar(i);
        let n = self.result_type(i).width().unwrap_or(4);
        (0..n)
            .map(|k| {
                let v = self.extract(mask, k);
                let v = self.convert(Scalar::U32, to, v);
                match other.as_ref().and_then(|o| o.get(k as usize)) {
                    Some(&o) => self.bin(Binary::And, o, v),
                    None => v,
                }
            })
            .collect()
    }
}
