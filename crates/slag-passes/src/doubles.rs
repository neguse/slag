//! Functions of numbers with 64 bits, which Direct3D has only for smaller ones.
//!
//! They look at the two words of a number, because integers of 64 bits would be one more thing that a device has to have.

use crate::facts::{Facts, Shape};
use crate::ops::{Write, Writer};
use slag_base::{Diag, Diags, List, Span, list, text};
use slag_ir::*;

/// The exponent field of 1.0.
const BIAS: u64 = 1023;
/// How many bits a fraction has.
const FRACTION: u64 = 52;
/// How many of them are in the high word.
const HIGH: u64 = 20;
const SIGN: u64 = 1 << 31;
/// The high word of an infinite number without its sign.
const INFINITE: u64 = 0x7ff << HIGH;

/// No number can be multiplied by a larger power of two, or a smaller one, without overflowing or vanishing.
const FARTHEST: f64 = 2200.0;

/// Does the same with each part of vectors or matrices, and puts the results together.
fn split(
    w: &mut Writer,
    args: &[Val],
    next: &mut dyn FnMut(&mut Writer, &[Val]) -> List<Val>,
) -> List<Val> {
    let from = w.from;
    let (Shape::Vector(part, n) | Shape::Matrix(part, n)) = Facts::<Mono>::shape(w.t, from) else {
        return next(w, args);
    };
    let mut parts: List<List<Val>> = List::new();
    for &a in args {
        let ty = Facts::<Mono>::ty_of(w.t, w.out, a);
        parts.push(w.parts(a, ty));
    }
    w.from = part;
    let mut results: List<List<Val>> = List::new();
    for k in 0..n as usize {
        let args: List<Val> = parts.iter().map(|p| p[k]).collect();
        for (r, v) in next(w, &args).into_iter().enumerate() {
            if k == 0 {
                results.push(List::new());
            }
            results[r].push(v);
        }
    }
    w.from = from;
    let mut whole = List::new();
    for all in &results {
        let ty = Facts::<Mono>::ty_of(w.t, w.out, all[0]);
        let s = w.scalar(ty);
        let ty = w.like(from, s);
        whole.push(w.op(Op::Make, all, ty));
    }
    whole
}

/// Not every instruction takes a whole matrix.
fn by_rows(w: &mut Writer, args: &[Val], write: Write) -> List<Val> {
    match Facts::<Mono>::shape(w.t, w.from) {
        Shape::Matrix(..) => split(w, args, &mut |w, args| write(w, args)),
        _ => write(w, args),
    }
}

fn by_numbers(w: &mut Writer, args: &[Val], write: Write) -> List<Val> {
    match Facts::<Mono>::shape(w.t, w.from) {
        Shape::Scalar => write(w, args),
        _ => split(w, args, &mut |w, args| by_numbers(w, args, write)),
    }
}

fn word(w: &mut Writer, n: u64) -> Val {
    let ty = Facts::<Mono>::uint_ty(w.t);
    w.number(n, ty)
}

/// An instruction with words.
fn bits(w: &mut Writer, op: Op, a: Val, b: Val) -> Val {
    let ty = Facts::<Mono>::uint_ty(w.t);
    w.op(op, &[a, b], ty)
}

fn compare(w: &mut Writer, op: Op, a: Val, b: Val) -> Val {
    let ty = Facts::<Mono>::bool_ty(w.t);
    w.op(op, &[a, b], ty)
}

fn choose(w: &mut Writer, condition: Val, a: Val, b: Val) -> Val {
    let ty = Facts::<Mono>::ty_of(w.t, w.out, a);
    w.op(Op::Select, &[condition, a, b], ty)
}

/// The low and the high word of a number.
fn words(w: &mut Writer, x: Val) -> [Val; 2] {
    let ty = w.t.types.vector(Scalar::U32, 2);
    let both = w.op(Op::BitCast, &[x], ty);
    let parts = w.parts(both, ty);
    [parts[0], parts[1]]
}

fn number(w: &mut Writer, low: Val, high: Val) -> Val {
    let ty = w.t.types.vector(Scalar::U32, 2);
    let both = w.op(Op::Make, &[low, high], ty);
    w.op(Op::BitCast, &[both], w.from)
}

/// The number without what comes behind the point.
fn whole(w: &mut Writer, x: Val) -> Val {
    let [low, high] = words(w, x);
    let (shift, field) = (word(w, HIGH), word(w, 0x7ff));
    let e = bits(w, Op::Shr, high, shift);
    let e = bits(w, Op::BitAnd, e, field);
    // How many bits of the fraction count less than one. What is not finite keeps all of them.
    let (first, last) = (word(w, BIAS), word(w, BIAS + FRACTION));
    let within = bits(w, Op::Max, e, first);
    let within = bits(w, Op::Min, within, last);
    let n = bits(w, Op::Sub, last, within);
    let (zero, all, width) = (word(w, 0), word(w, u32::MAX as u64), word(w, 32));
    let is_long = compare(w, Op::Ge, n, width);
    let kept = bits(w, Op::Shl, all, n);
    let low_kept = choose(w, is_long, zero, kept);
    let more = bits(w, Op::Sub, n, width);
    let kept = bits(w, Op::Shl, all, more);
    let high_kept = choose(w, is_long, kept, all);
    let low = bits(w, Op::BitAnd, low, low_kept);
    let new = bits(w, Op::BitAnd, high, high_kept);
    // Nothing is left of a number below one except its sign.
    let sign = word(w, SIGN);
    let sign = bits(w, Op::BitAnd, high, sign);
    let is_small = compare(w, Op::Lt, e, first);
    let low = choose(w, is_small, zero, low);
    let high = choose(w, is_small, sign, new);
    number(w, low, high)
}

pub fn trunc(w: &mut Writer, args: &[Val]) -> List<Val> {
    by_numbers(w, args, |w, a| list![whole(w, a[0])])
}

/// The next whole number in a direction, for `Gt` and -1 or `Lt` and 1.
fn towards(w: &mut Writer, x: Val, passed: Op, step: f64) -> Val {
    let ty = w.from;
    let near = whole(w, x);
    let has_passed = compare(w, passed, near, x);
    let step = w.real(step, ty);
    let next = w.op(Op::Add, &[near, step], ty);
    choose(w, has_passed, next, near)
}

pub fn floor(w: &mut Writer, args: &[Val]) -> List<Val> {
    by_numbers(w, args, |w, a| list![towards(w, a[0], Op::Gt, -1.0)])
}

pub fn ceil(w: &mut Writer, args: &[Val]) -> List<Val> {
    by_numbers(w, args, |w, a| list![towards(w, a[0], Op::Lt, 1.0)])
}

pub fn frac(w: &mut Writer, args: &[Val]) -> List<Val> {
    by_numbers(w, args, |w, a| {
        let below = towards(w, a[0], Op::Gt, -1.0);
        list![w.op(Op::Sub, &[a[0], below], w.from)]
    })
}

/// The nearest whole number, and the even one of two that are equally near.
pub fn round(w: &mut Writer, args: &[Val]) -> List<Val> {
    by_numbers(w, args, |w, a| {
        let (x, ty) = (a[0], w.from);
        let near = whole(w, x);
        let rest = w.op(Op::Sub, &[x, near], ty);
        let rest = w.op(Op::Abs, &[rest], ty);
        let half = w.real(0.5, ty);
        let halved = w.op(Op::Mul, &[near, half], ty);
        let even = whole(w, halved);
        let is_odd = compare(w, Op::Ne, even, halved);
        let is_middle = compare(w, Op::Eq, rest, half);
        let goes = compare(w, Op::And, is_middle, is_odd);
        let is_far = compare(w, Op::Gt, rest, half);
        let goes = compare(w, Op::Or, goes, is_far);
        let [zero, down, up] = [0.0, -1.0, 1.0].map(|n| w.real(n, ty));
        let is_negative = compare(w, Op::Lt, x, zero);
        let step = choose(w, is_negative, down, up);
        let next = w.op(Op::Add, &[near, step], ty);
        list![choose(w, goes, next, near)]
    })
}

pub fn modf(w: &mut Writer, args: &[Val]) -> List<Val> {
    by_numbers(w, args, |w, a| {
        let near = whole(w, a[0]);
        let rest = w.op(Op::Sub, &[a[0], near], w.from);
        // An infinite number less itself is none.
        let is_whole = compare(w, Op::Eq, near, a[0]);
        let zero = w.real(0.0, w.from);
        list![choose(w, is_whole, zero, rest), near]
    })
}

/// What is left of a number when another one is taken away as often as possible.
pub fn rem(w: &mut Writer, args: &[Val]) -> List<Val> {
    by_numbers(w, args, |w, a| {
        let (x, y, ty) = (a[0], a[1], w.from);
        let times = w.op(Op::Div, &[x, y], ty);
        let times = whole(w, times);
        let less = w.op(Op::Neg, &[times], ty);
        let rest = w.op(Op::Fma, &[less, y, x], ty);
        // The quotient was rounded up to a whole number when the rest has the other sign.
        let zero = w.real(0.0, ty);
        let product = w.op(Op::Mul, &[rest, x], ty);
        let is_past = compare(w, Op::Lt, product, zero);
        let size = w.op(Op::Abs, &[y], ty);
        let is_negative = compare(w, Op::Lt, x, zero);
        let back = w.op(Op::Neg, &[size], ty);
        let back = choose(w, is_negative, back, size);
        let next = w.op(Op::Add, &[rest, back], ty);
        list![choose(w, is_past, next, rest)]
    })
}

/// A number from a half to one, the power of two that it has to be multiplied with, and whether the original has these: it is finite and not zero.
fn taken_apart(w: &mut Writer, x: Val) -> (Val, Val, Val) {
    let ty = w.from;
    let uint = Facts::<Mono>::uint_ty(w.t);
    let int = w.like(uint, Scalar::I32);
    let [zero, smallest, end] = [0.0, f64::MIN_POSITIVE, f64::INFINITY].map(|n| w.real(n, ty));
    let size = w.op(Op::Abs, &[x], ty);
    // The smallest numbers have no exponent of their own.
    let is_small = compare(w, Op::Lt, size, smallest);
    let factor = w.real(18014398509481984.0, ty);
    let larger = w.op(Op::Mul, &[x, factor], ty);
    let normal = choose(w, is_small, larger, x);
    let [low, high] = words(w, normal);
    let (shift, field) = (word(w, HIGH), word(w, 0x7ff));
    let e = bits(w, Op::Shr, high, shift);
    let e = bits(w, Op::BitAnd, e, field);
    let e = w.op(Op::Cast, &[e], int);
    let less = w.number(BIAS - 1, int);
    let more = w.number(BIAS - 1 + 54, int);
    let less = choose(w, is_small, more, less);
    let e = w.op(Op::Sub, &[e, less], int);
    let (rest, half) = (
        word(w, !INFINITE & u32::MAX as u64),
        word(w, (BIAS - 1) << HIGH),
    );
    let high = bits(w, Op::BitAnd, high, rest);
    let high = bits(w, Op::BitOr, high, half);
    let m = number(w, low, high);
    let is_some = compare(w, Op::Gt, size, zero);
    let is_finite = compare(w, Op::Lt, size, end);
    (m, e, compare(w, Op::And, is_some, is_finite))
}

pub fn frexp(w: &mut Writer, args: &[Val]) -> List<Val> {
    by_numbers(w, args, |w, a| {
        let (m, e, is_good) = taken_apart(w, a[0]);
        let ty = Facts::<Mono>::ty_of(w.t, w.out, e);
        let none = w.number(0, ty);
        list![choose(w, is_good, m, a[0]), choose(w, is_good, e, none)]
    })
}

/// The whole number that is nearest to an exponent, and what is left.
fn exponent(w: &mut Writer, x: Val) -> (Val, Val) {
    let ty = w.from;
    let uint = Facts::<Mono>::uint_ty(w.t);
    let int = w.like(uint, Scalar::I32);
    let (low, high) = (w.real(-FARTHEST, ty), w.real(FARTHEST, ty));
    let x = w.op(Op::Max, &[x, low], ty);
    let x = w.op(Op::Min, &[x, high], ty);
    let near = w.op(Op::Round, &[x], ty);
    let rest = w.op(Op::Sub, &[x, near], ty);
    (w.op(Op::Cast, &[near], int), rest)
}

/// The power of two for a number from -0.5 to 0.5, by the first terms of its series. The others are smaller than what rounding changes.
fn power(w: &mut Writer, x: Val) -> Val {
    let ty = w.from;
    let mut factors = [1.0; 14];
    for k in 1..factors.len() {
        factors[k] = factors[k - 1] * core::f64::consts::LN_2 / k as f64;
    }
    let mut factors = factors.iter().rev();
    let mut sum = w.real(factors.next().copied().unwrap_or(0.0), ty);
    for &f in factors {
        let f = w.real(f, ty);
        sum = w.op(Op::Fma, &[sum, x, f], ty);
    }
    sum
}

/// A number that is not far from one, times a power of two.
fn scaled(w: &mut Writer, x: Val, e: Val) -> Val {
    let ty = w.from;
    let int = Facts::<Mono>::ty_of(w.t, w.out, e);
    let uint = Facts::<Mono>::uint_ty(w.t);
    // Every result overflows or vanishes beyond this.
    let (low, high) = (w.number(-1200i64 as u64, int), w.number(1200, int));
    let e = w.op(Op::Max, &[e, low], int);
    let e = w.op(Op::Min, &[e, high], int);
    // The factor alone can be too large or too small for a double. Only the second half of it can make the number lose something.
    let one = w.number(1, int);
    let first = w.op(Op::Shr, &[e, one], int);
    let second = w.op(Op::Sub, &[e, first], int);
    let mut x = x;
    for e in [first, second] {
        let bias = w.number(BIAS, int);
        let e = w.op(Op::Add, &[e, bias], int);
        let e = w.op(Op::Cast, &[e], uint);
        let (shift, low) = (word(w, HIGH), word(w, 0));
        let high = bits(w, Op::Shl, e, shift);
        let factor = number(w, low, high);
        x = w.op(Op::Mul, &[x, factor], ty);
    }
    x
}

/// Gives back what is no number, because the comparisons on the way to a result lose it.
fn unless_none(w: &mut Writer, x: Val, result: Val) -> Val {
    let ty = Facts::<Mono>::bool_ty(w.t);
    let is_none = w.op(Op::IsNan, &[x], ty);
    choose(w, is_none, x, result)
}

pub fn exp2(w: &mut Writer, args: &[Val]) -> List<Val> {
    by_numbers(w, args, |w, a| {
        let (e, rest) = exponent(w, a[0]);
        let near = power(w, rest);
        let result = scaled(w, near, e);
        list![unless_none(w, a[0], result)]
    })
}

pub fn ldexp(w: &mut Writer, args: &[Val]) -> List<Val> {
    by_numbers(w, args, |w, a| {
        let ty = w.from;
        let (mut m, own, is_good) = taken_apart(w, a[0]);
        let int = Facts::<Mono>::ty_of(w.t, w.out, own);
        let given = Facts::<Mono>::ty_of(w.t, w.out, a[1]);
        let s = w.scalar(given);
        let e = if s.is_float() {
            let (e, rest) = exponent(w, a[1]);
            let factor = power(w, rest);
            m = w.op(Op::Mul, &[m, factor], ty);
            e
        } else {
            let (low, high) = (
                w.number(-FARTHEST as i64 as u64, int),
                w.number(FARTHEST as u64, int),
            );
            let e = w.op(Op::Max, &[a[1], low], int);
            w.op(Op::Min, &[e, high], int)
        };
        let e = w.op(Op::Add, &[own, e], int);
        let result = scaled(w, m, e);
        let result = choose(w, is_good, result, a[0]);
        list![match s.is_float() {
            true => unless_none(w, a[1], result),
            false => result,
        }]
    })
}

/// Degrees from radians, or the other way.
pub fn turned(w: &mut Writer, args: &[Val]) -> List<Val> {
    let half = core::f64::consts::PI;
    let factor = match w.op {
        Op::Degrees => 180.0 / half,
        _ => half / 180.0,
    };
    let factor = w.real(factor, w.from);
    list![w.op(Op::Mul, &[args[0], factor], w.from)]
}

/// The root from that of a `float`. Each round doubles the bits that are right, and the last step rounds.
pub fn sqrt(w: &mut Writer, args: &[Val]) -> List<Val> {
    by_numbers(w, args, |w, a| {
        let ty = w.from;
        let float = w.like(ty, Scalar::F32);
        let (m, e, is_good) = taken_apart(w, a[0]);
        let int = Facts::<Mono>::ty_of(w.t, w.out, e);
        // An even power of two is one factor of the root, and what is left is near one.
        let (none, one) = (w.number(0, int), w.number(1, int));
        let odd = w.op(Op::BitAnd, &[e, one], int);
        let is_odd = compare(w, Op::Ne, odd, none);
        let twice = w.op(Op::Add, &[m, m], ty);
        let x = choose(w, is_odd, twice, m);
        let power = w.op(Op::Shr, &[e, one], int);

        let near = w.op(Op::Cast, &[x], float);
        let near = w.op(Op::RSqrt, &[near], float);
        let near = w.op(Op::Cast, &[near], ty);
        let half = w.real(0.5, ty);
        let mut root = w.op(Op::Mul, &[x, near], ty);
        let mut by = w.op(Op::Mul, &[near, half], ty);
        for _ in 0..2 {
            let less = w.op(Op::Neg, &[root], ty);
            let wrong = w.op(Op::Fma, &[less, by, half], ty);
            root = w.op(Op::Fma, &[root, wrong, root], ty);
            by = w.op(Op::Fma, &[by, wrong, by], ty);
        }
        let less = w.op(Op::Neg, &[root], ty);
        let rest = w.op(Op::Fma, &[less, root, x], ty);
        let root = w.op(Op::Fma, &[rest, by, root], ty);

        let [low, high] = words(w, root);
        let uint = Facts::<Mono>::uint_ty(w.t);
        let power = w.op(Op::Cast, &[power], uint);
        let shift = word(w, HIGH);
        let power = bits(w, Op::Shl, power, shift);
        let high = bits(w, Op::Add, high, power);
        let root = number(w, low, high);
        // Zero and the infinite number are their own roots, and negative ones have none.
        let (zero, nothing) = (w.real(0.0, ty), w.real(f64::NAN, ty));
        let is_negative = compare(w, Op::Lt, a[0], zero);
        let other = choose(w, is_good, root, a[0]);
        list![choose(w, is_negative, nothing, other)]
    })
}

pub fn rsqrt(w: &mut Writer, args: &[Val]) -> List<Val> {
    let ty = w.from;
    let root = w.op(Op::Sqrt, args, ty);
    let one = w.real(1.0, ty);
    list![w.op(Op::Div, &[one, root], ty)]
}

fn length_of(w: &mut Writer, a: Val) -> Val {
    let s = w.scalar(w.from);
    let one = w.t.types.scalar(s);
    if w.from == one {
        return w.op(Op::Abs, &[a], one);
    }
    let sum = products(w, a, a);
    w.op(Op::Sqrt, &[sum], one)
}

pub fn length(w: &mut Writer, args: &[Val]) -> List<Val> {
    list![length_of(w, args[0])]
}

pub fn distance(w: &mut Writer, args: &[Val]) -> List<Val> {
    let way = w.op(Op::Sub, args, w.from);
    list![length_of(w, way)]
}

pub fn normalize(w: &mut Writer, args: &[Val]) -> List<Val> {
    let ty = w.from;
    let l = length_of(w, args[0]);
    let l = w.repeated(l, ty);
    list![w.op(Op::Div, &[args[0], l], ty)]
}

pub fn refract(w: &mut Writer, args: &[Val]) -> List<Val> {
    let ty = w.from;
    let (a, b, eta) = (args[0], args[1], args[2]);
    let s = w.scalar(ty);
    let single = w.t.types.scalar(s);
    let [zero, one] = [0.0, 1.0].map(|n| w.real(n, single));
    let cos = products(w, b, a);
    let square = w.op(Op::Mul, &[cos, cos], single);
    let rest = w.op(Op::Sub, &[one, square], single);
    let square = w.op(Op::Mul, &[eta, eta], single);
    let rest = w.op(Op::Mul, &[square, rest], single);
    let k = w.op(Op::Sub, &[one, rest], single);
    let is_through = compare(w, Op::Ge, k, zero);
    let root = w.op(Op::Sqrt, &[k], single);
    let along = w.op(Op::Mul, &[eta, cos], single);
    let along = w.op(Op::Add, &[along, root], single);
    let (eta, along) = (w.repeated(eta, ty), w.repeated(along, ty));
    let x = w.op(Op::Mul, &[eta, a], ty);
    let y = w.op(Op::Mul, &[along, b], ty);
    let way = w.op(Op::Sub, &[x, y], ty);
    let nowhere = w.real(0.0, ty);
    list![choose(w, is_through, way, nowhere)]
}

/// The functions that no target has for numbers of 64 bits.
const MISSING: &[Op] = &[
    Op::Exp,
    Op::Exp10,
    Op::Log,
    Op::Log2,
    Op::Log10,
    Op::Pow,
    Op::Sin,
    Op::Cos,
    Op::Tan,
    Op::Asin,
    Op::Acos,
    Op::Atan,
    Op::Atan2,
    Op::Sinh,
    Op::Cosh,
    Op::Tanh,
    Op::Asinh,
    Op::Acosh,
    Op::Atanh,
];

/// Reports each of them once.
pub fn report_missing<P: Expanded>(m: &Module<P>, lang: Lang, diags: &mut Diags) {
    let mut seen: List<Op> = List::new();
    for (_, f) in m.funcs.iter() {
        for id in f.body.walk() {
            let i = f.body.insts[id];
            let mut types = i.results.iter().map(|v| m.types.get(f.body.values[v]));
            let is_double = types.any(|t| t.scalar() == Some(Scalar::F64));
            if !is_double || !MISSING.contains(&i.op) || seen.contains(&i.op) {
                continue;
            }
            seen.push(i.op);
            let what = text!("'{}' for 'double'", i.op.name());
            let help = "convert the operands to 'float', for which every target has this function";
            let at = Span::at(i.loc, 1);
            diags.push(Diag::absent(at, lang.device(), what).help(help));
        }
    }
}

/// Looks at the bits, because a compiler may assume that a comparison never meets such a number.
pub fn is_special(w: &mut Writer, args: &[Val]) -> List<Val> {
    by_numbers(w, args, |w, a| {
        let [low, high] = words(w, a[0]);
        let (rest, end, zero) = (word(w, SIGN - 1), word(w, INFINITE), word(w, 0));
        let size = bits(w, Op::BitAnd, high, rest);
        if w.op == Op::IsFinite {
            return list![compare(w, Op::Lt, size, end)];
        }
        let is_end = compare(w, Op::Eq, size, end);
        let is_past = compare(w, Op::Gt, size, end);
        list![match w.op {
            Op::IsInf => {
                let is_even = compare(w, Op::Eq, low, zero);
                compare(w, Op::And, is_end, is_even)
            }
            _ => {
                let has_more = compare(w, Op::Ne, low, zero);
                let is_none = compare(w, Op::And, is_end, has_more);
                compare(w, Op::Or, is_past, is_none)
            }
        }]
    })
}

/// The sum of the products of the components.
fn products(w: &mut Writer, a: Val, b: Val) -> Val {
    let s = w.scalar(w.from);
    let one = w.t.types.scalar(s);
    let all = w.op(Op::Mul, &[a, b], w.from);
    let parts = w.parts(all, w.from);
    let mut sum = parts[0];
    for &x in &parts[1..] {
        sum = w.op(Op::Add, &[sum, x], one);
    }
    sum
}

pub fn dot(w: &mut Writer, args: &[Val]) -> List<Val> {
    list![products(w, args[0], args[1])]
}

pub fn cross(w: &mut Writer, args: &[Val]) -> List<Val> {
    let ty = w.from;
    let mut turned = |v: Val, k: [u32; 3]| {
        let turn = Swizzle::new(&k).0;
        w.out.val(Op::Swizzle, turn, &[v], ty)
    };
    let [a, b] = [args[0], args[1]].map(|v| (turned(v, [1, 2, 0]), turned(v, [2, 0, 1])));
    let x = w.op(Op::Mul, &[a.0, b.1], ty);
    let y = w.op(Op::Mul, &[a.1, b.0], ty);
    list![w.op(Op::Sub, &[x, y], ty)]
}

pub fn reflect(w: &mut Writer, args: &[Val]) -> List<Val> {
    let ty = w.from;
    let d = products(w, args[1], args[0]);
    let d = w.repeated(d, ty);
    let two = w.real(2.0, ty);
    let twice = w.op(Op::Mul, &[two, d], ty);
    let along = w.op(Op::Mul, &[twice, args[1]], ty);
    list![w.op(Op::Sub, &[args[0], along], ty)]
}

pub fn face_forward(w: &mut Writer, args: &[Val]) -> List<Val> {
    let ty = w.from;
    let d = products(w, args[2], args[1]);
    let s = w.scalar(ty);
    let one = w.t.types.scalar(s);
    let zero = w.real(0.0, one);
    let is_towards = compare(w, Op::Lt, d, zero);
    let other = w.op(Op::Neg, &[args[0]], ty);
    list![choose(w, is_towards, args[0], other)]
}

pub fn lerp(w: &mut Writer, args: &[Val]) -> List<Val> {
    by_rows(w, args, |w, a| {
        let ty = w.from;
        let way = w.op(Op::Sub, &[a[1], a[0]], ty);
        let way = w.op(Op::Mul, &[way, a[2]], ty);
        list![w.op(Op::Add, &[a[0], way], ty)]
    })
}

pub fn step(w: &mut Writer, args: &[Val]) -> List<Val> {
    by_rows(w, args, |w, a| {
        let ty = w.from;
        let is_below = w.test(Op::Lt, a[1], a[0], ty);
        let (zero, one) = (w.real(0.0, ty), w.real(1.0, ty));
        list![choose(w, is_below, zero, one)]
    })
}

pub fn smooth_step(w: &mut Writer, args: &[Val]) -> List<Val> {
    by_rows(w, args, |w, a| {
        let ty = w.from;
        let over = w.op(Op::Sub, &[a[2], a[0]], ty);
        let width = w.op(Op::Sub, &[a[1], a[0]], ty);
        let t = w.op(Op::Div, &[over, width], ty);
        let t = w.op(Op::Saturate, &[t], ty);
        let square = w.op(Op::Mul, &[t, t], ty);
        let twice = w.op(Op::Add, &[t, t], ty);
        let three = w.real(3.0, ty);
        let rest = w.op(Op::Sub, &[three, twice], ty);
        list![w.op(Op::Mul, &[square, rest], ty)]
    })
}
