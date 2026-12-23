//! The elementary functions against results that `tools/math_reference.py` computed with 80 digits.

use slag_interp::math::*;

fn format(name: &str) -> Format {
    match name {
        "f16" => F16,
        "f32" => F32,
        _ => F64,
    }
}

type Unary = fn(Format, u64) -> u64;

const UNARY: [(&str, Unary); 22] = [
    ("exp", exp),
    ("exp2", exp2),
    ("exp10", exp10),
    ("log", log),
    ("log2", log2),
    ("log10", log10),
    ("sin", sin),
    ("cos", cos),
    ("tan", tan),
    ("asin", asin),
    ("acos", acos),
    ("atan", atan),
    ("sinh", sinh),
    ("cosh", cosh),
    ("tanh", tanh),
    ("asinh", asinh),
    ("acosh", acosh),
    ("atanh", atanh),
    ("sqrt", sqrt),
    ("rsqrt", rsqrt),
    ("degrees", degrees),
    ("radians", radians),
];

#[test]
fn results_are_correctly_rounded() {
    let mut wrong = String::new();
    let mut lines = 0;
    for line in include_str!("math.txt").lines() {
        let words: Vec<&str> = line.split(' ').collect();
        let f = format(words[1]);
        let bits: Vec<u64> = words[2..]
            .iter()
            .map(|w| u64::from_str_radix(w, 16).unwrap())
            .collect();
        let (got, expected) = match words[0] {
            "pow" => (pow(f, bits[0], bits[1]), bits[2]),
            "atan2" => (atan2(f, bits[0], bits[1]), bits[2]),
            "fma" => (fma(f, bits[0], bits[1], bits[2]), bits[3]),
            name => {
                let function = UNARY.iter().find(|u| u.0 == name).unwrap().1;
                (function(f, bits[0]), bits[1])
            }
        };
        lines += 1;
        if got != expected {
            wrong += &format!("{line} but got {got:x}\n");
        }
    }
    assert!(lines > 1000);
    assert!(wrong.is_empty(), "\n{wrong}");
}

#[test]
fn a_tiny_summand_decides_a_tie() {
    let bits = |x: f64| x.to_bits();
    let power = |n: i32| f64::from_bits(((1023 + n) as u64) << 52);
    // The product is 1 + 2^-26 + 2^-27 + 2^-53, which lies exactly between two numbers.
    let (a, b) = (bits(1.0 + power(-26)), bits(1.0 + power(-27)));
    let low = 1.0 + power(-26) + power(-27);
    assert_eq!(fma(F64, a, b, bits(-1e-300)), bits(low));
    assert_eq!(fma(F64, a, b, 0), bits(low));
    assert_eq!(fma(F64, a, b, bits(1e-300)), bits(low + f64::EPSILON));
}
