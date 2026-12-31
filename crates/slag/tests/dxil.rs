//! Shaders compute the same as DXIL as they do in the interpreter.

use crate::dxil_run::{self, Buffer, Buffers, CONSTANT, READ, UNORDERED};
use slag::base::{List, Meter};
use slag::emit::dxil;
use slag::ir::{Lang, Platform};
use slag::{Code, CodeTarget, Inputs, Profile, Status, Target, interp};
use std::path::Path;

const GROUPS: [u32; 3] = [2, 1, 1];

/// What every shader of the folder finds in its registers, if it declares them.
fn inputs() -> Vec<(&'static str, u8, u32, Vec<u8>)> {
    let bytes =
        |n: u32, of: &dyn Fn(u32) -> u32| (0..n).flat_map(|k| of(k).to_le_bytes()).collect();
    let real = |k: u32| (k as f32 * 1.75 - 3.5).to_bits();
    let mixed = |k: u32| (k + 1).wrapping_mul(0x9e37_79b1);
    // Each word is two numbers of 16 bits, which are neither infinite nor unknown.
    let halves = |k: u32| 0x3c80_b901u32.wrapping_add(k * 0x0123_0211);
    let constants = |k: u32| match k {
        0..4 => mixed(k + 100),
        k => real(k),
    };
    vec![
        ("input", READ, 0, bytes(32, &mixed)),
        ("output", UNORDERED, 0, bytes(256, &|_| 0)),
        ("large", UNORDERED, 1, bytes(22 * 8, &real)),
        ("bytes", UNORDERED, 2, bytes(64, &mixed)),
        ("fixed", READ, 1, bytes(64, &real)),
        ("table", READ, 2, bytes(16, &halves)),
        ("Constants", CONSTANT, 0, bytes(20, &constants)),
    ]
}

/// Runs a shader in both forms, with DXIL for the shader model `6.minor`.
fn compare(name: &str, minor: u8) {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/dxil");
    let source = std::fs::read_to_string(folder.join(name).with_extension("slang")).unwrap();
    let mut request = crate::common::request_to_run("main.slang");
    let platform = Platform {
        version: (6, minor),
        ..Platform::new(Lang::Dxil)
    };
    let mut target = CodeTarget::new(platform);
    target.profile = Profile::named(&format!("cs_6_{minor}"));
    request.targets.push(Target::Code(target));
    let answer = crate::common::session(&[("main.slang", &source)]).compile(&request);
    assert_eq!(
        answer.status,
        Status::Ok,
        "{}",
        crate::common::pages(&answer)
    );

    let mut host = Inputs::new(&answer.outputs[0], 0).unwrap();
    let mut buffers = Buffers::new();
    let mut outputs = Vec::new();
    for (name, class, register, bytes) in inputs() {
        let is_there = match class {
            CONSTANT => {
                let parts = [("whole", 0..16), ("real", 16..32), ("matrix", 32..80)];
                let set = |(name, part): (&str, std::ops::Range<usize>)| {
                    host.set(&format!("Constants.{name}"), &bytes[part]).is_ok()
                };
                parts.map(set) == [true; 3]
            }
            _ => match host.buffer(name, &bytes, 0, None) {
                Ok(b) => {
                    outputs.push((name, (class, 0, register), b.handle));
                    true
                }
                Err(_) => false,
            },
        };
        if is_there {
            buffers.insert((class, 0, register), Buffer { bytes, counter: 0 });
        }
    }
    let options = interp::Options::default();
    let ran = host.run(GROUPS, &options, &mut Meter::unlimited());
    ran.unwrap_or_else(|f| panic!("{f:?}"));

    let [Code::Dxil(container)] = &answer.outputs[1].code[..] else {
        panic!("there is no DXIL");
    };
    let module = dxil::read(dxil::container::bitcode(container).unwrap()).unwrap();
    let model = format!("!{{!\"cs\", i32 6, i32 {minor}}}");
    assert!(dxil::print(&module).as_str().contains(&model));
    if let Err(why) = dxil_run::run(&module, GROUPS, &mut buffers, false) {
        panic!("{why}\n{}", dxil::print(&module));
    }
    let words = |b: &[u8]| -> Vec<u32> {
        let words = b
            .chunks(4)
            .map(|w| u32::from_le_bytes(w.try_into().unwrap()));
        words.collect()
    };
    for (what, place, handle) in outputs {
        let wanted = words(host.bytes(handle).unwrap());
        let got = words(&buffers[&place].bytes);
        assert!(wanted.iter().any(|&w| w != 0), "{what} has no result");
        let differ = wanted
            .iter()
            .zip(&got)
            .enumerate()
            .filter(|(_, (w, g))| w != g);
        let differ: List<_> = differ
            .map(|(k, (w, g))| format!("{what}[{k}] is {g:x} and not {w:x}\n"))
            .collect();
        assert!(
            differ.is_empty(),
            "{}{}",
            differ.concat(),
            dxil::print(&module)
        );
    }
}

macro_rules! shaders {
    ($($name:ident $minors:expr;)*) => {
        $(
            #[test]
            fn $name() {
                // Buffers are used in another way from 6.2 and from 6.3 on, and handles from 6.6 on.
                for minor in $minors {
                    compare(stringify!($name), minor);
                }
            }
        )*
    };
}

shaders! {
    buffers [2, 3, 6, 8];
    memory [0, 2, 6];
    numbers [2, 3, 8];
    tables [2, 6];
    threads [0, 6];
}
