//! Instructions that are written with others give the same results.

mod common;

use common::*;
use slag_base::{Meter, Names, float};
use slag_interp::{Host, Options, Program, dispatch};
use slag_ir::*;
use slag_passes::constants;
use slag_passes::ops::{self, On, RULES};

const LANGS: [Lang; 6] = [
    Lang::Spirv,
    Lang::Glsl,
    Lang::Hlsl,
    Lang::Dxil,
    Lang::Metal,
    Lang::Wgsl,
];

/// Runs a shader that reads from the raw buffer `in` and writes to `out`.
fn run(m: &Module<Mono>, names: &Names, input: &[u8], room: usize) -> Vec<u8> {
    let p = Program::new(m, names).unwrap();
    let mut host = Host::new();
    let from = host.add_buffer(input);
    let to = host.add_buffer(&vec![0; room]);
    host.bind(p.param("in").unwrap(), 0, from);
    host.bind(p.param("out").unwrap(), 0, to);
    let mut meter = Meter::unlimited();
    meter.begin_request(Some(1 << 24));
    let entry = p.entry("main").unwrap();
    dispatch(
        &p,
        entry,
        [1; 3],
        &mut host,
        &Options::default(),
        &mut meter,
    )
    .unwrap();
    host.buffer(to).unwrap().bytes.to_vec()
}

fn shader(body: &str) -> (Module<Mono>, Names) {
    read(&format!(
        "param @in: bytes<ro> in handle\nparam @out: bytes<rw> in handle\nfn f() -> void {{\n  %0 = load @in : bytes<ro>\n  %1 = load @out : bytes<rw>\n{body}  return\n}}\nentry compute \"main\" f threads 1 1 1\n"
    ))
}

/// Numbers with which something can go wrong: around zero, around the largest, single bits and mixed ones.
fn numbers(bits: u32) -> Vec<u64> {
    let mut out = vec![
        0,
        1,
        2,
        3,
        0x5a5a_1234_9876_fedc,
        0x8000_0001_0000_0000,
        0xffff_ffff,
    ];
    for b in [7, 8, 15, 16, 31, 32, 33, 62, 63] {
        out.extend([1 << b, (1 << b) - 1, !(1 << b)]);
    }
    out.push(u64::MAX);
    let mask = u64::MAX >> (64 - bits);
    let mut out: Vec<u64> = out.into_iter().map(|v| v & mask).collect();
    out.sort();
    out.dedup();
    out
}

#[test]
fn integers_of_all_sizes_give_the_same_bits() {
    let types = [Scalar::I16, Scalar::U16, Scalar::I64, Scalar::U64];
    let bit_ops = [
        Op::CountBits,
        Op::ReverseBits,
        Op::FirstBitLow,
        Op::FirstBitHigh,
    ];
    for s in types {
        let (t, size) = (s.name(), s.bits() / 8);
        let all = numbers(s.bits());
        let mut input: Vec<u8> = all
            .iter()
            .flat_map(|v| v.to_le_bytes()[..size as usize].to_vec())
            .collect();
        input.resize(input.len().next_multiple_of(4), 0);
        let counts = input.len();
        input.extend((0..=s.bits()).flat_map(|n| n.to_le_bytes()));
        let mut body = String::new();
        let mut next = 2;
        let mut at = 0;
        // Loads the operands, runs the instruction and stores its results.
        let mut case = |op: &str, args: &[(String, usize)], results: &[&str]| {
            let first = next;
            for (ty, at) in args {
                body += &format!("  %{next} = byte_load %0, uint({at}) : {ty}\n");
                next += 1;
            }
            let args: Vec<String> = (first..next).map(|v| format!("%{v}")).collect();
            let made: Vec<String> = (0..results.len())
                .map(|k| format!("%{}", next + k))
                .collect();
            next += made.len();
            body += &format!(
                "  {} = {op} {} : {}\n",
                made.join(", "),
                args.join(", "),
                results.join(", ")
            );
            for v in made {
                body += &format!("  byte_store %1, uint({at}), {v}\n");
                at += 16;
            }
        };
        let place = |k: usize| (t.to_string(), k * size as usize);
        let pair = |k: usize| (format!("{t}2"), k * size as usize);
        let count = |n: u32| ("uint".to_string(), counts + n as usize * 4);
        for op in bit_ops {
            for k in 0..all.len() {
                case(op.name(), &[place(k)], &[t]);
            }
            case(op.name(), &[pair(1)], &[&format!("{t}2")]);
        }
        for a in 0..all.len() {
            for b in 0..all.len() {
                case("mul_wide", &[place(a), place(b)], &[t, t]);
            }
        }
        let two = format!("{t}2");
        case("mul_wide", &[pair(1), pair(4)], &[&two, &two]);
        for k in [3, 5, all.len() - 1] {
            for offset in [0, 1, 7, s.bits() - 1, s.bits()] {
                for n in [0, 1, 8, s.bits() - 1, s.bits()] {
                    if offset + n <= s.bits() {
                        let (offset, n) = (count(offset), count(n));
                        let extract = [place(k), offset.clone(), n.clone()];
                        case("bitfield_extract", &extract, &[t]);
                        let insert = [place(k), place(all.len() - 2), offset, n];
                        case("bitfield_insert", &insert, &[t]);
                    }
                }
            }
        }
        let room = at;
        let (m, names) = shader(&body);
        let wanted = run(&m, &names, &input, room);
        for lang in LANGS {
            let mut new = m.clone();
            ops::legalize_ops(&mut new, &Platform::new(lang));
            assert!(verify(&new, &names).is_empty());
            let left = |r: &ops::Rule| {
                let mut insts = new.funcs.iter().flat_map(|(_, f)| f.body.insts.iter());
                r.on == On::Unusual && r.langs.contains(&lang) && insts.any(|(_, i)| i.op == r.op)
            };
            assert!(!RULES.iter().any(left), "something is left for {lang:?}");
            let got = run(&new, &names, &input, room);
            let wrong = got
                .chunks(16)
                .zip(wanted.chunks(16))
                .position(|(a, b)| a != b);
            assert_eq!(
                wrong, None,
                "result number {wrong:?} of {t} differs on {lang:?}"
            );
        }
    }
}

/// Doubles with which something can go wrong: the limits of the format, halves, and any bits.
fn doubles() -> Vec<f64> {
    let limit = (1u64 << 52) as f64;
    let mut all = vec![
        0.0,
        f64::from_bits(1),
        2.5e-310,
        f64::MIN_POSITIVE,
        0.25,
        0.5,
        0.75,
        1.0 - f64::EPSILON / 2.0,
        1.0,
        1.5,
        2.0,
        2.5,
        3.5,
        2147483648.5,
        4294967295.5,
        4294967296.5,
        limit / 2.0 + 0.5,
        limit - 0.5,
        limit,
        limit + 1.0,
        limit * 2.0 - 1.0,
        1e300,
        f64::MAX,
        f64::INFINITY,
    ];
    let mut seed = 1u64;
    for k in 0..200 {
        seed = seed
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        // Any number, or one with a few bits before the point.
        all.push(match k % 2 {
            0 => f64::from_bits(seed >> 1),
            _ => (seed >> 12) as f64 / (1u64 << (k % 53)) as f64,
        });
    }
    all.retain(|x| !x.is_nan());
    let negative: Vec<f64> = all.iter().map(|x| -x).collect();
    all.extend(negative);
    all.push(f64::NAN);
    all
}

/// Runs an instruction on three numbers at a time, before and after a pass for a target.
/// A word behind its name is the type that the last operand is converted to.
fn on_doubles(lang: Lang, op: &str, args: &[Vec<f64>], results: &[&str]) -> [Vec<Vec<f64>>; 2] {
    let (op, last) = op.split_once(' ').unwrap_or((op, ""));
    let n = args[0].len().next_multiple_of(3);
    let mut body = String::new();
    let mut next = 2;
    for k in 0..n / 3 {
        let mut line = |text: String| {
            body += &format!("  %{next} = {text}\n");
            next += 1;
            format!("%{}", next - 1)
        };
        let mut values: Vec<String> = (0..args.len())
            .map(|a| {
                line(format!(
                    "byte_load %0, uint({}) : double3",
                    (a * n + k * 3) * 8
                ))
            })
            .collect();
        if !last.is_empty() {
            let v = values.pop().unwrap();
            values.push(line(format!("cast {v} : {last}")));
        }
        let first: usize = next;
        let made: Vec<String> = (0..results.len())
            .map(|r| format!("%{}", first + r))
            .collect();
        next += made.len();
        body += &format!(
            "  {} = {op} {} : {}\n",
            made.join(", "),
            values.join(", "),
            results.join(", ")
        );
        for (r, (v, ty)) in made.iter().zip(results).enumerate() {
            let mut v = v.clone();
            if !ty.starts_with("double") {
                body += &format!("  %{next} = cast {v} : double3\n");
                v = format!("%{next}");
                next += 1;
            }
            body += &format!("  byte_store %1, uint({}), {v}\n", (r * n + k * 3) * 8);
        }
    }
    let (m, names) = shader(&body);
    let mut input = Vec::new();
    for a in args {
        let mut a = a.clone();
        a.resize(n, 1.0);
        input.extend(a.iter().flat_map(|x| x.to_le_bytes()));
    }
    let mut new = m.clone();
    ops::legalize_ops(&mut new, &Platform::new(lang));
    assert!(verify(&new, &names).is_empty());
    let text = print(&new, &names);
    // The root begins with that of a `float`.
    let is_left = |l: &str| l.contains(&format!("= {op} ")) && !l.ends_with(": float");
    assert!(!text.lines().any(is_left), "{op} is left for {lang:?}");
    [&m, &new].map(|m| {
        let bytes = run(m, &names, &input, results.len() * n * 8);
        let all: Vec<f64> = bytes
            .chunks(8)
            .map(|b| f64::from_le_bytes(b.try_into().unwrap()))
            .collect();
        all.chunks(n).map(<[f64]>::to_vec).collect()
    })
}

/// How many numbers of the format lie between two of them.
fn distance(a: f64, b: f64) -> u64 {
    if a == b || a.is_nan() && b.is_nan() {
        return 0;
    }
    match a.is_finite() && b.is_finite() && (a < 0.0) == (b < 0.0) {
        true => a.to_bits().abs_diff(b.to_bits()),
        false => u64::MAX,
    }
}

#[test]
fn doubles_lose_nothing_on_direct3d() {
    let one = doubles();
    let turned = |by: usize| -> Vec<f64> {
        let mut v = one.clone();
        v.rotate_left(by);
        v
    };
    // Each has a small partner here, because a quotient has to fit into a double to have a rest.
    let divisors: Vec<f64> = one
        .iter()
        .zip(turned(7))
        .map(|(a, b)| a / (b.abs() % 1e9 + 0.3))
        .collect();
    // Products of these stay inside of the format.
    let tame = |by: usize| -> Vec<f64> {
        turned(by)
            .iter()
            .map(|x| x % 1024.0)
            .map(|x| if x.is_nan() { 0.5 } else { x })
            .collect()
    };
    let exponents: Vec<f64> = (0..one.len())
        .map(|k| (k as f64 * 37.0) % 2300.0 - 1150.0)
        .collect();
    let single = vec![one.clone()];
    let two = vec![tame(0), tame(5)];
    let three = vec![tame(0), tame(5), tame(11)];
    let ways = ["double3"];
    // An instruction, its operands, the types of its results, and how far these may be from the right ones.
    type Case<'a> = (&'a str, Vec<Vec<f64>>, &'a [&'a str], u64);
    let cases: Vec<Case> = vec![
        ("trunc", single.clone(), &ways, 0),
        ("floor", single.clone(), &ways, 0),
        ("ceil", single.clone(), &ways, 0),
        ("round", single.clone(), &ways, 0),
        ("frac", single.clone(), &ways, 0),
        ("modf", single.clone(), &["double3", "double3"], 0),
        ("frexp", single.clone(), &["double3", "int3"], 0),
        ("sqrt", single.clone(), &ways, 0),
        ("rsqrt", single.clone(), &ways, 1),
        ("exp2", single.clone(), &ways, 2),
        ("degrees", single.clone(), &ways, 1),
        ("radians", single.clone(), &ways, 1),
        ("ldexp", vec![one.clone(), turned(3)], &ways, 2),
        ("ldexp int3", vec![one.clone(), exponents.clone()], &ways, 0),
        (
            "ldexp uint3",
            vec![one.clone(), exponents.clone()],
            &ways,
            0,
        ),
        (
            "ldexp int64_t3",
            vec![one.clone(), exponents.clone()],
            &ways,
            0,
        ),
        ("ldexp", vec![one.clone(), exponents], &ways, 0),
        ("isnan", single.clone(), &["bool3"], 0),
        ("isinf", single.clone(), &["bool3"], 0),
        ("isfinite", single, &["bool3"], 0),
        ("rem", vec![one.clone(), divisors], &ways, 0),
        ("length", vec![tame(0)], &["double"], 0),
        ("distance", two.clone(), &["double"], 0),
        ("normalize", vec![tame(0)], &ways, 0),
        ("dot", two.clone(), &["double"], 0),
        ("cross", two.clone(), &ways, 0),
        ("reflect", two.clone(), &ways, 0),
        ("step", two, &ways, 0),
        ("faceforward", three.clone(), &ways, 0),
        ("lerp", three.clone(), &ways, 0),
        ("smoothstep", three, &ways, 0),
    ];
    for (op, args, results, room) in cases {
        for lang in [Lang::Hlsl, Lang::Dxil] {
            // The emitter of DXIL writes these with simpler instructions itself.
            let own = [
                "dot",
                "cross",
                "reflect",
                "step",
                "faceforward",
                "lerp",
                "smoothstep",
            ];
            if lang == Lang::Dxil && own.contains(&op) {
                continue;
            }
            let [wanted, got] = on_doubles(lang, op, &args, results);
            for (r, (wanted, got)) in wanted.iter().zip(&got).enumerate() {
                for (k, (&a, &b)) in wanted.iter().zip(got).enumerate() {
                    let of: Vec<f64> = args.iter().filter_map(|a| a.get(k).copied()).collect();
                    assert!(
                        distance(a, b) <= room,
                        "{op} {of:?} on {lang:?}: {b:e} instead of {a:e}, result {r}"
                    );
                }
            }
        }
    }
}

#[test]
fn a_matrix_times_its_inverse_is_one() {
    for n in 2..=4usize {
        let t = format!("float{n}x{n}");
        let (m, names) = shader(&format!(
            "  %2 = byte_load %0, uint(0) : {t}\n  %3 = inverse %2 : {t}\n  %4 = matmul %2, %3 : {t}\n  byte_store %1, uint(0), %4\n"
        ));
        let input: Vec<u8> = (0..n * n)
            .map(|k| ((k * k * 7 + 3) % 11) as f32 + if k % (n + 1) == 0 { 20.0 } else { 0.0 })
            .flat_map(f32::to_le_bytes)
            .collect();
        for lang in [Lang::Hlsl, Lang::Metal, Lang::Wgsl] {
            let mut new = m.clone();
            ops::legalize_ops(&mut new, &Platform::new(lang));
            assert!(!print(&new, &names).contains("inverse"));
            let bytes = run(&new, &names, &input, n * n * 4);
            for (k, x) in bytes.chunks(4).enumerate() {
                let x = f32::from_le_bytes(x.try_into().unwrap());
                let one = if k % (n + 1) == 0 { 1.0 } else { 0.0 };
                assert!((x - one).abs() < 1e-5, "{t} {k}: {x}");
            }
        }
    }
}

/// DXC ends with an internal error for the whole matrix when its types of 16 bits are turned off.
#[test]
fn a_matrix_of_half_is_split_row_by_row_for_hlsl() {
    let (m, names) = shader(
        "  %2 = byte_load %0, uint(0) : half2x3\n  %3, %4 = modf %2 : half2x3, half2x3\n  byte_store %1, uint(0), %3\n  byte_store %1, uint(12), %4\n",
    );
    let input: Vec<u8> = [1.5, -2.25, 0.0, 7.0, -0.5, 100.125]
        .iter()
        .flat_map(|x| float::to_f16_bits(*x).to_le_bytes())
        .collect();
    let wanted = run(&m, &names, &input, 24);
    for lang in LANGS {
        let mut new = m.clone();
        ops::legalize_ops(&mut new, &Platform::new(lang));
        let text = print(&new, &names).to_string();
        let has_whole = text.contains("modf %2 : half2x3, half2x3");
        assert_eq!(has_whole, lang != Lang::Hlsl, "{text}");
        assert_eq!(run(&new, &names, &input, 24), wanted);
    }
}

#[test]
fn a_division_by_a_constant_zero_does_not_reach_wgsl() {
    let (m, names) = shader(
        "  %2 = byte_load %0, uint(0) : uint3\n  %3 = div %2, const<uint3>{uint(2), uint(0), uint(4)} : uint3\n  %4 = swizzle.x %2 : uint\n  %5 = rem %4, uint(0) : uint\n  byte_store %1, uint(0), %3\n  byte_store %1, uint(12), %5\n",
    );
    let written = |lang| {
        let mut m = m.clone();
        ops::legalize_ops(&mut m, &Platform::new(lang));
        print(&m, &names).to_string()
    };
    let text = written(Lang::Wgsl);
    assert!(
        text.contains("div %2, const<uint3>{uint(2), uint(1), uint(4)}"),
        "{text}"
    );
    assert!(text.contains("rem %4, uint(1)"), "{text}");
    assert_eq!(written(Lang::Metal), print(&m, &names).to_string());
}

#[test]
fn a_constant_count_is_smaller_than_the_width() {
    let (m, names) = shader(
        "  %2 = byte_load %0, uint(0) : int2\n  %3 = shr %2, const<int2>{int(33), int(-1)} : int2\n  byte_store %1, uint(0), %3\n",
    );
    let input: Vec<u8> = [-1234567i32, 1234567].map(i32::to_le_bytes).concat();
    let wanted = run(&m, &names, &input, 8);
    for lang in LANGS {
        let mut m = m.clone();
        ops::legalize_ops(&mut m, &Platform::new(lang));
        let text = print(&m, &names);
        assert!(text.contains("const<int2>{int(1), int(31)}"), "{text}");
        assert_eq!(run(&m, &names, &input, 8), wanted);
    }
}

#[test]
fn wgsl_does_not_see_what_it_would_refuse_to_compute() {
    let (mut m, names) = shader(
        r#"  %2 = byte_load %0, uint(0) : float
  %3 = div float(1.0), float(0.0) : float
  %4 = smoothstep float(1.0), float(0.0), %2 : float
  %5 = smoothstep float(0.0), float(1.0), %2 : float
  %6 = clamp %2, float(3.0), float(3.0) : float
  %7 = make %3, %4, %5, %6 : float4
  byte_store %1, uint(0), %7
"#,
    );
    let mut same = m.clone();
    constants::hide_constants(&mut same, &Platform::new(Lang::Spirv));
    assert_eq!(print(&same, &names), print(&m, &names));
    constants::hide_constants(&mut m, &Platform::new(Lang::Wgsl));
    assert!(verify(&m, &names).is_empty());
    expect(
        &print(&m, &names),
        r#"
        param @in: bytes<ro> in handle
        param @out: bytes<rw> in handle
        fn f() -> void {
          %0 = load @in : bytes<ro>
          %1 = load @out : bytes<rw>
          %2 = byte_load %0, uint(0) : float
          %3 = var : ptr<local, float>
          store %3, float(1.0)
          %4 = load %3 : float
          %5 = div %4, float(0.0) : float
          %6 = var : ptr<local, float>
          store %6, float(1.0)
          %7 = load %6 : float
          %8 = smoothstep %7, float(0.0), %2 : float
          %9 = smoothstep float(0.0), float(1.0), %2 : float
          %10 = clamp %2, float(3.0), float(3.0) : float
          %11 = make %5, %8, %9, %10 : float4
          byte_store %1, uint(0), %11
          return
        }
        entry compute "main" f threads 1 1 1
        "#,
    );
}
