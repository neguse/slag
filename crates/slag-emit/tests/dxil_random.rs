//! Random shaders compute the same as DXIL as they do in the interpreter.

mod dxil_run;
#[path = "../../slag-passes/tests/common/mod.rs"]
mod passes;

use passes::host::{Bound, Source, Written};
use passes::{programs, random};
use slag_base::{Diags, Meter, Names, Severity};
use slag_emit::dxil;
use slag_interp::{Event, Handle, Host, Options, Program, Report, dispatch};
use slag_ir::*;
use slag_passes::{Calls, legalize};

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

/// The first few places that have different values.
fn differences(wanted: &Written, got: &Written) -> String {
    let wrong = wanted.iter().filter(|(k, w)| {
        let v = got.get(k);
        v != Some(w) && !(is_nan(**w) && v.is_some_and(|&v| is_nan(v)))
    });
    let lines = wrong.take(8).map(|(k, w)| {
        let v = got.get(k);
        format!("{}[{}] is {v:#x?} and not {w:#x}\n", k.0, k.1)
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
        "E56003: a resource is used here that has never been set",
        "E56004: which resource this is",
        "E56019: which resource this is",
        "S0001: slag does not support an array of constant buffers that contain resources",
        "S0001: slag does not support the data of a parameter without a layout",
        "S0001: slag does not support the parameter 'cbs.r' without a binding",
    ];
    !why.is_empty() && why.lines().all(|l| known.iter().any(|k| l.starts_with(k)))
}

#[test]
fn random_shaders_compute_the_same_in_dxil() {
    let first = std::env::var("SLAG_FIRST_PROGRAM").map_or(1, |s| s.parse().unwrap());
    let (mut compared, mut open, mut refused) = (0, 0, 0);
    for seed in first..first + programs() {
        let options = random::Options {
            size: [6, 15, 30][seed as usize % 3],
            functions: 1 + seed as usize % 3,
            resources: seed % 2 == 0,
            shader: true,
            undefined: false,
            ..Default::default()
        };
        let platform = Platform {
            // Resources are used in another way from 6.6 on, and buffers from 6.2 on.
            version: [(0, 0), (6, 2), (6, 3), (6, 6)][seed as usize / 6 % 4],
            ..Platform::new(Lang::Dxil)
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
                Calls::Needed,
                &mut names,
                &mut diags,
            ),
        };
        let Some(mut new) = new else {
            let why = errors(&diags);
            assert!(is_known(&why), "seed {seed}: {why}");
            refused += 1;
            continue;
        };
        // The second entry point of a library shares what the first one has left in the module.
        let library = seed % 5 == 0 && platform.version != (6, 2);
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
            open += 1;
            continue;
        }
        let mut bound = source.bind_target(&new);
        let Some(report) = interpret(&new, source.names, &mut bound.host) else {
            open += 1;
            continue;
        };
        if is_open(&report) {
            open += 1;
            continue;
        }
        let wanted = bound.written();
        let entries: Vec<EntryId> = new.entries.ids().collect();
        let options = dxil::Options {
            library,
            ..Default::default()
        };
        let made = dxil::emit(
            &new,
            &platform,
            &entries,
            &options,
            source.names,
            &mut diags,
        );
        let Some(made) = made else {
            panic!(
                "seed {seed}: {}\n{}",
                errors(&diags),
                print(&new, source.names)
            );
        };
        let bitcode = dxil::container::bitcode(&made.container).expect("a container");
        let module = dxil::read(bitcode).unwrap_or_else(|e| panic!("seed {seed}: {e:?}"));
        let mut bound = source.bind_target(&new);
        let ran = evaluate(&module, &new, &mut bound);
        let wrong = match ran {
            Ok(()) => differences(&wanted, &bound.written()),
            Err(why) => why,
        };
        assert!(
            wrong.is_empty(),
            "seed {seed}\n{wrong}\nbefore\n{}\nafter\n{}",
            print(&new, source.names),
            dxil::print(&module)
        );
        compared += 1;
    }
    println!("{compared} shaders compared, {open} without a defined result, {refused} refused");
    assert!(compared > programs() / 4, "too few shaders have a result");
}
