//! Numbers as literals that keep their type and their bits.

use super::expr::{Expr, Prec};
use super::types::scalar_name;
use slag_base::{Text, float::from_f16_bits, text};
use slag_ir::{Lang, Scalar};

/// A literal for the bits of a scalar. Floats have to be finite.
pub fn scalar(lang: Lang, s: Scalar, bits: u64) -> Expr {
    match s {
        Scalar::Bool => Expr::atom(if bits != 0 { "true" } else { "false" }),
        s if s.is_float() => float(lang, s, value(s, bits)),
        s => int(lang, s, bits),
    }
}

/// The number that the bits of a float stand for.
pub fn value(s: Scalar, bits: u64) -> f64 {
    match s {
        Scalar::F16 => from_f16_bits(bits as u16) as f64,
        Scalar::F32 => f32::from_bits(bits as u32) as f64,
        _ => f64::from_bits(bits),
    }
}

/// The bits of a number in a float type.
pub fn bits_of(s: Scalar, x: f64) -> u64 {
    match s {
        Scalar::F16 => slag_base::float::to_f16_bits(x) as u64,
        Scalar::F32 => (x as f32).to_bits() as u64,
        _ => x.to_bits(),
    }
}

pub fn float(lang: Lang, s: Scalar, x: f64) -> Expr {
    let mut t = decimal(x);
    t.push_str(match (lang, s) {
        (Lang::Glsl, Scalar::F16) => "HF",
        (Lang::Glsl, Scalar::F64) => "LF",
        (Lang::Glsl, _) => "",
        (_, Scalar::F16) => "h",
        (_, Scalar::F64) => "L",
        _ => "f",
    });
    signed(t)
}

fn signed(t: Text) -> Expr {
    let prec = if t.starts_with('-') {
        Prec::Prefix
    } else {
        Prec::Atom
    };
    Expr::new(t, prec)
}

/// Digits that give the same `f64` back, in the form that upstream writes.
///
/// A narrower float is written with the digits of its exact value as an `f64`.
/// A compiler that reads the literal as `f64` and one that reads it as the narrow type then round to the same number.
fn decimal(x: f64) -> Text {
    // The number is between 2^(e-1) and 2^e.
    let e = (x.to_bits() >> 52 & 0x7ff) as i32 - 1022;
    let t = if x == 0.0 {
        text!("{x:.1}")
    } else if e.abs() >= 17 {
        text!("{x:.17e}")
    } else {
        // 17 digits tell all numbers apart.
        let t = text!("{x:.16e}");
        match t.split_once('e').and_then(|(_, e)| e.parse::<i32>().ok()) {
            Some(e) if e >= -4 => text!("{x:.0$}", (16 - e) as usize),
            _ => t,
        }
    };
    let (digits, exp) = t.split_once('e').unwrap_or((&t, ""));
    let digits = digits.trim_end_matches('0');
    let zero = if digits.ends_with('.') { "0" } else { "" };
    match exp.strip_prefix('-') {
        Some(e) => text!("{digits}{zero}e-{e:0>2}"),
        None if exp.is_empty() => text!("{digits}{zero}"),
        None => text!("{digits}{zero}e+{exp:0>2}"),
    }
}

fn int(lang: Lang, s: Scalar, bits: u64) -> Expr {
    let n = bits as i64;
    let suffix = match (lang, s) {
        (Lang::Glsl, Scalar::I64) => "L",
        (Lang::Glsl, Scalar::U64) => "UL",
        (_, Scalar::I64) => "LL",
        (_, Scalar::U64) => "ULL",
        (Lang::Wgsl, _) => "",
        (_, Scalar::U32) => "U",
        _ => "",
    };
    match (lang, s) {
        (Lang::Wgsl, _) => {
            // The number between the parentheses has no type of its own, so every value of 32 bits fits. WGSL has no wider ones.
            let name = scalar_name(lang, s);
            Expr::atom(text!("{name}({n})"))
        }
        // The smallest number has no literal: the digits are read before the sign and do not fit.
        (_, Scalar::I64) if n == i64::MIN => {
            let m = i64::MAX;
            Expr::new(text!("-{m}{suffix} - 1{suffix}"), Prec::Additive)
        }
        (Lang::Hlsl | Lang::Glsl, Scalar::I32) if n == i32::MIN as i64 => {
            Expr::new("-2147483647 - 1", Prec::Additive)
        }
        (Lang::Hlsl, Scalar::I32) if n > 0 => Expr::atom(text!("{n}L")),
        (Lang::Glsl, Scalar::I32) => signed(text!("{n}")),
        (_, Scalar::I64) => signed(text!("{n}{suffix}")),
        (_, Scalar::U64) => Expr::atom(text!("{bits}{suffix}")),
        (_, Scalar::U32) => Expr::atom(text!("{bits}{suffix}")),
        _ => Expr::atom(text!("{}({n})", scalar_name(lang, s))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn f32_text(x: f32) -> Text {
        scalar(Lang::Metal, Scalar::F32, x.to_bits() as u64).text
    }

    #[test]
    fn floats_look_as_upstream_writes_them() {
        for (x, t) in [
            (1.0, "1.0f"),
            (-0.0, "-0.0f"),
            (0.48, "0.47999998927116394f"),
            (1e8, "1.0e+08f"),
            (1234567.0, "1.234567e+06f"),
            (1.0 / 3.0, "0.3333333432674408f"),
            (12345.0, "12345.0f"),
            (65535.0, "65535.0f"),
            (65536.0, "6.5536e+04f"),
            (0.1, "0.10000000149011612f"),
            (1e-8, "9.99999993922529029e-09f"),
            (0.0001, "9.9999997473787516e-05f"),
            (0.001, "0.0010000000474974513f"),
            (f32::MAX, "3.4028234663852886e+38f"),
        ] {
            assert_eq!(&*f32_text(x), t);
        }
        let double = |x: f64| scalar(Lang::Hlsl, Scalar::F64, x.to_bits()).text;
        assert_eq!(&*double(0.1), "0.10000000000000001L");
        assert_eq!(&*double(1e100), "1.00000000000000002e+100L");
        assert_eq!(&*double(5e-324), "4.94065645841246544e-324L");
    }

    #[test]
    fn floats_keep_their_bits() {
        let mut bits = 1u32;
        for _ in 0..20000 {
            // A step without pattern, so that all exponents appear.
            bits = bits.wrapping_mul(0x9E37_79B1).wrapping_add(0x7F4A_7C15);
            let x = f32::from_bits(bits);
            if x.is_finite() {
                let t = f32_text(x);
                let digits = t.trim_end_matches('f');
                assert_eq!(digits.parse::<f32>().unwrap().to_bits(), bits);
                assert_eq!((digits.parse::<f64>().unwrap() as f32).to_bits(), bits);
            }
        }
    }

    #[test]
    fn integers_keep_their_type() {
        let t = |l, s: Scalar, n: i64| scalar(l, s, s.wrap(n as u64)).text;
        assert_eq!(&*t(Lang::Metal, Scalar::I32, -1), "int(-1)");
        assert_eq!(&*t(Lang::Metal, Scalar::U32, 3), "3U");
        assert_eq!(&*t(Lang::Hlsl, Scalar::I32, 0), "int(0)");
        assert_eq!(&*t(Lang::Hlsl, Scalar::I32, 7), "7L");
        assert_eq!(
            &*t(Lang::Wgsl, Scalar::I32, i32::MIN as i64),
            "i32(-2147483648)"
        );
        assert_eq!(
            &*t(Lang::Glsl, Scalar::I32, i32::MIN as i64),
            "-2147483647 - 1"
        );
        assert_eq!(
            &*t(Lang::Metal, Scalar::I64, i64::MIN),
            "-9223372036854775807LL - 1LL"
        );
        assert_eq!(&*t(Lang::Metal, Scalar::U16, 9), "ushort(9)");
    }
}
