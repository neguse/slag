//! Arithmetic on constants.
//!
//! A result is given only when every target computes the same bits.
//! That leaves out everything that the source language does not define, and all floats that are not normal:
//! devices may replace subnormal numbers by zero, and NaN has many forms.
//! Only the floats of 8 bits have the same subnormal numbers everywhere, because their few numbers count on them.

use crate::*;
use slag_base::{List, Set, Table};

/// The tables of a module whose functions are being changed.
pub struct Tables<'a> {
    pub types: &'a mut Types,
    pub consts: &'a mut Consts,
    pub structs: &'a Structs,
    pub globals: &'a Table<GlobalId, Global>,
    /// Functions that are known to change nothing when they run. Those that are missing here may change something.
    pub idle: Set<FuncId>,
}

/// Splits a module into its functions and the tables that they refer to.
pub fn split<P: Expanded>(m: &mut Module<P>) -> (Tables<'_>, &mut Table<FuncId, Func<P>>) {
    (
        Tables {
            types: &mut m.types,
            consts: &mut m.consts,
            structs: &m.structs,
            globals: &m.globals,
            idle: Set::default(),
        },
        &mut m.funcs,
    )
}

/// The most constants in one calculation, which emitters write down as a whole.
const MAX_PARTS: u32 = 256;

/// The components of a constant scalar, vector or matrix, row by row.
#[derive(Clone, Copy)]
pub struct Numbers {
    pub scalar: Scalar,
    bits: [u64; 16],
    len: usize,
}

impl Numbers {
    fn new(scalar: Scalar) -> Numbers {
        Numbers {
            scalar,
            bits: [0; 16],
            len: 0,
        }
    }
    pub fn bits(&self) -> &[u64] {
        &self.bits[..self.len]
    }
    fn push(&mut self, bits: u64) {
        self.bits[self.len] = bits;
        self.len += 1;
    }
}

/// How many numbers a scalar, vector or matrix has.
fn count(t: Type) -> Option<usize> {
    Some(match t {
        Type::Scalar(_) => 1,
        Type::Vector(_, n) => n as usize,
        Type::Matrix { rows, cols, .. } => rows as usize * cols as usize,
        _ => return None,
    })
}

pub fn numbers(t: &Tables, c: ConstId) -> Option<Numbers> {
    match t.consts.get(c) {
        Const::Scalar(s, bits) => {
            let mut n = Numbers::new(*s);
            n.push(*bits);
            Some(n)
        }
        Const::Zero(ty) => {
            let ty = t.types.get(*ty);
            let mut n = Numbers::new(ty.scalar()?);
            n.len = count(ty)?;
            Some(n)
        }
        Const::Composite(ty, parts) => {
            let ty = t.types.get(*ty);
            count(ty)?;
            let mut n = Numbers::new(ty.scalar()?);
            for &p in parts {
                for &b in numbers(t, p)?.bits() {
                    n.push(b);
                }
            }
            Some(n)
        }
        _ => None,
    }
}

/// The constant of type `ty` with these numbers.
pub fn constant(t: &mut Tables, ty: TypeId, bits: &[u64]) -> ConstId {
    let (scalar, row) = match t.types.get(ty) {
        Type::Scalar(s) => return t.consts.add(Const::Scalar(s, bits[0])),
        _ if bits.iter().all(|b| *b == 0) => return t.consts.add(Const::Zero(ty)),
        Type::Matrix { scalar, cols, .. } => (scalar, cols as usize),
        Type::Vector(s, _) => (s, 1),
        t => unreachable!("{t:?} has no numbers"),
    };
    let row_ty = t.types.vector(scalar, row as u32);
    let parts: List<ConstId> = bits.chunks(row).map(|r| constant(t, row_ty, r)).collect();
    t.consts.add(Const::Composite(ty, parts))
}

/// The type of a field, element, component or row.
pub fn part_type(t: &mut Tables, ty: TypeId, index: u32) -> Option<TypeId> {
    match t.types.get(ty) {
        Type::Struct(s) => t.structs[s].fields.get(index as usize).map(|f| f.ty),
        Type::Array { elem, len, .. } => (index < len).then_some(elem),
        Type::Vector(s, n) => (index < n as u32).then(|| t.types.scalar(s)),
        Type::CoopVec { scalar, len } => (index < len).then(|| t.types.scalar(scalar)),
        Type::Matrix {
            scalar, rows, cols, ..
        } => (index < rows as u32).then(|| t.types.vector(scalar, cols as u32)),
        _ => None,
    }
}

/// A field, element, component or row.
pub fn part(t: &mut Tables, c: ConstId, index: u32) -> Option<ConstId> {
    match *t.consts.get(c) {
        Const::Composite(_, ref parts) => parts.get(index as usize).copied(),
        Const::Zero(ty) => {
            let ty = part_type(t, ty, index)?;
            Some(match t.types.get(ty) {
                Type::Scalar(s) => t.consts.add(Const::Scalar(s, 0)),
                _ => t.consts.add(Const::Zero(ty)),
            })
        }
        Const::Undef(ty) => {
            let ty = part_type(t, ty, index)?;
            Some(t.consts.add(Const::Undef(ty)))
        }
        _ => None,
    }
}

/// The value of an instruction whose operands are constants.
pub fn instruction(t: &mut Tables, op: Op, data: u32, args: &[Val], ty: TypeId) -> Option<Val> {
    let ids: List<ConstId> = args
        .iter()
        .map(|a| a.as_const())
        .collect::<Option<List<ConstId>>>()?;
    match op {
        Op::Make => return make(t, ty, &ids),
        Op::Splat => {
            let n = match t.types.get(ty) {
                Type::Array { len, .. } | Type::CoopVec { len, .. } => {
                    // A large array is shorter as an instruction than as a constant.
                    let short = len <= 64;
                    let parts = (0..len.min(64)).map(|_| ids[0]).collect();
                    return short.then(|| Val::constant(t.consts.add(Const::Composite(ty, parts))));
                }
                ty => count(ty)?,
            };
            let x = numbers(t, ids[0])?.bits()[0];
            return Some(Val::constant(constant(t, ty, &[x; 16][..n])));
        }
        Op::Field => return part(t, ids[0], data).map(Val::constant),
        Op::Elem => {
            let i = *numbers(t, ids[1])?.bits().first()?;
            return part(t, ids[0], u32::try_from(i).ok()?).map(Val::constant);
        }
        Op::PtrToInt => {
            let is_null = matches!(t.consts.get(ids[0]), Const::Zero(_));
            return is_null.then(|| Val::constant(t.consts.add(Const::Scalar(Scalar::U64, 0))));
        }
        _ => {}
    }
    let result = t.types.get(ty);
    let to = result.scalar()?;
    let n = count(result)?;
    let args: List<Numbers> = ids
        .iter()
        .map(|&c| numbers(t, c))
        .collect::<Option<List<Numbers>>>()?;
    let a = args.first()?;
    let mut out = [0u64; 16];
    match op {
        Op::Swizzle => {
            for (o, c) in out.iter_mut().zip(Swizzle(data).iter()) {
                *o = *a.bits().get(c as usize)?;
            }
        }
        Op::WithSwizzle => {
            out[..n].copy_from_slice(a.bits());
            for (c, x) in Swizzle(data).iter().zip(args[1].bits()) {
                out[c as usize] = *x;
            }
        }
        Op::Any => out[0] = a.bits().iter().any(|b| *b != 0) as u64,
        Op::All => out[0] = a.bits().iter().all(|b| *b != 0) as u64,
        Op::Select => {
            for (i, o) in out[..n].iter_mut().enumerate() {
                let c = if a.len == 1 { a.bits[0] } else { a.bits[i] };
                *o = args[2 - (c != 0) as usize].bits[i];
            }
        }
        Op::Dot if a.scalar.is_int() => {
            out[0] = a
                .bits()
                .iter()
                .zip(args[1].bits())
                .fold(0u64, |s, (x, y)| s.wrapping_add(x.wrapping_mul(*y)));
        }
        Op::Transpose => {
            let Type::Matrix { rows, cols, .. } = result else {
                return None;
            };
            let (rows, cols) = (rows as usize, cols as usize);
            for (r, row) in out[..n].chunks_mut(cols).enumerate() {
                for (c, x) in row.iter_mut().enumerate() {
                    *x = a.bits[c * rows + r];
                }
            }
        }
        Op::BitCast if a.scalar.bits() == to.bits() => out = a.bits,
        Op::BitCast if a.scalar.bits() as usize * a.len == to.bits() as usize * n => {
            regroup(a, to, &mut out[..n]);
        }
        _ if elementwise(op) && args.iter().all(|x| x.len == n) => {
            for (i, o) in out[..n].iter_mut().enumerate() {
                let mut x = [0u64; 4];
                for (x, a) in x.iter_mut().zip(&args) {
                    *x = a.bits[i];
                }
                *o = number(op, a.scalar, to, &x[..args.len()])?;
            }
        }
        _ => return None,
    }
    for o in &mut out {
        *o = to.wrap(*o);
    }
    Some(Val::constant(constant(t, ty, &out[..n])))
}

/// Makes numbers of another size from the same bytes. The first number has the lowest ones.
fn regroup(from: &Numbers, to: Scalar, out: &mut [u64]) {
    let (old, new) = (from.scalar.bits() as usize / 8, to.bits() as usize / 8);
    for k in 0..old * from.len {
        let byte = from.bits[k / old] >> (8 * (k % old)) & 0xff;
        out[k / new] |= byte << (8 * (k % new));
    }
}

/// Whether shading languages have the instruction for scalars that the host sets when it makes the pipeline.
pub fn can_wait(op: Op) -> bool {
    matches!(
        op,
        Op::Cast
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
            | Op::Select
    )
}

/// What an instruction gives for constants of which the host may set some.
///
/// `None` means that there is no value, or that such constants cannot be calculated with in this way.
pub fn calculation(
    t: &mut Tables,
    op: Op,
    data: u32,
    args: &[ConstId],
    ty: TypeId,
) -> Option<ConstId> {
    let values: List<Val> = args.iter().map(|&c| Val::constant(c)).collect();
    if let Some(v) = instruction(t, op, data, &values, ty) {
        return v.as_const();
    }
    let waits = args
        .iter()
        .any(|&c| matches!(t.consts.get(c), Const::Calc { .. }));
    if !waits || !can_wait(op) || !matches!(t.types.get(ty), Type::Scalar(_)) {
        return None;
    }
    if op == Op::Select {
        if let Some(n) = numbers(t, args[0]) {
            return Some(args[2 - (n.bits()[0] != 0) as usize]);
        }
        let bits = |c| match t.consts.get(c) {
            Const::Scalar(Scalar::Bool, bits) => Some(*bits),
            _ => None,
        };
        // `a && true` arrives as a choice between two constants.
        if (bits(args[1]), bits(args[2])) == (Some(1), Some(0)) {
            return Some(args[0]);
        }
    }
    let mut left = MAX_PARTS;
    let args = List::from(args);
    let is_short = args.iter().all(|&a| take_parts(t.consts, a, &mut left));
    is_short.then(|| t.consts.add(Const::Calc { op, ty, args }))
}

/// Counts the constants in a calculation, up to a limit. One that stands in several places counts every time, because it is written every time.
fn take_parts(consts: &Consts, c: ConstId, left: &mut u32) -> bool {
    let Some(rest) = left.checked_sub(1) else {
        return false;
    };
    *left = rest;
    match consts.get(c) {
        Const::Calc { args, .. } => args.iter().all(|&a| take_parts(consts, a, left)),
        _ => true,
    }
}

fn make(t: &mut Tables, ty: TypeId, parts: &[ConstId]) -> Option<Val> {
    let c = match t.types.get(ty) {
        Type::Vector(_, n) => {
            let mut all = [0u64; 16];
            let mut at = 0;
            for &p in parts {
                for &b in numbers(t, p)?.bits() {
                    all[at] = b;
                    at += 1;
                }
            }
            constant(t, ty, &all[..n as usize])
        }
        _ => {
            // Undefined parts would make the whole constant look defined.
            if parts
                .iter()
                .any(|&p| matches!(t.consts.get(p), Const::Undef(_)))
            {
                return None;
            }
            t.consts.add(Const::Composite(ty, List::from(parts)))
        }
    };
    Some(Val::constant(c))
}

fn elementwise(op: Op) -> bool {
    matches!(
        op,
        Op::Cast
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
            | Op::Abs
            | Op::Sign
            | Op::Floor
            | Op::Ceil
            | Op::Round
            | Op::Trunc
            | Op::Frac
            | Op::Saturate
            | Op::Min
            | Op::Max
            | Op::Step
            | Op::Clamp
            | Op::Mad
            | Op::CountBits
            | Op::ReverseBits
            | Op::FirstBitHigh
            | Op::FirstBitLow
    )
}

/// The value of an instruction that computes one number from others. `s` is the kind of the operands, `to` that of the result.
pub fn scalar(op: Op, s: Scalar, to: Scalar, args: &[u64]) -> Option<u64> {
    let bits = number(op, s, to, args).filter(|_| elementwise(op))?;
    Some(to.wrap(bits))
}

/// Whether targets differ in what an integer of the kind `s` gives with `y` as the second operand.
///
/// That is so for a shift by a negative number or by all bits and more, whatever is shifted, and when the quotient does not fit the type.
pub fn depends_on_target(op: Op, s: Scalar, x: Option<u64>, y: u64) -> bool {
    match op {
        // A negative number is a huge one here.
        Op::Shl | Op::Shr => y >= s.bits() as u64,
        Op::Div | Op::Rem => {
            s.is_signed() && y == u64::MAX && x == Some(s.wrap(1 << (s.bits() - 1)))
        }
        _ => false,
    }
}

/// One component. `s` is the kind of the operands, `to` that of the result.
fn number(op: Op, s: Scalar, to: Scalar, a: &[u64]) -> Option<u64> {
    if op == Op::Cast {
        return convert(s, to, a[0]);
    }
    if s.is_float() {
        let mut x = [0f64; 4];
        for (x, a) in x.iter_mut().zip(a) {
            *x = read(s, *a)?;
        }
        return floats(op, s, x);
    }
    let bits = s.bits();
    let mask = if bits == 64 {
        u64::MAX
    } else {
        (1 << bits) - 1
    };
    let (x, y) = (a[0], a.get(1).copied().unwrap_or(0));
    let less = |x: u64, y: u64| {
        if s.is_signed() {
            (x as i64) < (y as i64)
        } else {
            x < y
        }
    };
    let min = |x, y| if less(y, x) { y } else { x };
    let max = |x, y| if less(x, y) { y } else { x };
    let divides = y != 0 && !depends_on_target(Op::Div, s, Some(x), y);
    Some(match op {
        Op::Neg => x.wrapping_neg(),
        Op::Add => x.wrapping_add(y),
        Op::Sub => x.wrapping_sub(y),
        Op::Mul => x.wrapping_mul(y),
        Op::Div if divides && s.is_signed() => (x as i64 / y as i64) as u64,
        Op::Div if divides => x / y,
        Op::Rem if divides && s.is_signed() => (x as i64 % y as i64) as u64,
        Op::Rem if divides => x % y,
        Op::BitNot => !x,
        Op::BitAnd | Op::And => x & y,
        Op::BitOr | Op::Or => x | y,
        Op::BitXor => x ^ y,
        Op::Not => (x == 0) as u64,
        Op::Shl => x << (y & (bits as u64 - 1)),
        Op::Shr if s.is_signed() => ((x as i64) >> (y & (bits as u64 - 1))) as u64,
        Op::Shr => x >> (y & (bits as u64 - 1)),
        Op::Eq => (x == y) as u64,
        Op::Ne => (x != y) as u64,
        Op::Lt => less(x, y) as u64,
        Op::Le => !less(y, x) as u64,
        Op::Gt => less(y, x) as u64,
        Op::Ge => !less(x, y) as u64,
        Op::Abs => (x as i64).unsigned_abs(),
        Op::Sign => (x as i64).signum() as u64,
        Op::Min => min(x, y),
        Op::Max => max(x, y),
        Op::Clamp => min(max(x, y), a[2]),
        Op::Mad => x.wrapping_mul(y).wrapping_add(a[2]),
        Op::CountBits => (x & mask).count_ones() as u64,
        Op::ReverseBits => (x & mask).reverse_bits() >> (64 - bits),
        Op::FirstBitLow if x & mask == 0 => u64::MAX,
        Op::FirstBitLow => x.trailing_zeros() as u64,
        Op::FirstBitHigh => {
            let x = if s.is_signed() && (x as i64) < 0 {
                !x
            } else {
                x
            } & mask;
            63u64.wrapping_sub(x.leading_zeros() as u64)
        }
        _ => return None,
    })
}

/// The value of a float that is the same number on every device.
fn read(s: Scalar, bits: u64) -> Option<f64> {
    let (x, normal) = match s {
        Scalar::F16 => (s.float_value(bits), bits & 0x7c00 != 0),
        Scalar::E4M3 | Scalar::E5M2 => (s.float_value(bits), true),
        Scalar::BFloat16 => (s.float_value(bits), bits & 0x7f80 != 0),
        Scalar::F32 => {
            let x = f32::from_bits(bits as u32);
            (x as f64, x.is_normal())
        }
        _ => {
            let x = f64::from_bits(bits);
            (x, x.is_normal())
        }
    };
    (x == 0.0 || normal && x.is_finite()).then_some(x)
}

/// Rounds to a type and refuses what is not the same number on every device.
fn write(s: Scalar, x: f64) -> Option<u64> {
    let bits = s.float_bits(x);
    let back = read(s, bits)?;
    // A small number that rounds to zero was not zero before.
    (back != 0.0 || x == 0.0 || s.bits() == 8).then_some(bits)
}

pub fn trunc(x: f64) -> f64 {
    // From 2^52 on there is no fraction.
    if x.abs() >= 4503599627370496.0 {
        x
    } else {
        ((x as i64) as f64).copysign(x)
    }
}

pub fn floor(x: f64) -> f64 {
    let t = trunc(x);
    if t > x { t - 1.0 } else { t }
}

fn floats(op: Op, s: Scalar, x: [f64; 4]) -> Option<u64> {
    let [a, b, c, _] = x;
    // The rounding to `s` after a sum, product or quotient in f64 gives what a computation in `s` gives,
    // because f64 has more than twice the digits.
    let order = |x: f64, y: f64| {
        // Zeros of different sign are equal, and targets pick either.
        (x != y || x.is_sign_negative() == y.is_sign_negative()).then_some(())
    };
    let min = |x: f64, y: f64| order(x, y).map(|()| if y < x { y } else { x });
    let max = |x: f64, y: f64| order(x, y).map(|()| if x < y { y } else { x });
    let y = match op {
        Op::Neg => -a,
        Op::Add => a + b,
        Op::Sub => a - b,
        Op::Mul => a * b,
        Op::Div if b != 0.0 => a / b,
        Op::Abs => a.abs(),
        Op::Sign if a == 0.0 && a.is_sign_positive() => 0.0,
        Op::Sign if a == 0.0 => return None,
        Op::Sign => 1f64.copysign(a),
        Op::Floor => floor(a),
        Op::Ceil => -floor(-a),
        Op::Trunc => trunc(a),
        Op::Round => {
            let t = trunc(a);
            let rest = (a - t).abs();
            let odd = trunc(t / 2.0) * 2.0 != t;
            if rest > 0.5 || rest == 0.5 && odd {
                t + 1f64.copysign(a)
            } else {
                t
            }
        }
        // Just below an integer the difference rounds to 1, which some targets avoid.
        Op::Frac => return write(s, a - floor(a)).filter(|b| read(s, *b) != Some(1.0)),
        Op::Saturate => min(max(a, 0.0)?, 1.0)?,
        Op::Min => min(a, b)?,
        Op::Max => max(a, b)?,
        Op::Clamp => min(max(a, b)?, c)?,
        Op::Step => (b >= a) as u32 as f64,
        Op::Eq => return Some((a == b) as u64),
        Op::Ne => return Some((a != b) as u64),
        Op::Lt => return Some((a < b) as u64),
        Op::Le => return Some((a <= b) as u64),
        Op::Gt => return Some((a > b) as u64),
        Op::Ge => return Some((a >= b) as u64),
        _ => return None,
    };
    write(s, y)
}

fn convert(s: Scalar, to: Scalar, bits: u64) -> Option<u64> {
    if s.is_float() {
        let x = read(s, bits)?;
        if to.is_float() {
            return write(to, x);
        }
        if to == Scalar::Bool {
            return Some((x != 0.0) as u64);
        }
        // What does not fit is not defined.
        let t = trunc(x);
        let limit = power_of_two(to.bits() - to.is_signed() as u32);
        let low = if to.is_signed() { -limit } else { 0.0 };
        return (t >= low && t < limit).then(|| {
            if to.is_signed() {
                t as i64 as u64
            } else {
                t as u64
            }
        });
    }
    if to == Scalar::F32 {
        // Going through f64 would round twice.
        let x = if s.is_signed() {
            bits as i64 as f32
        } else {
            bits as f32
        };
        return Some(x.to_bits() as u64);
    }
    if to.is_float() {
        let x = if s.is_signed() {
            bits as i64 as f64
        } else {
            bits as f64
        };
        return write(to, x);
    }
    Some(to.wrap(bits))
}

fn power_of_two(n: u32) -> f64 {
    f64::from_bits((1023 + n as u64) << 52)
}
