//! Numbers: arithmetic, mathematics, conversions, and building values from parts.

use super::emit::TOO_LONG;
use super::func::Body;
use super::names::{capability, glsl, op, storage_class};
use super::types::{like, vector};
use slag_base::{List, text};
use slag_ir::*;

const GLSL: &str = "GLSL.std.450";

/// The instruction that does the same as one of the IR for operands with these components, if there is a single one.
pub fn simple(op: Op, s: Scalar) -> Option<u16> {
    let (float, signed) = (s.is_float(), s.is_signed());
    // The number of the instruction for floats, for signed and for unsigned integers.
    let pick = |f: u16, i: u16, u: u16| {
        if float {
            f
        } else if signed {
            i
        } else {
            u
        }
    };
    Some(match op {
        Op::Neg => pick(op::FNegate, op::SNegate, op::SNegate),
        Op::Add => pick(op::FAdd, op::IAdd, op::IAdd),
        Op::Sub => pick(op::FSub, op::ISub, op::ISub),
        Op::Mul => pick(op::FMul, op::IMul, op::IMul),
        Op::Div => pick(op::FDiv, op::SDiv, op::UDiv),
        Op::Rem => pick(op::FRem, op::SRem, op::UMod),
        Op::BitNot => op::Not,
        Op::BitAnd => op::BitwiseAnd,
        Op::BitOr => op::BitwiseOr,
        Op::BitXor => op::BitwiseXor,
        Op::Shl => op::ShiftLeftLogical,
        Op::Shr if !float => pick(0, op::ShiftRightArithmetic, op::ShiftRightLogical),
        Op::Not => op::LogicalNot,
        Op::And => op::LogicalAnd,
        Op::Or => op::LogicalOr,
        Op::Eq if s == Scalar::Bool => op::LogicalEqual,
        Op::Ne if s == Scalar::Bool => op::LogicalNotEqual,
        Op::Eq => pick(op::FOrdEqual, op::IEqual, op::IEqual),
        Op::Ne => pick(op::FUnordNotEqual, op::INotEqual, op::INotEqual),
        Op::Lt => pick(op::FOrdLessThan, op::SLessThan, op::ULessThan),
        Op::Le => pick(
            op::FOrdLessThanEqual,
            op::SLessThanEqual,
            op::ULessThanEqual,
        ),
        Op::Gt => pick(op::FOrdGreaterThan, op::SGreaterThan, op::UGreaterThan),
        Op::Ge => pick(
            op::FOrdGreaterThanEqual,
            op::SGreaterThanEqual,
            op::UGreaterThanEqual,
        ),
        Op::IsNan => op::IsNan,
        Op::IsInf => op::IsInf,
        _ => return None,
    })
}

impl Body<'_, '_> {
    /// Calls a function of the extended instruction set for shaders.
    pub fn glsl(&mut self, function: u32, ty: Type, args: &[u32]) -> u32 {
        let mut words = List::from([self.e.w.set(GLSL), function]);
        words.extend_from_slice(args);
        self.op(op::ExtInst, ty, &words)
    }
    fn number(&mut self, t: Type, x: f64) -> u32 {
        let s = t.scalar().unwrap_or(Scalar::F32);
        self.e.repeat(t, s.float_bits(x))
    }
    pub fn integer(&mut self, t: Type, n: i64) -> u32 {
        let s = t.scalar().unwrap_or(Scalar::U32);
        self.e.repeat(t, s.wrap(n as u64))
    }
    /// The same scalar in every component.
    fn splat(&mut self, v: u32, t: Type) -> u32 {
        match t {
            Type::Vector(_, n) => self.op(op::CompositeConstruct, t, &[v; 4][..n as usize]),
            Type::CoopVec { .. } => {
                self.e.capability(capability::ReplicatedCompositesEXT);
                self.op(op::CompositeConstructReplicateEXT, t, &[v])
            }
            Type::CoopMat { .. } => self.op(op::CompositeConstruct, t, &[v]),
            _ => v,
        }
    }
    /// The first `n` components of a vector, filled up with zeros if there are not so many.
    pub fn resize(&mut self, v: u32, t: Type, n: u32) -> u32 {
        let (Some(s), Some(have)) = (t.scalar(), t.width()) else {
            return v;
        };
        if n == have {
            v
        } else if n == 1 {
            self.op(op::CompositeExtract, vector(s, 1), &[v, 0])
        } else if n < have {
            let words = [v, v, 0, 1, 2, 3];
            self.op(op::VectorShuffle, vector(s, n), &words[..2 + n as usize])
        } else {
            let zero = self.e.number(s, 0);
            let mut words = List::from([v]);
            words.resize(1 + (n - have) as usize, zero);
            self.op(op::CompositeConstruct, vector(s, n), &words)
        }
    }

    pub fn arithmetic(&mut self, i: &Inst, args: &[Val]) {
        let Some(result) = i.results.first() else {
            return;
        };
        let t = self.e.m.ty(self.b.values[result]);
        let first = args.first().map_or(Type::Void, |&a| self.type_of(a));
        let ids = match i.op {
            Op::PtrOffset | Op::PtrCast | Op::PtrToInt => {
                args.iter().map(|&a| self.id_of(a)).collect()
            }
            _ => self.ids(args),
        };
        let id = match i.op {
            Op::Make => self.make(t, &ids),
            Op::Splat => match t {
                Type::Matrix {
                    scalar, rows, cols, ..
                } => {
                    let row = self.splat(ids[0], vector(scalar, cols as u32));
                    self.op(op::CompositeConstruct, t, &[row; 4][..rows as usize])
                }
                Type::Array { len, .. } => {
                    if self.is_too_long(len) {
                        return;
                    }
                    let one = self.as_element(t, ids[0]);
                    let mut words = List::new();
                    words.resize(len as usize, one);
                    self.op(op::CompositeConstruct, t, &words)
                }
                _ => self.splat(ids[0], t),
            },
            Op::Field => {
                let id = self.op(op::CompositeExtract, t, &[ids[0], i.data]);
                self.taken_out(id, t)
            }
            Op::WithField => self.op(op::CompositeInsert, t, &[ids[1], ids[0], i.data]),
            Op::Elem => {
                let id = self.elem(t, first, args, &ids);
                self.taken_out(id, t)
            }
            Op::WithElem => self.with_elem(t, args, &ids),
            Op::Swizzle => {
                let s = Swizzle(i.data);
                match (first, s.len()) {
                    (Type::Scalar(_), 1) => ids[0],
                    (Type::Scalar(_), _) => self.splat(ids[0], t),
                    (_, 1) => self.op(op::CompositeExtract, t, &[ids[0], s.get(0)]),
                    _ => {
                        let mut words = List::from([ids[0], ids[0]]);
                        words.extend(s.iter());
                        self.op(op::VectorShuffle, t, &words)
                    }
                }
            }
            Op::WithSwizzle => {
                let s = Swizzle(i.data);
                if s.len() == 1 {
                    self.op(op::CompositeInsert, t, &[ids[1], ids[0], s.get(0)])
                } else {
                    let n = t.width().unwrap_or(1);
                    let mut words = List::from([ids[0], ids[1]]);
                    words.extend((0..n).map(|c| {
                        let at = s.iter().position(|m| m == c);
                        at.map_or(c, |k| n + k as u32)
                    }));
                    self.op(op::VectorShuffle, t, &words)
                }
            }
            Op::BitCast => self.bit_cast(ids[0], first, t),
            Op::PtrToInt => {
                let at = self.whole_address(ids[0], first);
                self.op(op::ConvertPtrToU, t, &[at])
            }
            Op::IntToPtr => self.op(op::ConvertUToPtr, t, &ids),
            // A pointer to `void` has the type of a pointer to `uint` here.
            Op::PtrCast if self.e.ty(t) == self.e.ty(first) => ids[0],
            Op::PtrCast => {
                let at = self.whole_address(ids[0], first);
                self.op(op::Bitcast, t, &[at])
            }
            Op::PtrOffset => {
                let index = self.index(args[1]);
                self.step(t, ids[0], index)
            }
            Op::Select => {
                let ids = [
                    ids[0],
                    self.copied(args[1], ids[1]),
                    self.copied(args[2], ids[2]),
                ];
                self.select(t, first, &ids)
            }
            Op::Any | Op::All => match first {
                Type::Vector(..) => {
                    let op = if i.op == Op::Any { op::Any } else { op::All };
                    self.op(op, t, &ids)
                }
                _ => ids[0],
            },
            Op::Dot => self.dot(t, first, &ids),
            Op::Cross => self.glsl(glsl::Cross, t, &ids),
            Op::Length => self.glsl(glsl::Length, t, &ids),
            Op::Distance => self.glsl(glsl::Distance, t, &ids),
            Op::Normalize => self.glsl(glsl::Normalize, t, &ids),
            Op::Reflect => self.glsl(glsl::Reflect, t, &ids),
            Op::Refract => self.glsl(glsl::Refract, t, &ids),
            Op::FaceForward => self.glsl(glsl::FaceForward, t, &ids),
            Op::MatMul => {
                // Rows of the source are columns here, so the operands change places.
                let op = match (first, self.type_of(args[1])) {
                    (Type::Matrix { .. }, Type::Matrix { .. }) => op::MatrixTimesMatrix,
                    (Type::Matrix { .. }, _) => op::VectorTimesMatrix,
                    _ => op::MatrixTimesVector,
                };
                self.op(op, t, &[ids[1], ids[0]])
            }
            Op::Transpose => self.op(op::Transpose, t, &ids),
            Op::Determinant => self.glsl(glsl::Determinant, t, &ids),
            Op::Inverse => self.glsl(glsl::MatrixInverse, t, &ids),
            Op::Modf | Op::Frexp | Op::MulWide => return self.two_results(i, first, &ids),
            Op::Pack => self.pack(Packing::from_bits(i.data), first, t, ids[0]),
            Op::Unpack => self.unpack(Packing::from_bits(i.data), t, ids[0]),
            Op::NonUniform => {
                let id = self.op(op::CopyObject, t, &ids);
                self.mark_nonuniform(id);
                id
            }
            Op::Shl | Op::Shr => {
                // SPIR-V leaves counts of the width and more undefined.
                let bits = first.scalar().map_or(32, Scalar::bits);
                let known = self.const_int(args[1]).is_some_and(|n| n < bits as u64);
                let mut ids = ids;
                if !known {
                    let mask = self.integer(first, bits as i64 - 1);
                    ids[1] = self.op(op::BitwiseAnd, first, &[ids[1], mask]);
                }
                self.scalar_op(i, first, t, &ids)
            }
            _ => self.by_rows(i, args, t, &ids),
        };
        self.set(i, 0, id);
    }
    /// SPIR-V has few instructions for whole matrices, so the others are applied to each row.
    fn by_rows(&mut self, i: &Inst, args: &[Val], t: Type, ids: &[u32]) -> u32 {
        let first = self.type_of(args[0]);
        let Type::Matrix {
            scalar, rows, cols, ..
        } = first
        else {
            return self.scalar_op(i, first, t, ids);
        };
        let row = vector(scalar, cols as u32);
        let Some(to) = t.scalar().filter(|s| s.is_float()) else {
            return self.e.internal(text!(
                "`{}` gives a matrix that is not made of floats",
                i.op.name()
            ));
        };
        let mut out = List::new();
        for r in 0..rows as u32 {
            let mut parts = List::new();
            for (&v, &a) in ids.iter().zip(args) {
                let s = self.type_of(a).scalar().unwrap_or(scalar);
                parts.push(self.op(op::CompositeExtract, like(row, s), &[v, r]));
            }
            out.push(self.scalar_op(i, row, like(row, to), &parts));
        }
        self.op(op::CompositeConstruct, t, &out)
    }
    /// An elementwise instruction on scalars or vectors. `a` is the type of the first operand.
    fn scalar_op(&mut self, i: &Inst, a: Type, t: Type, v: &[u32]) -> u32 {
        let s = a.scalar().unwrap_or(Scalar::F32);
        let (float, signed) = (s.is_float(), s.is_signed());
        if let Some(simple) = simple(i.op, s) {
            return self.op(simple, t, v);
        }
        let pick = |f: u32, i: u32, u: u32| {
            if float {
                f
            } else if signed {
                i
            } else {
                u
            }
        };
        let function = match i.op {
            Op::Abs => pick(glsl::FAbs, glsl::SAbs, glsl::SAbs),
            Op::Sign => pick(glsl::FSign, glsl::SSign, glsl::SSign),
            Op::Floor => glsl::Floor,
            Op::Ceil => glsl::Ceil,
            Op::Round => glsl::RoundEven,
            Op::Trunc => glsl::Trunc,
            Op::Frac => glsl::Fract,
            Op::Sqrt => glsl::Sqrt,
            Op::RSqrt => glsl::InverseSqrt,
            Op::Exp => glsl::Exp,
            Op::Exp2 => glsl::Exp2,
            Op::Log => glsl::Log,
            Op::Log2 => glsl::Log2,
            Op::Sin => glsl::Sin,
            Op::Cos => glsl::Cos,
            Op::Tan => glsl::Tan,
            Op::Asin => glsl::Asin,
            Op::Acos => glsl::Acos,
            Op::Atan => glsl::Atan,
            Op::Sinh => glsl::Sinh,
            Op::Cosh => glsl::Cosh,
            Op::Tanh => glsl::Tanh,
            Op::Asinh => glsl::Asinh,
            Op::Acosh => glsl::Acosh,
            Op::Atanh => glsl::Atanh,
            Op::Degrees => glsl::Degrees,
            Op::Radians => glsl::Radians,
            Op::Pow => glsl::Pow,
            Op::Atan2 => glsl::Atan2,
            // With one NaN these give the other operand, as Direct3D does.
            Op::Min => pick(glsl::NMin, glsl::SMin, glsl::UMin),
            Op::Max => pick(glsl::NMax, glsl::SMax, glsl::UMax),
            Op::Clamp => pick(glsl::FClamp, glsl::SClamp, glsl::UClamp),
            Op::Step => glsl::Step,
            Op::SmoothStep => glsl::SmoothStep,
            Op::Lerp => glsl::FMix,
            Op::Fma => glsl::Fma,
            Op::Mad if float => glsl::Fma,
            _ => 0,
        };
        if function != 0 {
            if s == Scalar::F64 && !has_double(function) {
                self.e
                    .unsupported(format_args!("`{}` of double in SPIR-V", i.op.name()));
                return 0;
            }
            return self.glsl(function, t, v);
        }
        match i.op {
            Op::Cast => self.convert(v[0], a, t),
            Op::Mad => {
                let p = self.op(op::IMul, t, &v[..2]);
                self.op(op::IAdd, t, &[p, v[2]])
            }
            Op::Rcp => {
                let one = self.number(t, 1.0);
                self.op(op::FDiv, t, &[one, v[0]])
            }
            Op::Saturate => {
                let (zero, one) = (self.number(t, 0.0), self.number(t, 1.0));
                self.glsl(glsl::FClamp, t, &[v[0], zero, one])
            }
            Op::Exp10 | Op::Log10 if s == Scalar::F64 => {
                self.e
                    .unsupported(format_args!("`{}` of double in SPIR-V", i.op.name()));
                0
            }
            Op::Exp10 => {
                let k = self.number(t, core::f64::consts::LN_10);
                let x = self.op(op::FMul, t, &[v[0], k]);
                self.glsl(glsl::Exp, t, &[x])
            }
            Op::Log10 => {
                let x = self.glsl(glsl::Log, t, v);
                let k = self.number(t, core::f64::consts::LOG10_E);
                self.op(op::FMul, t, &[x, k])
            }
            Op::IsFinite => {
                let nan = self.op(op::IsNan, t, v);
                let inf = self.op(op::IsInf, t, v);
                let either = self.op(op::LogicalOr, t, &[nan, inf]);
                self.op(op::LogicalNot, t, &[either])
            }
            Op::Ldexp => {
                let e = self.type_of(self.b.args.slice(i.args)[1]);
                if e.is_float() {
                    if e.scalar() == Some(Scalar::F64) {
                        self.e.unsupported("`ldexp` of double in SPIR-V");
                        return 0;
                    }
                    let p = self.glsl(glsl::Exp2, like(t, e.scalar().unwrap_or(s)), &v[1..]);
                    let p = self.convert(p, like(t, e.scalar().unwrap_or(s)), t);
                    return self.op(op::FMul, t, &[v[0], p]);
                }
                let from = like(t, e.scalar().unwrap_or(Scalar::I32));
                let e = self.convert(v[1], from, like(t, Scalar::I32));
                self.glsl(glsl::Ldexp, t, &[v[0], e])
            }
            Op::Ddx | Op::Ddy | Op::Fwidth => self.difference(i, t, v[0]),
            Op::CountBits | Op::ReverseBits | Op::FirstBitHigh | Op::FirstBitLow => {
                self.bits(i.op, a, t, v[0])
            }
            Op::BitFieldExtract => self.extract_bits(a, v),
            Op::BitFieldInsert => self.insert_bits(a, v),
            Op::F32ToF16 | Op::F16ToF32 => self.half(i.op, a, t, v[0]),
            _ => {
                self.e
                    .unsupported(format_args!("`{}` in SPIR-V", i.op.name()));
                0
            }
        }
    }
    fn difference(&mut self, i: &Inst, t: Type, v: u32) -> u32 {
        let p = Precision::from_bits(i.data);
        if p != Precision::Any {
            self.e.capability(capability::DerivativeControl);
        }
        let op = match (i.op, p) {
            (Op::Ddx, Precision::Any) => op::DPdx,
            (Op::Ddx, Precision::Coarse) => op::DPdxCoarse,
            (Op::Ddx, Precision::Fine) => op::DPdxFine,
            (Op::Ddy, Precision::Any) => op::DPdy,
            (Op::Ddy, Precision::Coarse) => op::DPdyCoarse,
            (Op::Ddy, Precision::Fine) => op::DPdyFine,
            (_, Precision::Any) => op::Fwidth,
            (_, Precision::Coarse) => op::FwidthCoarse,
            (_, Precision::Fine) => op::FwidthFine,
        };
        // Only 32-bit floats have differences.
        let wide = like(t, Scalar::F32);
        let v = self.convert(v, t, wide);
        let r = self.op(op, wide, &[v]);
        self.convert(r, wide, t)
    }

    // Conversions.

    /// Converts numbers between types of one shape.
    pub fn convert(&mut self, v: u32, from: Type, to: Type) -> u32 {
        let (Some(a), Some(b)) = (from.scalar(), to.scalar()) else {
            return self
                .e
                .internal(text!("a conversion of something without numbers"));
        };
        let (v, from) = self.convert_use(v, from, to);
        if a == b {
            return v;
        }
        if b == Scalar::Bool {
            let zero = self.e.repeat(from, 0);
            let op = if a.is_float() {
                op::FUnordNotEqual
            } else {
                op::INotEqual
            };
            return self.op(op, to, &[v, zero]);
        }
        if a == Scalar::Bool {
            let one = if b.is_float() {
                self.number(to, 1.0)
            } else {
                self.integer(to, 1)
            };
            let zero = self.e.repeat(to, 0);
            return self.op(op::Select, to, &[v, one, zero]);
        }
        match (a.is_float(), b.is_float()) {
            (true, true) => self.op(op::FConvert, to, &[v]),
            (true, false) if b.is_signed() => self.op(op::ConvertFToS, to, &[v]),
            (true, false) => self.op(op::ConvertFToU, to, &[v]),
            (false, true) if a.is_signed() => self.op(op::ConvertSToF, to, &[v]),
            (false, true) => self.op(op::ConvertUToF, to, &[v]),
            _ if a.bits() == b.bits() => self.op(op::Bitcast, to, &[v]),
            _ if a.is_signed() => self.op(op::SConvert, to, &[v]),
            _ => {
                // The result of this conversion has to be unsigned.
                let unsigned = like(to, b.unsigned());
                let v = self.op(op::UConvert, unsigned, &[v]);
                self.convert(v, unsigned, to)
            }
        }
    }
    pub fn bit_cast(&mut self, v: u32, from: Type, to: Type) -> u32 {
        if from == to {
            return v;
        }
        self.op(op::Bitcast, to, &[v])
    }

    // Parts.

    pub fn make(&mut self, t: Type, ids: &[u32]) -> u32 {
        // A vector made of one operand is that operand.
        if let (Type::Vector(..) | Type::Scalar(_), [one]) = (t, ids) {
            return *one;
        }
        let ids: List<u32> = ids.iter().map(|&id| self.as_element(t, id)).collect();
        self.op(op::CompositeConstruct, t, &ids)
    }
    /// A value as an element of an array.
    fn as_element(&mut self, of: Type, id: u32) -> u32 {
        match of {
            Type::Array { elem, .. } | Type::LateArray { elem, .. } if self.e.has_cells(of) => {
                let cell = self.e.cell(elem);
                self.op_as(op::CompositeConstruct, cell, &[id])
            }
            _ => id,
        }
    }
    /// The element of an array with a number that is known, as the program sees it.
    pub fn part(&mut self, t: Type, of: Type, id: u32, n: u32) -> u32 {
        let words = [id, n, 0];
        let len = 2 + usize::from(self.e.has_cells(of));
        self.op(op::CompositeExtract, t, &words[..len])
    }
    /// Whether an instruction with an operand for each element would not fit its format. The module is refused then.
    pub fn is_too_long(&mut self, len: u32) -> bool {
        let too_long = len > u16::MAX as u32;
        if too_long {
            self.e.unsupported(TOO_LONG);
        }
        too_long
    }
    /// How many elements a value has.
    fn len(&self, t: Type) -> u64 {
        match t {
            Type::Vector(_, n) => n as u64,
            Type::Matrix { rows, .. } => rows as u64,
            Type::Array { len, .. } | Type::CoopVec { len, .. } => len as u64,
            // Only the host can say that there is no such element, and only the device how many a thread has.
            Type::LateArray { .. } | Type::CoopMat { .. } => u64::MAX,
            _ => 0,
        }
    }
    fn elem(&mut self, t: Type, of: Type, args: &[Val], ids: &[u32]) -> u32 {
        if let Some(n) = self.const_int(args[1]) {
            if n >= self.len(of) {
                return self.e.undefined(t);
            }
            return self.part(t, of, ids[0], n as u32);
        }
        if let Type::Vector(..) = of {
            return self.op(op::VectorExtractDynamic, t, ids);
        }
        let ty = self.e.ty(of);
        // A constant with addresses is made in the function, so no variable of the module can hold it from the start.
        let has_address = match of {
            Type::Array { elem, .. } | Type::LateArray { elem, .. } => self.e.has_address(elem),
            _ => false,
        };
        let (base, class) = if args[0].is_const() && !has_address {
            let id = self.e.constant_variable(ids[0], ty);
            self.touch(id, storage_class::Private);
            (id, storage_class::Private)
        } else {
            let (id, all) = (self.temporary(ty), self.copied(args[0], ids[0]));
            self.stmt(op::Store, &[id, all]);
            (id, storage_class::Function)
        };
        let part = self.e.ty(t);
        let way = self.way_to(of, ids[1]);
        let p = self.chain(base, class, part, &way, false);
        self.op(op::Load, t, &[p])
    }
    fn with_elem(&mut self, t: Type, args: &[Val], ids: &[u32]) -> u32 {
        if let Some(n) = self.const_int(args[1]) {
            if n >= self.len(t) {
                return ids[0];
            }
            let new = self.as_element(t, ids[2]);
            return self.op(op::CompositeInsert, t, &[new, ids[0], n as u32]);
        }
        if let Type::Vector(..) = t {
            return self.op(op::VectorInsertDynamic, t, &[ids[0], ids[2], ids[1]]);
        }
        let ty = self.e.ty(t);
        let (var, all) = (self.temporary(ty), self.copied(args[0], ids[0]));
        self.stmt(op::Store, &[var, all]);
        let part = self.type_of(args[2]);
        let part = self.e.ty(part);
        let way = self.way_to(t, ids[1]);
        let p = self.chain(var, storage_class::Function, part, &way, false);
        self.stmt(op::Store, &[p, ids[2]]);
        self.op(op::Load, t, &[var])
    }
    pub fn select(&mut self, t: Type, condition: Type, ids: &[u32]) -> u32 {
        match t {
            Type::Vector(_, n) if condition.width() == Some(1) => {
                // Before version 1.4 the condition has to have the shape of the operands.
                let c = self.splat(ids[0], vector(Scalar::Bool, n as u32));
                self.op(op::Select, t, &[c, ids[1], ids[2]])
            }
            Type::Scalar(_) | Type::Vector(..) => self.op(op::Select, t, ids),
            _ => self.choose(t, ids),
        }
    }
    fn dot(&mut self, t: Type, of: Type, ids: &[u32]) -> u32 {
        let (mul, add) = if t.is_float() {
            (op::FMul, op::FAdd)
        } else {
            (op::IMul, op::IAdd)
        };
        let Type::Vector(_, n) = of else {
            return self.op(mul, t, ids);
        };
        if t.is_float() {
            return self.op(op::Dot, t, ids);
        }
        let products = self.op(mul, of, ids);
        let mut sum = self.op(op::CompositeExtract, t, &[products, 0]);
        for k in 1..n as u32 {
            let p = self.op(op::CompositeExtract, t, &[products, k]);
            sum = self.op(add, t, &[sum, p]);
        }
        sum
    }
    fn two_results(&mut self, i: &Inst, a: Type, ids: &[u32]) {
        let types: List<Type> = i
            .results
            .iter()
            .map(|v| self.e.m.ty(self.b.values[v]))
            .collect();
        let parts: List<u32> = types.iter().map(|&t| self.e.ty(t)).collect();
        if a.width().is_none() {
            self.e
                .unsupported(format_args!("`{}` of a matrix in SPIR-V", i.op.name()));
            return;
        }
        let pair = self.e.w.declare(op::TypeStruct, None, &parts);
        let both = match i.op {
            Op::MulWide => {
                let signed = a.scalar().is_some_and(Scalar::is_signed);
                let op = if signed {
                    op::SMulExtended
                } else {
                    op::UMulExtended
                };
                self.op_as(op, pair, ids)
            }
            _ => {
                let function = if i.op == Op::Modf {
                    glsl::ModfStruct
                } else {
                    glsl::FrexpStruct
                };
                let words = [self.e.w.set(GLSL), function, ids[0]];
                self.op_as(op::ExtInst, pair, &words)
            }
        };
        for (n, &t) in types.iter().enumerate() {
            let id = self.op(op::CompositeExtract, t, &[both, n as u32]);
            self.set(i, n, id);
        }
    }

    // Bits.

    /// Instructions on bits exist only for 32-bit integers. Others are put together from those.
    fn bits(&mut self, op: Op, a: Type, t: Type, v: u32) -> u32 {
        let s = a.scalar().unwrap_or(Scalar::U32);
        let wide = like(
            a,
            if s.is_signed() {
                Scalar::I32
            } else {
                Scalar::U32
            },
        );
        let bits = s.bits();
        if bits == 64 {
            return self.bits_of_64(op, a, t, v);
        }
        let v = self.convert(v, a, wide);
        let r = match op {
            Op::CountBits => {
                // The sign of a narrow number would count as well.
                let v = if bits < 32 && s.is_signed() {
                    let mask = self.integer(wide, (1 << bits) - 1);
                    self.op(op::BitwiseAnd, wide, &[v, mask])
                } else {
                    v
                };
                self.op(op::BitCount, wide, &[v])
            }
            Op::ReverseBits => {
                let r = self.op(op::BitReverse, wide, &[v]);
                if bits < 32 {
                    let n = self.integer(wide, 32 - bits as i64);
                    self.op(op::ShiftRightLogical, wide, &[r, n])
                } else {
                    r
                }
            }
            Op::FirstBitHigh if s.is_signed() => self.glsl(glsl::FindSMsb, wide, &[v]),
            Op::FirstBitHigh => self.glsl(glsl::FindUMsb, wide, &[v]),
            _ => self.glsl(glsl::FindILsb, wide, &[v]),
        };
        self.convert(r, wide, t)
    }
    fn bits_of_64(&mut self, op: Op, a: Type, t: Type, v: u32) -> u32 {
        let signed = a.scalar().is_some_and(Scalar::is_signed);
        let long = like(a, Scalar::U64);
        let half = like(a, Scalar::U32);
        let flag = like(a, Scalar::Bool);
        let v = self.convert(v, a, long);
        let low = self.op(op::UConvert, half, &[v]);
        let n = self.integer(long, 32);
        let high = self.op(op::ShiftRightLogical, long, &[v, n]);
        let high = self.op(op::UConvert, half, &[high]);
        let r = match op {
            Op::CountBits => {
                let l = self.op(op::BitCount, half, &[low]);
                let h = self.op(op::BitCount, half, &[high]);
                self.op(op::IAdd, half, &[l, h])
            }
            Op::ReverseBits => {
                let l = self.op(op::BitReverse, half, &[low]);
                let h = self.op(op::BitReverse, half, &[high]);
                let l = self.op(op::UConvert, long, &[l]);
                let h = self.op(op::UConvert, long, &[h]);
                let l = self.op(op::ShiftLeftLogical, long, &[l, n]);
                let r = self.op(op::BitwiseOr, long, &[l, h]);
                return self.convert(r, long, t);
            }
            _ => {
                // The half that decides, how far it is from the lowest bit, and the other half.
                let (low, high) = if op == Op::FirstBitHigh && signed {
                    // For negative numbers the highest clear bit counts, so they are turned around.
                    let sign = self.integer(half, 31);
                    let int = like(a, Scalar::I32);
                    let h = self.op(op::Bitcast, int, &[high]);
                    let m = self.op(op::ShiftRightArithmetic, int, &[h, sign]);
                    let m = self.op(op::Bitcast, half, &[m]);
                    let l = self.op(op::BitwiseXor, half, &[low, m]);
                    (l, self.op(op::BitwiseXor, half, &[high, m]))
                } else {
                    (low, high)
                };
                let function = if op == Op::FirstBitHigh {
                    glsl::FindUMsb
                } else {
                    glsl::FindILsb
                };
                let zero = self.integer(half, 0);
                let n = self.integer(half, 32);
                let l = self.glsl(function, half, &[low]);
                let h = self.glsl(function, half, &[high]);
                let moved = self.op(op::IAdd, half, &[h, n]);
                // When the upper half has no such bit, its answer is all ones already.
                let none = self.op(op::IEqual, flag, &[high, zero]);
                let h = self.op(op::Select, half, &[none, h, moved]);
                if op == Op::FirstBitHigh {
                    self.op(op::Select, half, &[none, l, h])
                } else {
                    let none = self.op(op::IEqual, flag, &[low, zero]);
                    self.op(op::Select, half, &[none, h, l])
                }
            }
        };
        // All ones stay all ones in a wider type.
        let signed = like(a, Scalar::I32);
        let r = self.convert(r, half, signed);
        self.convert(r, signed, t)
    }
    /// `v` holds the value, the offset and the count, the latter two scalars.
    fn extract_bits(&mut self, a: Type, v: &[u32]) -> u32 {
        let s = a.scalar().unwrap_or(Scalar::U32);
        if s.bits() <= 32 {
            let wide = like(
                a,
                if s.is_signed() {
                    Scalar::I32
                } else {
                    Scalar::U32
                },
            );
            let x = self.convert(v[0], a, wide);
            let op = if s.is_signed() {
                op::BitFieldSExtract
            } else {
                op::BitFieldUExtract
            };
            let r = self.op(op, wide, &[x, v[1], v[2]]);
            return self.convert(r, wide, a);
        }
        // The field moves to the top and back down, which brings the sign or zeros with it.
        let uint = Type::Scalar(Scalar::U32);
        let bits = self.e.uint(64);
        let end = self.op(op::IAdd, uint, &[v[1], v[2]]);
        let up = self.op(op::ISub, uint, &[bits, end]);
        let down = self.op(op::ISub, uint, &[bits, v[2]]);
        let (up, down) = (self.count(up, a), self.count(down, a));
        let r = self.op(op::ShiftLeftLogical, a, &[v[0], up]);
        let op = if s.is_signed() {
            op::ShiftRightArithmetic
        } else {
            op::ShiftRightLogical
        };
        let r = self.op(op, a, &[r, down]);
        self.unless_empty(a, v[2], r)
    }
    /// A scalar count as a shift for every component. It stays below the width, as shifts want it.
    fn count(&mut self, n: u32, a: Type) -> u32 {
        let uint = Type::Scalar(Scalar::U32);
        let mask = self.e.uint(63);
        let n = self.op(op::BitwiseAnd, uint, &[n, mask]);
        self.splat(n, like(a, Scalar::U32))
    }
    /// Zero when a field has no bits, because the shifts would then keep some.
    fn unless_empty(&mut self, a: Type, count: u32, r: u32) -> u32 {
        let zero = self.e.uint(0);
        let empty = self.op(op::IEqual, Type::Scalar(Scalar::Bool), &[count, zero]);
        let zero = self.integer(a, 0);
        self.select(a, Type::Scalar(Scalar::Bool), &[empty, zero, r])
    }
    /// `v` holds the base, the bits to insert, the offset and the count, the latter two scalars.
    fn insert_bits(&mut self, a: Type, v: &[u32]) -> u32 {
        let s = a.scalar().unwrap_or(Scalar::U32);
        if s.bits() <= 32 {
            let wide = like(
                a,
                if s.is_signed() {
                    Scalar::I32
                } else {
                    Scalar::U32
                },
            );
            let base = self.convert(v[0], a, wide);
            let insert = self.convert(v[1], a, wide);
            let r = self.op(op::BitFieldInsert, wide, &[base, insert, v[2], v[3]]);
            return self.convert(r, wide, a);
        }
        let uint = Type::Scalar(Scalar::U32);
        let bits = self.e.uint(64);
        let rest = self.op(op::ISub, uint, &[bits, v[3]]);
        let (rest, offset) = (self.count(rest, a), self.count(v[2], a));
        let ones = self.integer(a, -1);
        let mask = self.op(op::ShiftRightLogical, a, &[ones, rest]);
        let mask = self.op(op::ShiftLeftLogical, a, &[mask, offset]);
        let mask = self.unless_empty(a, v[3], mask);
        let insert = self.op(op::ShiftLeftLogical, a, &[v[1], offset]);
        let insert = self.op(op::BitwiseAnd, a, &[insert, mask]);
        let keep = self.op(op::Not, a, &[mask]);
        let base = self.op(op::BitwiseAnd, a, &[v[0], keep]);
        self.op(op::BitwiseOr, a, &[base, insert])
    }
    /// Conversions between floats and the bits of 16-bit floats, one component at a time.
    fn half(&mut self, op: Op, a: Type, t: Type, v: u32) -> u32 {
        let pair = Type::Vector(Scalar::F32, 2);
        let float = Type::Scalar(Scalar::F32);
        let uint = Type::Scalar(Scalar::U32);
        let n = a.width().unwrap_or(1);
        let mut out = List::new();
        for k in 0..n {
            let one = vector(a.scalar().unwrap_or(Scalar::F32), 1);
            let x = if n == 1 {
                v
            } else {
                self.op(op::CompositeExtract, one, &[v, k])
            };
            out.push(if op == Op::F32ToF16 {
                let zero = self.number(float, 0.0);
                let both = self.op(op::CompositeConstruct, pair, &[x, zero]);
                self.glsl(glsl::PackHalf2x16, uint, &[both])
            } else {
                let both = self.glsl(glsl::UnpackHalf2x16, pair, &[x]);
                self.op(op::CompositeExtract, float, &[both, 0])
            });
        }
        self.make(t, &out)
    }
    fn pack(&mut self, p: Packing, from: Type, t: Type, v: u32) -> u32 {
        let uint = Type::Scalar(Scalar::U32);
        let function = match p {
            Packing::Unorm4x8 => glsl::PackUnorm4x8,
            Packing::Snorm4x8 => glsl::PackSnorm4x8,
            Packing::Unorm2x16 => glsl::PackUnorm2x16,
            Packing::Snorm2x16 => glsl::PackSnorm2x16,
            Packing::Half2x16 => glsl::PackHalf2x16,
            _ => 0,
        };
        if function != 0 {
            let v = self.convert(v, from, like(from, Scalar::F32));
            let r = self.glsl(function, uint, &[v]);
            return self.convert(r, uint, t);
        }
        let v = match p {
            Packing::ClampU8 | Packing::ClampS8 => {
                let (low, high) = if p == Packing::ClampU8 {
                    (0, 255)
                } else {
                    (-128, 127)
                };
                let (low, high) = (self.integer(from, low), self.integer(from, high));
                let signed = from.scalar().is_some_and(Scalar::is_signed);
                let clamp = if signed { glsl::SClamp } else { glsl::UClamp };
                self.glsl(clamp, from, &[v, low, high])
            }
            _ => v,
        };
        // Each component fills eight bits, the first one the lowest.
        let v = self.convert(v, from, like(from, Scalar::U32));
        let mut sum = self.e.uint(0);
        let (width, mask) = (self.e.uint(8), from.width().unwrap_or(1));
        for k in 0..mask {
            let x = self.op(op::CompositeExtract, uint, &[v, k]);
            let at = self.e.uint(8 * k);
            sum = self.op(op::BitFieldInsert, uint, &[sum, x, at, width]);
        }
        self.convert(sum, uint, t)
    }
    fn unpack(&mut self, p: Packing, t: Type, v: u32) -> u32 {
        let (function, n) = match p {
            Packing::Unorm4x8 => (glsl::UnpackUnorm4x8, 4),
            Packing::Snorm4x8 => (glsl::UnpackSnorm4x8, 4),
            Packing::Unorm2x16 => (glsl::UnpackUnorm2x16, 2),
            Packing::Snorm2x16 => (glsl::UnpackSnorm2x16, 2),
            Packing::Half2x16 => (glsl::UnpackHalf2x16, 2),
            _ => (0, 4),
        };
        if function != 0 {
            let floats = vector(Scalar::F32, n);
            let r = self.glsl(function, floats, &[v]);
            return self.convert(r, floats, t);
        }
        let signed = matches!(p, Packing::Int4x8 | Packing::ClampS8);
        let (s, op) = if signed {
            (Scalar::I32, op::BitFieldSExtract)
        } else {
            (Scalar::U32, op::BitFieldUExtract)
        };
        let one = Type::Scalar(s);
        let v = self.convert(v, Type::Scalar(Scalar::U32), one);
        let width = self.e.uint(8);
        let mut parts = List::new();
        for k in 0..n {
            let at = self.e.uint(8 * k);
            parts.push(self.op(op, one, &[v, at, width]));
        }
        let all = self.op(op::CompositeConstruct, vector(s, n), &parts);
        self.convert(all, vector(s, n), t)
    }
}

/// Whether a function of the extended set takes 64-bit floats.
fn has_double(function: u32) -> bool {
    !matches!(
        function,
        glsl::Radians
            | glsl::Degrees
            | glsl::Sin
            | glsl::Cos
            | glsl::Tan
            | glsl::Asin
            | glsl::Acos
            | glsl::Atan
            | glsl::Sinh
            | glsl::Cosh
            | glsl::Tanh
            | glsl::Asinh
            | glsl::Acosh
            | glsl::Atanh
            | glsl::Atan2
            | glsl::Pow
            | glsl::Exp
            | glsl::Log
            | glsl::Exp2
            | glsl::Log2
    )
}
