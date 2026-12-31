//! Random shaders compute the same as DXIL as they do in the interpreter, whether slag writes the DXIL or DXC makes it of slag's HLSL.

use crate::compare::passes::{host::Bound, random};
use crate::compare::{
    self, Floats, Kind, Outcome, Shader, compare_all, differences, errors, folder, places,
};
use crate::dxil_run;
use slag_base::Diags;
use slag_base::float::from_f16_bits;
use slag_emit::{dxil, text};
use slag_interp::Handle;
use slag_ir::*;
use std::fs::File;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

const GROUPS: [u32; 3] = [3, 1, 1];

/// The place of each buffer in the registers, and its handle in the interpreter.
fn registers(m: &Module<Target>, bound: &mut Bound) -> Vec<((u8, u32, u32), Handle)> {
    let all = places(m, bound).into_iter().map(|p| {
        let g = &m.globals[p.global];
        let mut elem = g.ty;
        while let Type::Array { elem: e, .. } = m.ty(elem) {
            elem = e;
        }
        let class = match m.ty(elem) {
            Type::ConstantBuffer { .. } | Type::ParameterBlock { .. } => dxil_run::CONSTANT,
            Type::StructuredBuffer { access, .. } | Type::ByteBuffer { access }
                if access.writes() =>
            {
                dxil_run::UNORDERED
            }
            _ => dxil_run::READ,
        };
        let b = g.bindings.first().unwrap();
        ((class, b.set, b.index + p.element), p.handle)
    });
    all.collect()
}

/// Runs the DXIL with the buffers of the interpreter, and puts back what it wrote.
fn evaluate(
    module: &dxil::ir::Module,
    m: &Module<Target>,
    bound: &mut Bound,
    is_strict: bool,
) -> Result<(), String> {
    let places = registers(m, bound);
    let mut buffers = dxil_run::Buffers::new();
    for &(place, h) in &places {
        let bytes = bound.host.buffer(h).unwrap().bytes.to_vec();
        buffers.insert(place, dxil_run::Buffer { bytes, counter: 0 });
    }
    dxil_run::run(module, GROUPS, &mut buffers, is_strict)?;
    for (place, h) in places {
        let to = &mut bound.host.buffer_mut(h).unwrap().bytes;
        to.copy_from_slice(&buffers[&place].bytes);
    }
    Ok(())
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

/// Lets DXC compile HLSL. It has to keep to the rules for numbers, because the interpreter does.
fn compile(
    dxc: &Path,
    name: &str,
    version: (u8, u8),
    effort: &str,
    hlsl: &str,
) -> Result<Vec<u8>, String> {
    let file = folder().join(format!("{name}.hlsl"));
    std::fs::write(&file, hlsl).unwrap();
    let profile = format!("cs_{}_{}", version.0, version.1);
    let mut options = vec!["-T", &profile, "-E", "main", "-Gis", effort];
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

/// Shaders with everything that DXIL can say.
fn mixed(seed: u64) -> Kind {
    Kind::Mixed(random::Options {
        size: [6, 15, 30][seed as usize % 3],
        functions: 1 + seed as usize % 3,
        resources: seed.is_multiple_of(2),
        shader: true,
        undefined: false,
        lists: [0, 40][(seed / 3 % 2) as usize],
        ..Default::default()
    })
}

/// Runs one random shader in the interpreter and as DXIL. Gives what is wrong.
fn compare(seed: u64, kind: Kind, maker: Maker) -> Result<Outcome, String> {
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
    // The second entry point of a library shares what the first one has left in the module.
    let library = lang == Lang::Dxil && seed.is_multiple_of(5) && platform.version != (6, 2);
    compare::shader(seed, kind, &platform, GROUPS, |shader| {
        run(shader, seed, maker, &platform, library)
    })
}

/// Runs a shader as DXIL, and compares what it writes. `library` says that it is one of two in a library.
fn run(
    mut shader: Shader,
    seed: u64,
    maker: Maker,
    platform: &Platform,
    library: bool,
) -> Result<Outcome, String> {
    let mut names = shader.source.names.clone();
    if library {
        let mut entry = shader.new.entries.iter().next().unwrap().1.clone();
        entry.name = names.add("again");
        shader.new.entries.push(entry);
    }
    if matches!(maker, Maker::Dxc(_)) && has_open_results(&mut shader.new) {
        return Ok(Outcome::Open);
    }
    let new = &shader.new;
    let entries: Vec<EntryId> = new.entries.ids().collect();
    let mut diags = Diags::new();
    let name = format!("{}-dxc-{seed}", shader.kind.name());
    let mut hlsl = None;
    let code = match maker {
        Maker::Slag => {
            let options = dxil::Options {
                library,
                ..Default::default()
            };
            dxil::emit(
                new,
                platform,
                &entries,
                &options,
                &mut Room::unlimited(),
                &names,
                &mut diags,
            )
            .map(|made| {
                let bitcode = dxil::container::bitcode(&made.container);
                bitcode.expect("a container").to_vec()
            })
        }
        Maker::Dxc(dxc) => {
            let options = text::Options::default();
            hlsl = text::emit(
                new,
                platform,
                &entries,
                &options,
                &mut Room::unlimited(),
                &names,
                &mut diags,
            );
            let code = hlsl.as_ref();
            code.map(|hlsl| compile(dxc, &name, platform.version, "-O3", hlsl))
                .transpose()?
        }
    };
    let Some(code) = code else {
        let why = errors(&diags);
        return Err(format!("{why}{}", shader.print()));
    };
    let module = match (dxil::read(&code), maker) {
        (Ok(m), _) => m,
        (Err(e), Maker::Slag) => return Err(format!("{e:?}")),
        // DXC leaves calculations with undefined values in its constants, which no other DXIL has.
        (Err(_), Maker::Dxc(_)) => return Ok(Outcome::Open),
    };
    let mut bound = shader.source.bind_target(new);
    // DXC does not choose between the zeros like the interpreter.
    let floats = match maker {
        Maker::Slag => Floats::Exact,
        Maker::Dxc(_) => Floats::AnyZero,
    };
    let compare = |module: &dxil::ir::Module, bound: &mut Bound, is_strict: bool| match evaluate(
        module, new, bound, is_strict,
    ) {
        Ok(()) => differences(&[&shader.wanted], &bound.written(), floats),
        Err(why) => why,
    };
    let wrong = compare(&module, &mut bound, false);
    // DXC makes mistakes of its own when it optimizes.
    // It is one of them if its code is right before that and leaves nothing undefined, because then the HLSL is right too.
    if let (false, Maker::Dxc(dxc), Some(hlsl)) = (wrong.is_empty(), maker, &hlsl) {
        let plain = compile(dxc, &name, platform.version, "-Od", hlsl)?;
        let mut bound = shader.source.bind_target(new);
        if dxil::read(&plain).is_ok_and(|m| compare(&m, &mut bound, true).is_empty()) {
            return Ok(Outcome::Theirs);
        }
    }
    match wrong.is_empty() {
        true => Ok(Outcome::Compared),
        false => Err(format!(
            "{wrong}\nbefore\n{}\nafter\n{}",
            shader.print(),
            dxil::print(&module)
        )),
    }
}

#[test]
fn random_shaders_compute_the_same_in_dxil() {
    compare_all(|seed| compare(seed, mixed(seed), Maker::Slag));
}

#[test]
fn integers_near_the_ends_of_their_types_are_the_same_in_dxil() {
    compare_all(|seed| compare(seed, Kind::Edges, Maker::Slag));
}

/// `SLAG_DXC` names the compiler, because nothing else here needs another program.
fn dxc() -> Option<PathBuf> {
    let dxc = std::env::var_os("SLAG_DXC").map(PathBuf::from);
    if dxc.is_none() {
        println!("skipped: SLAG_DXC does not name the compiler");
    }
    dxc
}

#[test]
fn random_shaders_compute_the_same_after_dxc() {
    if let Some(dxc) = dxc() {
        compare_all(|seed| compare(seed, mixed(seed), Maker::Dxc(&dxc)));
    }
}

#[test]
fn integers_near_the_ends_of_their_types_are_the_same_after_dxc() {
    if let Some(dxc) = dxc() {
        compare_all(|seed| compare(seed, Kind::Edges, Maker::Dxc(&dxc)));
    }
}
