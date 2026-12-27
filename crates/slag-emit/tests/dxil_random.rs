//! Random shaders compute the same as DXIL as they do in the interpreter, whether slag writes the DXIL or DXC makes it of slag's HLSL.

mod dxil_run;
#[path = "../../slag-passes/tests/common/mod.rs"]
mod passes;

use passes::host::{Bound, Source, Written};
use passes::{programs, random};
use slag_base::float::from_f16_bits;
use slag_base::{Diags, Meter, Names, Severity};
use slag_emit::{dxil, text};
use slag_interp::{Event, Handle, Host, Options, Program, Report, dispatch};
use slag_ir::*;
use slag_passes::{Wishes, legalize};
use std::fs::File;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

const GROUPS: [u32; 3] = [3, 1, 1];

fn interpret<P: Expanded>(m: &Module<P>, names: &Names, host: &mut Host) -> Option<Report> {
    let program = Program::new(m, names).unwrap_or_else(|e| panic!("{e:?}"));
    let entry = program.entry("main").unwrap();
    let mut meter = Meter::unlimited();
    meter.begin_request(Some(1 << 22));
    let options = Options::default();
    dispatch(&program, entry, GROUPS, host, &options, &mut meter).ok()
}

/// Whether the source leaves some result of the run open.
fn is_open(r: &Report) -> bool {
    let events = [
        Event::Undefined,
        Event::MissingResource,
        Event::ReadOutside,
        Event::WriteOutside,
        Event::DivisionByZero,
        Event::Unreachable,
    ];
    events.into_iter().any(|e| r.times(e) > 0)
}

/// The place of each buffer in the registers, and its handle in the interpreter.
fn registers(m: &Module<Target>, bound: &mut Bound) -> Vec<((u8, u32, u32), Handle)> {
    let mut out = Vec::new();
    for (id, g) in m.globals.iter() {
        if g.kind != GlobalKind::Param {
            continue;
        }
        let (mut elem, mut count) = (g.ty, 1);
        while let Type::Array { elem: e, len, .. } = m.ty(elem) {
            (elem, count) = (e, count * len);
        }
        // How the interpreter places the elements of an array of resources.
        let step = match m.ty(elem) {
            Type::ConstantBuffer { .. } | Type::ParameterBlock { .. } => 8,
            _ => 16,
        };
        let class = match m.ty(elem) {
            Type::ConstantBuffer { .. } | Type::ParameterBlock { .. } => dxil_run::CONSTANT,
            Type::StructuredBuffer { access, .. } | Type::ByteBuffer { access }
                if access.writes() =>
            {
                dxil_run::UNORDERED
            }
            _ => dxil_run::READ,
        };
        for k in 0..count {
            let at = k as usize * step;
            let word = &bound.host.param_memory(id)[at..at + 8];
            let handle = Handle(u64::from_le_bytes(word.try_into().unwrap()));
            let b = g.bindings.first().unwrap();
            out.push(((class, b.set, b.index + k), handle));
        }
    }
    out
}

/// Runs the DXIL with the buffers of the interpreter, and puts back what it wrote.
fn evaluate(
    module: &dxil::ir::Module,
    m: &Module<Target>,
    bound: &mut Bound,
) -> Result<(), String> {
    let places = registers(m, bound);
    let mut buffers = dxil_run::Buffers::new();
    for &(place, h) in &places {
        let bytes = bound.host.buffer(h).unwrap().bytes.to_vec();
        buffers.insert(place, dxil_run::Buffer { bytes, counter: 0 });
    }
    dxil_run::run(module, GROUPS, &mut buffers)?;
    for (place, h) in places {
        let to = &mut bound.host.buffer_mut(h).unwrap().bytes;
        to.copy_from_slice(&buffers[&place].bytes);
    }
    Ok(())
}

/// Whether the bits are those of a float that is no number. Which of them an operation gives is open.
fn is_nan(bits: u64) -> bool {
    match bits {
        0..=0xffff => bits & 0x7fff > 0x7c00,
        0x1_0000..=0xffff_ffff => bits & 0x7fff_ffff > 0x7f80_0000,
        _ => f64::from_bits(bits).is_nan(),
    }
}

/// Whether the bits are those of a zero. Which of the two `max(-0.0, 0.0)` gives is open, and DXC does not choose like the interpreter.
fn is_zero(bits: u64) -> bool {
    matches!(bits, 0 | 0x8000 | 0x8000_0000)
}

/// The first few places that have different values.
fn differences(wanted: &Written, got: &Written, maker: Maker) -> String {
    let is_same = |v: u64, w: u64| {
        let has_same_zeros = matches!(maker, Maker::Dxc(_)) && is_zero(v) && is_zero(w);
        v == w || is_nan(v) && is_nan(w) || has_same_zeros
    };
    let wrong = wanted.iter().filter(|(k, w)| {
        let v = got.get(k);
        !v.is_some_and(|v| is_same(v.bits, w.bits))
    });
    let lines = wrong.take(8).map(|(k, w)| {
        let v = got.get(k).map(|v| v.bits);
        format!("{}[{}] is {v:#x?} and not {:#x}\n", k.0, k.1, w.bits)
    });
    lines.collect()
}

fn errors(diags: &Diags) -> String {
    let errors = diags.iter().filter(|d| d.severity == Severity::Error);
    errors
        .map(|d| format!("{}: {}\n", d.code, d.message))
        .collect()
}

/// What DXIL cannot express, or what random programs do that no target takes.
fn is_known(why: &str) -> bool {
    let known = [
        // An element of an array is replaced at an index that only the shader knows.
        "E56019: which resource this is",
        "S0001: slag does not support an array of constant buffers that contain resources",
    ];
    !why.is_empty() && why.lines().all(|l| known.iter().any(|k| l.starts_with(k)))
}

/// Whether constants leave the result of an instruction open: a number that does not fit into its new type, limits in the wrong order, or two zeros that differ in their sign.
///
/// The interpreter has an answer for these and says nothing about it. DXC has another one.
fn has_open_results(m: &mut Module<Target>) -> bool {
    let (t, funcs) = slag_passes::split(m);
    let real = |s: Scalar, bits: u64| match s {
        Scalar::F16 => from_f16_bits(bits as u16) as f64,
        Scalar::F32 => f32::from_bits(bits as u32) as f64,
        _ => f64::from_bits(bits),
    };
    let is_open = |b: &Body<Target>, i: InstId| {
        let inst = &b.insts[i];
        let known = |k: usize| fold::numbers(&t, b.args(i)[k].as_const()?);
        let result = inst.results.first().map(|v| t.types.get(b.values[v]));
        let Some(to) = result.and_then(|ty| ty.scalar()) else {
            return false;
        };
        match inst.op {
            Op::Cast if !to.is_float() && to != Scalar::Bool => known(0).is_some_and(|n| {
                let (least, most) = match to.is_signed() {
                    true => (i32::MIN as f64, i32::MAX as f64),
                    false => (0.0, u32::MAX as f64),
                };
                let fits = |&b: &u64| (least..=most).contains(&real(n.scalar, b).trunc());
                n.scalar.is_float() && !n.bits().iter().all(fits)
            }),
            Op::Min | Op::Max | Op::Clamp | Op::Saturate if to.is_float() => {
                let negative = (-0f64).to_bits();
                let has_zero = |n: fold::Numbers| {
                    (n.bits().iter()).any(|&b| real(to, b).to_bits() == negative)
                };
                let is_turned = |low: fold::Numbers, high: fold::Numbers| {
                    let mut limits = low.bits().iter().zip(high.bits());
                    limits.any(|(&l, &h)| real(to, l) > real(to, h))
                };
                let limits = (inst.op == Op::Clamp).then(|| known(1).zip(known(2)));
                (0..b.args(i).len()).filter_map(known).any(has_zero)
                    || limits.flatten().is_some_and(|(l, h)| is_turned(l, h))
            }
            _ => false,
        }
    };
    (funcs.iter()).any(|(_, f)| f.body.walk().iter().any(|&i| is_open(&f.body, i)))
}

/// Who makes the DXIL.
#[derive(Clone, Copy)]
enum Maker<'a> {
    Slag,
    /// DXC, from the HLSL that slag writes.
    Dxc(&'a Path),
}

/// What came of a shader that has no fault.
#[derive(Clone, Copy, PartialEq)]
enum Outcome {
    Compared,
    /// Its result is not defined.
    Open,
    /// It has something that the target cannot express.
    Refused,
}

/// Lets DXC compile HLSL. It has to keep to the rules for numbers, because the interpreter does.
fn compile(dxc: &Path, seed: u64, version: (u8, u8), hlsl: &str) -> Result<Vec<u8>, String> {
    let file = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("random-{seed}.hlsl"));
    std::fs::write(&file, hlsl).unwrap();
    let profile = format!("cs_{}_{}", version.0, version.1);
    let mut options = vec!["-T", &profile, "-E", "main", "-Gis"];
    options.extend((version >= (6, 2)).then_some("-enable-16bit-types"));
    let made = call(dxc, &options, &file);
    // Undefined values are no fault in code that never runs, and at times DXC itself joins a handle with the same one.
    // So the values have to show whether something is wrong.
    let known = [
        "Assignment of undefined values to UAV",
        "Resource handle should returned by createHandle",
    ];
    let is_known = |l: &str| known.iter().any(|k| l.contains(k));
    match &made {
        Err(why) if (why.lines().find(|l| l.contains(": error: "))).is_some_and(is_known) => {
            options.push("-Vd");
            call(dxc, &options, &file)
        }
        _ => made,
    }
}

/// The bitcode of a container. DXC leaves out the digest when it does not check the code, so nothing can be said about that here.
fn bitcode(bytes: &[u8]) -> &[u8] {
    let word = |at: usize| u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap()) as usize;
    let mut parts = (0..word(28)).map(|k| word(32 + 4 * k));
    let at = parts.find(|&at| bytes[at..].starts_with(b"DXIL")).unwrap();
    // The part has a header of its own.
    &bytes[at + 32..at + 8 + word(at + 4)]
}

/// Gives the bitcode, or what DXC says.
fn call(dxc: &Path, options: &[&str], file: &Path) -> Result<Vec<u8>, String> {
    let [made, said] = ["dxil", "txt"].map(|e| file.with_extension(e));
    let errors = File::create(&said).unwrap();
    let mut command = Command::new(dxc);
    command.args(options).arg("-Fo").arg(&made).arg(file);
    let mut dxc = command.stderr(errors).spawn().unwrap();
    // Some code keeps DXC busy for ever, and a test that waits for it says nothing.
    let start = Instant::now();
    let status = loop {
        match dxc.try_wait().unwrap() {
            Some(status) => break status,
            None if start.elapsed() > Duration::from_secs(60) => dxc.kill().unwrap(),
            None => std::thread::sleep(Duration::from_millis(2)),
        }
    };
    match status.success() {
        true => Ok(bitcode(&std::fs::read(made).unwrap()).to_vec()),
        false => {
            let said = std::fs::read_to_string(said).unwrap();
            Err(format!("{}: {status}\n{said}", file.display()))
        }
    }
}

/// Runs one random shader in the interpreter and as DXIL. Gives what is wrong.
fn compare(seed: u64, maker: Maker) -> Result<Outcome, String> {
    let options = random::Options {
        size: [6, 15, 30][seed as usize % 3],
        functions: 1 + seed as usize % 3,
        resources: seed.is_multiple_of(2),
        shader: true,
        undefined: false,
        ..Default::default()
    };
    let lang = match maker {
        Maker::Slag => Lang::Dxil,
        Maker::Dxc(_) => Lang::Hlsl,
    };
    let lowest = if lang == Lang::Dxil { (0, 0) } else { (6, 0) };
    let platform = Platform {
        // Resources are used in another way from 6.6 on, and buffers from 6.2 on.
        version: [lowest, (6, 2), (6, 3), (6, 6)][seed as usize / 6 % 4],
        ..Platform::new(lang)
    };
    let mut names = Names::new();
    let mut m = random::module(seed, options, &mut names);
    let before = m.clone();
    let mut diags = Diags::new();
    let mut legal = before.clone();
    let layouts = slag_layout::assign(&mut legal, &platform, &names, &mut diags);
    // What has no layout is refused before the passes, and they may take any place for it.
    let new = match diags.has_errors() {
        true => None,
        false => legalize(
            legal,
            &layouts,
            &platform,
            &Wishes::NONE,
            &mut names,
            &mut diags,
        ),
    };
    let Some(mut new) = new else {
        let why = errors(&diags);
        return match is_known(&why) {
            true => Ok(Outcome::Refused),
            false => Err(why),
        };
    };
    // The second entry point of a library shares what the first one has left in the module.
    let library = lang == Lang::Dxil && seed.is_multiple_of(5) && platform.version != (6, 2);
    if library {
        let mut entry = new.entries.iter().next().unwrap().1.clone();
        entry.name = names.add("again");
        new.entries.push(entry);
    }
    let source = Source::new(&mut m, &mut names);
    // Only the source tells that it reads a value which nobody has set. The passes make a constant of it that can be anything.
    let mut bound = source.bind();
    let report = interpret(source.m, source.names, &mut bound.host);
    if report.is_none_or(|r| is_open(&r)) {
        return Ok(Outcome::Open);
    }
    let mut bound = source.bind_target(&new);
    let report = interpret(&new, source.names, &mut bound.host);
    if report.is_none_or(|r| is_open(&r)) {
        return Ok(Outcome::Open);
    }
    if matches!(maker, Maker::Dxc(_)) && has_open_results(&mut new) {
        return Ok(Outcome::Open);
    }
    let wanted = bound.written();
    let entries: Vec<EntryId> = new.entries.ids().collect();
    let code = match maker {
        Maker::Slag => {
            let options = dxil::Options {
                library,
                ..Default::default()
            };
            dxil::emit(
                &new,
                &platform,
                &entries,
                &options,
                source.names,
                &mut diags,
            )
            .map(|made| {
                let bitcode = dxil::container::bitcode(&made.container);
                bitcode.expect("a container").to_vec()
            })
        }
        Maker::Dxc(dxc) => {
            let options = text::Options::default();
            text::emit(
                &new,
                &platform,
                &entries,
                &options,
                source.names,
                &mut diags,
            )
            .map(|hlsl| compile(dxc, seed, platform.version, &hlsl))
            .transpose()?
        }
    };
    let Some(code) = code else {
        let why = errors(&diags);
        return Err(format!("{why}{}", print(&new, source.names)));
    };
    let module = match (dxil::read(&code), maker) {
        (Ok(m), _) => m,
        (Err(e), Maker::Slag) => return Err(format!("{e:?}")),
        // DXC leaves calculations with undefined values in its constants, which no other DXIL has.
        (Err(_), Maker::Dxc(_)) => return Ok(Outcome::Open),
    };
    let mut bound = source.bind_target(&new);
    let wrong = match evaluate(&module, &new, &mut bound) {
        Ok(()) => differences(&wanted, &bound.written(), maker),
        Err(why) => why,
    };
    match wrong.is_empty() {
        true => Ok(Outcome::Compared),
        false => Err(format!(
            "{wrong}\nbefore\n{}\nafter\n{}",
            print(&new, source.names),
            dxil::print(&module)
        )),
    }
}

/// Compares many shaders at the same time, and stops with the first one that has a fault.
fn compare_all(maker: Maker) {
    let first = std::env::var("SLAG_FIRST_PROGRAM").map_or(1, |s| s.parse().unwrap());
    let seeds: Vec<u64> = (first..first + programs()).collect();
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get());
    let run = |part: &[u64]| part.iter().map(|&s| (s, compare(s, maker))).collect();
    let all: Vec<(u64, Result<Outcome, String>)> = std::thread::scope(|s| {
        let parts = seeds.chunks(seeds.len().div_ceil(threads).max(1));
        let all: Vec<_> = parts.map(|part| s.spawn(move || run(part))).collect();
        let join = |t: std::thread::ScopedJoinHandle<'_, Vec<_>>| t.join().unwrap();
        all.into_iter().flat_map(join).collect()
    });
    let wrong: Vec<_> = all
        .iter()
        .filter_map(|(s, r)| Some((s, r.as_ref().err()?)))
        .collect();
    if let Some((seed, why)) = wrong.first() {
        let seeds: Vec<_> = wrong.iter().map(|w| w.0).collect();
        panic!(
            "{} shaders are wrong: {seeds:?}\nseed {seed}: {why}",
            wrong.len()
        );
    }
    let count = |o| all.iter().filter(|(_, r)| *r == Ok(o)).count();
    let compared = count(Outcome::Compared);
    let (open, refused) = (count(Outcome::Open), count(Outcome::Refused));
    println!("{compared} shaders compared, {open} without a defined result, {refused} refused");
    assert!(
        compared as u64 > programs() / 4,
        "too few shaders have a result"
    );
}

#[test]
fn random_shaders_compute_the_same_in_dxil() {
    compare_all(Maker::Slag);
}

/// `SLAG_DXC` names the compiler, because nothing else here needs another program.
#[test]
fn random_shaders_compute_the_same_after_dxc() {
    match std::env::var_os("SLAG_DXC").map(PathBuf::from) {
        Some(dxc) => compare_all(Maker::Dxc(&dxc)),
        None => println!("skipped: SLAG_DXC does not name the compiler"),
    }
}
