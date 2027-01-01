//! What an elementwise instruction does with one component.
//!
//! A component is a `u64` that holds the bits of [`Scalar::wrap`]. Constant folding can use these functions, because they give the bits of the runtime.
//!
//! Where the language leaves a result open, one is chosen here:
//! - Floats that do not fit an integer type give its nearest value, and NaN gives 0.
//! - An integer divided by zero gives 0, and the remainder is the first operand.
//! - `min` and `max` give the operand that is not NaN, and order -0 before +0.
//! - Every calculation that has NaN as its result gives the same NaN.

use crate::math::{self, F16, F32, F64, Format};
use crate::settled::{same, settled, to_cut};
use slag_ir::{Op, Packing, Scalar};

pub type Unary = fn(Scalar, u64) -> u64;
pub type Binary = fn(Scalar, u64, u64) -> u64;
pub type Ternary = fn(Scalar, u64, u64, u64) -> u64;
/// For the instructions with two results.
pub type Pair = fn(Scalar, u64, u64) -> (u64, u64);

/// The format of a float type. Other types never get here, because the functions are chosen by type.
pub fn format(s: Scalar) -> Format {
    match s {
        Scalar::F16 => F16,
        Scalar::F64 => F64,
        _ => F32,
    }
}

/// The value of a float component. It is exact.
pub fn to_f64(s: Scalar, a: u64) -> f64 {
    s.float_value(a)
}

/// Rounds to a float type.
pub fn from_f64(s: Scalar, x: f64) -> u64 {
    if x.is_nan() && !s.is_only_stored() {
        return settled(s, format(s).nan());
    }
    settled(s, s.float_bits(x))
}

fn from_f32(x: f32) -> u64 {
    let bits = if x.is_nan() {
        F32.nan()
    } else {
        x.to_bits() as u64
    };
    settled(Scalar::F32, bits)
}

/// Evaluates an expression in the precision of the type. The 16-bit type is computed in 64 bits, which rounds to the same result as computing exactly.
macro_rules! in_type {
    ($s:expr, ($($a:ident),*) $e:expr) => {
        match $s {
            Scalar::F32 => {
                $(let $a = f32::from_bits($a as u32);)*
                from_f32($e)
            }
            s => {
                $(let $a = to_f64(s, $a);)*
                from_f64(s, $e)
            }
        }
    };
}

/// Whether `a` comes before `b`, for numbers.
pub fn less(s: Scalar, a: u64, b: u64) -> bool {
    if s.is_float() {
        let (a, b) = (to_f64(s, a), to_f64(s, b));
        same(s, a, b).map_or(a < b, |same| !same)
    } else if s.is_signed() {
        (a as i64) < b as i64
    } else {
        a < b
    }
}

fn at_most(s: Scalar, a: u64, b: u64) -> bool {
    if s.is_float() {
        let (a, b) = (to_f64(s, a), to_f64(s, b));
        same(s, a, b).unwrap_or(a <= b)
    } else {
        !less(s, b, a)
    }
}

fn equal(s: Scalar, a: u64, b: u64) -> bool {
    if s.is_float() {
        let (a, b) = (to_f64(s, a), to_f64(s, b));
        same(s, a, b).unwrap_or(a == b)
    } else {
        a == b
    }
}

fn is_nan(s: Scalar, a: u64) -> bool {
    s.is_float() && to_f64(s, a).is_nan()
}

pub fn neg(s: Scalar, a: u64) -> u64 {
    if s.is_float() {
        a ^ format(s).zero(true)
    } else {
        s.wrap(a.wrapping_neg())
    }
}

pub fn add(s: Scalar, a: u64, b: u64) -> u64 {
    if s.is_float() {
        in_type!(s, (a, b) a + b)
    } else {
        s.wrap(a.wrapping_add(b))
    }
}

pub fn sub(s: Scalar, a: u64, b: u64) -> u64 {
    if s.is_float() {
        in_type!(s, (a, b) a - b)
    } else {
        s.wrap(a.wrapping_sub(b))
    }
}

pub fn mul(s: Scalar, a: u64, b: u64) -> u64 {
    if s.is_float() {
        in_type!(s, (a, b) a * b)
    } else {
        s.wrap(a.wrapping_mul(b))
    }
}

pub fn div(s: Scalar, a: u64, b: u64) -> u64 {
    if s.is_float() {
        in_type!(s, (a, b) a / b)
    } else if b == 0 {
        0
    } else if s.is_signed() {
        s.wrap((a as i64).wrapping_div(b as i64) as u64)
    } else {
        a / b
    }
}

fn rem(s: Scalar, a: u64, b: u64) -> u64 {
    if s.is_float() {
        // The remainder is exact, so the precision does not matter.
        let (x, y) = (to_f64(s, a), to_f64(s, b));
        let y = same(s, y, 0.0).map_or(y, |_| 0.0);
        let times = x / y;
        from_f64(s, same(s, times, round_even(times)).map_or(x % y, |_| 0.0))
    } else if b == 0 {
        a
    } else if s.is_signed() {
        s.wrap((a as i64).wrapping_rem(b as i64) as u64)
    } else {
        a % b
    }
}

pub fn min(s: Scalar, a: u64, b: u64) -> u64 {
    if is_nan(s, a) {
        return if is_nan(s, b) { format(s).nan() } else { b };
    }
    let negative_zero = s.is_float() && equal(s, a, b) && b != a && b != 0;
    if less(s, b, a) || negative_zero { b } else { a }
}

pub fn max(s: Scalar, a: u64, b: u64) -> u64 {
    if is_nan(s, a) {
        return if is_nan(s, b) { format(s).nan() } else { b };
    }
    let positive_zero = s.is_float() && equal(s, a, b) && b != a && b == 0;
    if less(s, a, b) || positive_zero { b } else { a }
}

fn clamp(s: Scalar, x: u64, low: u64, high: u64) -> u64 {
    min(s, max(s, x, low), high)
}

fn saturate(s: Scalar, x: u64) -> u64 {
    clamp(s, x, 0, format(s).one())
}

/// Drops the fraction and keeps the sign, also that of zero.
fn trunc(x: f64) -> f64 {
    // From here on there are no fractions, and NaN fails the comparison too.
    if x.abs() < 4503599627370496.0 {
        (x as i64 as f64).copysign(x)
    } else {
        x
    }
}

pub fn floor(x: f64) -> f64 {
    let t = trunc(x);
    if t > x { t - 1.0 } else { t }
}

fn ceil(x: f64) -> f64 {
    let t = trunc(x);
    if t < x { t + 1.0 } else { t }
}

/// The nearest whole number, or of two the even one.
pub fn round_even(x: f64) -> f64 {
    let t = trunc(x);
    let rest = (x - t).abs();
    if rest > 0.5 || (rest == 0.5 && t % 2.0 != 0.0) {
        t + 1f64.copysign(x)
    } else {
        t
    }
}

fn sign(s: Scalar, a: u64) -> u64 {
    if s.is_float() {
        from_f64(s, less(s, 0, a) as i32 as f64 - less(s, a, 0) as i32 as f64)
    } else {
        s.wrap((a as i64).signum() as u64)
    }
}

/// The bits of an integer that belong to its type, without the copies of the sign above them.
fn own_bits(s: Scalar, a: u64) -> u64 {
    a & (u64::MAX >> (64 - s.bits()))
}

/// The function of an elementwise instruction with one operand. The result has the type of the operand unless the instruction says otherwise.
pub fn unary(op: Op, s: Scalar) -> Option<Unary> {
    let float = s.is_float();
    let int = s.is_int();
    let whole: Unary = match op {
        Op::Neg if s != Scalar::Bool => neg,
        Op::Abs if float => |s, a| a & !format(s).zero(true),
        Op::Abs if int => |s, a| s.wrap((a as i64).wrapping_abs() as u64),
        Op::Sign if s != Scalar::Bool => sign,
        Op::BitNot if int => |s, a| s.wrap(!a),
        Op::Not if s == Scalar::Bool => |_, a| a ^ 1,
        Op::ReverseBits if int => |s, a| s.wrap(own_bits(s, a).reverse_bits() >> (64 - s.bits())),
        _ if !float => return None,
        Op::Floor => |s, a| from_f64(s, floor(to_cut(s, a))),
        Op::Ceil => |s, a| from_f64(s, ceil(to_cut(s, a))),
        Op::Round => |s, a| from_f64(s, round_even(to_cut(s, a))),
        Op::Trunc => |s, a| from_f64(s, trunc(to_cut(s, a))),
        Op::Frac => |s, a| sub(s, a, from_f64(s, floor(to_cut(s, a)))),
        Op::Saturate => saturate,
        Op::Rcp => |s, a| in_type!(s, (a) 1.0 / a),
        Op::IsNan => |s, a| is_nan(s, a) as u64,
        Op::IsInf => |s, a| to_f64(s, a).is_infinite() as u64,
        Op::IsFinite => |s, a| to_f64(s, a).is_finite() as u64,
        Op::Sqrt => |s, a| math::sqrt(format(s), a),
        Op::RSqrt => |s, a| math::rsqrt(format(s), a),
        Op::Exp => |s, a| math::exp(format(s), a),
        Op::Exp2 => |s, a| math::exp2(format(s), a),
        Op::Exp10 => |s, a| math::exp10(format(s), a),
        Op::Log => |s, a| math::log(format(s), a),
        Op::Log2 => |s, a| math::log2(format(s), a),
        Op::Log10 => |s, a| math::log10(format(s), a),
        Op::Sin => |s, a| math::sin(format(s), a),
        Op::Cos => |s, a| math::cos(format(s), a),
        Op::Tan => |s, a| math::tan(format(s), a),
        Op::Asin => |s, a| math::asin(format(s), a),
        Op::Acos => |s, a| math::acos(format(s), a),
        Op::Atan => |s, a| math::atan(format(s), a),
        Op::Sinh => |s, a| math::sinh(format(s), a),
        Op::Cosh => |s, a| math::cosh(format(s), a),
        Op::Tanh => |s, a| math::tanh(format(s), a),
        Op::Asinh => |s, a| math::asinh(format(s), a),
        Op::Acosh => |s, a| math::acosh(format(s), a),
        Op::Atanh => |s, a| math::atanh(format(s), a),
        Op::Degrees => |s, a| math::degrees(format(s), a),
        Op::Radians => |s, a| math::radians(format(s), a),
        _ => return None,
    };
    Some(whole)
}

/// Counts and positions. The result is an integer that may have another type than the operand, so it still has to be wrapped to it.
pub fn bit_count(op: Op, s: Scalar) -> Option<Unary> {
    if !s.is_int() {
        return None;
    }
    Some(match op {
        Op::CountBits => |s, a| own_bits(s, a).count_ones() as u64,
        Op::FirstBitLow => |s, a| match own_bits(s, a) {
            0 => u64::MAX,
            a => a.trailing_zeros() as u64,
        },
        Op::FirstBitHigh => |s, a| {
            let a = if s.is_signed() && (a as i64) < 0 {
                !a
            } else {
                a
            };
            match own_bits(s, a) {
                0 => u64::MAX,
                a => 63 - a.leading_zeros() as u64,
            }
        },
        _ => return None,
    })
}

pub fn binary(op: Op, s: Scalar) -> Option<Binary> {
    let (float, int, flag) = (s.is_float(), s.is_int(), s == Scalar::Bool);
    Some(match op {
        Op::Eq => |s, a, b| equal(s, a, b) as u64,
        Op::Ne => |s, a, b| !equal(s, a, b) as u64,
        Op::And if flag => |_, a, b| a & b,
        Op::Or if flag => |_, a, b| a | b,
        _ if flag => return None,
        Op::Lt => |s, a, b| less(s, a, b) as u64,
        Op::Gt => |s, a, b| less(s, b, a) as u64,
        Op::Le => |s, a, b| at_most(s, a, b) as u64,
        Op::Ge => |s, a, b| at_most(s, b, a) as u64,
        Op::Add => add,
        Op::Sub => sub,
        Op::Mul => mul,
        Op::Div => div,
        Op::Rem => rem,
        Op::Min => min,
        Op::Max => max,
        Op::BitAnd if int => |_, a, b| a & b,
        Op::BitOr if int => |_, a, b| a | b,
        Op::BitXor if int => |_, a, b| a ^ b,
        Op::Shl if int => |s, a, n| s.wrap(a << (n & (s.bits() as u64 - 1))),
        // The sign is already copied up to bit 63.
        Op::Shr if s.is_signed() => |s, a, n| ((a as i64) >> (n & (s.bits() as u64 - 1))) as u64,
        Op::Shr if int => |s, a, n| a >> (n & (s.bits() as u64 - 1)),
        Op::Step if float => |s, edge, x| match less(s, x, edge) {
            true => 0,
            false => format(s).one(),
        },
        Op::Pow if float => |s, a, b| math::pow(format(s), a, b),
        Op::Atan2 if float => |s, a, b| math::atan2(format(s), a, b),
        _ => return None,
    })
}

pub fn ternary(op: Op, s: Scalar) -> Option<Ternary> {
    let float = s.is_float();
    Some(match op {
        Op::Clamp if s != Scalar::Bool => clamp,
        Op::Mad if s != Scalar::Bool => |s, a, b, c| add(s, mul(s, a, b), c),
        Op::Fma if float => |s, a, b, c| math::fma(format(s), a, b, c),
        Op::Lerp if float => |s, a, b, t| add(s, a, mul(s, sub(s, b, a), t)),
        Op::SmoothStep if float => |s, low, high, x| {
            let t = saturate(s, div(s, sub(s, x, low), sub(s, high, low)));
            let three = from_f64(s, 3.0);
            mul(s, mul(s, t, t), sub(s, three, add(s, t, t)))
        },
        _ => return None,
    })
}

/// `modf` and `frexp` have one operand and ignore the second.
pub fn pair(op: Op, s: Scalar) -> Option<Pair> {
    Some(match op {
        Op::Modf if s.is_float() => |s, a, _| {
            let x = to_f64(s, a);
            let whole = trunc(to_cut(s, a));
            let part = if x.is_infinite() { 0.0 } else { x - whole };
            (from_f64(s, part.copysign(x)), from_f64(s, whole))
        },
        Op::Frexp if s.is_float() => |s, a, _| {
            let x = to_f64(s, a);
            if x == 0.0 || !x.is_finite() {
                return (from_f64(s, x), 0);
            }
            // Numbers below the normal ones are brought up first, so that the exponent field is right.
            let (bits, low) = match x.abs() < f64::MIN_POSITIVE {
                true => ((x * 18014398509481984.0).to_bits(), 54),
                false => (x.to_bits(), 0),
            };
            let exp = (bits >> 52 & 0x7ff) as i64 - 1022 - low;
            let man = f64::from_bits(bits & !(0x7ff << 52) | 1022 << 52);
            (from_f64(s, man), exp as u64)
        },
        Op::MulWide if s.is_signed() => |s, a, b| {
            let p = a as i64 as i128 * b as i64 as i128;
            (s.wrap(p as u64), s.wrap((p >> s.bits()) as u64))
        },
        Op::MulWide if s.is_int() => |s, a, b| {
            let p = a as u128 * b as u128;
            (s.wrap(p as u64), s.wrap((p >> s.bits()) as u64))
        },
        _ => return None,
    })
}

/// `x * 2^e`, where the exponent has a type of its own.
pub fn ldexp(s: Scalar, x: u64, e_type: Scalar, e: u64) -> u64 {
    if e_type.is_float() {
        // The exponent is exact in 64 bits, and so is the factor when it is whole.
        let e = to_f64(e_type, e);
        match trunc(e) == e && e.abs() < 1e6 {
            true => math::scale(format(s), x, e as i64),
            false => math::ldexp(format(s), x, from_f64(s, e)),
        }
    } else if e_type.is_signed() {
        math::scale(format(s), x, e as i64)
    } else {
        math::scale(format(s), x, e.min(i64::MAX as u64) as i64)
    }
}

pub fn bitfield_extract(s: Scalar, a: u64, offset: u64, count: u64) -> u64 {
    let width = s.bits() as u64;
    let count = count.min(width - offset.min(width));
    if count == 0 {
        return 0;
    }
    let field = a >> offset << (64 - count);
    match s.is_signed() {
        true => (field as i64 >> (64 - count)) as u64,
        false => field >> (64 - count),
    }
}

pub fn bitfield_insert(s: Scalar, base: u64, insert: u64, offset: u64, count: u64) -> u64 {
    let width = s.bits() as u64;
    let count = count.min(width - offset.min(width));
    if count == 0 {
        return base;
    }
    let mask = (u64::MAX >> (64 - count)) << offset;
    s.wrap(base & !mask | insert << offset & mask)
}

/// Whether the language says what a conversion gives.
/// It does not when the new type is an integer that cannot hold the whole part of a float.
pub fn is_cast_defined(from: Scalar, to: Scalar, a: u64) -> bool {
    if !from.is_float() || to.is_float() || to == Scalar::Bool {
        return true;
    }
    let half = (1u64 << (to.bits() - 1)) as f64;
    let whole = trunc(to_f64(from, a));
    match to.is_signed() {
        true => (-half..half).contains(&whole),
        false => (0.0..2.0 * half).contains(&whole),
    }
}

/// Converts one number.
/// What an integer cannot hold becomes its smallest or largest value, and NaN becomes 0.
pub fn cast(from: Scalar, to: Scalar, a: u64) -> u64 {
    if from == to {
        return a;
    }
    match (from, to) {
        (_, Scalar::Bool) if from.is_float() => !equal(from, a, 0) as u64,
        (_, Scalar::Bool) => (a != 0) as u64,
        _ if from.is_float() && to.is_float() => from_f64(to, to_f64(from, a)),
        _ if from.is_float() && to.is_signed() => {
            let limit = i64::MAX >> (64 - to.bits());
            (to_cut(from, a) as i64).clamp(-limit - 1, limit) as u64
        }
        _ if from.is_float() => (to_cut(from, a) as u64).min(u64::MAX >> (64 - to.bits())),
        // 64-bit integers go to 32-bit floats in one step, because two would round twice.
        (_, Scalar::F32) if from.is_signed() => from_f32(a as i64 as f32),
        (_, Scalar::F32) => from_f32(a as f32),
        _ if to.is_float() && from.is_signed() => from_f64(to, a as i64 as f64),
        _ if to.is_float() => from_f64(to, a as f64),
        _ => to.wrap(a),
    }
}

/// Rounds a number between 0 and 1 to an integer of so many bits.
pub fn to_unorm(x: f64, bits: u32) -> u64 {
    round_even(x.clamp(0.0, 1.0) * ((1u64 << bits) - 1) as f64) as u64
}

/// Rounds a number between -1 and 1 to a signed integer of so many bits. NaN gives 0.
pub fn to_snorm(x: f64, bits: u32) -> u64 {
    round_even(x.clamp(-1.0, 1.0) * ((1u64 << (bits - 1)) - 1) as f64) as i64 as u64
}

pub fn from_unorm(n: u64, bits: u32) -> f64 {
    n as f64 / ((1u64 << bits) - 1) as f64
}

/// The smallest integer means -1, like the one after it.
pub fn from_snorm(n: i64, bits: u32) -> f64 {
    (n as f64 / ((1u64 << (bits - 1)) - 1) as f64).max(-1.0)
}

/// How many components a packing has, and how many bits each of them takes.
pub fn packing_shape(p: Packing) -> (usize, u32) {
    match p {
        Packing::Unorm2x16 | Packing::Snorm2x16 | Packing::Half2x16 => (2, 16),
        _ => (4, 8),
    }
}

/// The bits of one component of a packed number.
pub fn pack(p: Packing, s: Scalar, a: u64) -> u64 {
    let (_, bits) = packing_shape(p);
    let packed = match p {
        Packing::Unorm4x8 | Packing::Unorm2x16 => to_unorm(to_f64(s, a), bits),
        Packing::Snorm4x8 | Packing::Snorm2x16 => to_snorm(to_f64(s, a), bits),
        Packing::Half2x16 => cast(s, Scalar::F16, a),
        Packing::Uint4x8 | Packing::Int4x8 => a,
        Packing::ClampU8 if s.is_signed() => (a as i64).clamp(0, 255) as u64,
        Packing::ClampU8 => a.min(255),
        Packing::ClampS8 if s.is_signed() => (a as i64).clamp(-128, 127) as u64,
        Packing::ClampS8 => a.min(127),
    };
    packed & ((1 << bits) - 1)
}

/// Reads one component of a packed number as a value of type `to`.
pub fn unpack(p: Packing, to: Scalar, bits: u64) -> u64 {
    match p {
        Packing::Unorm4x8 => from_f64(to, from_unorm(bits, 8)),
        Packing::Unorm2x16 => from_f64(to, from_unorm(bits, 16)),
        Packing::Snorm4x8 => from_f64(to, from_snorm(bits as i8 as i64, 8)),
        Packing::Snorm2x16 => from_f64(to, from_snorm(bits as i16 as i64, 16)),
        Packing::Half2x16 => cast(Scalar::F16, to, bits),
        Packing::Uint4x8 | Packing::ClampU8 => to.wrap(bits),
        Packing::Int4x8 | Packing::ClampS8 => to.wrap(bits as i8 as i64 as u64),
    }
}
