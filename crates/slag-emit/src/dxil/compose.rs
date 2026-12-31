//! Sends each instruction to the code that writes it, and builds and takes apart values.

use super::emit::{Emitter, Known};
use super::ir::{Pred, Value};
use super::table::op;
use crate::limits::refusal;
use slag_base::{List, text};
use slag_ir::*;

impl Emitter<'_> {
    pub fn instruction(&mut self, id: InstId) {
        if self.control(id) {
            return;
        }
        let i = &self.b.insts[id];
        let args = self.b.args(id);
        self.build.precise = i.is_precise();
        // Every instruction stands here by name, so that a new one cannot be forgotten.
        match i.op {
            Op::Var => {
                self.var(i);
                self.declare_variable(i);
            }
            Op::Shown => self.note_variable(i),
            Op::Tell => self.tell(args),
            Op::Load => {
                self.note_coherence(i, args[0]);
                self.load(i, args[0]);
            }
            Op::Store => {
                self.note_coherence(i, args[0]);
                self.store(i, args);
            }
            Op::StoreSwizzle => {
                self.note_coherence(i, args[0]);
                self.store_swizzle(i, args);
            }
            Op::FieldPtr => self.field_ptr(i, args),
            Op::ElemPtr => self.elem_ptr(i, args),
            Op::Atomic => {
                self.build.precise = false;
                self.atomic(i, args);
            }
            Op::NonUniform => {
                let v = self.leaves(args[0]);
                self.nonuniform.insert(v[0]);
                self.give(i, &v);
            }
            Op::Call => {
                self.internal(text!("a function is still called in a module for DXIL"));
            }
            Op::Printf | Op::Abort | Op::SubpassLoad | Op::Clock => {
                if let Some((what, help)) = refusal(i.op) {
                    self.exceeds(what.into(), help);
                }
            }
            Op::DebugBreak => {
                // Before that no shader could stop a debugger, and a program without one goes on.
                if self.minor >= 10 {
                    self.dx_call(op::DEBUG_BREAK, self.t.void, &[]);
                }
            }
            Op::Splat | Op::Cast | Op::Elem | Op::WithElem if self.is_matrix(i, args) => {
                self.matrix(i, args);
            }
            Op::CoopMatLoad | Op::CoopMatStore | Op::CoopMatMulAdd | Op::CoopMatLength => {
                self.matrix(i, args);
            }
            Op::Make
            | Op::Splat
            | Op::Field
            | Op::Elem
            | Op::WithField
            | Op::WithElem
            | Op::Swizzle
            | Op::WithSwizzle
            | Op::Select => self.compose(i, args),
            Op::ConstPtr
            | Op::BufPtr
            | Op::BytePtr
            | Op::BufLen
            | Op::BufCount
            | Op::BufAppend
            | Op::BufConsume
            | Op::BufLoadStatus
            | Op::ByteLoad
            | Op::ByteStore => self.buffer_op(i, args),
            Op::TexSample
            | Op::TexGather
            | Op::TexLoad
            | Op::TexStore
            | Op::TexSize
            | Op::TexLevels
            | Op::TexSamples
            | Op::TexLod
            | Op::TexSamplePosition
            | Op::TexAtomic => self.texture_op(i, args),
            Op::Attribute => self.attribute(i, args),
            Op::CoopMul | Op::CoopOuter | Op::CoopSum => self.linear_algebra(i, args),
            Op::EmitVertex | Op::EndStrip => self.stream_op(i, args),
            Op::Resident => {
                // `status_of` has explained the status already.
                let status = self.leaf(args[0]);
                let none = self.int(0);
                let v = self.cmp(Pred::Ne, status, none);
                self.give(i, &[v]);
            }
            Op::Barrier
            | Op::Wave
            | Op::Discard
            | Op::IsHelper
            | Op::TargetSamples
            | Op::SamplePosition => self.thread_op(i, args),
            Op::Cast
            | Op::BitCast
            | Op::Neg
            | Op::Add
            | Op::Sub
            | Op::Mul
            | Op::Div
            | Op::Rem
            | Op::BitNot
            | Op::BitAnd
            | Op::BitOr
            | Op::BitXor
            | Op::Shl
            | Op::Shr
            | Op::Not
            | Op::And
            | Op::Or
            | Op::Eq
            | Op::Ne
            | Op::Lt
            | Op::Le
            | Op::Gt
            | Op::Ge
            | Op::Any
            | Op::All
            | Op::Abs
            | Op::Sign
            | Op::Floor
            | Op::Ceil
            | Op::Round
            | Op::Trunc
            | Op::Frac
            | Op::Sqrt
            | Op::RSqrt
            | Op::Rcp
            | Op::Exp
            | Op::Exp2
            | Op::Exp10
            | Op::Log
            | Op::Log2
            | Op::Log10
            | Op::Sin
            | Op::Cos
            | Op::Tan
            | Op::Asin
            | Op::Acos
            | Op::Atan
            | Op::Sinh
            | Op::Cosh
            | Op::Tanh
            | Op::Asinh
            | Op::Acosh
            | Op::Atanh
            | Op::Degrees
            | Op::Radians
            | Op::Saturate
            | Op::IsNan
            | Op::IsInf
            | Op::IsFinite
            | Op::Pow
            | Op::Atan2
            | Op::Min
            | Op::Max
            | Op::Step
            | Op::Ldexp
            | Op::Clamp
            | Op::Mad
            | Op::Fma
            | Op::Lerp
            | Op::SmoothStep
            | Op::Modf
            | Op::Frexp
            | Op::Dot
            | Op::Cross
            | Op::Length
            | Op::Distance
            | Op::Normalize
            | Op::Reflect
            | Op::Refract
            | Op::FaceForward
            | Op::MatMul
            | Op::Transpose
            | Op::Determinant
            | Op::CountBits
            | Op::ReverseBits
            | Op::FirstBitHigh
            | Op::FirstBitLow
            | Op::BitFieldExtract
            | Op::BitFieldInsert
            | Op::F32ToF16
            | Op::F16ToF32
            | Op::MulWide
            | Op::Pack
            | Op::Unpack
            | Op::Ddx
            | Op::Ddy
            | Op::Fwidth => {
                if !self.arithmetic(i, args) {
                    self.unsupported(text!("'{}' of these types in DXIL", i.op.name()));
                }
            }
            Op::RayQuery => self.ray_query(id, i, args),
            Op::RayQueryGet => self.ray_query_get(i, args),
            Op::TraceRay | Op::CallShader | Op::ReportHit | Op::EndHit | Op::RayGet => {
                self.ray_stage(i, args);
            }
            Op::HitObject | Op::HitObjectGet | Op::ReorderThread => self.hit_object(i, args),
            Op::OutletPtr | Op::OutletSet | Op::MeshCounts | Op::DispatchMesh => {
                self.mesh_op(i, args);
            }
            Op::NodeRecord
            | Op::NodeCount
            | Op::NodeElem
            | Op::NodeIsValid
            | Op::NodeAllocate
            | Op::NodeIncrement
            | Op::NodeComplete
            | Op::MemoryBarrier => self.node_op(i, args),
            Op::Alloc
            | Op::PtrToInt
            | Op::IntToPtr
            | Op::PtrCast
            | Op::PtrOffset
            | Op::Inverse
            | Op::TexFeedback
            | Op::TexFootprint
            | Op::TexCombine
            | Op::TexPart
            | Op::Descriptor
            | Op::DescriptorHeap
            | Op::Interlock
            | Op::TessFactors
            | Op::Exchanged
            | Op::ResourceAt
            | Op::ResourceAs
            | Op::UniformLoad
            | Op::CoopLoad
            | Op::CoopStore
            | Op::Asm
            | Op::Native
            | Op::NativeRead
            | Op::StringHash => self.unsupported(text!("'{}' in DXIL", i.op.name())),
            // It names an extension or a version of another target. Text for the file has been refused before.
            Op::Header => {}
            // `control` has done the first ones, the target has no matrices for the last ones, and expansion and the passes replace the others.
            Op::Block
            | Op::Loop
            | Op::If
            | Op::Switch
            | Op::Break
            | Op::Continue
            | Op::Next
            | Op::Fallthrough
            | Op::Return
            | Op::Unreachable
            | Op::MakeDyn
            | Op::TanhSlope
            | Op::OpenDyn
            | Op::IsDyn
            | Op::AsType
            | Op::CreateDyn
            | Op::Reinterpret
            | Op::Expand
            | Op::Each
            | Op::Take
            | Op::SystemValue
            | Op::BufStride
            | Op::CoopMatTranspose
            | Op::CoopMatReduce
            | Op::CoopMatMap
            | Op::CoopMatElem
            | Op::CoopMatPlace
            | Op::TensorNew
            | Op::TensorSet
            | Op::TensorLoad
            | Op::TensorDecode
            | Op::TensorStore
            | Op::TensorPlace => {
                self.internal(text!(
                    "'{}' is in the code of a module for DXIL",
                    i.op.name()
                ));
            }
        }
        self.build.precise = false;
        if self.has_failed() {
            return;
        }
        if let Some(r) = i.results.first()
            && self.known(Val::value(r)).is_none()
        {
            self.internal(text!("'{}' gives nothing in DXIL", i.op.name()));
        }
    }
    /// Memory that other threads look at is marked at the resource, not at the access.
    fn note_coherence(&mut self, i: &Inst, address: Val) {
        if i.flags & flags::COHERENT != 0
            && let Some(super::memory::Place::Buffer { buffer, .. }) = self.place(address)
        {
            self.record_mut(&buffer).coherent = true;
        }
    }
    fn compose(&mut self, i: &Inst, args: &[Val]) {
        let out = match i.op {
            Op::Make => {
                let mut out = List::new();
                for &a in args {
                    out.append(&mut self.leaves(a));
                }
                out
            }
            Op::Splat => {
                let one = self.leaves(args[0]);
                let n = i
                    .results
                    .first()
                    .map_or(0, |r| self.leaf_count(self.b.values[r]));
                if n > super::emit::MAX_LEAVES {
                    self.unsupported("values with so many numbers in DXIL");
                    return;
                }
                one.iter().copied().cycle().take(n as usize).collect()
            }
            Op::Field if let Some(p) = self.packed(args[0]) => {
                let part = p.field(self.int(i.data));
                self.give_packed(i, part);
                return;
            }
            Op::Field => {
                let all = self.leaves(args[0]);
                let (at, n) = self.field_range(args[0], i.data);
                all.get(at..at + n).unwrap_or(&[]).into()
            }
            Op::WithField => {
                let mut all = self.leaves(args[0]);
                let (at, _) = self.field_range(args[0], i.data);
                let part = self.leaves(args[1]);
                put(&mut all, at, &part);
                all
            }
            Op::Elem => {
                let index = self.index(args[1]);
                if let Some(mut p) = self.packed(args[0]) {
                    self.step_packed(&mut p, self.ty(args[0]), index);
                    self.give_packed(i, p);
                    return;
                }
                if !self.is_constant(index)
                    && let Some(point) = self.point(args[0], index)
                {
                    self.give(i, &point);
                    return;
                }
                let all = self.leaves(args[0]);
                let len = self.length(args[0]);
                self.choose(args[0].as_value(), &all, len, index)
            }
            Op::WithElem => {
                let mut all = self.leaves(args[0]);
                let index = self.index(args[1]);
                let part = self.leaves(args[2]);
                if let Some(n) = self.out.as_int(index) {
                    put(&mut all, n as usize * part.len(), &part);
                } else {
                    for n in 0..self.length(args[0]) {
                        let number = self.int(n as u32);
                        let hit = self.cmp(super::ir::Pred::Eq, index, number);
                        for (k, &new) in part.iter().enumerate() {
                            let at = n * part.len() + k;
                            all[at] = self.select(hit, new, all[at]);
                        }
                    }
                }
                all
            }
            Op::Swizzle => {
                let all = self.leaves(args[0]);
                Swizzle(i.data)
                    .iter()
                    .filter_map(|c| all.get(c as usize).copied())
                    .collect()
            }
            Op::WithSwizzle => {
                let mut all = self.leaves(args[0]);
                let part = self.leaves(args[1]);
                for (c, v) in Swizzle(i.data).iter().zip(part) {
                    put(&mut all, c as usize, &[v]);
                }
                all
            }
            Op::Select => {
                let conds = self.leaves(args[0]);
                if self.leaf_count(self.type_id(args[1])) == 0 {
                    self.unsupported("a choice between addresses in DXIL");
                    return;
                }
                let (a, b) = (self.leaves(args[1]), self.leaves(args[2]));
                let mut out = List::new();
                for (k, (&a, &b)) in a.iter().zip(&b).enumerate() {
                    let c = conds.get(k).or(conds.first()).copied().unwrap_or(a);
                    out.push(self.select(c, a, b));
                }
                out
            }
            _ => return,
        };
        self.give(i, &out);
    }
    /// A part of a payload, which is not read before somebody needs it.
    fn give_packed(&mut self, i: &Inst, p: super::mesh::Packed) {
        if let Some(r) = i.results.first() {
            self.set(
                r,
                super::emit::Known::Place(super::memory::Place::Packed(p)),
            );
        }
    }
    /// Where the scalars of a field are among those of the struct.
    fn field_range(&self, v: Val, field: u32) -> (usize, usize) {
        let Type::Struct(s) = self.ty(v) else {
            return (0, 0);
        };
        let fields = &self.m.structs[s].fields;
        let at = fields[..field as usize]
            .iter()
            .map(|f| self.leaf_count(f.ty) as usize)
            .sum();
        (at, self.leaf_count(fields[field as usize].ty) as usize)
    }
    /// How many parts an index can choose from.
    fn length(&self, v: Val) -> usize {
        match self.ty(v) {
            Type::Array { len, .. } => len as usize,
            Type::Vector(_, n) => n as usize,
            Type::Matrix { rows, .. } => rows as usize,
            _ => 1,
        }
    }
    /// The type of the first result.
    pub fn result_type(&self, i: &Inst) -> Type {
        i.results
            .first()
            .map_or(Type::Void, |r| self.m.ty(self.b.values[r]))
    }
    /// The handle of a resource that an instruction works on.
    pub fn handle_of(&mut self, v: Option<&Val>) -> Option<super::resource::Handle> {
        if let Some(&v) = v
            && let Some(&Known::Handle(h)) = self.known(v)
        {
            return Some(h);
        }
        self.internal(text!("an operand that should be a resource is not one"));
        None
    }
}

/// Replaces scalars from `at` on.
fn put(all: &mut [Value], at: usize, part: &[Value]) {
    if let Some(to) = all.get_mut(at..at.saturating_add(part.len())) {
        to.copy_from_slice(part);
    }
}
