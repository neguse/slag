//! The elementary functions against results that `tools/math_reference.py` computed with 80 digits.

mod common;
use common::{Bind, run};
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
    for (name, f, bits) in samples() {
        let f = format(f);
        let (got, expected) = match name {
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
            wrong += &format!("{name} {f:?} {bits:x?} but got {got:x}\n");
        }
    }
    assert!(lines > 1000);
    assert!(wrong.is_empty(), "\n{wrong}");
}

/// The lines of the file as a name, a type, the operands and the result.
fn samples() -> impl Iterator<Item = (&'static str, &'static str, Vec<u64>)> {
    include_str!("math.txt").lines().map(|line| {
        let mut words = line.split(' ');
        let (name, f) = (words.next().unwrap(), words.next().unwrap());
        let bits = words.map(|w| u64::from_str_radix(w, 16).unwrap()).collect();
        (name, f, bits)
    })
}

#[test]
fn shaders_get_the_same_results() {
    let mut names: Vec<&str> = samples().map(|s| s.0).collect();
    names.dedup();
    names.sort();
    names.dedup();
    assert_eq!(names.len(), UNARY.len() + 3);
    for name in names {
        for (f, ty, size) in [
            ("f16", "half", 2),
            ("f32", "float", 4),
            ("f64", "double", 8),
        ] {
            let rows: Vec<Vec<u64>> = samples()
                .filter(|s| s.0 == name && s.1 == f)
                .map(|s| s.2)
                .collect();
            let Some(first) = rows.first() else {
                panic!("nothing to test {name} for {f} with");
            };
            let count = first.len() - 1;
            let column = |k: usize| -> Vec<u8> {
                let numbers = rows
                    .iter()
                    .flat_map(|r| r[k].to_le_bytes()[..size].to_vec());
                numbers.collect()
            };
            let mut ir = format!("param @out: structured<{ty}, rw, c> in handle\n");
            let mut body = String::new();
            let mut binds = Vec::new();
            let parameters: Vec<String> = (0..count).map(|k| format!("in{k}")).collect();
            for (k, p) in parameters.iter().enumerate() {
                ir += &format!("param @{p}: structured<{ty}, ro, c> in handle\n");
                let v = k * 3 + 1;
                body += &format!(
                    "  %{v} = load @{p} : structured<{ty}, ro, c>\n  %{} = buf_ptr %{v}, %0 : ptr<storage, {ty}>\n  %{} = load %{} : {ty}\n",
                    v + 1,
                    v + 2,
                    v + 1
                );
                binds.push((p.as_str(), Bind::Buffer(column(k))));
            }
            let args: Vec<String> = (0..count).map(|k| format!("%{}", k * 3 + 3)).collect();
            let v = count * 3 + 1;
            ir += &format!(
                "fn main(%0/i: uint sys(SV_GroupIndex 0)) -> void {{\n{body}  %{v} = {name} {} : {ty}\n  %{} = load @out : structured<{ty}, rw, c>\n  %{} = buf_ptr %{}, %0 : ptr<storage, {ty}>\n  store %{}, %{v}\n  return\n}}\nentry compute \"main\" main threads {} 1 1\n",
                args.join(", "),
                v + 1,
                v + 2,
                v + 1,
                v + 2,
                rows.len()
            );
            binds.push((
                "out",
                Bind::Buffer(vec![0; (rows.len() * size).next_multiple_of(4)]),
            ));
            let out = run(&ir, [1; 3], &binds);
            assert_eq!(
                out.bytes("out")[..rows.len() * size],
                column(count),
                "{name} for {ty}"
            );
        }
    }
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
