//! Formatting of `printf`, by the rules of the C standard.

use crate::scalar;
use core::fmt::Write;
use core::iter::Peekable;
use core::slice::Iter;
use core::str::Chars;
use slag_base::{List, Text, text};
use slag_ir::Scalar;

/// A value to print, taken apart into its components.
#[derive(Clone, Debug)]
pub enum Arg {
    Numbers(Scalar, List<u64>),
    Text(Text),
}

#[derive(Clone, Copy, Default)]
struct Spec {
    left: bool,
    plus: bool,
    space: bool,
    alt: bool,
    zero: bool,
    width: usize,
    precision: Option<usize>,
}

/// More digits than any type has. It keeps a wrong width from filling the memory.
const MAX_WIDTH: usize = 512;

/// Adds the sign and fills up to the width. `body` has no sign, and `prefix` stays in front of zeros.
fn pad(out: &mut Text, s: Spec, sign: &str, prefix: &str, body: &str, zeros: bool) {
    let len = sign.len() + prefix.len() + body.chars().count();
    let fill = s.width.saturating_sub(len);
    let (spaces, zeros) = if zeros && !s.left {
        (0, fill)
    } else {
        (fill, 0)
    };
    let repeat = |c: char, n: usize, out: &mut Text| (0..n).for_each(|_| out.push(c));
    if !s.left {
        repeat(' ', spaces, out);
    }
    out.push_str(sign);
    out.push_str(prefix);
    repeat('0', zeros, out);
    out.push_str(body);
    if s.left {
        repeat(' ', spaces, out);
    }
}

fn sign_of(s: Spec, negative: bool) -> &'static str {
    match (negative, s.plus, s.space) {
        (true, ..) => "-",
        (_, true, _) => "+",
        (.., true) => " ",
        _ => "",
    }
}

fn integer(out: &mut Text, s: Spec, conversion: char, ty: Scalar, bits: u64) {
    let signed = matches!(conversion, 'd' | 'i');
    // A float printed as an integer is a mistake in C. Its value is more useful than its bits.
    let (ty, bits) = match ty.is_float() {
        true => (Scalar::I64, scalar::cast(ty, Scalar::I64, bits)),
        false => (ty, bits),
    };
    let negative = signed && ty.bits() > 1 && {
        let top = bits << (64 - ty.bits());
        (top as i64) < 0
    };
    let own = bits & (u64::MAX >> (64 - ty.bits()));
    let size = match negative {
        true => own.wrapping_neg() & (u64::MAX >> (64 - ty.bits())),
        false => own,
    };
    let mut digits = match conversion {
        'x' => text!("{size:x}"),
        'X' => text!("{size:X}"),
        'o' => text!("{size:o}"),
        'b' => text!("{size:b}"),
        _ => text!("{size}"),
    };
    if let Some(p) = s.precision {
        if p == 0 && size == 0 {
            digits.clear();
        }
        while digits.len() < p {
            digits.insert_str(0, "0");
        }
    }
    let prefix = match conversion {
        'x' if s.alt && size != 0 => "0x",
        'X' if s.alt && size != 0 => "0X",
        'o' if s.alt && !digits.starts_with('0') => "0",
        _ => "",
    };
    let sign = if signed { sign_of(s, negative) } else { "" };
    pad(
        out,
        s,
        sign,
        prefix,
        &digits,
        s.zero && s.precision.is_none(),
    );
}

/// `d.ddde+XX`, with at least two digits of exponent.
fn exponential(x: f64, precision: usize) -> (Text, i32) {
    let t = text!("{x:.precision$e}");
    let (digits, exp) = t.split_once('e').unwrap_or((&t, "0"));
    (Text::from(digits), exp.parse().unwrap_or(0))
}

fn with_exponent(digits: &str, exp: i32) -> Text {
    let sign = if exp < 0 { '-' } else { '+' };
    text!("{digits}e{sign}{:02}", exp.unsigned_abs())
}

fn hexadecimal(x: f64, precision: Option<usize>) -> Text {
    let bits = x.to_bits();
    let (mut exp, mut man) = ((bits >> 52 & 0x7ff) as i32 - 1023, bits & ((1 << 52) - 1));
    let mut lead = 1;
    if exp == -1023 {
        (exp, lead) = if man == 0 { (0, 0) } else { (-1022, 0) };
    }
    let mut digits = 13;
    if let Some(p) = precision.filter(|p| *p < 13) {
        // Round to even in the digits that remain, and let a carry reach the leading one.
        let drop = 4 * (13 - p) as u32;
        let all = lead << 52 | man;
        let (kept, rest, half) = (all >> drop, all & ((1 << drop) - 1), 1u64 << (drop - 1));
        let kept = kept + (rest > half || (rest == half && kept & 1 == 1)) as u64;
        (lead, man, digits) = (kept >> (52 - drop), kept & ((1 << (52 - drop)) - 1), p);
    } else {
        while precision.is_none() && digits > 0 && man & 15 == 0 {
            (man, digits) = (man >> 4, digits - 1);
        }
    }
    let mut t = text!("0x{lead}");
    if digits > 0 {
        let _ = write!(t, ".{man:0digits$x}");
    }
    for _ in 13..precision.unwrap_or(0) {
        t.push('0');
    }
    let _ = write!(t, "p{exp:+}");
    t
}

fn float(out: &mut Text, s: Spec, conversion: char, x: f64) {
    let size = x.abs();
    let precision = s.precision.unwrap_or(6);
    let trim = |t: &str| -> Text {
        match t.contains('.') && !s.alt {
            true => Text::from(t.trim_end_matches('0').trim_end_matches('.')),
            false => Text::from(t),
        }
    };
    let mut body = match conversion.to_ascii_lowercase() {
        _ if x.is_nan() => Text::from("nan"),
        _ if x.is_infinite() => Text::from("inf"),
        'e' => {
            let (digits, exp) = exponential(size, precision);
            with_exponent(&digits, exp)
        }
        'g' => {
            let p = precision.max(1);
            let (digits, exp) = exponential(size, p - 1);
            if exp < -4 || exp >= p as i32 {
                with_exponent(&trim(&digits), exp)
            } else {
                let places = (p as i32 - 1 - exp) as usize;
                trim(&text!("{size:.places$}"))
            }
        }
        'a' => hexadecimal(size, s.precision),
        _ => text!("{size:.precision$}"),
    };
    if s.alt && precision == 0 && x.is_finite() && !body.contains('.') {
        body.push('.');
    }
    if conversion.is_ascii_uppercase() {
        body = body.chars().fold(Text::new(), |mut t, c| {
            t.push(c.to_ascii_uppercase());
            t
        });
    }
    let sign = sign_of(s, x.is_sign_negative() && !x.is_nan());
    pad(out, s, sign, "", &body, s.zero && x.is_finite());
}

fn value(out: &mut Text, s: Spec, conversion: char, ty: Scalar, bits: u64) {
    match conversion {
        'c' => {
            let c = char::from_u32(bits as u32).unwrap_or('\u{fffd}');
            pad(out, s, "", "", &text!("{c}"), false);
        }
        'd' | 'i' | 'u' | 'x' | 'X' | 'o' | 'b' | 'p' => {
            let conversion = if conversion == 'p' { 'x' } else { conversion };
            integer(out, s, conversion, ty, bits);
        }
        _ => {
            let x = scalar::to_f64(Scalar::F64, scalar::cast(ty, Scalar::F64, bits));
            float(out, s, conversion, x);
        }
    }
}

/// Reads the digits of a width or precision, or takes it from the values where a `*` stands.
fn number(rest: &mut Peekable<Chars>, args: &mut Iter<Arg>) -> Option<i64> {
    if rest.next_if_eq(&'*').is_some() {
        return match args.next() {
            Some(Arg::Numbers(_, v)) => v.first().map(|&v| v as i64),
            _ => None,
        };
    }
    let mut n = None;
    while let Some(d) = rest.peek().and_then(|c| c.to_digit(10)) {
        n = Some((n.unwrap_or(0) * 10 + d as i64).min(MAX_WIDTH as i64));
        rest.next();
    }
    n
}

/// Appends the formatted text. A conversion without a value prints nothing, and values that are left over are ignored.
pub fn format(out: &mut Text, format: &str, args: &[Arg]) {
    let mut args = args.iter();
    let mut rest = format.chars().peekable();
    while let Some(c) = rest.next() {
        if c != '%' {
            out.push(c);
            continue;
        }
        let mut s = Spec::default();
        while let Some(&c) = rest.peek() {
            match c {
                '-' => s.left = true,
                '+' => s.plus = true,
                ' ' => s.space = true,
                '#' => s.alt = true,
                '0' => s.zero = true,
                _ => break,
            }
            rest.next();
        }
        if let Some(w) = number(&mut rest, &mut args) {
            s.left |= w < 0;
            s.width = (w.unsigned_abs() as usize).min(MAX_WIDTH);
        }
        if rest.next_if_eq(&'.').is_some() {
            // A negative precision counts as none, and a missing one as zero.
            let n = number(&mut rest, &mut args).unwrap_or(0);
            s.precision = usize::try_from(n).ok().map(|p| p.min(MAX_WIDTH));
        }
        // `v` and a digit ask for a whole vector, and the rest are sizes, which the values know themselves.
        while rest
            .next_if(|c| matches!(c, 'h' | 'l' | 'L' | 'z' | 'j' | 't' | 'q'))
            .is_some()
        {}
        if rest.next_if_eq(&'v').is_some() {
            rest.next_if(char::is_ascii_digit);
            while rest.next_if(|c| matches!(c, 'h' | 'l')).is_some() {}
        }
        let Some(conversion) = rest.next() else {
            out.push('%');
            return;
        };
        if conversion == '%' {
            out.push('%');
            continue;
        }
        match args.next() {
            Some(Arg::Text(t)) => {
                let end = s.precision.unwrap_or(usize::MAX);
                let t = t.chars().take(end).fold(Text::new(), |mut t, c| {
                    t.push(c);
                    t
                });
                pad(out, s, "", "", &t, false);
            }
            Some(Arg::Numbers(ty, v)) => {
                for (i, &v) in v.iter().enumerate() {
                    if i > 0 {
                        out.push_str(", ");
                    }
                    let conversion = match conversion {
                        's' if ty.is_float() => 'f',
                        's' if ty.is_signed() => 'd',
                        's' => 'u',
                        c => c,
                    };
                    value(out, s, conversion, *ty, v);
                }
            }
            None => {}
        }
    }
}
