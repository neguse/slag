//! Elementary functions with the same bits on every machine.
//!
//! They work on integers with at least 110 correct bits and round once, for all float types with the same code.
//! So a result is the float nearest to the exact value, unless the exact value is within 2^-110 of the middle between two floats.
//! Exact results are the only ones that can lie exactly in the middle, and `pow` and `exp10` find them with integers.
//! No input of a 32-bit function with one argument comes that close. For 64 bits it would take 2^56 inputs to expect one.
//! Special values follow the C standard: `pow(x, 0)` is 1, and a negative base needs an integer exponent.

mod big;
mod format;
#[rustfmt::skip]
mod tables;

pub use format::{F16, F32, F64, Format};

use big::{Big, ONE, mul_high};
use format::Real;
use tables::*;

/// `c0 + z * (c1 + z * (c2 ...`, with `z` below one and all sums below two.
fn sum(c: &[u128], z: u128) -> u128 {
    c.iter().rev().fold(0, |p, c| c + mul_high(p, z))
}

/// `c0 - z * (c1 - z * (c2 ...`
fn alternating_sum(c: &[u128], z: u128) -> u128 {
    c.iter().rev().fold(0, |p, c| c - mul_high(p, z))
}

/// A number below two that has 127 bits after the point.
fn unit(n: u128) -> Big {
    Big::scaled(false, n, -127)
}

/// `2^y`
fn exp2_real(y: Big) -> Big {
    const HUGE: i32 = 1 << 20;
    if y.exp >= 14 && !y.is_zero() {
        return Big::new(if y.neg { -HUGE } else { HUGE }, 1 << 127);
    }
    let fixed = y.fixed(14);
    let (mut whole, mut part) = ((fixed >> 114) as i32, fixed << 14);
    if y.neg {
        whole = -whole - (part != 0) as i32;
        part = part.wrapping_neg();
    }
    let step = (part >> 123) as usize;
    let rest = part & (u128::MAX >> 5);
    let power = sum(&EXP, mul_high(rest, LN2.man));
    Big::scaled(false, mul_high(power, EXP2[step]), whole - 126)
}

/// `log2(1 + u)` for a `u` between -1/64 and 1/64, precise relative to the result.
fn log2_near_one(u: Big) -> Big {
    let z = u.fixed(0);
    let series = if u.neg {
        sum(&INVERSE, z)
    } else {
        alternating_sum(&INVERSE, z)
    };
    u.mul(unit(series)).mul(LOG2_E)
}

/// `log2(x)` of a positive number.
fn log2_real(x: Big) -> Big {
    const UNIT: u128 = 1 << 126;
    let part = (x.man >> 121) as usize & 63;
    let near = mul_high(x.man, (LOG_CENTER[part] as u128) << 118);
    let rest = Big::scaled(near < UNIT, near.abs_diff(UNIT), -126);
    Big::int(x.exp)
        .add(unit(LOG_VALUE[part]))
        .add(log2_near_one(rest))
}

/// `ln(1 + x)` of a number that is not negative.
fn ln_1p(x: Big) -> Big {
    let log = if x.exp < -7 || x.is_zero() {
        log2_near_one(x)
    } else {
        log2_real(x.add(ONE))
    };
    log.mul(LN2)
}

fn sin_series(r: Big) -> Big {
    r.mul(unit(alternating_sum(&SIN, r.square_fixed())))
}

fn cos_series(r: Big) -> Big {
    unit(alternating_sum(&COS, r.square_fixed()))
}

/// Takes off the nearest multiple of pi / 2. Gives that multiple modulo 4 and the rest, which is below one.
///
/// `x` has at most 53 significant bits. No such number is closer than 2^-62 to a multiple, and 200 bits after the point are kept.
fn quarter_turns(x: Big) -> (u32, Big) {
    if x.exp < 0 {
        return (0, x);
    }
    // Bits of 2/pi that are worth 4 or more after the multiplication change nothing, so skip them.
    let skip = x.exp as usize;
    let word = |i: usize| -> u64 {
        let (i, shift) = (skip / 64 + i, skip % 64);
        TWO_OVER_PI[i] << shift
            | TWO_OVER_PI[i + 1]
                .checked_shr(64 - shift as u32)
                .unwrap_or(0)
    };
    let factor = x.man >> 65;
    let mut product = [0u64; 4];
    let mut carry = 0u128;
    for i in (0..4).rev() {
        let t = factor * word(i) as u128 + carry;
        product[i] = t as u64;
        carry = t >> 64;
    }
    let pair = |i: usize| (product[i] as u128) << 64 | product[i + 1] as u128;
    let (high, low) = (pair(0), pair(2));
    let mut turns = (high >> 126) as u32;
    let (mut high, mut low) = (high << 2 | low >> 126, low << 2);
    let past_half = high >> 127 == 1;
    if past_half {
        turns = (turns + 1) & 3;
        low = low.wrapping_neg();
        high = (!high).wrapping_add((low == 0) as u128);
    }
    let shift = high.leading_zeros();
    let man = high << shift | low.checked_shr(128 - shift).unwrap_or(0);
    let rest = Big::scaled(past_half, man, -128 - shift as i32);
    (turns, rest.mul(HALF_PI))
}

fn sin_real(x: Big) -> Big {
    let (turns, r) = quarter_turns(x.abs());
    let y = if turns & 1 == 0 {
        sin_series(r)
    } else {
        cos_series(r)
    };
    y.flip((turns & 2 != 0) != x.neg)
}

fn cos_real(x: Big) -> Big {
    let (turns, r) = quarter_turns(x.abs());
    let y = if turns & 1 == 0 {
        cos_series(r)
    } else {
        sin_series(r)
    };
    y.flip(turns == 1 || turns == 2)
}

fn tan_real(x: Big) -> Big {
    let (turns, r) = quarter_turns(x.abs());
    let (s, c) = (sin_series(r), cos_series(r));
    let y = if turns & 1 == 0 {
        s.div(c)
    } else {
        c.div(s).negate()
    };
    y.flip(x.neg)
}

/// The angle of the point (x, y) in the first quarter, which must not be the origin.
fn angle(y: Big, x: Big) -> Big {
    if x.is_below(y) {
        HALF_PI.sub(small_angle(x, y))
    } else {
        small_angle(y, x)
    }
}

/// `atan(n / d)` for `n <= d`.
fn small_angle(n: Big, d: Big) -> Big {
    if n.is_zero() {
        return n;
    }
    // The table takes off the nearest of 32 angles, and the series does the rest.
    let apart = d.exp - n.exp;
    let near = if apart > 6 {
        0
    } else {
        let ratio = (n.man >> 64) as f64 / (d.man >> 64) as f64;
        (ratio * 32.0 / (1u32 << apart) as f64 + 0.5) as u32
    };
    let c = Big::scaled(false, near as u128, -5);
    let t = if near == 0 {
        n.div(d)
    } else {
        n.sub(d.mul(c)).div(d.add(n.mul(c)))
    };
    // The angle is a little less than its tangent. For small ones that shows only in bits that are not there,
    // but it decides the rounding when the quotient lies in the middle of two floats, so take off more than its error.
    let t = match t.exp < -56 && near == 0 {
        true => Big::scaled(false, t.man - (1 << 8), t.exp - 127),
        false => t,
    };
    let rest = t.mul(unit(alternating_sum(&ODD, t.square_fixed())));
    Big::scaled(false, ATAN[near as usize], -128).add(rest)
}

/// `e^x` and `e^-x`
fn exp_pair(x: Big) -> (Big, Big) {
    let y = x.mul(LOG2_E);
    (exp2_real(y), exp2_real(y.negate()))
}

fn sinh_real(x: Big) -> Big {
    if x.exp < 0 {
        return x.mul(unit(sum(&SIN, x.square_fixed())));
    }
    let (a, b) = exp_pair(x);
    a.sub(b).shift(-1)
}

fn cosh_real(x: Big) -> Big {
    if x.exp < 0 {
        return unit(sum(&COS, x.square_fixed()));
    }
    let (a, b) = exp_pair(x);
    a.add(b).shift(-1)
}

/// Runs a function on a finite number that is not zero. The other three values are given.
#[inline]
fn eval(
    f: Format,
    x: u64,
    inf: impl Fn(bool) -> u64,
    zero: impl Fn(bool) -> u64,
    finite: impl Fn(Big) -> Option<Big>,
) -> u64 {
    match f.read(x) {
        Real::Nan => f.nan(),
        Real::Inf(neg) => inf(neg),
        Real::Finite(x) if x.is_zero() => zero(x.neg),
        Real::Finite(x) => match finite(x) {
            Some(y) => f.round(y),
            None => f.nan(),
        },
    }
}

fn exponential(f: Format, x: u64, power: impl Fn(Big) -> Big) -> u64 {
    let end = |neg: bool| if neg { 0 } else { f.inf(false) };
    eval(f, x, end, |_| f.one(), |x| Some(power(x)))
}

pub fn exp(f: Format, x: u64) -> u64 {
    exponential(f, x, |x| exp2_real(x.mul(LOG2_E)))
}
pub fn exp2(f: Format, x: u64) -> u64 {
    exponential(f, x, exp2_real)
}
pub fn exp10(f: Format, x: u64) -> u64 {
    exponential(f, x, |x| match x.small_int() {
        // 10^23 lies in the middle of two 64-bit floats. 5^55 is the last power with less than 128 bits.
        Some(n) if n <= 55 && !x.neg => Big::scaled(false, 5u128.pow(n), n as i32),
        _ => exp2_real(x.mul(LOG2_10)),
    })
}

fn logarithm(f: Format, x: u64, unit: Option<Big>) -> u64 {
    let end = |neg: bool| if neg { f.nan() } else { f.inf(false) };
    eval(
        f,
        x,
        end,
        |_| f.inf(true),
        |x| {
            let log = || log2_real(x);
            (!x.neg).then(|| unit.map_or_else(log, |u| log().mul(u)))
        },
    )
}

pub fn log(f: Format, x: u64) -> u64 {
    logarithm(f, x, Some(LN2))
}
pub fn log2(f: Format, x: u64) -> u64 {
    logarithm(f, x, None)
}
pub fn log10(f: Format, x: u64) -> u64 {
    logarithm(f, x, Some(LOG10_2))
}

pub fn sin(f: Format, x: u64) -> u64 {
    eval(f, x, |_| f.nan(), |_| x, |x| Some(sin_real(x)))
}
pub fn cos(f: Format, x: u64) -> u64 {
    eval(f, x, |_| f.nan(), |_| f.one(), |x| Some(cos_real(x)))
}
pub fn tan(f: Format, x: u64) -> u64 {
    eval(f, x, |_| f.nan(), |_| x, |x| Some(tan_real(x)))
}

/// `sqrt(1 - x^2)`, or nothing when `x` is beyond one.
fn other_side(x: Big) -> Option<Big> {
    let x = x.abs();
    (!ONE.is_below(x)).then(|| ONE.sub(x).mul(ONE.add(x)).sqrt())
}

pub fn asin(f: Format, x: u64) -> u64 {
    eval(
        f,
        x,
        |_| f.nan(),
        |_| x,
        |x| Some(angle(x.abs(), other_side(x)?).flip(x.neg)),
    )
}
pub fn acos(f: Format, x: u64) -> u64 {
    let right = f.round(HALF_PI);
    eval(
        f,
        x,
        |_| f.nan(),
        |_| right,
        |x| {
            let a = angle(other_side(x)?, x.abs());
            Some(if x.neg { PI.sub(a) } else { a })
        },
    )
}
pub fn atan(f: Format, x: u64) -> u64 {
    let right = |neg| f.round(HALF_PI.flip(neg));
    eval(
        f,
        x,
        right,
        |_| x,
        |x| Some(angle(x.abs(), ONE).flip(x.neg)),
    )
}

pub fn sinh(f: Format, x: u64) -> u64 {
    eval(f, x, |_| x, |_| x, |x| Some(sinh_real(x)))
}
pub fn cosh(f: Format, x: u64) -> u64 {
    eval(f, x, |_| f.inf(false), |_| f.one(), |x| Some(cosh_real(x)))
}
pub fn tanh(f: Format, x: u64) -> u64 {
    let one = |neg| f.round(ONE.flip(neg));
    eval(f, x, one, |_| x, |x| Some(sinh_real(x).div(cosh_real(x))))
}
pub fn asinh(f: Format, x: u64) -> u64 {
    eval(
        f,
        x,
        |_| x,
        |_| x,
        |x| {
            // This form of x + sqrt(1 + x^2) - 1 does not cancel for small numbers.
            let (a, square) = (x.abs(), x.mul(x));
            let rest = square.div(ONE.add(ONE.add(square).sqrt()));
            Some(ln_1p(a.add(rest)).flip(x.neg))
        },
    )
}
pub fn acosh(f: Format, x: u64) -> u64 {
    let end = |neg: bool| if neg { f.nan() } else { x };
    eval(
        f,
        x,
        end,
        |_| f.nan(),
        |x| {
            let above = x.sub(ONE);
            (!above.neg).then(|| ln_1p(above.add(above.mul(x.add(ONE)).sqrt())))
        },
    )
}
pub fn atanh(f: Format, x: u64) -> u64 {
    match f.read(x) {
        Real::Finite(a) if a.abs() == ONE => f.inf(a.neg),
        _ => eval(
            f,
            x,
            |_| f.nan(),
            |_| x,
            |x| {
                let a = x.abs();
                let ratio = || a.shift(1).div(ONE.sub(a));
                a.is_below(ONE)
                    .then(|| ln_1p(ratio()).shift(-1).flip(x.neg))
            },
        ),
    }
}

pub fn sqrt(f: Format, x: u64) -> u64 {
    match f.read(x) {
        Real::Finite(x) if !x.neg || x.is_zero() => f.round(x.sqrt()),
        Real::Inf(false) => x,
        _ => f.nan(),
    }
}
pub fn rsqrt(f: Format, x: u64) -> u64 {
    match f.read(x) {
        Real::Finite(x) if x.is_zero() => f.inf(x.neg),
        Real::Finite(x) if !x.neg => f.round(ONE.div(x.sqrt())),
        Real::Inf(false) => 0,
        _ => f.nan(),
    }
}

fn scaled(f: Format, x: u64, factor: Big) -> u64 {
    eval(f, x, |_| x, |_| x, |x| Some(x.mul(factor)))
}
pub fn degrees(f: Format, x: u64) -> u64 {
    scaled(f, x, DEGREES)
}
pub fn radians(f: Format, x: u64) -> u64 {
    scaled(f, x, RADIANS)
}

pub fn pow(f: Format, x: u64, y: u64) -> u64 {
    let (a, b) = (f.read(x), f.read(y));
    if x == f.one() || matches!(b, Real::Finite(b) if b.is_zero()) {
        return f.one();
    }
    // What is left when the size of the result is only "huge" or "tiny".
    let end = |huge: bool, neg: bool| if huge { f.inf(neg) } else { f.zero(neg) };
    match (a, b) {
        (Real::Nan, _) | (_, Real::Nan) => f.nan(),
        (Real::Inf(_), Real::Inf(down)) => end(!down, false),
        (Real::Finite(a), Real::Inf(down)) => match a.abs() {
            a if a == ONE => f.one(),
            a => end(a.is_below(ONE) == down, false),
        },
        (Real::Inf(neg), Real::Finite(b)) => end(!b.neg, neg && b.parity().1),
        (Real::Finite(a), Real::Finite(b)) => {
            let (whole, odd) = b.parity();
            if a.is_zero() {
                return end(b.neg, a.neg && odd);
            }
            if a.neg && !whole {
                return f.nan();
            }
            let y = exact_power(a.abs(), b).unwrap_or_else(|| exp2_real(log2_real(a.abs()).mul(b)));
            f.round(y.flip(a.neg && odd))
        }
    }
}

/// `a^b` when the result has few enough bits to lie in the middle of two floats.
///
/// With `a = m * 2^k` and `b = c / 2^s`, where `m` and `c` are odd, that needs `m` to be the `2^s`-th power of an integer.
fn exact_power(a: Big, b: Big) -> Option<Big> {
    let shift = a.man.trailing_zeros();
    let (mut root, mut exp) = (a.man >> shift, a.exp - 127 + shift as i32);
    // Powers of two are exact in the logarithm already, and other numbers have no exact inverse.
    if b.neg || root == 1 {
        return None;
    }
    let mut b = b;
    while !b.parity().0 {
        let r = root.isqrt();
        if r * r != root || exp & 1 != 0 {
            return None;
        }
        (root, exp, b) = (r, exp / 2, b.shift(1));
    }
    let n = b.small_int()?;
    let power = root.checked_pow(n)?;
    Some(Big::scaled(false, power, exp * n as i32))
}

pub fn atan2(f: Format, y: u64, x: u64) -> u64 {
    // Infinite sides become sides of length one, next to which finite ones are zero.
    let side = |v: Real, other: Real| match (v, other) {
        (Real::Nan, _) => None,
        (Real::Inf(neg), _) => Some(ONE.flip(neg)),
        (Real::Finite(v), Real::Inf(_)) => Some(Big { man: 0, ..v }),
        (Real::Finite(v), _) => Some(v),
    };
    let (a, b) = (f.read(y), f.read(x));
    let (Some(y), Some(x)) = (side(a, b), side(b, a)) else {
        return f.nan();
    };
    let first = if y.is_zero() && x.is_zero() {
        y.abs()
    } else {
        angle(y.abs(), x.abs())
    };
    let turned = if x.neg { PI.sub(first) } else { first };
    f.round(turned.flip(y.neg))
}

/// `x * 2^e` for an exponent that is a float too.
pub fn ldexp(f: Format, x: u64, e: u64) -> u64 {
    match (f.read(x), f.read(e)) {
        (Real::Nan, _) | (_, Real::Nan) => f.nan(),
        (Real::Finite(a), Real::Inf(false)) if !a.is_zero() => f.inf(a.neg),
        (Real::Finite(a), Real::Inf(true)) => f.zero(a.neg),
        (Real::Inf(neg), e) if e != Real::Inf(true) => f.inf(neg),
        (Real::Finite(a), Real::Finite(e)) => f.round(a.mul(exp2_real(e))),
        _ => f.nan(),
    }
}

/// The nearest number of another format.
pub fn convert(from: Format, to: Format, x: u64) -> u64 {
    match from.read(x) {
        Real::Nan => to.nan(),
        Real::Inf(neg) => to.inf(neg),
        Real::Finite(x) => to.round(x),
    }
}

/// `x * 2^e`, rounded once.
pub fn scale(f: Format, x: u64, e: i64) -> u64 {
    match f.read(x) {
        Real::Nan => f.nan(),
        Real::Inf(_) => x,
        // Beyond this limit every number overflows or vanishes.
        Real::Finite(a) => f.round(a.shift(e.clamp(-10_000, 10_000) as i32)),
    }
}

/// `a * b + c`, rounded once.
pub fn fma(f: Format, a: u64, b: u64, c: u64) -> u64 {
    let (x, y, z) = (f.read(a), f.read(b), f.read(c));
    let product = match (x, y) {
        (Real::Nan, _) | (_, Real::Nan) => Real::Nan,
        (Real::Inf(n), Real::Inf(m)) => Real::Inf(n != m),
        (Real::Inf(n), Real::Finite(v)) | (Real::Finite(v), Real::Inf(n)) => match v.is_zero() {
            true => Real::Nan,
            false => Real::Inf(n != v.neg),
        },
        // Two numbers of 53 bits have a product of 106, so nothing is lost.
        (Real::Finite(x), Real::Finite(y)) => Real::Finite(x.mul(y)),
    };
    match (product, z) {
        (Real::Nan, _) | (_, Real::Nan) => f.nan(),
        (Real::Inf(n), Real::Inf(m)) if n != m => f.nan(),
        (Real::Inf(n), _) | (_, Real::Inf(n)) => f.inf(n),
        (Real::Finite(p), Real::Finite(z)) => f.round(exact_sum(p, z)),
    }
}

/// A sum in which the bits that do not fit leave a trace in the last place, so that rounding sees on which side of a tie it is.
fn exact_sum(a: Big, b: Big) -> Big {
    let (a, b) = if a.is_below(b) { (b, a) } else { (a, b) };
    let shift = (a.exp - b.exp) as u32;
    if b.is_zero() || shift == 0 || shift <= b.man.trailing_zeros() {
        return a.add(b);
    }
    let kept = b.man.checked_shr(shift).unwrap_or(0) | 1;
    // The last bit of `a` is clear, because it is a product of 106 bits or a number of 53.
    let traced = Big::scaled(b.neg, kept, a.exp - 127);
    a.add(traced)
}
