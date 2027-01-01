//! Random shaders and what they compute in the interpreter, for the tests that run what slag writes on another machine.
#![allow(dead_code)]

pub mod other_form;
#[path = "../../../slag-passes/tests/common/mod.rs"]
pub mod passes;

use passes::host::{Bound, Number, Source, Written};
use passes::{edges, loops, prepared, programs, random};
use slag_base::float::from_f16_bits;
use slag_base::{Diags, Meter, Names, Severity};
use slag_interp::{Event, Handle, Host, Program, Report, dispatch};
use slag_ir::*;
use slag_passes::{Prepared, calls::callees_first, compact::compact, flush};
use std::fs::File;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::time::{Duration, Instant};

/// Where a test leaves the files of a program.
///
/// `tools/shrink.py` runs a test many times at once with the same number, so the files then lie next to the program that it gives.
pub fn folder() -> PathBuf {
    let given = std::env::var_os("SLAG_PROGRAM").map(PathBuf::from);
    let next = given.and_then(|p| Some(p.parent()?.to_path_buf()));
    next.unwrap_or_else(|| env!("CARGO_TARGET_TMPDIR").into())
}

/// Runs a program that gets this file. Gives nothing if it does not come to an end within a minute.
///
/// Some code keeps a compiler or a driver busy for ever, and a test that waits for it says nothing.
pub fn finish(command: &mut Command, file: &Path) -> Option<Output> {
    let files = ["out", "err"].map(|e| file.with_extension(e));
    let [out, err] = files.each_ref().map(|f| File::create(f).unwrap());
    let mut running = command.stdout(out).stderr(err).spawn().unwrap();
    let start = Instant::now();
    let status = loop {
        match running.try_wait().unwrap() {
            Some(status) => break Some(status),
            None if start.elapsed() > Duration::from_secs(60) => {
                running.kill().unwrap();
                running.wait().unwrap();
                break None;
            }
            None => std::thread::sleep(Duration::from_millis(2)),
        }
    };
    let [stdout, stderr] = files.map(|f| {
        let said = std::fs::read(&f).unwrap();
        std::fs::remove_file(f).unwrap();
        said
    });
    Some(Output {
        status: status?,
        stdout,
        stderr,
    })
}

/// What came of a shader that has no fault.
#[derive(Clone, Copy, PartialEq)]
pub enum Outcome {
    Compared,
    /// Its result is not defined.
    Open,
    /// It has something that the target cannot express.
    Refused,
    /// It needs something that the machine does not have.
    Skipped,
    /// It is right, and what comes behind slag gets it wrong.
    Theirs,
}

/// What the random shaders of a test are about.
#[derive(Clone, Copy)]
pub enum Kind {
    /// Everything that a shader can have.
    Mixed(random::Options),
    /// Integers near the ends of their types.
    Edges,
    /// Loops in which all threads do the same.
    Loops,
}

impl Kind {
    /// Goes into the names of files, because the tests about several kinds run at the same time.
    pub fn name(self) -> &'static str {
        match self {
            Kind::Mixed(o) if o.calls > 1 => "lists",
            Kind::Mixed(_) => "mixed",
            Kind::Edges => "edges",
            Kind::Loops => "loops",
        }
    }
}

/// A random shader before and after the passes.
pub struct Shader<'a> {
    pub source: &'a Source<'a>,
    pub new: Module<Target>,
    /// What it writes in the interpreter.
    pub wanted: Written,
    /// The random shader before anything else.
    first: Module<Mono>,
    first_names: Names,
    pub kind: Kind,
    groups: [u32; 3],
}

impl Shader<'_> {
    /// How far the floats that a device writes may be from the wanted ones.
    pub fn floats(&self) -> Floats {
        let bodies = self.source.m.funcs.iter().map(|(_, f)| &f.body);
        let mut all = bodies.flat_map(|b| b.insts.iter());
        let has_open_digits = all.any(|(_, i)| i.op == Op::MatMul);
        Floats::Device { has_open_digits }
    }
    /// The text of the module that the emitters get.
    pub fn print(&self) -> String {
        print(&self.new, self.source.names).to_string()
    }
    /// What it writes when arithmetic takes denormal numbers for zero, as many devices do.
    pub fn flushed(&self) -> Written {
        let (mut m, mut names) = (self.first.clone(), self.first_names.clone());
        let denormals = Denormals {
            f16: Denormal::Flush,
            f32: Denormal::Flush,
            f64: Denormal::Flush,
        };
        flush(&mut m, &denormals);
        let source = Source::new(&mut m, &mut names);
        let mut bound = source.bind();
        interpret(source.m, source.names, self.groups, &mut bound.host);
        bound.written()
    }
}

/// The random shader with this number. It has only the parameters that it uses, because a function of MSL takes few buffers.
fn module(seed: u64, kind: Kind, names: &mut Names) -> Module<Mono> {
    let m = match kind {
        Kind::Mixed(options) => random::module(seed, options, names),
        Kind::Edges => edges::shader(seed, names),
        Kind::Loops => loops::shader(seed, names),
    };
    let order = callees_first(&m, names, &mut Diags::new()).expect("no function reaches itself");
    let mut new: Module<Mono> = compact(&m, &order);
    // The copy has no notes, but one of them says which buffer holds push constants.
    for (_, old) in m.globals.iter() {
        let mut all = new.globals.iter_mut();
        if let Some(note) = old.note
            && let Some((_, g)) = all.find(|(_, g)| g.name == old.name)
        {
            g.note = Some(new.notes.push(m.notes[note].clone()));
        }
    }
    new
}

/// Makes a random shader for a target, and lets `run` compare what another machine makes of it.
pub fn shader(
    seed: u64,
    kind: Kind,
    platform: &Platform,
    groups: [u32; 3],
    run: impl FnOnce(Shader) -> Result<Outcome, String>,
) -> Result<Outcome, String> {
    let mut names = Names::new();
    let mut m = module(seed, kind, &mut names);
    let (first, first_names) = (m.clone(), names.clone());
    let mut diags = Diags::new();
    let made = prepared(m.clone(), platform, &mut names, &mut diags);
    let Some(Prepared { module: new, .. }) = made else {
        let why = errors(&diags);
        return match is_known(&why) {
            true => Ok(Outcome::Refused),
            false => Err(format!("{why}\n{}", print(&m, &names))),
        };
    };
    let source = Source::new(&mut m, &mut names);
    // Only the source tells that it reads a value which nobody has set. The passes make a constant of it that can be anything.
    let mut bound = source.bind();
    let report = interpret(source.m, source.names, groups, &mut bound.host);
    if report.is_none_or(|r| is_open(&r)) {
        return Ok(Outcome::Open);
    }
    let mut bound = source.bind_target(&new);
    let report = interpret(&new, source.names, groups, &mut bound.host);
    if report.is_none_or(|r| is_open(&r)) {
        return Ok(Outcome::Open);
    }
    run(Shader {
        source: &source,
        new,
        wanted: bound.written(),
        first,
        first_names,
        kind,
        groups,
    })
}

fn interpret<P: Expanded>(
    m: &Module<P>,
    names: &Names,
    groups: [u32; 3],
    host: &mut Host,
) -> Option<Report> {
    let program = Program::new(m, names).unwrap_or_else(|e| panic!("{e:?}"));
    let entry = program.entry("main").unwrap();
    let mut meter = Meter::unlimited();
    meter.begin_request(Some(1 << 22));
    let options = slag_interp::Options::default();
    dispatch(&program, entry, groups, host, &options, &mut meter).ok()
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

pub fn errors(diags: &Diags) -> String {
    let errors = diags.iter().filter(|d| d.severity == Severity::Error);
    errors
        .map(|d| format!("{}: {}\n", d.code, d.message))
        .collect()
}

/// What a target cannot express, or what random programs do that no target takes.
pub fn is_known(why: &str) -> bool {
    let known = [
        // Nothing sets a resource that is used behind a place which no way leaves.
        "E56003: a resource is used here that has never been set",
        // An element of an array is replaced at an index that only the shader knows.
        "E56019: which resource this is",
        "E56004: a resource is used here, but there is none",
        "E56004: which resource this is",
        "S0001: slag does not support an array of constant buffers that contain resources",
        // The shader model of the test is an early one, which every number apart from `half` can do without.
        "E41013: a number with 16 bits in memory that the host sees needs shader model 6.2",
        "E41013: a type with 16 bits needs shader model 6.2",
        // Direct3D has no numbers with 8 bits.
        "E55200: the type 'int8_t' does not exist on",
        "E55200: the type 'uint8_t' does not exist on",
    ];
    // Random programs can have more resources than Metal has numbers for. The message begins with the name of one.
    let no_number =
        |l: &str| l.starts_with("E55204: ") && l.contains(", and the last one in Metal is ");
    let is_known = |l: &str| no_number(l) || known.iter().any(|k| l.starts_with(k));
    !why.is_empty() && why.lines().all(is_known)
}

/// One buffer of a program that came out of the passes, and its handle in the interpreter.
pub struct Place {
    pub global: GlobalId,
    /// Its number in the array of buffers that the global is, counted through all arrays inside of each other.
    pub element: u32,
    pub handle: Handle,
}

/// All buffers that the parameters of a program lead to.
pub fn places(m: &Module<Target>, bound: &mut Bound) -> Vec<Place> {
    let mut out = Vec::new();
    for (global, g) in m.globals.iter() {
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
        for element in 0..count {
            let at = element as usize * step;
            let word = &bound.host.param_memory(global)[at..at + 8];
            let handle = Handle(u64::from_le_bytes(word.try_into().unwrap()));
            out.push(Place {
                global,
                element,
                handle,
            });
        }
    }
    out
}

/// How far the floats of two runs may be from each other.
#[derive(Clone, Copy, PartialEq)]
pub enum Floats {
    /// Only which of the many bits stand for what is no number is open.
    Exact,
    /// The sign of a zero is open too, as for `max(-0.0, 0.0)`.
    AnyZero,
    /// A device may also take denormal numbers for zeros.
    Device {
        /// Whether the last digits are open, as in a product of matrices, which can round each product and each sum or only some.
        has_open_digits: bool,
    },
}

impl Floats {
    fn are_same(self, v: Number, w: Number) -> bool {
        if v == w {
            return true;
        }
        // Any word of a raw buffer can be a float, but one that is no usual number is more likely an integer.
        let scalar = v.scalar.unwrap_or(Scalar::F32);
        let (x, least, digit) = match scalar {
            Scalar::F16 => (
                [v, w].map(|n| from_f16_bits(n.bits as u16) as f64),
                2f64.powi(-14),
                2f64.powi(-10),
            ),
            Scalar::F32 => (
                [v, w].map(|n| f32::from_bits(n.bits as u32) as f64),
                f32::MIN_POSITIVE as f64,
                f32::EPSILON as f64,
            ),
            Scalar::F64 => (
                [v, w].map(|n| f64::from_bits(n.bits)),
                f64::MIN_POSITIVE,
                f64::EPSILON,
            ),
            _ => return false,
        };
        let is_typed = v.scalar.is_some();
        if x[0].is_nan() && x[1].is_nan() {
            const NO_NUMBER: u64 = 0x7fc0_0000;
            return is_typed || [v, w].iter().all(|n| n.bits & 0x7fff_ffff == NO_NUMBER);
        }
        let [x, y] = x;
        let size = x.abs().max(y.abs());
        match self {
            Floats::Exact => false,
            Floats::AnyZero => size == 0.0,
            Floats::Device { .. } if size < least => is_typed || size == 0.0,
            Floats::Device { has_open_digits } => {
                has_open_digits && (x - y).abs() <= 4.0 * digit * size
            }
        }
    }
}

/// The first few places that have a value which none of the runs in `wanted` gives there.
pub fn differences(wanted: &[&Written], got: &Written, floats: Floats) -> String {
    let is_right = |k, v: Number| wanted.iter().any(|w| floats.are_same(v, w[k]));
    // The source can have buffers that are not parameters any more after the passes.
    let wrong = got.iter().filter(|(k, v)| !is_right(*k, **v));
    let lines = wrong.take(8).map(|(k, v)| {
        let all: Vec<String> = (wanted.iter())
            .map(|w| format!("{:#x}", w[k].bits))
            .collect();
        let all = all.join(" or ");
        format!("{}[{}] is {:#x} and not {all}\n", k.0, k.1, v.bits)
    });
    lines.collect()
}

/// Compares many shaders at the same time. Prints the start of what is wrong with each of them, and everything about the first one.
pub fn compare_all(compare: impl Fn(u64) -> Result<Outcome, String> + Sync) {
    let first = std::env::var("SLAG_FIRST_PROGRAM").map_or(1, |s| s.parse().unwrap());
    let seeds: Vec<u64> = (first..first + programs()).collect();
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get());
    let run = |part: &[u64]| -> Vec<(u64, Result<Outcome, String>)> {
        part.iter().map(|&s| (s, compare(s))).collect()
    };
    let all = match threads {
        // There may be no way to make another one.
        1 => run(&seeds),
        _ => std::thread::scope(|s| {
            let parts = seeds.chunks(seeds.len().div_ceil(threads).max(1));
            let all: Vec<_> = parts.map(|part| s.spawn(move || run(part))).collect();
            all.into_iter().flat_map(|t| t.join().unwrap()).collect()
        }),
    };
    let wrong: Vec<_> = all
        .iter()
        .filter_map(|(s, r)| Some((s, r.as_ref().err()?)))
        .collect();
    let count = |o| all.iter().filter(|(_, r)| *r == Ok(o)).count();
    let compared = count(Outcome::Compared);
    let (open, refused) = (count(Outcome::Open), count(Outcome::Refused));
    let skipped = count(Outcome::Skipped);
    println!(
        "{compared} shaders compared, {open} without a defined result, {refused} refused, {skipped} beyond the machine"
    );
    let theirs = all.iter().filter(|(_, r)| *r == Ok(Outcome::Theirs));
    let theirs: Vec<u64> = theirs.map(|(s, _)| *s).collect();
    if !theirs.is_empty() {
        println!("The next compiler gets these wrong by itself: {theirs:?}");
    }
    for (seed, why) in &wrong {
        let start: Vec<&str> = why.lines().take(4).collect();
        println!("seed {seed}: {}", start.join(" | "));
    }
    if let Some((seed, why)) = wrong.first() {
        panic!("{} shaders are wrong. Seed {seed}: {why}", wrong.len());
    }
    // One program alone can be beyond this machine and not beyond the next one.
    assert!(
        programs() < 4 || (compared + theirs.len()) as u64 > programs() / 4,
        "too few shaders have a result"
    );
}
