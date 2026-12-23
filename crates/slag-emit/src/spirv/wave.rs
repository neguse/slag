//! Operations over the threads of a wave or of a quad.

use super::func::Body;
use super::names::{capability, group_operation, op};
use super::types::{like, vector};
use crate::size_is_known;
use slag_base::{List, text};
use slag_ir::*;

impl Body<'_, '_> {
    pub fn wave(&mut self, i: &Inst, args: &[Val]) {
        let Some(r) = i.results.first() else { return };
        if !self.e.need((1, 3), "a wave operation") {
            return;
        }
        let t = self.e.m.ty(self.b.values[r]);
        let of = args.first().map_or(Type::Void, |&a| self.type_of(a));
        let mut ids = self.ids(args);
        let w = Wave::from_bits(i.data);
        let second = args.get(1).map_or(Type::Void, |&a| self.type_of(a));
        if matches!(w, Wave::ReadLane | Wave::Shuffle) {
            // The number of a thread has to be unsigned.
            ids[1] = match self.const_int(args[1]) {
                Some(n) => self.e.uint(n as u32),
                None => self.convert(ids[1], second, Type::Scalar(Scalar::U32)),
            };
        }
        if !size_is_known(w, args, second) {
            self.e
                .unsupported("clusters of a wave whose size is not a constant");
            return;
        }
        let id = self.wave_op(w, t, (of, second), &ids);
        self.set(i, 0, id);
    }
    /// The operations take scalars and vectors, so a matrix or a struct is taken apart.
    fn wave_op(&mut self, w: Wave, t: Type, (of, second): (Type, Type), v: &[u32]) -> u32 {
        let parts: List<Type> = match of {
            Type::Matrix {
                scalar, rows, cols, ..
            } => {
                let mut l = List::new();
                l.resize(rows as usize, vector(scalar, cols as u32));
                l
            }
            Type::Struct(s) => {
                let fields = &self.e.m.structs[s].fields;
                fields.iter().map(|f| self.e.m.ty(f.ty)).collect()
            }
            Type::Array { len, .. } if self.is_too_long(len) => return 0,
            Type::Array { elem, len, .. } => {
                let mut l = List::new();
                l.resize(len as usize, self.e.m.ty(elem));
                l
            }
            _ => return self.wave_numbers(w, t, (of, second), v),
        };
        if t != of {
            self.e.unsupported(format_args!(
                "the wave operation `{}` on a matrix or a struct in SPIR-V",
                w.name()
            ));
            return 0;
        }
        let mut out = List::new();
        for (k, &p) in parts.iter().enumerate() {
            let x = self.op(op::CompositeExtract, p, &[v[0], k as u32]);
            let mut words = List::from([x]);
            words.extend_from_slice(&v[1..]);
            out.push(self.wave_op(w, p, (p, second), &words));
        }
        self.op(op::CompositeConstruct, t, &out)
    }
    fn wave_numbers(&mut self, w: Wave, t: Type, (of, second): (Type, Type), v: &[u32]) -> u32 {
        use capability::*;
        let bool_ = Type::Scalar(Scalar::Bool);
        let mask = vector(Scalar::U32, 4);
        let s = of.scalar().unwrap_or(Scalar::U32);
        let pick = |f: u16, i: u16, u: u16| {
            if s.is_float() {
                f
            } else if s.is_signed() {
                i
            } else {
                u
            }
        };
        let logic = |b: u16, i: u16| if s == Scalar::Bool { b } else { i };
        let sum = pick(
            op::GroupNonUniformFAdd,
            op::GroupNonUniformIAdd,
            op::GroupNonUniformIAdd,
        );
        let product = pick(
            op::GroupNonUniformFMul,
            op::GroupNonUniformIMul,
            op::GroupNonUniformIMul,
        );
        let min = pick(
            op::GroupNonUniformFMin,
            op::GroupNonUniformSMin,
            op::GroupNonUniformUMin,
        );
        let max = pick(
            op::GroupNonUniformFMax,
            op::GroupNonUniformSMax,
            op::GroupNonUniformUMax,
        );
        let and = logic(op::GroupNonUniformLogicalAnd, op::GroupNonUniformBitwiseAnd);
        let or = logic(op::GroupNonUniformLogicalOr, op::GroupNonUniformBitwiseOr);
        let xor = logic(op::GroupNonUniformLogicalXor, op::GroupNonUniformBitwiseXor);
        let scope = self.e.scope(Scope::Subgroup);
        if let Some(Combination { with, part }) = w.combination() {
            let op = match with {
                Op::Add => sum,
                Op::Mul => product,
                Op::Min => min,
                Op::Max => max,
                Op::BitAnd => and,
                Op::BitOr => or,
                _ => xor,
            };
            let Some(&chosen) = v.get(1) else {
                self.e.capability(GroupNonUniformArithmetic);
                let how = match part {
                    Part::All => group_operation::Reduce,
                    Part::Before => group_operation::ExclusiveScan,
                    Part::UpTo => group_operation::InclusiveScan,
                };
                return self.op(op, t, &[scope, how, v[0]]);
            };
            let how = if second.width() == Some(4) {
                self.e.capability(GroupNonUniformPartitionedEXT);
                match part {
                    Part::All => group_operation::PartitionedReduceEXT,
                    Part::Before => group_operation::PartitionedExclusiveScanEXT,
                    Part::UpTo => group_operation::PartitionedInclusiveScanEXT,
                }
            } else {
                self.e.capability(GroupNonUniformArithmetic);
                self.e.capability(GroupNonUniformClustered);
                group_operation::ClusteredReduce
            };
            return self.op(op, t, &[scope, how, v[0], chosen]);
        }
        match w {
            Wave::IsFirstLane => {
                self.e.capability(GroupNonUniform);
                self.op(op::GroupNonUniformElect, t, &[scope])
            }
            Wave::LaneCount => self.built_in(System::WaveLaneCount, t),
            Wave::LaneIndex => self.built_in(System::WaveLaneIndex, t),
            Wave::AnyTrue | Wave::AllTrue => {
                self.e.capability(GroupNonUniformVote);
                let op = if w == Wave::AnyTrue {
                    op::GroupNonUniformAny
                } else {
                    op::GroupNonUniformAll
                };
                self.op(op, t, &[scope, v[0]])
            }
            Wave::AllEqual => {
                self.e.capability(GroupNonUniformVote);
                let n = t.width().unwrap_or(1);
                if n == 1 {
                    return self.op(op::GroupNonUniformAllEqual, t, &[scope, v[0]]);
                }
                let mut parts = List::new();
                for k in 0..n {
                    let x = self.op(op::CompositeExtract, vector(s, 1), &[v[0], k]);
                    parts.push(self.op(op::GroupNonUniformAllEqual, bool_, &[scope, x]));
                }
                self.op(op::CompositeConstruct, t, &parts)
            }
            Wave::Ballot => {
                self.e.capability(GroupNonUniformBallot);
                let r = self.op(op::GroupNonUniformBallot, mask, &[scope, v[0]]);
                self.convert(r, mask, t)
            }
            Wave::PrefixCountTrue if v.len() > 1 => {
                self.e
                    .unsupported("counting the threads of a set in SPIR-V");
                0
            }
            Wave::CountTrue | Wave::PrefixCountTrue => {
                self.e.capability(GroupNonUniformBallot);
                let r = self.op(op::GroupNonUniformBallot, mask, &[scope, v[0]]);
                let how = if w == Wave::CountTrue {
                    group_operation::Reduce
                } else {
                    group_operation::ExclusiveScan
                };
                self.op(op::GroupNonUniformBallotBitCount, t, &[scope, how, r])
            }
            Wave::ReadFirst => {
                self.e.capability(GroupNonUniformBallot);
                self.op(op::GroupNonUniformBroadcastFirst, t, &[scope, v[0]])
            }
            // The number of the thread may differ between threads, which a broadcast does not allow.
            Wave::ReadLane | Wave::Shuffle => {
                self.e.capability(GroupNonUniformShuffle);
                self.op(op::GroupNonUniformShuffle, t, &[scope, v[0], v[1]])
            }
            Wave::Rotate => {
                self.e.capability(GroupNonUniformRotateKHR);
                let mut words = List::from([scope]);
                words.extend_from_slice(v);
                self.op(op::GroupNonUniformRotateKHR, t, &words)
            }
            Wave::Match => {
                self.e.capability(GroupNonUniformPartitionedEXT);
                let r = self.op(op::GroupNonUniformPartitionEXT, mask, &[v[0]]);
                self.convert(r, mask, t)
            }
            Wave::QuadReadX => self.swap(0, t, v[0]),
            Wave::QuadReadY => self.swap(1, t, v[0]),
            Wave::QuadReadDiagonal => self.swap(2, t, v[0]),
            Wave::QuadReadLane => {
                self.e.capability(GroupNonUniformQuad);
                // Until version 1.5 the number has to be a constant.
                if self.e.w.allows((1, 5)) {
                    self.e.need((1, 5), "reading a chosen thread of a quad");
                    return self.op(op::GroupNonUniformQuadBroadcast, t, &[scope, v[0], v[1]]);
                }
                self.quad_lane(t, v)
            }
            Wave::QuadAny | Wave::QuadAll => {
                let op = if w == Wave::QuadAny {
                    op::LogicalOr
                } else {
                    op::LogicalAnd
                };
                let x = self.swap(0, bool_, v[0]);
                let row = self.op(op, bool_, &[v[0], x]);
                let y = self.swap(1, bool_, row);
                self.op(op, bool_, &[row, y])
            }
            _ => self
                .e
                .internal(text!("the wave operation `{}` is not known", w.name())),
        }
    }
    /// The value of the thread beside, above or below, or across.
    fn swap(&mut self, direction: u32, t: Type, v: u32) -> u32 {
        self.e.capability(capability::GroupNonUniformQuad);
        let scope = self.e.scope(Scope::Subgroup);
        let direction = self.e.uint(direction);
        self.op(op::GroupNonUniformQuadSwap, t, &[scope, v, direction])
    }
    /// Reads the thread `v[1]` of the quad by reading all four and choosing.
    fn quad_lane(&mut self, t: Type, v: &[u32]) -> u32 {
        let scope = self.e.scope(Scope::Subgroup);
        let uint = Type::Scalar(Scalar::U32);
        let mut out = 0;
        for k in 0..4 {
            let n = self.e.uint(k);
            let x = self.op(op::GroupNonUniformQuadBroadcast, t, &[scope, v[0], n]);
            if k == 0 {
                out = x;
                continue;
            }
            let here = self.op(op::IEqual, like(uint, Scalar::Bool), &[v[1], n]);
            out = self.select(t, like(uint, Scalar::Bool), &[here, x, out]);
        }
        out
    }
}
