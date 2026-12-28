//! Simpler forms of single instructions.
//!
//! Every rule gives exactly the same bits as the instruction that it replaces.

use crate::facts::{Facts, Shape};
use slag_base::List;
use slag_ir::*;

/// How far a rule follows a chain of `with_field` and the like. It keeps the work per instruction constant.
const CHAIN: usize = 64;

/// Appends an instruction with one result, or finds a value that already has it.
pub fn val<P: Phase, F: Facts<P>>(
    f: &mut F,
    out: &mut Builder<P>,
    op: Op,
    data: u32,
    args: &[Val],
    ty: P::Ty,
) -> Val {
    match reduce(f, out, op, data, args, ty) {
        Some(v) => v,
        None => out.val(op, data, args, ty),
    }
}

/// The instruction that makes an operand, if it is `op`.
fn made_by<P: Phase>(out: &Builder<P>, v: Val, op: Op) -> Option<InstId> {
    out.def(v).filter(|d| out.body().insts[*d].op == op)
}

/// A value that has the result of the instruction, if there is a simpler one.
pub fn reduce<P: Phase, F: Facts<P>>(
    f: &mut F,
    out: &mut Builder<P>,
    op: Op,
    data: u32,
    args: &[Val],
    ty: P::Ty,
) -> Option<Val> {
    if args.iter().all(|a| a.is_const())
        && !args.is_empty()
        && let Some(v) = f.fold(op, data, args, ty)
    {
        return Some(v);
    }
    match op {
        Op::Field => field(f, out, args[0], data, ty),
        Op::Elem => elem(f, out, args[0], args[1], ty),
        Op::Swizzle => swizzle(f, out, args[0], Swizzle(data), ty),
        Op::Make => make(f, out, args, ty),
        Op::WithField => {
            let Shape::Struct(fields) = f.shape(ty) else {
                return None;
            };
            gather(f, out, op, args[0], data, args[1], fields.len(), ty)
        }
        Op::WithElem => {
            let i = f.number(args[1])?;
            match f.shape(ty) {
                Shape::Vector(_, n) if i < n as u64 => {
                    let mask = Swizzle::new(&[i as u32]);
                    let v = val(f, out, Op::WithSwizzle, mask.0, &[args[0], args[2]], ty);
                    Some(v)
                }
                Shape::Array(_, n) | Shape::Matrix(_, n) | Shape::Coop(_, n) if i < n as u64 => {
                    gather(f, out, op, args[0], i as u32, args[2], n as usize, ty)
                }
                _ => None,
            }
        }
        Op::WithSwizzle => with_swizzle(f, out, args[0], Swizzle(data), args[1], ty),
        Op::Select => {
            if args[1] == args[2] || f.is_undef(args[2]) {
                return Some(args[1]);
            }
            if f.is_undef(args[1]) {
                return Some(args[2]);
            }
            if let Some(c) = f.number(args[0]) {
                return Some(args[2 - (c != 0) as usize]);
            }
            let (a, b) = (f.number(args[1])?, f.number(args[2])?);
            let same = f.ty_of(out, args[0]) == ty;
            match (a, b) {
                (1, 0) if same => Some(args[0]),
                (0, 1) if same => Some(val(f, out, Op::Not, 0, &[args[0]], ty)),
                _ => None,
            }
        }
        Op::Cast => {
            if f.ty_of(out, args[0]) == ty {
                return Some(args[0]);
            }
            // Every type of numbers has 0 and 1, so a truth value can become the last type at once.
            let d = made_by(out, args[0], op)?;
            let x = out.body().args(d)[0];
            let from = f.ty_of(out, x);
            is_truth(f, from).then(|| val(f, out, op, 0, &[x], ty))
        }
        Op::Transpose => {
            // What has been turned twice can only have another order in memory.
            let d = made_by(out, args[0], op)?;
            let x = out.body().args(d)[0];
            Some(val(f, out, Op::Cast, 0, &[x], ty))
        }
        Op::BitCast => {
            if f.ty_of(out, args[0]) == ty {
                return Some(args[0]);
            }
            let d = made_by(out, args[0], Op::BitCast)?;
            let x = out.body().args(d)[0];
            Some(val(f, out, op, 0, &[x], ty))
        }
        Op::Not | Op::BitNot | Op::Neg => {
            // Turning a sign twice gives the same bits for floats, too.
            let d = made_by(out, args[0], op)?;
            Some(out.body().args(d)[0])
        }
        Op::Load => {
            let v = constant_at(f, out, args[0], CHAIN)?;
            is_short(f, ty).then_some(v)
        }
        Op::Eq | Op::Ne => {
            let (x, n) = match (whole(f, args[0]), whole(f, args[1])) {
                (None, Some((Scalar::Bool, n))) => (args[0], n),
                (Some((Scalar::Bool, n)), None) => (args[1], n),
                _ => return None,
            };
            Some(if (op == Op::Eq) == (n != 0) {
                x
            } else {
                val(f, out, Op::Not, 0, &[x], ty)
            })
        }
        _ if args.len() == 2 => {
            let (a, b) = (args[0], args[1]);
            match (whole(f, a), whole(f, b)) {
                (None, Some((s, n))) => {
                    with_constant(op, s, n, a, b).or_else(|| together(f, out, op, data, a, b, ty))
                }
                (Some((s, n)), None) if commutes(op) => with_constant(op, s, n, b, a),
                _ if a == b => match op {
                    Op::And | Op::Or | Op::BitAnd | Op::BitOr => Some(a),
                    _ => None,
                },
                _ => None,
            }
        }
        _ => None,
    }
}

/// Whether a type is `bool` or consists of `bool`.
fn is_truth<P: Phase, F: Facts<P>>(f: &mut F, ty: P::Ty) -> bool {
    match f.shape(ty) {
        Shape::Vector(t, _) | Shape::Matrix(t, _) => is_truth(f, t),
        _ => ty == f.bool_ty(),
    }
}

/// The number in all components of a constant that is not a float.
fn whole<P: Phase, F: Facts<P>>(f: &F, v: Val) -> Option<(Scalar, u64)> {
    f.every(v).filter(|(s, _)| !s.is_float())
}

fn commutes(op: Op) -> bool {
    matches!(
        op,
        Op::Add | Op::Mul | Op::BitAnd | Op::BitOr | Op::BitXor | Op::And | Op::Or
    )
}

/// `x op n`, where `c` is the constant that holds `n`.
fn with_constant(op: Op, s: Scalar, n: u64, x: Val, c: Val) -> Option<Val> {
    let ones = s.wrap(u64::MAX);
    match (op, n) {
        (Op::Add | Op::Sub | Op::BitOr | Op::BitXor | Op::Or | Op::Shl | Op::Shr, 0) => Some(x),
        (Op::Mul | Op::Div, 1) => Some(x),
        (Op::And, 1) => Some(x),
        (Op::Mul | Op::BitAnd | Op::And, 0) => Some(c),
        (Op::Or, 1) => Some(c),
        (Op::BitAnd, n) if n == ones => Some(x),
        (Op::BitOr, n) if n == ones => Some(c),
        _ => None,
    }
}

/// `x op (n op m)` for `(x op n) op m`, where `m` is the last operand.
///
/// A counter that a loop raises in several steps stays one addition away from its value in the round before.
/// Compilers behind slag follow such a counter only then.
fn together<P: Phase, F: Facts<P>>(
    f: &mut F,
    out: &mut Builder<P>,
    op: Op,
    data: u32,
    from: Val,
    last: Val,
    ty: P::Ty,
) -> Option<Val> {
    // Subtracting twice is subtracting the sum.
    let of_numbers = if op == Op::Sub { Op::Add } else { op };
    if !commutes(of_numbers) {
        return None;
    }
    let d = made_by(out, from, op).filter(|d| out.body().insts[*d].data == data)?;
    let args = out.body().args(d);
    let (x, first, a) = match (whole(f, args[0]), whole(f, args[1])) {
        (None, Some((_, a))) => (args[0], args[1], a),
        (Some((_, a)), None) if commutes(op) => (args[1], args[0], a),
        _ => return None,
    };
    let (s, b) = whole(f, last)?;
    if overflows(of_numbers, s, a, b) {
        return None;
    }
    let n = f.fold(of_numbers, data, &[first, last], ty)?;
    Some(val(f, out, op, data, &[x, n], ty))
}

/// Whether a signed result does not fit its type.
///
/// MSL and GLSL leave open what such a step gives, so none may appear where the program has none.
fn overflows(op: Op, s: Scalar, a: u64, b: u64) -> bool {
    let unused = 64 - s.bits().min(64);
    let wide = |n: u64| i128::from(((n << unused) as i64) >> unused);
    let exact = match op {
        Op::Add => wide(a) + wide(b),
        Op::Mul => wide(a) * wide(b),
        _ => return false,
    };
    s.is_signed() && exact != wide(exact as u64)
}

/// Whether a constant can stand wherever its value is used. A table would be built again at every use.
fn is_short<P: Phase, F: Facts<P>>(f: &mut F, ty: P::Ty) -> bool {
    !matches!(
        f.shape(ty),
        Shape::Array(..) | Shape::Struct(_) | Shape::Coop(..)
    )
}

/// One part of a table that has been read as a whole.
fn part_of_table<P: Phase, F: Facts<P>>(
    f: &mut F,
    out: &Builder<P>,
    ptr: Val,
    index: u32,
    ty: P::Ty,
) -> Option<Val> {
    let table = constant_at(f, out, ptr, CHAIN)?;
    let part = f.part(table, index)?;
    is_short(f, ty).then_some(part)
}

fn constant_at<P: Phase, F: Facts<P>>(
    f: &mut F,
    out: &Builder<P>,
    ptr: Val,
    steps: usize,
) -> Option<Val> {
    if ptr.is_const() {
        return f.stored(ptr);
    }
    let d = out.def(ptr).filter(|_| steps > 0)?;
    let i = out.body().insts[d];
    let args = out.body().args(d);
    let index = match i.op {
        Op::FieldPtr => i.data,
        Op::ElemPtr => u32::try_from(f.number(args[1])?).ok()?,
        _ => return None,
    };
    let whole = constant_at(f, out, args[0], steps - 1)?;
    f.part(whole, index)
}

fn field<P: Phase, F: Facts<P>>(
    f: &mut F,
    out: &mut Builder<P>,
    mut from: Val,
    k: u32,
    ty: P::Ty,
) -> Option<Val> {
    let first = from;
    for _ in 0..CHAIN {
        if from.is_const() {
            return f.part(from, k);
        }
        let Some(d) = out.def(from) else { break };
        let args = out.body().args(d);
        match out.body().insts[d].op {
            Op::Make => return Some(args[k as usize]),
            Op::WithField if out.body().insts[d].data == k => return Some(args[1]),
            Op::WithField => from = args[0],
            Op::Load => return part_of_table(f, out, args[0], k, ty),
            _ => break,
        }
    }
    (from != first).then(|| out.val(Op::Field, k, &[from], ty))
}

fn elem<P: Phase, F: Facts<P>>(
    f: &mut F,
    out: &mut Builder<P>,
    mut from: Val,
    index: Val,
    ty: P::Ty,
) -> Option<Val> {
    let whole = f.ty_of(out, from);
    let shape = f.shape(whole);
    let Some(i) = f.number(index) else {
        // Whichever element it is, it has this value.
        let d = made_by(out, from, Op::Splat)?;
        return matches!(
            shape,
            Shape::Vector(..) | Shape::Array(..) | Shape::Coop(..)
        )
        .then(|| out.body().args(d)[0]);
    };
    let n = match shape {
        Shape::Vector(_, n) | Shape::Matrix(_, n) | Shape::Array(_, n) | Shape::Coop(_, n) => n,
        _ => return None,
    };
    if i >= n as u64 {
        // The pass `outside` finds it and tells the user.
        return None;
    }
    let i = i as u32;
    if matches!(shape, Shape::Vector(..)) {
        return Some(val(f, out, Op::Swizzle, Swizzle::new(&[i]).0, &[from], ty));
    }
    let first = from;
    for _ in 0..CHAIN {
        if from.is_const() {
            return f.part(from, i);
        }
        let Some(d) = out.def(from) else { break };
        let args = out.body().args(d);
        match out.body().insts[d].op {
            Op::Make => return Some(args[i as usize]),
            Op::Splat if matches!(shape, Shape::Array(..)) => return Some(args[0]),
            Op::Splat => {
                let x = args[0];
                // The row of a matrix with one column is a single number.
                return match f.shape(ty) {
                    Shape::Scalar => Some(x),
                    _ => Some(val(f, out, Op::Splat, 0, &[x], ty)),
                };
            }
            Op::WithElem => match f.number(args[1]) {
                Some(j) if j == i as u64 => return Some(args[2]),
                Some(_) => from = args[0],
                None => break,
            },
            // Another order in memory changes no row.
            Op::Cast if matches!(shape, Shape::Matrix(..)) => {
                let have = f.ty_of(out, args[0]);
                match (f.shape(have), &shape) {
                    (Shape::Matrix(a, _), Shape::Matrix(b, _)) if a == *b => {
                        from = out.body().args(d)[0];
                    }
                    _ => break,
                }
            }
            Op::Load => return part_of_table(f, out, args[0], i, ty),
            _ => break,
        }
    }
    (from != first).then(|| out.val(Op::Elem, 0, &[from, index], ty))
}

/// Where component `c` of a vector comes from: a scalar, or a component of another vector.
fn component<P: Phase, F: Facts<P>>(f: &mut F, out: &Builder<P>, v: Val, c: u32) -> (Val, u32) {
    let (mut v, mut c) = (v, c);
    for _ in 0..CHAIN {
        let Some(d) = out.def(v) else { break };
        let args = out.body().args(d);
        let data = Swizzle(out.body().insts[d].data);
        match out.body().insts[d].op {
            Op::Swizzle => (v, c) = (args[0], data.get(c as usize)),
            Op::Splat => return (args[0], 0),
            Op::WithSwizzle => match data.iter().position(|m| m == c) {
                Some(k) => (v, c) = (args[1], k as u32),
                None => v = args[0],
            },
            Op::Make => {
                for k in 0..args.len() {
                    let t = f.ty_of(out, out.body().args(d)[k]);
                    let n = match f.shape(t) {
                        Shape::Vector(_, n) => n,
                        _ => 1,
                    };
                    if c < n {
                        v = out.body().args(d)[k];
                        break;
                    }
                    c -= n;
                }
            }
            _ => break,
        }
    }
    (v, c)
}

/// Builds a vector or scalar of these components with as few instructions as possible.
fn join<P: Phase, F: Facts<P>>(
    f: &mut F,
    out: &mut Builder<P>,
    parts: &[(Val, u32)],
    ty: P::Ty,
) -> Val {
    let scalar = match f.shape(ty) {
        Shape::Vector(s, _) => s,
        _ => ty,
    };
    // Neighbours from one vector become one operand.
    let mut runs: List<Val> = List::new();
    let mut at = 0;
    while at < parts.len() {
        let from = parts[at].0;
        let from_ty = f.ty_of(out, from);
        let width = match f.shape(from_ty) {
            Shape::Vector(_, n) => n,
            _ => 1,
        };
        let mut end = at + 1;
        while end < parts.len() && parts[end].0 == from && width > 1 {
            end += 1;
        }
        let picked: List<u32> = parts[at..end].iter().map(|p| p.1).collect();
        at = end;
        let whole = picked.len() == width as usize && (0..width).eq(picked.iter().copied());
        if whole {
            runs.push(from);
            continue;
        }
        let t = f.vector(scalar, picked.len() as u32);
        let s = Swizzle::new(&picked).0;
        let part = f
            .fold(Op::Swizzle, s, &[from], t)
            .filter(|_| from.is_const());
        runs.push(part.unwrap_or_else(|| out.val(Op::Swizzle, s, &[from], t)));
    }
    match runs[..] {
        [one] => one,
        _ if runs.iter().all(|r| *r == runs[0]) && runs.len() == parts.len() => {
            out.val(Op::Splat, 0, &[runs[0]], ty)
        }
        _ => match f.fold(Op::Make, 0, &runs, ty) {
            Some(v) if runs.iter().all(|r| r.is_const()) => v,
            _ => out.val(Op::Make, 0, &runs, ty),
        },
    }
}

fn swizzle<P: Phase, F: Facts<P>>(
    f: &mut F,
    out: &mut Builder<P>,
    from: Val,
    s: Swizzle,
    ty: P::Ty,
) -> Option<Val> {
    let from_ty = f.ty_of(out, from);
    if from_ty == ty && s.iter().eq(0..s.len() as u32) {
        return Some(from);
    }
    let parts: List<(Val, u32)> = s.iter().map(|c| component(f, out, from, c)).collect();
    if parts.iter().all(|p| p.0 == from) {
        return None;
    }
    // Taking a vector apart is only simpler when it does not take more instructions than before.
    let sources = {
        let mut n = 1;
        for w in parts.windows(2) {
            n += (w[0].0 != w[1].0) as usize;
        }
        n
    };
    let scalars = parts.iter().all(|p| {
        let t = f.ty_of(out, p.0);
        !matches!(f.shape(t), Shape::Vector(..))
    });
    (sources == 1 || scalars).then(|| join(f, out, &parts, ty))
}

fn with_swizzle<P: Phase, F: Facts<P>>(
    f: &mut F,
    out: &mut Builder<P>,
    from: Val,
    mask: Swizzle,
    v: Val,
    ty: P::Ty,
) -> Option<Val> {
    let Shape::Vector(_, n) = f.shape(ty) else {
        return None;
    };
    let mut parts: [Option<(Val, u32)>; 4] = [None; 4];
    for (k, c) in mask.iter().enumerate() {
        parts[c as usize] = Some((v, k as u32));
    }
    let mut base = from;
    for _ in 0..CHAIN {
        if parts[..n as usize].iter().all(|p| p.is_some()) {
            break;
        }
        if base.is_const() && !f.is_undef(base) {
            for (c, p) in parts.iter_mut().enumerate() {
                p.get_or_insert((base, c as u32));
            }
            break;
        }
        let d = out.def(base)?;
        let args = out.body().args(d);
        match out.body().insts[d].op {
            Op::WithSwizzle => {
                let mask = Swizzle(out.body().insts[d].data);
                for (k, c) in mask.iter().enumerate() {
                    parts[c as usize].get_or_insert((args[1], k as u32));
                }
                base = args[0];
            }
            Op::Make | Op::Splat | Op::Swizzle => {
                for (c, p) in parts.iter_mut().enumerate() {
                    p.get_or_insert((base, c as u32));
                }
            }
            _ => return None,
        }
    }
    let mut all = List::with_capacity(4);
    for p in &parts[..n as usize] {
        let (v, c) = (*p)?;
        all.push(component(f, out, v, c));
    }
    Some(join(f, out, &all, ty))
}

/// Finds a `make` that has the value of replacing part `k` of `from`, if all parts are known.
#[expect(clippy::too_many_arguments)]
fn gather<P: Phase, F: Facts<P>>(
    f: &mut F,
    out: &mut Builder<P>,
    op: Op,
    from: Val,
    k: u32,
    v: Val,
    n: usize,
    ty: P::Ty,
) -> Option<Val> {
    if n > CHAIN {
        return None;
    }
    let mut parts: List<Option<Val>> = List::new();
    parts.resize(n, None);
    parts[k as usize] = Some(v);
    let mut missing = n - 1;
    let mut base = from;
    while missing > 0 {
        if base.is_const() {
            if f.is_undef(base) {
                return None;
            }
            for (i, p) in parts.iter_mut().enumerate() {
                if p.is_none() {
                    *p = f.part(base, i as u32);
                }
            }
            break;
        }
        let d = out.def(base)?;
        let i = out.body().insts[d];
        let args = out.body().args(d);
        match i.op {
            o if o == op => {
                let (at, v) = match op {
                    Op::WithField => (i.data as u64, args[1]),
                    _ => (f.number(args[1])?, args[2]),
                };
                let p = parts.get_mut(at as usize)?;
                missing -= p.is_none() as usize;
                p.get_or_insert(v);
                base = args[0];
            }
            Op::Make => {
                for (p, a) in parts.iter_mut().zip(args) {
                    p.get_or_insert(*a);
                }
                break;
            }
            _ => return None,
        }
    }
    let parts: List<Val> = parts.into_iter().collect::<Option<List<Val>>>()?;
    Some(val(f, out, Op::Make, 0, &parts, ty))
}

fn make<P: Phase, F: Facts<P>>(
    f: &mut F,
    out: &mut Builder<P>,
    args: &[Val],
    ty: P::Ty,
) -> Option<Val> {
    if let Shape::Vector(_, n) = f.shape(ty) {
        // `make` of components that are all found elsewhere in one vector.
        let mut parts: List<(Val, u32)> = List::new();
        for &a in args {
            let t = f.ty_of(out, a);
            let width = match f.shape(t) {
                Shape::Vector(_, n) => n,
                _ => 1,
            };
            for c in 0..width {
                parts.push(component(f, out, a, c));
            }
        }
        debug_assert_eq!(parts.len(), n as usize);
        let from = parts[0].0;
        let t = f.ty_of(out, from);
        let vector = matches!(f.shape(t), Shape::Vector(..));
        let same = parts.iter().all(|p| p.0 == from);
        return (same && (vector || !from.is_const())).then(|| join(f, out, &parts, ty));
    }
    // Taking a value apart and putting it together again.
    let mut whole = None;
    for (k, &a) in args.iter().enumerate() {
        let d = out.def(a)?;
        let i = out.body().insts[d];
        let from = out.body().args(d).first().copied()?;
        let same = match i.op {
            Op::Field => i.data as usize == k,
            Op::Elem => f.number(out.body().args(d)[1])? == k as u64,
            _ => false,
        };
        if !same || whole.is_some_and(|w| w != from) {
            return None;
        }
        whole = Some(from);
    }
    let whole = whole?;
    (f.ty_of(out, whole) == ty).then_some(whole)
}

/// Whether a type can be the result of a `select`.
pub fn selectable<P: Phase, F: Facts<P>>(f: &mut F, ty: P::Ty) -> bool {
    matches!(f.shape(ty), Shape::Scalar | Shape::Vector(..))
}
