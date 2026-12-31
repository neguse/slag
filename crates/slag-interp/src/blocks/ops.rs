//! Numbers, memory and threads.

use super::*;
use Numbers::{Bools, Floats, Integers, Signed, Unsigned};

/// The scope of a wave among the numbers of SPIR-V, and that of a group.
const SUBGROUP: u64 = 3;
const WORKGROUP: u64 = 2;

/// Instructions that do the same as one of the IR, whose operands and result all have one type.
fn plain(name: &str) -> Option<(Op, Numbers)> {
    Some(match name {
        "FNegate" => (Op::Neg, Floats),
        "SNegate" => (Op::Neg, Integers),
        "FAdd" => (Op::Add, Floats),
        "IAdd" => (Op::Add, Integers),
        "FSub" => (Op::Sub, Floats),
        "ISub" => (Op::Sub, Integers),
        "FMul" => (Op::Mul, Floats),
        "IMul" => (Op::Mul, Integers),
        "FDiv" => (Op::Div, Floats),
        "SDiv" => (Op::Div, Signed),
        "UDiv" => (Op::Div, Unsigned),
        "FRem" => (Op::Rem, Floats),
        "SRem" => (Op::Rem, Signed),
        "UMod" => (Op::Rem, Unsigned),
        "Not" => (Op::BitNot, Integers),
        "BitwiseAnd" => (Op::BitAnd, Integers),
        "BitwiseOr" => (Op::BitOr, Integers),
        "BitwiseXor" => (Op::BitXor, Integers),
        "BitReverse" => (Op::ReverseBits, Integers),
        "LogicalNot" => (Op::Not, Bools),
        "LogicalAnd" => (Op::And, Bools),
        "LogicalOr" => (Op::Or, Bools),
        "Transpose" => (Op::Transpose, Floats),
        _ => return None,
    })
}

/// The same for the instructions of `GLSL.std.450`.
fn plain_extended(name: &str) -> Option<(Op, Numbers)> {
    Some(match name {
        // The set leaves open what happens halfway between two numbers.
        "Round" | "RoundEven" => (Op::Round, Floats),
        "Trunc" => (Op::Trunc, Floats),
        "FAbs" => (Op::Abs, Floats),
        "SAbs" => (Op::Abs, Signed),
        "FSign" => (Op::Sign, Floats),
        "SSign" => (Op::Sign, Signed),
        "Floor" => (Op::Floor, Floats),
        "Ceil" => (Op::Ceil, Floats),
        "Fract" => (Op::Frac, Floats),
        "Radians" => (Op::Radians, Floats),
        "Degrees" => (Op::Degrees, Floats),
        "Sin" => (Op::Sin, Floats),
        "Cos" => (Op::Cos, Floats),
        "Tan" => (Op::Tan, Floats),
        "Asin" => (Op::Asin, Floats),
        "Acos" => (Op::Acos, Floats),
        "Atan" => (Op::Atan, Floats),
        "Sinh" => (Op::Sinh, Floats),
        "Cosh" => (Op::Cosh, Floats),
        "Tanh" => (Op::Tanh, Floats),
        "Asinh" => (Op::Asinh, Floats),
        "Acosh" => (Op::Acosh, Floats),
        "Atanh" => (Op::Atanh, Floats),
        "Atan2" => (Op::Atan2, Floats),
        "Pow" => (Op::Pow, Floats),
        "Exp" => (Op::Exp, Floats),
        "Exp2" => (Op::Exp2, Floats),
        "Log" => (Op::Log, Floats),
        "Log2" => (Op::Log2, Floats),
        "Sqrt" => (Op::Sqrt, Floats),
        "InverseSqrt" => (Op::RSqrt, Floats),
        "MatrixInverse" => (Op::Inverse, Floats),
        "FMin" | "NMin" => (Op::Min, Floats),
        "SMin" => (Op::Min, Signed),
        "UMin" => (Op::Min, Unsigned),
        "FMax" | "NMax" => (Op::Max, Floats),
        "SMax" => (Op::Max, Signed),
        "UMax" => (Op::Max, Unsigned),
        "FClamp" | "NClamp" => (Op::Clamp, Floats),
        "SClamp" => (Op::Clamp, Signed),
        "UClamp" => (Op::Clamp, Unsigned),
        "FMix" => (Op::Lerp, Floats),
        "Step" => (Op::Step, Floats),
        "SmoothStep" => (Op::SmoothStep, Floats),
        "Fma" => (Op::Fma, Floats),
        "Cross" => (Op::Cross, Floats),
        "Normalize" => (Op::Normalize, Floats),
        "FaceForward" => (Op::FaceForward, Floats),
        "Reflect" => (Op::Reflect, Floats),
        _ => return None,
    })
}

/// How many operands an instruction of the IR has when all of them have one type.
fn operands_of(op: Op) -> usize {
    match op {
        Op::Clamp | Op::Lerp | Op::SmoothStep | Op::Fma | Op::FaceForward => 3,
        Op::Add
        | Op::Sub
        | Op::Mul
        | Op::Div
        | Op::Rem
        | Op::BitAnd
        | Op::BitOr
        | Op::BitXor
        | Op::And
        | Op::Or
        | Op::Atan2
        | Op::Pow
        | Op::Min
        | Op::Max
        | Op::Step
        | Op::Cross
        | Op::Reflect => 2,
        _ => 1,
    }
}

/// A comparison, and whether its opposite is what the instruction gives. With NaN every comparison but `ne` is false.
fn comparison(name: &str) -> Option<(Op, Numbers, bool)> {
    Some(match name {
        "IEqual" => (Op::Eq, Integers, false),
        "INotEqual" => (Op::Ne, Integers, false),
        "LogicalEqual" => (Op::Eq, Bools, false),
        "LogicalNotEqual" => (Op::Ne, Bools, false),
        "SLessThan" => (Op::Lt, Signed, false),
        "SLessThanEqual" => (Op::Le, Signed, false),
        "SGreaterThan" => (Op::Gt, Signed, false),
        "SGreaterThanEqual" => (Op::Ge, Signed, false),
        "ULessThan" => (Op::Lt, Unsigned, false),
        "ULessThanEqual" => (Op::Le, Unsigned, false),
        "UGreaterThan" => (Op::Gt, Unsigned, false),
        "UGreaterThanEqual" => (Op::Ge, Unsigned, false),
        "FOrdEqual" => (Op::Eq, Floats, false),
        "FOrdLessThan" => (Op::Lt, Floats, false),
        "FOrdLessThanEqual" => (Op::Le, Floats, false),
        "FOrdGreaterThan" => (Op::Gt, Floats, false),
        "FOrdGreaterThanEqual" => (Op::Ge, Floats, false),
        "FUnordNotEqual" => (Op::Ne, Floats, false),
        "FUnordLessThan" => (Op::Ge, Floats, true),
        "FUnordLessThanEqual" => (Op::Gt, Floats, true),
        "FUnordGreaterThan" => (Op::Le, Floats, true),
        "FUnordGreaterThanEqual" => (Op::Lt, Floats, true),
        _ => return None,
    })
}

/// How the threads of a wave combine their values, over all of them, up to each and before each.
fn combined(name: &str) -> Option<([Wave; 3], Numbers)> {
    use Wave::*;
    let sum = [Sum, InclusiveSum, PrefixSum];
    let product = [Product, InclusiveProduct, PrefixProduct];
    let min = [Min, InclusiveMin, PrefixMin];
    let max = [Max, InclusiveMax, PrefixMax];
    Some(match name {
        "IAdd" => (sum, Integers),
        "FAdd" => (sum, Floats),
        "IMul" => (product, Integers),
        "FMul" => (product, Floats),
        "SMin" => (min, Signed),
        "UMin" => (min, Unsigned),
        "FMin" => (min, Floats),
        "SMax" => (max, Signed),
        "UMax" => (max, Unsigned),
        "FMax" => (max, Floats),
        "BitwiseAnd" => ([And, InclusiveAnd, PrefixAnd], Integers),
        "BitwiseOr" => ([Or, InclusiveOr, PrefixOr], Integers),
        "BitwiseXor" => ([Xor, InclusiveXor, PrefixXor], Integers),
        _ => return None,
    })
}

fn atomic(name: &str) -> Option<(Atomic, Option<Numbers>)> {
    Some(match name {
        "Load" => (Atomic::Load, None),
        "Store" => (Atomic::Store, None),
        "Exchange" => (Atomic::Exchange, None),
        "CompareExchange" => (Atomic::CompareExchange, Some(Integers)),
        "IIncrement" | "IAdd" => (Atomic::Add, Some(Integers)),
        "IDecrement" | "ISub" => (Atomic::Sub, Some(Integers)),
        "FAddEXT" => (Atomic::Add, Some(Floats)),
        "SMin" => (Atomic::Min, Some(Signed)),
        "UMin" => (Atomic::Min, Some(Unsigned)),
        "FMinEXT" => (Atomic::Min, Some(Floats)),
        "SMax" => (Atomic::Max, Some(Signed)),
        "UMax" => (Atomic::Max, Some(Unsigned)),
        "FMaxEXT" => (Atomic::Max, Some(Floats)),
        "And" => (Atomic::And, Some(Integers)),
        "Or" => (Atomic::Or, Some(Integers)),
        "Xor" => (Atomic::Xor, Some(Integers)),
        _ => return None,
    })
}

/// A variable that the hardware fills.
fn built_in(number: u32) -> Option<System> {
    Some(match spirv::enum_row(kind::BuiltIn, number)?.name {
        "GlobalInvocationId" => System::DispatchThreadId,
        "WorkgroupId" => System::GroupId,
        "LocalInvocationId" => System::GroupThreadId,
        "LocalInvocationIndex" => System::GroupIndex,
        "NumWorkgroups" => System::GroupCount,
        "WorkgroupSize" => System::GroupSize,
        "SubgroupSize" => System::WaveLaneCount,
        "SubgroupLocalInvocationId" => System::WaveLaneIndex,
        "SubgroupId" => System::WaveIndex,
        "NumSubgroups" => System::WaveCount,
        _ => return None,
    })
}

impl<P: Expanded> Lines<'_, P> {
    /// All values with the numbers that an instruction wants, and in the type of the first one.
    fn alike(&mut self, vs: &[Typed], as_: Numbers) -> Option<List<Typed>> {
        let first = self.take(*vs.first()?, as_)?;
        let mut out = List::from([first]);
        for &v in &vs[1..] {
            let v = self.take(v, as_)?;
            out.push(self.give(v, first.ty)?);
        }
        Some(out)
    }
    fn uniform(&mut self, op: Op, as_: Numbers, vs: &[Typed]) -> Option<Typed> {
        if vs.len() != operands_of(op) {
            return None;
        }
        let vs = self.alike(vs, as_)?;
        Some(self.emit(op, 0, &vs, vs[0].ty))
    }
    fn compare(&mut self, op: Op, as_: Numbers, is_opposite: bool, vs: &[Typed]) -> Option<Typed> {
        let vs = self.alike(vs, as_)?;
        let ty = self.m.types.with_scalar(vs[0].ty, Scalar::Bool);
        let (2, Some(_)) = (vs.len(), self.shape(ty)) else {
            return None;
        };
        let r = self.emit(op, 0, &vs, ty);
        Some(match is_opposite {
            true => self.emit(Op::Not, 0, &[r], ty),
            false => r,
        })
    }

    pub(super) fn compute(&mut self, name: &str, parts: &[Part], ty: TypeId) -> Option<Typed> {
        if let Some(rest) = name.strip_prefix("GroupNonUniform") {
            return self.wave(rest, parts, ty);
        }
        if let Some(rest) = name.strip_prefix("Atomic") {
            return self.atomic(rest, parts);
        }
        match (name, parts) {
            ("Undef", []) => return Some(self.undefined(ty)),
            ("ConstantNull", []) => {
                let v = Val::constant(self.m.consts.add(Const::Zero(ty)));
                return Some(Typed { v, ty });
            }
            ("ConstantTrue" | "ConstantFalse", []) => {
                let v = self
                    .m
                    .scalar_const(Scalar::Bool, (name == "ConstantTrue") as u64);
                return Some(Typed { v, ty });
            }
            ("Constant", [n]) => {
                let Type::Scalar(s) = self.m.ty(ty) else {
                    return None;
                };
                let bits = self.number(n)?;
                let v = self.m.scalar_const(s, bits);
                return Some(Typed { v, ty });
            }
            ("Variable", [class, start @ ..]) => {
                let class = spirv::enum_row(kind::StorageClass, self.number(class)? as u32)?;
                let Type::Ptr { .. } = self.m.ty(ty) else {
                    return None;
                };
                if class.name != "Function" {
                    return None;
                }
                let v = self.emit(Op::Var, Name::NONE.0, &[], ty);
                if let Some(start) = start.first() {
                    let start = self.value(start)?;
                    self.store(v, start)?;
                }
                return Some(v);
            }
            ("Load", [Part::BuiltIn(number, _), ..]) => {
                let system = built_in(*number)?;
                let (s, 0, _) = self.shape(ty)? else {
                    return None;
                };
                let data = system as u32;
                return s
                    .is_int()
                    .then(|| self.emit(Op::SystemValue, data, &[], ty));
            }
            ("Load", [from, ..]) => {
                let (from, to) = self.place(from)?;
                return Some(self.emit(Op::Load, 0, &[from], to));
            }
            ("AccessChain" | "InBoundsAccessChain", [base, path @ ..]) => {
                return self.chain(base, path);
            }
            ("CompositeExtract", [of, path @ ..]) => {
                let of = self.value(of)?;
                return Some(*self.parts_of(of, path)?.last()?);
            }
            ("CompositeInsert", [new, of, path @ ..]) => {
                let (new, of) = (self.value(new)?, self.value(of)?);
                return self.with_part(of, new, path);
            }
            ("VectorShuffle", [a, b, picks @ ..]) => {
                let (a, b) = (self.value(a)?, self.value(b)?);
                return self.shuffle(a, b, picks, ty);
            }
            ("ReadClockKHR", [scope]) => {
                let scope = match self.number(scope)? {
                    1 => Scope::Device,
                    SUBGROUP => Scope::Subgroup,
                    _ => return None,
                };
                let is_time = matches!(
                    self.m.ty(ty),
                    Type::Vector(Scalar::U32, 2) | Type::Scalar(Scalar::U64)
                );
                return is_time.then(|| self.emit(Op::Clock, scope as u32, &[], ty));
            }
            _ => {}
        }
        let vs = self.values(parts)?;
        if let Some((op, as_)) = plain(name) {
            if op == Op::Transpose {
                let v = self.take(*vs.first()?, as_)?;
                let Type::Matrix {
                    scalar,
                    rows,
                    cols,
                    major,
                } = self.m.ty(v.ty)
                else {
                    return None;
                };
                let turned = self.m.types.add(Type::Matrix {
                    scalar,
                    rows: cols,
                    cols: rows,
                    major,
                });
                return Some(self.emit(op, 0, &[v], turned));
            }
            return self.uniform(op, as_, &vs);
        }
        if let Some((op, as_, is_opposite)) = comparison(name) {
            return self.compare(op, as_, is_opposite, &vs);
        }
        self.special(name, &vs, ty)
    }

    /// Instructions whose operands differ from each other, or that need several of the IR.
    fn special(&mut self, name: &str, vs: &[Typed], ty: TypeId) -> Option<Typed> {
        Some(match (name, vs) {
            ("CopyObject", &[v]) => v,
            ("FMod" | "SMod", &[a, b]) => {
                // The remainder has the sign of the second operand here, and that of the first one in the IR.
                let as_ = if name == "FMod" { Floats } else { Signed };
                let vs = self.alike(&[a, b], as_)?;
                let t = vs[0].ty;
                let rest = self.emit(Op::Rem, 0, &vs, t);
                let zero = Val::constant(self.m.consts.add(Const::Zero(t)));
                let zero = Typed { v: zero, ty: t };
                let is_below = self.compare(Op::Lt, as_, false, &[rest, zero])?;
                let turns = self.compare(Op::Lt, as_, false, &[vs[1], zero])?;
                let differs = self.compare(Op::Ne, Bools, false, &[is_below, turns])?;
                let has_rest = self.compare(Op::Ne, as_, false, &[rest, zero])?;
                let is_wrong = self.emit(Op::And, 0, &[differs, has_rest], differs.ty);
                let moved = self.emit(Op::Add, 0, &[rest, vs[1]], t);
                self.emit(Op::Select, 0, &[is_wrong, moved, rest], t)
            }
            ("FOrdNotEqual" | "FUnordEqual", &[a, b]) => {
                let is_less = self.compare(Op::Lt, Floats, false, &[a, b])?;
                let is_more = self.compare(Op::Gt, Floats, false, &[a, b])?;
                let differs = self.emit(Op::Or, 0, &[is_less, is_more], is_less.ty);
                match name {
                    "FOrdNotEqual" => differs,
                    _ => self.emit(Op::Not, 0, &[differs], differs.ty),
                }
            }
            ("Ordered" | "Unordered", &[a, b]) => {
                let a = self.compare(Op::Eq, Floats, false, &[a, a])?;
                let b = self.compare(Op::Eq, Floats, false, &[b, b])?;
                let b = self.give(b, a.ty)?;
                let both = self.emit(Op::And, 0, &[a, b], a.ty);
                match name {
                    "Ordered" => both,
                    _ => self.emit(Op::Not, 0, &[both], both.ty),
                }
            }
            ("ShiftLeftLogical" | "ShiftRightLogical" | "ShiftRightArithmetic", &[v, by]) => {
                let (op, as_) = match name {
                    "ShiftLeftLogical" => (Op::Shl, Integers),
                    "ShiftRightLogical" => (Op::Shr, Unsigned),
                    _ => (Op::Shr, Signed),
                };
                let v = self.take(v, as_)?;
                let by = self.count(by, v.ty)?;
                self.emit(op, 0, &[v, by], v.ty)
            }
            ("BitFieldSExtract" | "BitFieldUExtract", &[v, at, count]) => {
                let as_ = match name {
                    "BitFieldSExtract" => Signed,
                    _ => Unsigned,
                };
                let v = self.take(v, as_)?;
                let uint = self.m.types.scalar(Scalar::U32);
                let (at, count) = (self.count(at, uint)?, self.count(count, uint)?);
                self.emit(Op::BitFieldExtract, 0, &[v, at, count], v.ty)
            }
            ("BitFieldInsert", &[base, new, at, count]) => {
                let vs = self.alike(&[base, new], Integers)?;
                let uint = self.m.types.scalar(Scalar::U32);
                let (at, count) = (self.count(at, uint)?, self.count(count, uint)?);
                self.emit(Op::BitFieldInsert, 0, &[vs[0], vs[1], at, count], vs[0].ty)
            }
            ("BitCount", &[v]) => {
                let v = self.take(v, Integers)?;
                self.fits_in(v, ty, Integers)?;
                self.emit(Op::CountBits, 0, &[v], ty)
            }
            ("Select", &[c, a, b]) => {
                let c = self.take(c, Bools)?;
                let b = self.give(b, a.ty)?;
                let (_, rows, n) = self.shape(c.ty)?;
                let fits = n == 1 || self.shape(a.ty).is_some_and(|s| (s.1, s.2) == (rows, n));
                if !fits {
                    return None;
                }
                self.emit(Op::Select, 0, &[c, a, b], a.ty)
            }
            ("Any" | "All", &[v]) => {
                let v = self.take(v, Bools)?;
                let op = if name == "Any" { Op::Any } else { Op::All };
                let bool_ = self.m.types.scalar(Scalar::Bool);
                self.emit(op, 0, &[v], bool_)
            }
            ("IsNan" | "IsInf", &[v]) => {
                let v = self.take(v, Floats)?;
                let op = if name == "IsNan" {
                    Op::IsNan
                } else {
                    Op::IsInf
                };
                let ty = self.m.types.with_scalar(v.ty, Scalar::Bool);
                self.emit(op, 0, &[v], ty)
            }

            ("ConvertFToS", &[v]) => self.convert(v, Floats, ty, Signed)?,
            ("ConvertFToU", &[v]) => self.convert(v, Floats, ty, Unsigned)?,
            ("ConvertSToF", &[v]) => self.convert(v, Signed, ty, Floats)?,
            ("ConvertUToF", &[v]) => self.convert(v, Unsigned, ty, Floats)?,
            ("FConvert", &[v]) => self.convert(v, Floats, ty, Floats)?,
            ("SConvert", &[v]) => self.convert(v, Signed, ty, Signed)?,
            ("UConvert", &[v]) => self.convert(v, Unsigned, ty, Unsigned)?,
            ("Bitcast", &[v]) => {
                if v.ty == ty {
                    return Some(v);
                }
                let ((a, 0, n), (b, 0, m)) = (self.shape(v.ty)?, self.shape(ty)?) else {
                    return None;
                };
                let fits = a != Scalar::Bool
                    && b != Scalar::Bool
                    && a.bits() * n as u32 == b.bits() * m as u32;
                return fits.then(|| self.emit(Op::BitCast, 0, &[v], ty));
            }

            ("VectorTimesScalar" | "MatrixTimesScalar", &[v, by]) => {
                let (v, by) = (self.take(v, Floats)?, self.take(by, Floats)?);
                let ((a, ..), (b, 0, 1)) = (self.shape(v.ty)?, self.shape(by.ty)?) else {
                    return None;
                };
                if a != b {
                    return None;
                }
                let by = self.emit(Op::Splat, 0, &[by], v.ty);
                self.emit(Op::Mul, 0, &[v, by], v.ty)
            }
            // The rows of the source language are the columns of SPIR-V, so the order of the factors turns around.
            ("MatrixTimesVector" | "VectorTimesMatrix" | "MatrixTimesMatrix", &[a, b]) => {
                self.product(b, a)?
            }
            ("Dot", &[a, b]) => {
                let vs = self.alike(&[a, b], Floats)?;
                self.scalar_of(Op::Dot, &vs)?
            }
            ("VectorExtractDynamic", &[v, at]) => {
                let (s, 0, _) = self.shape(v.ty)? else {
                    return None;
                };
                let (at, one) = (self.take(at, Integers)?, self.m.types.scalar(s));
                self.emit(Op::Elem, 0, &[v, at], one)
            }
            ("VectorInsertDynamic", &[v, new, at]) => {
                let (s, 0, 2..) = self.shape(v.ty)? else {
                    return None;
                };
                let (at, one) = (self.take(at, Integers)?, self.m.types.scalar(s));
                let new = self.give(new, one)?;
                self.emit(Op::WithElem, 0, &[v, at, new], v.ty)
            }
            ("CompositeConstruct" | "ConstantComposite", parts) => self.make(parts, ty)?,
            ("UMulExtended" | "SMulExtended", &[a, b]) => {
                let as_ = if name == "UMulExtended" {
                    Unsigned
                } else {
                    Signed
                };
                let vs = self.alike(&[a, b], as_)?;
                let halves = self.two(Op::MulWide, &vs, [vs[0].ty; 2]);
                self.make(&halves, ty)?
            }
            (
                "DPdx" | "DPdy" | "Fwidth" | "DPdxFine" | "DPdyFine" | "FwidthFine" | "DPdxCoarse"
                | "DPdyCoarse" | "FwidthCoarse",
                &[v],
            ) => {
                let v = self.take(v, Floats)?;
                let precision = match name {
                    n if n.ends_with("Fine") => Precision::Fine,
                    n if n.ends_with("Coarse") => Precision::Coarse,
                    _ => Precision::Any,
                };
                let op = match name {
                    n if n.starts_with("DPdx") => Op::Ddx,
                    n if n.starts_with("DPdy") => Op::Ddy,
                    _ => Op::Fwidth,
                };
                self.emit(op, precision as u32, &[v], v.ty)
            }
            _ => return None,
        })
    }

    /// A number of bits. It may be wider or narrower than what it is for.
    fn count(&mut self, by: Typed, ty: TypeId) -> Option<Typed> {
        let by = self.take(by, Unsigned)?;
        let (from, to) = (self.shape(by.ty)?, self.shape(ty)?);
        if (from.1, from.2) != (to.1, to.2) {
            return None;
        }
        Some(match by.ty == ty {
            true => by,
            false => self.emit(Op::Cast, 0, &[by], ty),
        })
    }
    /// Whether a type has the shape of a value and the numbers that an instruction gives.
    fn fits_in(&mut self, v: Typed, ty: TypeId, as_: Numbers) -> Option<()> {
        let ((_, 0, n), (s, 0, m)) = (self.shape(v.ty)?, self.shape(ty)?) else {
            return None;
        };
        let fits = match as_ {
            Floats => s.is_float(),
            Bools => s == Scalar::Bool,
            _ => s.is_int(),
        };
        (fits && n == m).then_some(())
    }
    fn convert(&mut self, v: Typed, from: Numbers, ty: TypeId, to: Numbers) -> Option<Typed> {
        let v = self.take(v, from)?;
        self.fits_in(v, ty, to)?;
        let (s, ..) = self.shape(ty)?;
        // The sign of the result decides how a float that is too large ends, and the instruction names it.
        let s = match to {
            Signed => s.signed(),
            Unsigned => s.unsigned(),
            _ => s,
        };
        let as_named = self.m.types.with_scalar(ty, s);
        Some(self.emit(Op::Cast, 0, &[v], as_named))
    }
    fn scalar_of(&mut self, op: Op, vs: &[Typed]) -> Option<Typed> {
        let (s, 0, _) = self.shape(vs[0].ty)? else {
            return None;
        };
        let one = self.m.types.scalar(s);
        Some(self.emit(op, 0, vs, one))
    }
    /// The product as the source language writes it.
    fn product(&mut self, a: Typed, b: Typed) -> Option<Typed> {
        let (a, b) = (self.take(a, Floats)?, self.take(b, Floats)?);
        let (x, y) = (self.shape(a.ty)?, self.shape(b.ty)?);
        let ty = match (x.1, y.1) {
            _ if x.0 != y.0 => return None,
            (0, 1..) if x.2 == y.1 => self.m.types.vector(x.0, y.2 as u32),
            (1.., 0) if x.2 == y.2 => self.m.types.vector(x.0, x.1 as u32),
            (1.., 1..) if x.2 == y.1 => self.m.types.add(Type::Matrix {
                scalar: x.0,
                rows: x.1,
                cols: y.2,
                major: Major::Row,
            }),
            _ => return None,
        };
        Some(self.emit(Op::MatMul, 0, &[a, b], ty))
    }
    fn two(&mut self, op: Op, args: &[Typed], tys: [TypeId; 2]) -> [Typed; 2] {
        let args: List<Val> = args.iter().map(|a| a.v).collect();
        let i = self.out.emit(op, 0, &args, &tys);
        [0, 1].map(|k| Typed {
            v: self.out.result(i, k),
            ty: tys[k],
        })
    }

    // Values made of others.

    fn make(&mut self, parts: &[Typed], ty: TypeId) -> Option<Typed> {
        let fits = match self.m.ty(ty) {
            Type::Vector(s, n) => {
                let mut count = 0;
                for p in parts {
                    let (from, 0, n) = self.shape(p.ty)? else {
                        return None;
                    };
                    if from != s {
                        return None;
                    }
                    count += n as usize;
                }
                count == n as usize
            }
            Type::Struct(s) => {
                let fields = &self.m.structs[s].fields;
                fields.len() == parts.len() && fields.iter().zip(parts).all(|(f, p)| f.ty == p.ty)
            }
            Type::Array { elem, len, .. } => {
                parts.len() == len as usize && parts.iter().all(|p| p.ty == elem)
            }
            Type::Matrix {
                scalar, rows, cols, ..
            } => {
                let row = self.m.types.vector(scalar, cols as u32);
                parts.len() == rows as usize && parts.iter().all(|p| p.ty == row)
            }
            _ => false,
        };
        fits.then(|| self.emit(Op::Make, 0, parts, ty))
    }
    /// The type of a part, and how many parts there are.
    fn inner(&mut self, ty: TypeId, at: u64) -> Option<(TypeId, u64)> {
        let t = self.m.ty(ty);
        Some(match t {
            Type::Struct(s) => {
                let fields = &self.m.structs[s].fields;
                (fields.get(at as usize)?.ty, fields.len() as u64)
            }
            Type::Array { elem, len, .. } => (elem, len as u64),
            Type::Vector(_, n) => (self.m.elem_type(ty)?, n as u64),
            Type::Matrix { rows, .. } => (self.m.elem_type(ty)?, rows as u64),
            _ => return None,
        })
    }
    /// The value and its parts along a path of numbers.
    fn parts_of(&mut self, of: Typed, path: &[Part]) -> Option<List<Typed>> {
        let mut all = List::from([of]);
        let mut v = of;
        for p in path {
            let at = self.number(p)?;
            let (ty, count) = self.inner(v.ty, at)?;
            if at >= count {
                return None;
            }
            v = match self.m.ty(v.ty) {
                Type::Struct(_) => self.emit(Op::Field, at as u32, &[v], ty),
                _ => {
                    let at = self.uint(at as u32);
                    self.emit(Op::Elem, 0, &[v, at], ty)
                }
            };
            all.push(v);
        }
        Some(all)
    }
    fn with_part(&mut self, of: Typed, new: Typed, path: &[Part]) -> Option<Typed> {
        let around = self.parts_of(of, path)?;
        let mut v = self.give(new, around.last()?.ty)?;
        for (p, &of) in path.iter().zip(&around).rev() {
            let at = self.number(p)? as u32;
            v = match self.m.ty(of.ty) {
                Type::Struct(_) => self.emit(Op::WithField, at, &[of, v], of.ty),
                _ => {
                    let at = self.uint(at);
                    self.emit(Op::WithElem, 0, &[of, at, v], of.ty)
                }
            };
        }
        Some(v)
    }
    fn shuffle(&mut self, a: Typed, b: Typed, picks: &[Part], ty: TypeId) -> Option<Typed> {
        let ((s, 0, n), (t, 0, m)) = (self.shape(a.ty)?, self.shape(b.ty)?) else {
            return None;
        };
        if s != t {
            return None;
        }
        let one = self.m.types.scalar(s);
        let mut parts = List::new();
        for p in picks {
            let at = self.number(p)?;
            let (of, at) = match at {
                0xffff_ffff => {
                    parts.push(self.undefined(one));
                    continue;
                }
                k if k < n as u64 => (a, k),
                k if k < n as u64 + m as u64 => (b, k - n as u64),
                _ => return None,
            };
            let at = self.uint(at as u32);
            parts.push(self.emit(Op::Elem, 0, &[of, at], one));
        }
        self.make(&parts, ty)
    }

    // Memory.

    fn store(&mut self, to: Typed, v: Typed) -> Option<()> {
        let Type::Ptr { to: of, .. } = self.m.ty(to.ty) else {
            return None;
        };
        let v = self.give(v, of)?;
        self.out.emit(Op::Store, 0, &[to.v, v.v], &[]);
        Some(())
    }
    fn chain(&mut self, base: &Part, path: &[Part]) -> Option<Typed> {
        let (mut v, mut of) = self.place(base)?;
        for p in path {
            let Type::Ptr { space, .. } = self.m.ty(v.ty) else {
                return None;
            };
            if let Type::Struct(_) = self.m.ty(of) {
                let at = self.number(p)?;
                of = self.inner(of, at)?.0;
                let ty = self.m.types.ptr(of, space);
                v = self.emit(Op::FieldPtr, at as u32, &[v], ty);
            } else {
                let at = self.value(p)?;
                let at = self.take(at, Integers)?;
                of = self.m.elem_type(of)?;
                let ty = self.m.types.ptr(of, space);
                v = self.emit(Op::ElemPtr, 0, &[v, at], ty);
            }
        }
        Some(v)
    }
    fn atomic(&mut self, name: &str, parts: &[Part]) -> Option<Typed> {
        let (what, numbers) = atomic(name)?;
        let (to, of) = self.place(parts.first()?)?;
        let (s, 0, 1) = self.shape(of)? else {
            return None;
        };
        // The sign of what is in the memory decides how the IR compares.
        let fits = match numbers {
            None => s != Scalar::Bool,
            Some(Floats) => s.is_float(),
            Some(Signed) => s.is_int() && s.is_signed(),
            Some(Unsigned) => s.is_int() && !s.is_signed(),
            _ => s.is_int(),
        };
        if !fits {
            return None;
        }
        let mut args = List::from([to]);
        if name.ends_with("crement") {
            let v = self.m.scalar_const(s, 1);
            args.push(Typed { v, ty: of });
        }
        // Between the address and the values stand the scope and one or two orders.
        let skip = 2 + what.orders();
        for p in parts.get(skip..)? {
            let v = self.value(p)?;
            args.push(self.give(v, of)?);
        }
        (args.len() == what.operands()).then(|| self.emit(Op::Atomic, what as u32, &args, of))
    }
    /// The memory that an order concerns.
    fn ordered(&mut self, scope: &Part, order: &Part) -> Option<Barrier> {
        let (scope, order) = (self.number(scope)?, self.number(order)?);
        Some(Barrier {
            sync: false,
            wave: scope == SUBGROUP,
            shared: order & 0x100 != 0,
            buffers: order & 0x40 != 0,
            images: order & 0x800 != 0,
            device: scope < WORKGROUP || scope == 5,
        })
    }

    // Threads.

    fn wave(&mut self, name: &str, parts: &[Part], ty: TypeId) -> Option<Typed> {
        let (scope, parts) = parts.split_first()?;
        if self.number(scope)? != SUBGROUP {
            return None;
        }
        let bool_ = self.m.types.scalar(Scalar::Bool);
        if let Some((ways, as_)) = combined(name) {
            let [way, v, size @ ..] = parts else {
                return None;
            };
            let v = self.value(v)?;
            let v = self.take(v, as_)?;
            return Some(match (self.number(way)?, size) {
                (way @ 0..=2, []) => self.emit(Op::Wave, ways[way as usize] as u32, &[v], v.ty),
                (3, [size]) => {
                    let size = self.number(size)?;
                    let size = self.uint(size as u32);
                    self.emit(Op::Wave, ways[0] as u32, &[v, size], v.ty)
                }
                _ => return None,
            });
        }
        let (what, args): (Wave, List<Typed>) = match (name, parts) {
            ("Elect", []) => (Wave::IsFirstLane, List::new()),
            ("QuadSwap", [v, way]) => {
                let what = match self.number(way)? {
                    0 => Wave::QuadReadX,
                    1 => Wave::QuadReadY,
                    2 => Wave::QuadReadDiagonal,
                    _ => return None,
                };
                (what, List::from([self.value(v)?]))
            }
            (_, parts) => {
                let what = match (name, parts.len()) {
                    ("All", 1) => Wave::AllTrue,
                    ("Any", 1) => Wave::AnyTrue,
                    ("AllEqual", 1) => Wave::AllEqual,
                    ("BroadcastFirst", 1) => Wave::ReadFirst,
                    ("Ballot", 1) => Wave::Ballot,
                    ("Broadcast", 2) => Wave::ReadLane,
                    ("Shuffle", 2) => Wave::Shuffle,
                    ("QuadBroadcast", 2) => Wave::QuadReadLane,
                    _ => return None,
                };
                let mut args = self.values(parts)?;
                if matches!(what, Wave::AllTrue | Wave::AnyTrue | Wave::Ballot) {
                    args[0] = self.take(args[0], Bools)?;
                } else if let Some(&lane) = args.get(1) {
                    let uint = self.m.types.scalar(Scalar::U32);
                    args[1] = self.count(lane, uint)?;
                }
                (what, args)
            }
        };
        let result = match what {
            Wave::IsFirstLane | Wave::AllTrue | Wave::AnyTrue | Wave::AllEqual => bool_,
            Wave::Ballot => {
                let Type::Vector(Scalar::U32, 4) = self.m.ty(ty) else {
                    return None;
                };
                ty
            }
            _ => args.first()?.ty,
        };
        self.shape(result)?;
        Some(self.emit(Op::Wave, what as u32, &args, result))
    }

    /// Instructions without a result.
    pub(super) fn effect(&mut self, name: &str, parts: &[Part]) -> Option<()> {
        match (name, parts) {
            ("Store", [to, v, ..]) => {
                let (to, v) = (self.value(to)?, self.value(v)?);
                self.store(to, v)?;
            }
            ("CopyMemory", [to, from, ..]) => {
                let (to, (from, of)) = (self.value(to)?, self.place(from)?);
                let v = self.emit(Op::Load, 0, &[from], of);
                self.store(to, v)?;
            }
            ("AtomicStore", parts) => {
                self.atomic("Store", parts)?;
            }
            ("ImageWrite", parts) => self.image_write(parts)?,
            ("ControlBarrier", [threads, scope, order]) => {
                let mut b = self.ordered(scope, order)?;
                b.sync = true;
                b.wave = match self.number(threads)? {
                    WORKGROUP => false,
                    SUBGROUP => true,
                    _ => return None,
                };
                self.out.emit(Op::Barrier, b.to_bits(), &[], &[]);
            }
            ("MemoryBarrier", [scope, order]) => {
                let b = self.ordered(scope, order)?;
                self.out.emit(Op::Barrier, b.to_bits(), &[], &[]);
            }
            // What follows the end of a pixel has no effect anymore, whether it runs or not.
            ("Kill" | "TerminateInvocation" | "DemoteToHelperInvocation", []) => {
                self.out.emit(Op::Discard, 0, &[], &[]);
            }
            ("Unreachable", []) => {
                self.out.emit(Op::Unreachable, 0, &[], &[]);
            }
            ("BeginInvocationInterlockEXT", []) => {
                self.out.emit(Op::Interlock, 0, &[], &[]);
            }
            ("EndInvocationInterlockEXT", []) => {
                self.out.emit(Op::Interlock, 1, &[], &[]);
            }
            _ => return None,
        }
        Some(())
    }

    // Extended instructions.

    pub(super) fn extended(&mut self, ty: &Part, parts: &[Part]) -> Option<Known> {
        let [set, number, parts @ ..] = parts else {
            return None;
        };
        let set = match set {
            Part::Glsl450 => spirv::set_of("GLSL.std.450")?,
            Part::DebugPrintf => spirv::set_of("NonSemantic.DebugPrintf")?,
            Part::Id(name) => match self.ids.get(name)? {
                Known::Set(s) => *s,
                _ => return None,
            },
            _ => return None,
        };
        let number = self.number(number)? as u32;
        let name = spirv::ext_row(set, number).map_or("", |r| r.name);
        if spirv::is_nonsemantic(set) {
            if name == "DebugPrintf" {
                self.print(parts)?;
            }
            return Some(Known::Nothing);
        }
        let ty = self.type_of(ty)?;
        let vs = self.values(parts)?;
        let v = match plain_extended(name) {
            Some((op, as_)) => self.uniform(op, as_, &vs)?,
            None => self.special_extended(name, &vs, ty)?,
        };
        self.fit(v, ty).map(Known::Value)
    }
    fn print(&mut self, parts: &[Part]) -> Option<()> {
        let (Part::Id(format), parts) = parts.split_first()? else {
            return None;
        };
        let Some(&Known::Text(format)) = self.ids.get(format) else {
            return None;
        };
        let mut args = List::from([Val::constant(self.m.consts.add(Const::String(format)))]);
        args.extend(self.values(parts)?.iter().map(|v| v.v));
        self.out.emit(Op::Printf, 0, &args, &[]);
        Some(())
    }
    fn special_extended(&mut self, name: &str, vs: &[Typed], ty: TypeId) -> Option<Typed> {
        Some(match (name, vs) {
            ("Determinant", &[m]) => {
                let m = self.take(m, Floats)?;
                let (s, 1.., _) = self.shape(m.ty)? else {
                    return None;
                };
                let one = self.m.types.scalar(s);
                self.emit(Op::Determinant, 0, &[m], one)
            }
            ("Length", &[v]) => {
                let v = self.take(v, Floats)?;
                self.scalar_of(Op::Length, &[v])?
            }
            ("Distance", &[a, b]) => {
                let vs = self.alike(&[a, b], Floats)?;
                self.scalar_of(Op::Distance, &vs)?
            }
            ("Refract", &[i, n, eta]) => {
                let vs = self.alike(&[i, n], Floats)?;
                let (s, 0, _) = self.shape(vs[0].ty)? else {
                    return None;
                };
                let one = self.m.types.scalar(s);
                let eta = self.give(eta, one)?;
                self.emit(Op::Refract, 0, &[vs[0], vs[1], eta], vs[0].ty)
            }
            ("Modf" | "Frexp", &[x, to]) => {
                let [first, second] = self.split(name, x)?;
                self.store(to, second)?;
                first
            }
            ("ModfStruct" | "FrexpStruct", &[x]) => {
                let both = self.split(&name[..name.len() - "Struct".len()], x)?;
                self.make(&both, ty)?
            }
            ("Ldexp", &[x, e]) => {
                let (x, e) = (self.take(x, Floats)?, self.take(e, Signed)?);
                let (a, b) = (self.shape(x.ty)?, self.shape(e.ty)?);
                if (a.1, a.2) != (b.1, b.2) {
                    return None;
                }
                self.emit(Op::Ldexp, 0, &[x, e], x.ty)
            }
            ("FindILsb" | "FindSMsb" | "FindUMsb", &[v]) => {
                let (op, as_) = match name {
                    "FindILsb" => (Op::FirstBitLow, Integers),
                    "FindSMsb" => (Op::FirstBitHigh, Signed),
                    _ => (Op::FirstBitHigh, Unsigned),
                };
                let v = self.take(v, as_)?;
                self.fits_in(v, ty, Integers)?;
                self.emit(op, 0, &[v], ty)
            }
            ("PackDouble2x32" | "UnpackDouble2x32", &[v]) => {
                let bits = |l: &Self, t| l.shape(t).map(|(s, _, n)| (s.bits(), n));
                let fits = matches!(
                    (bits(self, v.ty)?, bits(self, ty)?),
                    ((32, 2), (64, 1)) | ((64, 1), (32, 2))
                );
                return fits.then(|| self.emit(Op::BitCast, 0, &[v], ty));
            }
            (_, &[v]) => {
                let (op, name) = match name.strip_prefix("Unpack") {
                    Some(rest) => (Op::Unpack, rest),
                    None => (Op::Pack, name.strip_prefix("Pack")?),
                };
                let (how, count) = match name {
                    "Snorm4x8" => (Packing::Snorm4x8, 4),
                    "Unorm4x8" => (Packing::Unorm4x8, 4),
                    "Snorm2x16" => (Packing::Snorm2x16, 2),
                    "Unorm2x16" => (Packing::Unorm2x16, 2),
                    "Half2x16" => (Packing::Half2x16, 2),
                    _ => return None,
                };
                let (whole, parts) = match op {
                    Op::Pack => (ty, v.ty),
                    _ => (v.ty, ty),
                };
                let fits = matches!(self.shape(whole)?, (Scalar::U32 | Scalar::I32, 0, 1))
                    && matches!(self.shape(parts)?, (Scalar::F32, 0, n) if n == count);
                return fits.then(|| self.emit(op, how as u32, &[v], ty));
            }
            _ => return None,
        })
    }
    /// The two results of `modf` and `frexp`.
    fn split(&mut self, name: &str, x: Typed) -> Option<[Typed; 2]> {
        let x = self.take(x, Floats)?;
        let (op, second) = match name {
            "Modf" => (Op::Modf, x.ty),
            _ => (Op::Frexp, self.m.types.with_scalar(x.ty, Scalar::I32)),
        };
        Some(self.two(op, &[x], [x.ty, second]))
    }
}
