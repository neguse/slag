//! How the derivative of each instruction follows from those of its operands.
//!
//! There is one description for each instruction, and both directions use it.
//! Going forward, the derivative of a result is the sum of the derivatives of the operands times their factors.
//! Going backward, each operand gets the derivative of the result times its factor.
//!
//! At points where a function has no derivative, the factors are those that upstream chooses.

use super::make::{FieldDual, Make};
use slag_base::{List, text};
use slag_ir::*;
use slag_sema::Res;

/// What the derivative of an operand is multiplied with.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Factor {
    One,
    MinusOne,
    /// A value in the shape of the operand.
    Times(Val),
}

/// The values of an instruction that a factor is computed from.
///
/// Going backward these are not at hand and have to be kept, so only what is asked for counts.
pub(crate) trait Values<'a> {
    fn make(&mut self) -> &mut Make<'a>;
    fn arg(&mut self, i: usize) -> Res<Val>;
    fn result(&mut self) -> Res<Val>;
}

/// How many elements of an array get instructions of their own.
const MOST_ELEMENTS: i64 = 256;

/// Whether a derivative can flow through an instruction without regions and calls.
pub(crate) fn has_rule(op: Op) -> bool {
    is_elementwise(op)
        || matches!(
            op,
            Op::Make
                | Op::Splat
                | Op::Field
                | Op::Elem
                | Op::WithField
                | Op::WithElem
                | Op::Swizzle
                | Op::WithSwizzle
                | Op::Cast
                | Op::Select
                | Op::Dot
                | Op::Cross
                | Op::MatMul
                | Op::Transpose
                | Op::MakeDyn
                | Op::OpenDyn
                | Op::AsType
                | Op::Reinterpret
        )
}

/// Whether each component of the result depends only on the same component of the operands.
pub(crate) fn is_elementwise(op: Op) -> bool {
    matches!(
        op,
        Op::Neg
            | Op::Add
            | Op::Sub
            | Op::Mul
            | Op::Div
            | Op::Rem
            | Op::Abs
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
            | Op::TanhSlope
            | Op::Degrees
            | Op::Radians
            | Op::Saturate
            | Op::Pow
            | Op::Atan2
            | Op::Min
            | Op::Max
            | Op::Clamp
            | Op::Mad
            | Op::Fma
            | Op::Lerp
            | Op::NonUniform
            | Op::Ddx
            | Op::Ddy
    )
}

/// Whether an operand gives the result something, and does not only choose what the result is.
fn is_source(op: Op, i: usize) -> bool {
    !matches!((op, i), (Op::Elem | Op::WithElem, 1) | (Op::Select, 0))
}
/// Whether a derivative says how much a number of this type changes.
///
/// Whole numbers, truth values and enums jump from one value to the next.
/// An extension can make their types differentiable, but such a derivative can only be handed on together with the whole value.
fn is_smooth(m: &Make<'_>, elem: TermId) -> bool {
    elem.as_scalar().is_none_or(|s| s.is_float()) && m.w.is_enum(elem).is_none()
}
/// Whether the derivative of a value of this type is made of those of its parts.
///
/// The derivative of a vector of whole numbers is such a vector again, while that of one of its numbers can have any type.
pub(crate) fn has_parts(m: &Make<'_>, ty: TermId) -> bool {
    let elem = m.w.element(ty);
    elem == ty || is_smooth(m, elem)
}
/// Whether an instruction makes new numbers, and does not only hand on those that it gets.
fn calculates(op: Op) -> bool {
    is_elementwise(op) || matches!(op, Op::Cast | Op::Dot | Op::Cross | Op::MatMul)
}
/// Whether the derivatives of values of this type can go through an instruction.
fn goes_through(m: &Make<'_>, op: Op, ty: TermId) -> bool {
    Way::new(m, ty).is_open(op)
}

/// The instructions that the derivatives of a type can go through.
#[derive(Clone, Copy)]
pub(crate) struct Way {
    has_parts: bool,
    is_smooth: bool,
}

impl Way {
    pub fn new(m: &Make<'_>, ty: TermId) -> Way {
        let has_parts = has_parts(m, ty);
        Way {
            has_parts,
            is_smooth: has_parts && is_smooth(m, m.w.element(ty)),
        }
    }
    pub fn is_open(self, op: Op) -> bool {
        match calculates(op) {
            true => self.is_smooth,
            false => self.has_parts,
        }
    }
}

/// The factor of operand `i` of an elementwise instruction whose result has type `ty`. `None` is zero.
pub(crate) fn factor<'a>(
    v: &mut impl Values<'a>,
    op: Op,
    i: usize,
    ty: TermId,
) -> Res<Option<Factor>> {
    use Factor::*;
    Ok(Some(match (op, i) {
        (Op::Add, _) | (Op::Sub, 0) | (Op::Rem, 0) | (Op::Frac, _) | (Op::NonUniform, _) => One,
        (Op::Mad | Op::Fma, 2) => One,
        (Op::Neg, _) | (Op::Sub, _) => MinusOne,
        (Op::Rem, _) => return Ok(None),
        (Op::Mul, i) => Times(v.arg(1 - i)?),
        (Op::Mad | Op::Fma, i) => Times(v.arg(1 - i)?),
        (Op::Div, 0) => {
            let y = v.arg(1)?;
            let m = v.make();
            let one = m.number(ty, 1.0);
            Times(m.div(one, y, ty))
        }
        (Op::Div, _) => {
            let (x, y) = (v.arg(0)?, v.arg(1)?);
            let m = v.make();
            let top = m.neg(x, ty);
            let below = m.mul(y, y, ty);
            Times(m.div(top, below, ty))
        }
        (Op::Abs, _) => {
            let x = v.arg(0)?;
            Times(v.make().op(Op::Sign, &[x], ty))
        }
        (Op::Sqrt, _) => {
            // The bound keeps the derivative finite at zero.
            let x = v.arg(0)?;
            let m = v.make();
            let least = m.number(ty, 1e-7);
            let x = m.op(Op::Max, &[least, x], ty);
            let root = m.op(Op::Sqrt, &[x], ty);
            let half = m.number(ty, 0.5);
            Times(m.div(half, root, ty))
        }
        (Op::RSqrt, _) => {
            let x = v.arg(0)?;
            let m = v.make();
            let root = m.op(Op::Sqrt, &[x], ty);
            let below = m.mul(x, root, ty);
            let top = m.number(ty, -0.5);
            Times(m.div(top, below, ty))
        }
        (Op::Rcp, _) => {
            let x = v.arg(0)?;
            let m = v.make();
            let square = m.mul(x, x, ty);
            let least = m.number(ty, 1e-7);
            let below = m.op(Op::Max, &[least, square], ty);
            let top = m.number(ty, -1.0);
            Times(m.div(top, below, ty))
        }
        (Op::Exp, _) => Times(v.result()?),
        (Op::Exp2, _) => scaled(v, ty, core::f64::consts::LN_2)?,
        (Op::Exp10, _) => scaled(v, ty, core::f64::consts::LN_10)?,
        (Op::Log, _) => inverse_of(v, ty, 1.0)?,
        (Op::Log2, _) => inverse_of(v, ty, core::f64::consts::LN_2)?,
        (Op::Log10, _) => inverse_of(v, ty, core::f64::consts::LN_10)?,
        (Op::Sin, _) => {
            let x = v.arg(0)?;
            Times(v.make().op(Op::Cos, &[x], ty))
        }
        (Op::Cos, _) => {
            let x = v.arg(0)?;
            let m = v.make();
            let s = m.op(Op::Sin, &[x], ty);
            Times(m.neg(s, ty))
        }
        (Op::Tan, _) => {
            let x = v.arg(0)?;
            let m = v.make();
            let c = m.op(Op::Cos, &[x], ty);
            let square = m.mul(c, c, ty);
            let one = m.number(ty, 1.0);
            Times(m.div(one, square, ty))
        }
        (Op::Tanh, _) => {
            let x = v.arg(0)?;
            Times(v.make().op(Op::TanhSlope, &[x], ty))
        }
        (Op::TanhSlope, _) => {
            let (x, slope) = (v.arg(0)?, v.result()?);
            let m = v.make();
            let y = m.op(Op::Tanh, &[x], ty);
            let by = m.number(ty, -2.0);
            let y = m.mul(by, y, ty);
            Times(m.mul(y, slope, ty))
        }
        (Op::Sinh, _) => {
            let x = v.arg(0)?;
            Times(v.make().op(Op::Cosh, &[x], ty))
        }
        (Op::Cosh, _) => {
            let x = v.arg(0)?;
            Times(v.make().op(Op::Sinh, &[x], ty))
        }
        // One over the root of `a * x * x + b`.
        (Op::Asin, _) => over_root(v, ty, 1.0, -1.0, 1.0)?,
        (Op::Acos, _) => over_root(v, ty, -1.0, -1.0, 1.0)?,
        (Op::Asinh, _) => over_root(v, ty, 1.0, 1.0, 1.0)?,
        (Op::Acosh, _) => over_root(v, ty, 1.0, 1.0, -1.0)?,
        (Op::Atan | Op::Atanh, _) => {
            let x = v.arg(0)?;
            let m = v.make();
            let square = m.mul(x, x, ty);
            let one = m.number(ty, 1.0);
            let below = match op {
                Op::Atan => m.add(one, square, ty),
                _ => m.sub(one, square, ty),
            };
            Times(m.div(one, below, ty))
        }
        (Op::Degrees, _) => Times(v.make().number(ty, 180.0 / core::f64::consts::PI)),
        (Op::Radians, _) => Times(v.make().number(ty, core::f64::consts::PI / 180.0)),
        (Op::Saturate, _) => {
            let x = v.arg(0)?;
            let m = v.make();
            let (zero, one) = (m.zero(ty), m.number(ty, 1.0));
            let above = m.compare(Op::Ge, x, zero, ty);
            let below = m.compare(Op::Le, x, one, ty);
            let inside = both(m, above, below, ty);
            Times(m.select(inside, one, zero, ty))
        }
        (Op::Pow, i) => {
            let (x, y) = (v.arg(0)?, v.arg(1)?);
            let power = v.result()?;
            let m = v.make();
            let f = if i == 0 {
                let top = m.mul(power, y, ty);
                m.div(top, x, ty)
            } else {
                let log = m.op(Op::Log, &[x], ty);
                m.mul(power, log, ty)
            };
            // Powers of numbers that are not positive count as constant.
            let small = is_small(m, x, ty);
            let zero = m.zero(ty);
            Times(m.select(small, zero, f, ty))
        }
        (Op::Atan2, i) => {
            let (y, x) = (v.arg(0)?, v.arg(1)?);
            let m = v.make();
            let xx = m.mul(x, x, ty);
            let yy = m.mul(y, y, ty);
            let below = m.add(xx, yy, ty);
            let top = if i == 0 { x } else { m.neg(y, ty) };
            Times(m.div(top, below, ty))
        }
        (Op::Min | Op::Max, i) => {
            let (own, other) = (v.arg(i)?, v.arg(1 - i)?);
            let m = v.make();
            let (wins, loses) = match op {
                Op::Max => (Op::Gt, Op::Lt),
                _ => (Op::Lt, Op::Gt),
            };
            let (zero, one) = (m.zero(ty), m.number(ty, 1.0));
            let half = m.number(ty, 0.5);
            let loses = m.compare(loses, own, other, ty);
            let rest = m.select(loses, zero, half, ty);
            let wins = m.compare(wins, own, other, ty);
            Times(m.select(wins, one, rest, ty))
        }
        (Op::Clamp, i) => {
            let (x, low, high) = (v.arg(0)?, v.arg(1)?, v.arg(2)?);
            let m = v.make();
            let (zero, one) = (m.zero(ty), m.number(ty, 1.0));
            let here = match i {
                0 => {
                    let above = m.compare(Op::Ge, x, low, ty);
                    let below = m.compare(Op::Le, x, high, ty);
                    both(m, above, below, ty)
                }
                1 => m.compare(Op::Lt, x, low, ty),
                _ => m.compare(Op::Gt, x, high, ty),
            };
            Times(m.select(here, one, zero, ty))
        }
        (Op::Lerp, 0) => {
            let t = v.arg(2)?;
            let m = v.make();
            let one = m.number(ty, 1.0);
            Times(m.sub(one, t, ty))
        }
        (Op::Lerp, 1) => Times(v.arg(2)?),
        (Op::Lerp, _) => {
            let (a, b) = (v.arg(0)?, v.arg(1)?);
            Times(v.make().sub(b, a, ty))
        }
        _ => return Ok(None),
    }))
}

/// Whether `pow` treats a base as if it were zero.
pub(crate) fn is_small(m: &mut Make<'_>, x: Val, ty: TermId) -> Val {
    let least = m.number(ty, 1e-6);
    m.compare(Op::Lt, x, least, ty)
}
fn both(m: &mut Make<'_>, a: Val, b: Val, ty: TermId) -> Val {
    let to = m.bools(ty);
    m.op(Op::And, &[a, b], to)
}
fn scaled<'a>(v: &mut impl Values<'a>, ty: TermId, by: f64) -> Res<Factor> {
    let r = v.result()?;
    let m = v.make();
    let by = m.number(ty, by);
    Ok(Factor::Times(m.mul(r, by, ty)))
}
/// `1 / (x * by)`
fn inverse_of<'a>(v: &mut impl Values<'a>, ty: TermId, by: f64) -> Res<Factor> {
    let x = v.arg(0)?;
    let m = v.make();
    let below = if by == 1.0 {
        x
    } else {
        let by = m.number(ty, by);
        m.mul(x, by, ty)
    };
    let one = m.number(ty, 1.0);
    Ok(Factor::Times(m.div(one, below, ty)))
}
/// `top / sqrt(a * x * x + b)`
fn over_root<'a>(v: &mut impl Values<'a>, ty: TermId, top: f64, a: f64, b: f64) -> Res<Factor> {
    let x = v.arg(0)?;
    let m = v.make();
    let square = m.mul(x, x, ty);
    let b = m.number(ty, b);
    let inside = match a < 0.0 {
        true => m.sub(b, square, ty),
        false => m.add(square, b, ty),
    };
    let root = m.op(Op::Sqrt, &[inside], ty);
    let top = m.number(ty, top);
    Ok(Factor::Times(m.div(top, root, ty)))
}

impl Factor {
    /// The product with a derivative.
    pub fn apply(self, m: &mut Make<'_>, d: Val, ty: TermId) -> Val {
        match self {
            Factor::One => d,
            Factor::MinusOne => m.neg(d, ty),
            Factor::Times(f) => m.mul(f, d, ty),
        }
    }
}

/// The derivative of the result, from those of the operands. An operand without one counts as zero.
pub(crate) fn forward<'a>(
    v: &mut impl Values<'a>,
    inst: &Inst,
    ty: TermId,
    arg_types: &[TermId],
    duals: &[Option<Val>],
) -> Res<Option<Val>> {
    let op = inst.op;
    let mut duals = List::from(duals);
    for (i, (d, &t)) in duals.iter_mut().zip(arg_types).enumerate() {
        *d = d.filter(|_| is_source(op, i) && goes_through(v.make(), op, t));
    }
    if duals.iter().all(|d| d.is_none()) || !goes_through(v.make(), op, ty) {
        return Ok(None);
    }
    let Some(to) = v.make().differential(ty)? else {
        return Ok(None);
    };
    if is_elementwise(op) {
        let mut sum: Option<Val> = None;
        for (i, d) in duals.iter().enumerate() {
            let Some(d) = *d else {
                continue;
            };
            let part = match op {
                // A difference between pixels is linear.
                Op::Ddx | Op::Ddy => v.make().b.val(op, inst.data, &[d], to),
                _ => {
                    let Some(f) = factor(v, op, i, ty)? else {
                        continue;
                    };
                    f.apply(v.make(), d, to)
                }
            };
            sum = Some(match sum {
                Some(s) => v.make().add(s, part, to),
                None => part,
            });
        }
        return Ok(sum);
    }
    let m = v.make();
    // The derivative of an operand, which is zero when there is none.
    let full = |m: &mut Make<'a>, i: usize| -> Res<Val> {
        match duals[i] {
            Some(d) => Ok(d),
            None => {
                let d = m.differential(arg_types[i])?.unwrap_or(arg_types[i]);
                Ok(m.zero(d))
            }
        }
    };
    Ok(Some(match op {
        Op::Make if is_struct(m, ty) => {
            let mut parts = m.zeros_of(to)?;
            for (i, d) in duals.iter().enumerate() {
                match v.make().field_dual(ty, i as u32)? {
                    FieldDual::Field(at) => {
                        if let (Some(d), Some(p)) = (d, parts.get_mut(at as usize)) {
                            *p = *d;
                        }
                    }
                    FieldDual::Same(at) => {
                        let x = v.arg(i)?;
                        if let Some(p) = parts.get_mut(at as usize) {
                            *p = x;
                        }
                    }
                    FieldDual::None => {}
                }
            }
            v.make().op(Op::Make, &parts, to)
        }
        Op::Make => {
            let mut parts = List::new();
            for i in 0..duals.len() {
                parts.push(full(m, i)?);
            }
            m.op(Op::Make, &parts, to)
        }
        Op::Splat | Op::Swizzle | Op::Cast | Op::Transpose => {
            let d = full(m, 0)?;
            m.b.val(op, inst.data, &[d], to)
        }
        Op::Reinterpret => {
            let d = full(m, 0)?;
            m.reinterpret(d, arg_types[0], ty)?
        }
        Op::MakeDyn => {
            let d = full(m, 0)?;
            let inner = m.differential(arg_types[0])?.unwrap_or(TermId::ERROR);
            m.derivative_box(d, inner, to)?
        }
        Op::OpenDyn | Op::AsType => {
            let d = full(m, 0)?;
            m.derivative_inside(d, ty, to)?
        }
        Op::Field => {
            let FieldDual::Field(at) = m.field_dual(arg_types[0], inst.data)? else {
                return Ok(None);
            };
            let d = full(m, 0)?;
            m.b.val(Op::Field, at, &[d], to)
        }
        Op::Elem => {
            let d = full(m, 0)?;
            let i = v.arg(1)?;
            v.make().op(Op::Elem, &[d, i], to)
        }
        Op::WithField => {
            let d = full(m, 0)?;
            match m.field_dual(ty, inst.data)? {
                FieldDual::Field(at) => {
                    let part = full(m, 1)?;
                    m.b.val(Op::WithField, at, &[d, part], to)
                }
                FieldDual::Same(at) => {
                    let x = v.arg(1)?;
                    v.make().b.val(Op::WithField, at, &[d, x], to)
                }
                FieldDual::None => d,
            }
        }
        Op::WithElem => {
            let (d, part) = (full(m, 0)?, full(m, 2)?);
            let i = v.arg(1)?;
            v.make().op(Op::WithElem, &[d, i, part], to)
        }
        Op::WithSwizzle => {
            let (d, part) = (full(m, 0)?, full(m, 1)?);
            m.b.val(Op::WithSwizzle, inst.data, &[d, part], to)
        }
        Op::Select => {
            let (a, b) = (full(m, 1)?, full(m, 2)?);
            let c = v.arg(0)?;
            v.make().select(c, a, b, to)
        }
        Op::Dot | Op::Cross | Op::MatMul => {
            let mut sum: Option<Val> = None;
            for (i, d) in duals.iter().enumerate() {
                let &Some(d) = d else {
                    continue;
                };
                let other = v.arg(1 - i)?;
                let m = v.make();
                let args = if i == 0 { [d, other] } else { [other, d] };
                let part = m.op(op, &args, to);
                sum = Some(match sum {
                    Some(s) => m.add(s, part, to),
                    None => part,
                });
            }
            return Ok(sum);
        }
        _ => return Ok(None),
    }))
}

/// What each operand gets from the derivative of the result. Only operands that `wanted` names are looked at.
pub(crate) fn backward<'a>(
    v: &mut impl Values<'a>,
    inst: &Inst,
    ty: TermId,
    arg_types: &[TermId],
    wanted: &[bool],
    d: Val,
) -> Res<List<(usize, Val)>> {
    let mut out = List::new();
    let Some(from) = v.make().differential(ty)? else {
        return Ok(out);
    };
    let op = inst.op;
    if !goes_through(v.make(), op, ty) {
        return Ok(out);
    }
    // The component of a vector at which the next operand of `make` starts.
    let mut at = 0;
    for (i, &t) in arg_types.iter().enumerate() {
        let first = at;
        at += v.make().components(t);
        if !wanted[i] || !is_source(op, i) || !goes_through(v.make(), op, t) {
            continue;
        }
        let Some(to) = v.make().differential(t)? else {
            continue;
        };
        if is_elementwise(op) {
            if let Some(f) = factor(v, op, i, ty)? {
                out.push((i, f.apply(v.make(), d, to)));
            }
            continue;
        }
        let m = v.make();
        let part = match op {
            Op::Make if is_struct(m, ty) => {
                let FieldDual::Field(at) = m.field_dual(ty, i as u32)? else {
                    continue;
                };
                m.b.val(Op::Field, at, &[d], to)
            }
            Op::Make if m.w.as_vector(ty).is_some() => {
                let n = m.components(t);
                let parts: List<u32> = (first..first + n).collect();
                m.b.val(Op::Swizzle, Swizzle::new(&parts).0, &[d], to)
            }
            Op::Make => m.elem(d, i as i64, to),
            Op::Splat => m.total(d, from, to)?,
            Op::Field => {
                let FieldDual::Field(at) = m.field_dual(t, inst.data)? else {
                    continue;
                };
                if m.w.optional_content(to).is_some() {
                    // The value may be read before anybody asks whether there is one.
                    let whole = v.arg(0)?;
                    let m = v.make();
                    let has = m.b.val(Op::Field, 1, &[whole], TermId::BOOL);
                    m.op(Op::Make, &[d, has], to)
                } else {
                    let zero = m.zero(to);
                    m.b.val(Op::WithField, at, &[zero, d], to)
                }
            }
            Op::Elem => {
                let i = v.arg(1)?;
                let m = v.make();
                let zero = m.zero(to);
                m.op(Op::WithElem, &[zero, i, d], to)
            }
            Op::WithField => match (i, m.field_dual(ty, inst.data)?) {
                (0, FieldDual::Field(at)) => {
                    let part = m.fields(from)?.get(at as usize).copied();
                    let zero = m.zero(part.unwrap_or(TermId::ERROR));
                    m.b.val(Op::WithField, at, &[d, zero], to)
                }
                (0, _) => d,
                (_, FieldDual::Field(at)) => m.b.val(Op::Field, at, &[d], to),
                _ => continue,
            },
            Op::WithElem => {
                let at = v.arg(1)?;
                let m = v.make();
                if i == 0 {
                    let part = m.differential(arg_types[2])?.unwrap_or(TermId::ERROR);
                    let zero = m.zero(part);
                    m.op(Op::WithElem, &[d, at, zero], to)
                } else {
                    m.op(Op::Elem, &[d, at], to)
                }
            }
            Op::Swizzle => {
                // A component that the result has more than once gets the sum.
                let mask = Swizzle(inst.data);
                if m.is_scalar(t) {
                    m.total(d, from, to)?
                } else {
                    let elem = m.w.element(to);
                    let mut sum = m.zero(to);
                    for (n, c) in mask.iter().enumerate() {
                        let part = if m.is_scalar(from) {
                            d
                        } else {
                            m.elem(d, n as i64, elem)
                        };
                        let old = m.elem(sum, c as i64, elem);
                        let new = m.add(old, part, elem);
                        let c = m.int(c as i64);
                        sum = m.op(Op::WithElem, &[sum, c, new], to);
                    }
                    sum
                }
            }
            Op::WithSwizzle if i == 0 => {
                let part = m.zero(arg_types[1]);
                m.b.val(Op::WithSwizzle, inst.data, &[d, part], to)
            }
            Op::WithSwizzle => m.b.val(Op::Swizzle, inst.data, &[d], to),
            Op::Cast => m.op(Op::Cast, &[d], to),
            Op::Reinterpret => m.reinterpret(d, ty, t)?,
            Op::MakeDyn => m.derivative_inside(d, t, to)?,
            Op::OpenDyn | Op::AsType => m.derivative_box(d, from, to)?,
            Op::Transpose => m.op(Op::Transpose, &[d], to),
            Op::Select => {
                let c = v.arg(0)?;
                let m = v.make();
                let zero = m.zero(to);
                match i {
                    1 => m.select(c, d, zero, to),
                    _ => m.select(c, zero, d, to),
                }
            }
            Op::Dot => {
                let other = v.arg(1 - i)?;
                let m = v.make();
                let d = m.splat(d, to);
                m.mul(other, d, to)
            }
            Op::Cross => {
                let other = v.arg(1 - i)?;
                let args = if i == 0 { [other, d] } else { [d, other] };
                v.make().op(Op::Cross, &args, to)
            }
            Op::MatMul => {
                let other = v.arg(1 - i)?;
                v.make().product_part(i, d, other, arg_types, to)?
            }
            _ => continue,
        };
        out.push((i, part));
    }
    Ok(out)
}

fn is_struct(m: &Make<'_>, ty: TermId) -> bool {
    m.w.as_vector(ty).is_none()
        && m.w.as_matrix(ty).is_none()
        && m.w.as_array(ty).is_none()
        && m.w.as_coop_vec(ty).is_none()
        && !m.is_scalar(ty)
}

impl Make<'_> {
    /// How many numbers a scalar or vector has.
    pub fn components(&self, ty: TermId) -> u32 {
        match self.w.as_vector(ty) {
            Some((_, n)) => self.w.terms.as_int(n).unwrap_or(0) as u32,
            None => 1,
        }
    }
    fn length(&self, n: TermId) -> i64 {
        self.w.terms.as_int(n).unwrap_or(0)
    }
    /// A zero for each field of a struct.
    pub fn zeros_of(&mut self, ty: TermId) -> Res<List<Val>> {
        let fields = self.fields(ty)?;
        Ok(fields.into_iter().map(|t| self.zero(t)).collect())
    }
    /// The derivative of a value that keeps its bits under another type, given that of the value before.
    ///
    /// Parts without a derivative move the others, so each derivative first goes to the place of its own part.
    fn reinterpret(&mut self, d: Val, from: TermId, to: TermId) -> Res<Val> {
        let whole = self.whole_with(d, from)?;
        let new = self.op(Op::Reinterpret, &[whole], to);
        self.derivative_of(new, to)
    }
    /// Whether the derivative of a value has the type of the value itself.
    fn is_like_its_derivative(&mut self, ty: TermId) -> Res<bool> {
        let d = self.differential(ty)?;
        Ok(d.is_some_and(|d| self.w.same_type(d, ty)))
    }
    /// The elements of an array one by one. `None` when it has too many, which is reported.
    fn elements(&mut self, ty: TermId) -> Res<Option<(TermId, i64)>> {
        let Some((elem, n)) = self.w.as_array(ty) else {
            return Ok(None);
        };
        let n = self.length(n);
        if n > MOST_ELEMENTS {
            let name = self.w.show(ty);
            self.env().unsupported(
                text!("the derivative of 'reinterpret' for the {n} elements of '{name}'"),
                "convert the elements in a loop",
            );
        }
        Ok(Some((elem, n.min(MOST_ELEMENTS))))
    }
    /// A value of a type with the parts of a derivative in the place of its own, and zeros where there is none.
    fn whole_with(&mut self, d: Val, ty: TermId) -> Res<Val> {
        if self.is_like_its_derivative(ty)? {
            return Ok(d);
        }
        let mut parts = List::new();
        if let Some((elem, n)) = self.elements(ty)? {
            let part = self.differential(elem)?.unwrap_or(TermId::ERROR);
            for i in 0..n {
                let x = self.elem(d, i, part);
                parts.push(self.whole_with(x, elem)?);
            }
            return Ok(self.tuple(&parts, ty));
        }
        for (i, t) in self.fields(ty)?.into_iter().enumerate() {
            parts.push(match self.field_dual(ty, i as u32)? {
                FieldDual::Field(at) => {
                    let part = self.differential(t)?.unwrap_or(TermId::ERROR);
                    let x = self.b.val(Op::Field, at, &[d], part);
                    self.whole_with(x, t)?
                }
                FieldDual::Same(at) => self.b.val(Op::Field, at, &[d], t),
                FieldDual::None => self.zero(t),
            });
        }
        Ok(self.tuple(&parts, ty))
    }
    /// The opposite of [`Make::whole_with`]: what the parts with a derivative hold.
    fn derivative_of(&mut self, v: Val, ty: TermId) -> Res<Val> {
        if self.is_like_its_derivative(ty)? {
            return Ok(v);
        }
        let to = self.differential(ty)?.unwrap_or(TermId::ERROR);
        if let Some((elem, n)) = self.elements(ty)? {
            let mut parts = List::new();
            for i in 0..n {
                let x = self.elem(v, i, elem);
                parts.push(self.derivative_of(x, elem)?);
            }
            return Ok(self.tuple(&parts, to));
        }
        let mut parts = self.zeros_of(to)?;
        for (i, t) in self.fields(ty)?.into_iter().enumerate() {
            let i = i as u32;
            let dual = self.field_dual(ty, i)?;
            let (FieldDual::Field(at) | FieldDual::Same(at)) = dual else {
                continue;
            };
            let x = self.b.val(Op::Field, i, &[v], t);
            let x = match dual {
                FieldDual::Field(_) => self.derivative_of(x, t)?,
                _ => x,
            };
            if let Some(p) = parts.get_mut(at as usize) {
                *p = x;
            }
        }
        Ok(self.tuple(&parts, to))
    }
    /// The sum of all elements that `splat` would have filled with one value.
    fn total(&mut self, d: Val, from: TermId, to: TermId) -> Res<Val> {
        if self.is_scalar(from) {
            return Ok(d);
        }
        let many = self.w.as_array(from).or_else(|| self.w.as_coop_vec(from));
        if let Some((_, n)) = many {
            let mut sum = self.elem(d, 0, to);
            for i in 1..self.length(n) {
                let part = self.elem(d, i, to);
                sum = self.sum(sum, part, to)?;
            }
            return Ok(sum);
        }
        if let Some([_, rows, _, _]) = self.w.as_matrix(from) {
            let row = self.row_type(from);
            let mut sum = self.elem(d, 0, row);
            for i in 1..self.length(rows) {
                let part = self.elem(d, i, row);
                sum = self.add(sum, part, row);
            }
            return self.total(sum, row, to);
        }
        let mut sum = self.elem(d, 0, to);
        for i in 1..self.components(from) {
            let part = self.elem(d, i as i64, to);
            sum = self.add(sum, part, to);
        }
        Ok(sum)
    }
    /// What operand `i` of a product with matrices gets.
    fn product_part(
        &mut self,
        i: usize,
        d: Val,
        other: Val,
        types: &[TermId],
        to: TermId,
    ) -> Res<Val> {
        let is_vector = |m: &Self, t| m.w.as_matrix(t).is_none();
        let (left, right) = (types[0], types[1]);
        if i == 0 && is_vector(self, left) || i == 1 && is_vector(self, right) {
            // The matrix is multiplied with the derivative from its other side.
            let args = if i == 0 { [other, d] } else { [d, other] };
            return Ok(self.op(Op::MatMul, &args, to));
        }
        if is_vector(self, left) || is_vector(self, right) {
            // Row by row, the product of a component of one vector with all of the other.
            let (by, row) = if i == 0 { (d, other) } else { (other, d) };
            let row_type = self.row_type(to);
            let elem = self.w.element(to);
            let rows = self.w.as_matrix(to).map_or(0, |m| self.length(m[1]));
            let mut parts = List::new();
            for r in 0..rows {
                let x = self.elem(by, r, elem);
                let x = self.splat(x, row_type);
                parts.push(self.mul(x, row, row_type));
            }
            return Ok(self.op(Op::Make, &parts, to));
        }
        let turned = |m: &mut Self, t: TermId| match m.w.as_matrix(t) {
            Some([e, r, c, l]) => {
                let sym = m.w.known.matrix;
                m.w.terms.reference(sym, &[e, c, r, l])
            }
            None => t,
        };
        Ok(if i == 0 {
            let t = turned(self, right);
            let other = self.op(Op::Transpose, &[other], t);
            self.op(Op::MatMul, &[d, other], to)
        } else {
            let t = turned(self, left);
            let other = self.op(Op::Transpose, &[other], t);
            self.op(Op::MatMul, &[other, d], to)
        })
    }
}
/// Whether an instruction is written with simpler ones before its derivative is taken.
pub(crate) fn has_definition(op: Op) -> bool {
    matches!(
        op,
        Op::Length
            | Op::Distance
            | Op::Normalize
            | Op::Reflect
            | Op::Refract
            | Op::SmoothStep
            | Op::Determinant
    )
}

/// Computes an instruction with simpler ones. `ty` is the type of the result.
pub(crate) fn define(m: &mut Make<'_>, op: Op, args: &[Val], ty: TermId) -> Res<Option<Val>> {
    let elem = m.w.element(ty);
    let t = m.ty(args[0])?;
    let length = |m: &mut Make<'_>, x: Val| {
        let square = m.op(Op::Dot, &[x, x], elem);
        m.op(Op::Sqrt, &[square], elem)
    };
    Ok(Some(match op {
        Op::Length => length(m, args[0]),
        Op::Distance => {
            let d = m.sub(args[1], args[0], t);
            length(m, d)
        }
        Op::Normalize => {
            let len = length(m, args[0]);
            let one = m.number(elem, 1.0);
            let r = m.div(one, len, elem);
            let r = m.splat(r, ty);
            m.mul(args[0], r, ty)
        }
        Op::Reflect => {
            let along = m.op(Op::Dot, &[args[0], args[1]], elem);
            let two = m.number(elem, 2.0);
            let twice = m.mul(two, along, elem);
            let twice = m.splat(twice, ty);
            let part = m.mul(args[1], twice, ty);
            m.sub(args[0], part, ty)
        }
        Op::Refract => {
            let (i, n, eta) = (args[0], args[1], args[2]);
            let one = m.number(elem, 1.0);
            let zero = m.zero(elem);
            let along = m.op(Op::Dot, &[n, i], elem);
            let square = m.mul(along, along, elem);
            let rest = m.sub(one, square, elem);
            let eta2 = m.mul(eta, eta, elem);
            let lost = m.mul(eta2, rest, elem);
            let k = m.sub(one, lost, elem);
            let inside = m.op(Op::Max, &[zero, k], elem);
            let root = m.op(Op::Sqrt, &[inside], elem);
            let scaled = m.mul(eta, along, elem);
            let by = m.add(scaled, root, elem);
            let by = m.splat(by, ty);
            let back = m.mul(by, n, ty);
            let eta = m.splat(eta, ty);
            let on = m.mul(eta, i, ty);
            let bent = m.sub(on, back, ty);
            let none = m.zero(ty);
            let total = m.compare(Op::Lt, k, zero, elem);
            m.select(total, none, bent, ty)
        }
        Op::SmoothStep => {
            let (low, high, x) = (args[0], args[1], args[2]);
            let on = m.sub(x, low, ty);
            let range = m.sub(high, low, ty);
            let t = m.div(on, range, ty);
            let t = m.op(Op::Saturate, &[t], ty);
            let (two, three) = (m.number(ty, 2.0), m.number(ty, 3.0));
            let square = m.mul(t, t, ty);
            let twice = m.mul(two, t, ty);
            let rest = m.sub(three, twice, ty);
            m.mul(square, rest, ty)
        }
        Op::Determinant => {
            let n = m.w.as_matrix(t).map_or(1, |x| m.length(x[1]));
            let row = m.row_type(t);
            let mut cells: List<List<Val>> = List::new();
            for r in 0..n {
                let row_value = m.elem(args[0], r, row);
                cells.push((0..n).map(|c| m.elem(row_value, c, elem)).collect());
            }
            let columns: List<usize> = (0..n as usize).collect();
            minor(m, &cells, 0, &columns, elem)
        }
        _ => return Ok(None),
    }))
}
/// The determinant of the rows from `row` on, in these columns. A matrix has at most four rows.
fn minor(m: &mut Make<'_>, cells: &[List<Val>], row: usize, columns: &[usize], ty: TermId) -> Val {
    if let [only] = columns {
        return cells[row][*only];
    }
    let mut sum: Option<Val> = None;
    for (i, &c) in columns.iter().enumerate() {
        let rest: List<usize> = columns.iter().copied().filter(|&x| x != c).collect();
        let part = minor(m, cells, row + 1, &rest, ty);
        let part = m.mul(cells[row][c], part, ty);
        sum = Some(match sum {
            None => part,
            Some(s) if i % 2 == 1 => m.sub(s, part, ty),
            Some(s) => m.add(s, part, ty),
        });
    }
    sum.unwrap_or_else(|| m.zero(ty))
}
