//! What DXC makes of the HLSL that slag writes does the same as the DXIL that slag writes by itself.
//!
//! `SLAG_DXC` names the compiler. Without it these tests do nothing, because nothing else in slag needs another program.
//! Both sides run in the same evaluator and get the same numbers, so a difference means that one of them is wrong.

mod common;
#[path = "../../slag-emit/tests/dxil_run/mod.rs"]
mod dxil_run;

use common::text;
use dxil_run::stages::{self, Exchange, Values, run_stage};
use dxil_run::{Buffer, Buffers, CONSTANT, Caller, Passed, UNORDERED};
use slag::base::Text;
use slag::base::float::f16_of_f32_bits;
use slag::emit::dxil::{self, ir::*};
use slag::ir::{Lang, Major, Platform, Stage};
use slag::{Code, CodeTarget, EntryRequest, Profile, Target};
use std::path::{Path, PathBuf};
use std::process::Command;

/// One way to compile a shader. Whatever is chosen, both sides have to agree.
#[derive(Clone, Copy, Debug)]
struct Way<'a> {
    /// In the folder of the targets, without its ending.
    file: &'a str,
    /// Without one, the functions with `export` are all that there is.
    entry: Option<(&'a str, Stage)>,
    version: (u8, u8),
    major: Major,
    /// Makes rows the usual order of DXC, whatever the file says.
    has_rows: bool,
}

/// The module that slag writes, and the one that DXC makes of the HLSL.
fn compile(dxc: &Path, way: Way) -> [Module; 2] {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/targets");
    let source = folder.join(way.file).with_extension("slang");
    let source = std::fs::read_to_string(source).unwrap();
    let mut request = common::request("main.slang");
    request.complete = true;
    request.experimental = true;
    request.major = way.major;
    request
        .entries
        .extend(way.entry.map(|(name, stage)| EntryRequest {
            module: 0,
            name: text(name),
            stage: Some(stage),
            arguments: Default::default(),
        }));
    let targets = [Lang::Dxil, Lang::Hlsl].map(|lang| {
        let platform = Platform {
            version: way.version,
            ..Platform::new(lang)
        };
        let mut t = CodeTarget::new(platform);
        t.profile = Profile::of_version(lang, way.version);
        t.library |= way.entry.is_none();
        t.separate &= way.entry.is_some();
        Target::Code(t)
    });
    request.targets = targets.into();
    let answer = common::session(&[("main.slang", source)]).compile(&request);
    let code: Vec<&Code> = answer.outputs.iter().flat_map(|o| o.code.iter()).collect();
    let [Code::Dxil(own), Code::Text(hlsl)] = code[..] else {
        panic!("{way:?}\n{}", common::pages(&answer));
    };

    let name = way.entry.map_or("library", |e| e.0);
    let file = format!("{}-{name}-{:?}-{}", way.file, way.major, way.has_rows);
    let hlsl_file = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(file)
        .with_extension("hlsl");
    let made = hlsl_file.with_extension("dxil");
    std::fs::write(&hlsl_file, hlsl.as_str()).unwrap();
    let kind = match way.entry.map(|e| e.1) {
        Some(Stage::Vertex) => "vs",
        Some(Stage::Fragment) => "ps",
        Some(Stage::Geometry) => "gs",
        Some(Stage::Hull) => "hs",
        Some(Stage::Domain) => "ds",
        Some(Stage::Mesh) => "ms",
        Some(Stage::Amplification) => "as",
        Some(Stage::Compute) => "cs",
        _ => "lib",
    };
    let (major, minor) = way.version;
    let mut command = Command::new(dxc);
    command.args(["-T", &format!("{kind}_{major}_{minor}"), "-E", name]);
    command.args(way.has_rows.then_some("-Zpr"));
    command.args((way.version >= (6, 2)).then_some("-enable-16bit-types"));
    let output = command
        .arg(&hlsl_file)
        .arg("-Fo")
        .arg(&made)
        .output()
        .unwrap();
    let said = String::from_utf8_lossy(&output.stderr);
    assert!(
        output.status.success(),
        "{way:?}\n{}\n{said}",
        hlsl_file.display()
    );
    let theirs = std::fs::read(made).unwrap();
    [&own[..], &theirs].map(|c| dxil::read(dxil::container::bitcode(c).unwrap()).unwrap())
}

/// A number that no other place has. Integers are small, because some of them are used as an index.
fn number(t: &Ty, n: usize) -> u64 {
    let x = n as f32 + 1.0;
    match t {
        Ty::Half => f16_of_f32_bits(x.to_bits()) as u64,
        Ty::Float => x.to_bits() as u64,
        Ty::Double => (x as f64).to_bits(),
        _ => n as u64 % 2,
    }
}

/// Values for what a stage gets, as the semantics name them.
fn values(m: &Module, side: usize, first: usize) -> Values {
    let elements = stages::elements(m, side).unwrap_or_default();
    let elements = elements.into_iter().enumerate();
    let one = |(at, e): (usize, stages::Element)| {
        let t = if e.is_float { Ty::Float } else { Ty::Int(32) };
        (0..e.components).map(move |c| {
            let n = number(&t, first + 4 * at + c as usize);
            ((e.name.clone(), c), n)
        })
    };
    elements.flat_map(one).collect()
}

/// Arguments for a function of a library: addresses for what lies in memory, and values.
fn arguments(m: &Module, f: FnId) -> Vec<Passed> {
    let Ty::Func { params, .. } = m.ty(m.funcs[f].ty) else {
        panic!("a function has the type of a function")
    };
    let numbers = |(k, &t): (usize, &TyId)| {
        let leaves = dxil_run::leaves(m, t).into_iter().enumerate();
        let all = leaves.map(|(n, t)| number(m.ty(t), 100 * k + n)).collect();
        match m.ty(t) {
            Ty::Ptr(..) => Passed::Memory(all),
            _ => Passed::Value(all),
        }
    };
    params.iter().enumerate().map(numbers).collect()
}

fn show_all(args: &[Passed]) -> String {
    let show = |a: &Passed| match a {
        Passed::Value(_) => String::new(),
        Passed::Memory(all) => format!("{all:#?}\n"),
    };
    args.iter().map(show).collect()
}

/// Runs a shader or the functions of a library, and tells everything that others can see of it.
fn run(m: &Module, functions: &[Text], way: Way, k: [u32; 2]) -> Result<String, String> {
    let words = |all: &[u32]| Buffer {
        bytes: all.iter().flat_map(|n| n.to_le_bytes()).collect(),
        counter: 0,
    };
    let mut buffers = Buffers::new();
    buffers.insert((CONSTANT, 0, 0), words(&[k[0], k[1], 0, 0]));
    buffers.insert((UNORDERED, 0, 0), words(&[0; 16]));
    let numbers = |count| {
        (0..count)
            .map(|n| number(&Ty::Float, n))
            .collect::<Vec<u64>>()
    };
    let mut said = String::new();
    let mut e = Exchange {
        inputs: (0..3).map(|v| values(m, 0, 1000 * v)).collect(),
        place: [0.5, 0.25, 0.25],
        answer: numbers(200).into_iter().rev().collect(),
        ..Exchange::default()
    };
    match way.entry.map(|e| e.1) {
        Some(Stage::Hull) => {
            for i in 0..3 {
                e.number = i;
                run_stage(m, false, &mut e, &mut buffers)?;
                let point = std::mem::take(&mut e.outputs);
                e.points.push(point);
            }
            run_stage(m, true, &mut e, &mut buffers)?;
        }
        Some(stage) if !stage.is_of_rays() => {
            if stage == Stage::Domain {
                e.patch = values(m, 2, 5000);
            }
            let takes_payload = [Stage::Mesh, Stage::Node].contains(&stage);
            if takes_payload {
                e.payload = numbers(200);
            }
            run_stage(m, false, &mut e, &mut buffers)?;
            if takes_payload {
                e.payload.clear();
            }
        }
        _ => {
            let mut caller = Caller::new(m, &mut buffers)?;
            *caller.exchange() = e.clone();
            let entry = way.entry.map(|_| dxil_run::entry_of(m).unwrap());
            let named = |name: &Text| m.funcs.ids().find(|&f| m.funcs[f].name == *name);
            let library = functions.iter().filter(|_| entry.is_none());
            for f in entry.into_iter().chain(library.map(|n| named(n).unwrap())) {
                let mut args = arguments(m, f);
                let result = caller.call(m.funcs[f].name.as_str(), &mut args)?;
                said += &format!("{result:#?}\n{}", show_all(&args));
            }
            e = caller.exchange().clone();
        }
    }
    e.records.clear();
    Ok(format!(
        "{said}{e:#?}\n{:?}",
        buffers[&(UNORDERED, 0, 0)].bytes
    ))
}

/// A type, with the content of each struct in it.
fn whole_type(m: &Module, t: TyId) -> String {
    let all = |types: &[TyId]| {
        let types: Vec<String> = types.iter().map(|&t| whole_type(m, t)).collect();
        types.join(", ")
    };
    match m.ty(t) {
        Ty::Ptr(to, space) => format!("{} in {space}*", whole_type(m, *to)),
        Ty::Array(len, of) => format!("[{len} x {}]", whole_type(m, *of)),
        Ty::Vector(len, of) => format!("<{len} x {}>", whole_type(m, *of)),
        Ty::Struct { name, fields, .. } => format!("{name} {{ {} }}", all(fields)),
        Ty::Func { ret, params, .. } => format!("{} of ({})", whole_type(m, *ret), all(params)),
        t => format!("{t:?}"),
    }
}

/// What a caller has to agree on with each function of a library: its name, its types and how they are passed.
fn signatures(m: &Module) -> Vec<String> {
    let own = m.funcs.iter().filter(|(_, f)| !f.blocks.is_empty());
    let all = own.map(|(_, f)| {
        let set = f.attributes.checked_sub(1);
        let set = set.map_or(&[][..], |n| &m.attributes[n as usize]);
        // The rest is about the function's own code.
        let passed: Vec<_> = set.iter().filter(|(at, _)| *at != u32::MAX).collect();
        format!("{} {} {passed:?}", f.name, whole_type(m, f.ty))
    });
    let mut all: Vec<String> = all.collect();
    all.sort();
    all
}

/// The lines in which two outcomes differ.
fn differences(a: &str, b: &str) -> String {
    let lines = a.lines().zip(b.lines()).filter(|(a, b)| a != b);
    let mut all: Vec<String> = lines.map(|(a, b)| format!("{a} | {b}")).take(12).collect();
    if a.lines().count() != b.lines().count() {
        all.push("one is longer".into());
    }
    all.join("\n")
}

/// Compiles and runs everything in all ways, and says at the end what is wrong.
fn compare(file: &str, version: (u8, u8), entries: &[(&str, Stage)]) {
    let Some(dxc) = std::env::var_os("SLAG_DXC").map(PathBuf::from) else {
        println!("skipped: SLAG_DXC does not name the compiler");
        return;
    };
    let mut wrong = String::new();
    let library = [None].into_iter().filter(|_| entries.is_empty());
    for entry in entries.iter().copied().map(Some).chain(library) {
        for major in [Major::Row, Major::Column] {
            for has_rows in [false, true] {
                let way = Way {
                    file,
                    entry,
                    version,
                    major,
                    has_rows,
                };
                let both = compile(&dxc, way);
                if entry.is_none() {
                    let [own, theirs] = both.each_ref().map(signatures);
                    assert_eq!(own, theirs, "{way:?}");
                }
                let own = both[0].funcs.iter().filter(|(_, f)| !f.blocks.is_empty());
                let names: Vec<Text> = own.map(|(_, f)| f.name.clone()).collect();
                for k in [[0, 0], [0, 1], [1, 0], [1, 1]] {
                    let [own, theirs] = both.each_ref().map(|m| run(m, &names, way, k));
                    let found = match (own, theirs) {
                        (Ok(a), Ok(b)) if a == b => continue,
                        (Ok(a), Ok(b)) => differences(&a, &b),
                        (a, b) => format!("{:?} | {:?}", a.err(), b.err()),
                    };
                    wrong += &format!("{way:?} {k:?}\n{found}\n");
                }
            }
        }
    }
    assert!(
        wrong.is_empty(),
        "slag's DXIL | DXC's DXIL from slag's HLSL\n{wrong}"
    );
}

#[test]
fn matrices_go_from_stage_to_stage() {
    let entries = [
        ("vertices", Stage::Vertex),
        ("copies", Stage::Geometry),
        ("colors", Stage::Fragment),
        ("points", Stage::Hull),
        ("surface", Stage::Domain),
    ];
    compare("borders_of_stages", (6, 0), &entries);
}

#[test]
fn matrices_go_to_meshes_and_out_of_them() {
    let entries = [
        ("sendsOwn", Stage::Amplification),
        ("sendsShared", Stage::Amplification),
        ("draws", Stage::Mesh),
    ];
    compare("borders_of_meshes", (6, 5), &entries);
}

#[test]
fn matrices_go_along_with_rays() {
    let entries = [
        ("start", Stage::RayGeneration),
        ("hits", Stage::ClosestHit),
        ("mayEnd", Stage::AnyHit),
        ("misses", Stage::Miss),
        ("answers", Stage::Callable),
        ("cuts", Stage::Intersection),
    ];
    compare("borders_of_rays", (6, 6), &entries);
}

#[test]
fn matrices_go_from_node_to_node() {
    compare("borders_of_nodes", (6, 8), &[("takes", Stage::Node)]);
}

#[test]
fn matrices_go_to_functions_of_a_library() {
    compare("borders_of_functions", (6, 6), &[]);
}

/// The linker finds a function by its name, and nobody checks whether both sides mean the same by it.
#[test]
fn exported_functions_are_called_in_the_same_way() {
    for file in ["exported_types", "exported_state"] {
        compare(file, (6, 6), &[]);
    }
}
