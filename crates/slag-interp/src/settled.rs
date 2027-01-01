//! What the builds with the variable `SLAG_SETTLED` do otherwise. They show whether two programs mean the same.
//!
//! What a calculation gives that has no finite result, and the last digit of a number, are up to the compiler and the device.
//! So two programs can have other values although neither is wrong.
//! In these builds infinity is a very large number, NaN is an ordinary one, and a last digit decides nothing.
//! What a compiler does to a calculation with real numbers in mind then leaves its values as they are.
//!
//! One answer to these questions would hide whatever a program does only after the other answer.
//! So there are two builds, `high` and `low`, and they answer all of them the other way round.

use crate::scalar::round_even;
use slag_ir::Scalar;

/// Whether this is the build `high`. Nothing in the usual build.
const IS_HIGH: Option<bool> = match option_env!("SLAG_SETTLED") {
    None => None,
    Some(name) => match name.as_bytes() {
        b"high" => Some(true),
        b"low" => Some(false),
        _ => panic!("SLAG_SETTLED is 'high' or 'low'"),
    },
};
/// What stands for NaN, with a sign. It is no number that programs have by themselves.
const ORDINARY: f64 = 1234.567;

/// The bits that a calculation has given.
#[inline]
pub fn settled(s: Scalar, bits: u64) -> u64 {
    let Some(is_high) = IS_HIGH.filter(|_| s.is_float()) else {
        return bits;
    };
    let x = s.float_value(bits);
    let largest = match s {
        Scalar::F16 => 65504.0,
        _ => 1e31,
    };
    if x.is_nan() {
        s.float_bits(if is_high { ORDINARY } else { -ORDINARY })
    } else if x.abs() > largest {
        s.float_bits(largest.copysign(x))
    } else {
        bits
    }
}

/// Whether nothing but the last digits of two numbers differs. Small numbers can be what is left of numbers around 1.
#[inline]
fn is_beside(s: Scalar, a: f64, b: f64) -> bool {
    let digits = match s {
        Scalar::F64 => 1e-13,
        _ => 1e-5,
    };
    IS_HIGH.is_some() && (a - b).abs() <= digits * a.abs().max(b.abs()).max(1.0)
}

/// Whether two numbers count as the same, if their last digits would decide.
#[inline]
pub fn same(s: Scalar, a: f64, b: f64) -> Option<bool> {
    IS_HIGH.filter(|_| is_beside(s, a, b))
}

/// The value of a float that is about to lose its fraction. Right beside a whole number or the middle of two, it is that one.
#[inline]
pub fn to_cut(s: Scalar, a: u64) -> f64 {
    let x = s.float_value(a);
    let near = round_even(x * 2.0) / 2.0;
    if is_beside(s, x, near) { near } else { x }
}
