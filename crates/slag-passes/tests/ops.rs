//! Instructions that are written with others give the same results.

mod common;

use common::*;
use slag_base::{Meter, Names};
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
