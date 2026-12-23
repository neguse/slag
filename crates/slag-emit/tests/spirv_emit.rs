//! Modules in SPIR-V, made from the text form of the IR.
//!
//! `SLAG_SPIRV_VAL` names the program `spirv-val`, which then checks every module.
//! `SLAG_UPDATE` writes the expected texts anew.

use slag_base::{Diags, Names};
use slag_emit::spirv::{Options, TextOptions, assemble, disassemble, emit};
use slag_ir::{EntryId, Lang, Module, Platform, Target, parse, verify};
use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};

/// Every version that changes what is written, with the environment that brought it.
const VERSIONS: [((u8, u8), &str); 4] = [
    ((1, 0), "vulkan1.0"),
    ((1, 3), "vulkan1.1"),
    ((1, 5), "vulkan1.2"),
    ((1, 6), "vulkan1.3"),
];

/// The modules whose whole text is compared. Those that go through long lists of instructions are left to the validator.
const TEXTS: [&str; 11] = [
    "bindless",
    "buffers",
    "compute_derivatives",
    "control",
    "fragment",
    "fragment_rare",
    "ordered",
    "pointers",
    "triangle",
    "two_entries",
    "vertex",
];

fn folder() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/spirv/ir")
}

/// The names and texts of all modules, in the order of their names.
fn sources() -> Vec<(String, String)> {
    let mut out: Vec<_> = std::fs::read_dir(folder())
        .unwrap()
        .map(|f| f.unwrap().path())
        .filter(|p| p.extension().is_some_and(|e| e == "ir"))
        .map(|p| {
            let name = p.file_stem().unwrap().to_str().unwrap().to_string();
            (name, std::fs::read_to_string(p).unwrap())
        })
        .collect();
    out.sort();
    out
}

/// The first version in which a module can be written, from its comment `// needs 1.3`.
fn first_version(source: &str) -> (u8, u8) {
    let line = source.lines().find_map(|l| l.strip_prefix("// needs "));
    line.and_then(|l| l.split_once('.'))
        .map_or((1, 0), |(a, b)| (a.parse().unwrap(), b.parse().unwrap()))
}

/// The binary, or the diagnostics as text.
fn compile(source: &str, version: (u8, u8)) -> Result<Vec<u32>, String> {
    let mut names = Names::new();
    let m: Module<Target> = parse(source, &mut names).unwrap();
    let problems = verify(&m, &names);
    assert!(problems.is_empty(), "{problems:#?}");
    let mut platform = Platform::new(Lang::Spirv);
    platform.version = version;
    let entries: Vec<EntryId> = m.entries.ids().collect();
    let mut diags = Diags::new();
    let options = Options::default();
    match emit(&m, &platform, &entries, &options, &names, &mut diags) {
        Some(words) => Ok(words.to_vec()),
        None => Err(diags
            .iter()
            .map(|d| format!("{}: {}\n", d.code, d.message))
            .collect()),
    }
}

fn text(words: &[u32]) -> String {
    disassemble(words, TextOptions::default())
        .unwrap()
        .to_string()
}

#[test]
fn modules_have_the_expected_text() {
    for (name, source) in sources() {
        if !TEXTS.contains(&name.as_str()) {
            continue;
        }
        let got = text(&compile(&source, (1, 5)).unwrap());
        let path = folder().join(format!("{name}.spvasm"));
        if std::env::var_os("SLAG_UPDATE").is_some() {
            std::fs::write(&path, &got).unwrap();
        }
        let want = std::fs::read_to_string(&path).unwrap();
        let first = got.lines().zip(want.lines()).find(|(a, b)| a != b);
        assert!(got == want, "{name} differs: {first:?}");
    }
}

#[test]
fn every_version_is_respected() {
    let raw = TextOptions {
        friendly_names: false,
        header: false,
    };
    for (name, source) in sources() {
        for (version, _) in VERSIONS {
            let result = compile(&source, version);
            if version < first_version(&source) {
                let e = result.unwrap_err();
                assert!(e.starts_with("E41013: "), "{name}: {e}");
                continue;
            }
            let words = result.unwrap_or_else(|e| panic!("{name} {version:?}: {e}"));
            let given = ((words[1] >> 16) as u8, (words[1] >> 8) as u8);
            assert!(given <= version, "{name} has the version {given:?}");
            assert_eq!(words, compile(&source, version).unwrap(), "{name}");
            // The text holds everything, so the instructions are well formed.
            let again = assemble(&disassemble(&words, raw).unwrap(), given).unwrap();
            assert!(again[5..] == words[5..], "{name} {version:?}");
        }
    }
}

/// The lines of a module that contain a word, without the spaces before them.
fn lines_with(words: &[u32], what: &str) -> Vec<String> {
    let text = text(words);
    let lines = text.lines().filter(|l| l.contains(what));
    lines.map(|l| l.trim().to_string()).collect()
}

/// A compute shader with a raw buffer in `%0`, and the number of the thread in `%1`.
fn compute(globals: &str, body: &str) -> String {
    format!(
        "{globals}
        param @raw: bytes<rw> in handle bind(descriptor 0 0)
        input @id: uint in input sys(SV_GroupIndex 0)
        fn main() -> void {{ %0 = load @raw : bytes<rw> %1 = load @id : uint {body} return }}
        entry compute \"main\" main threads 8 1 1"
    )
}

#[test]
fn a_module_asks_for_no_more_than_it_needs() {
    let source = std::fs::read_to_string(folder().join("triangle.ir")).unwrap();
    let old = compile(&source, (1, 0)).unwrap();
    assert_eq!(lines_with(&old, "; Version"), ["; Version: 1.0"]);
    assert_eq!(
        lines_with(&old, "OpExtension"),
        ["OpExtension \"SPV_KHR_shader_draw_parameters\""]
    );
    assert_eq!(
        lines_with(&old, "BufferBlock"),
        ["OpDecorate %StructuredBuffer BufferBlock"]
    );
    // The first version with storage buffers and draw parameters is enough, although a later one is allowed.
    let new = compile(&source, (1, 6)).unwrap();
    assert_eq!(lines_with(&new, "; Version"), ["; Version: 1.3"]);
    assert!(lines_with(&new, "OpExtension").is_empty());
    assert!(lines_with(&new, "BufferBlock").is_empty());

    let plain = compute("", "byte_store.0 %0, uint(0), %1");
    let capabilities = lines_with(&compile(&plain, (1, 6)).unwrap(), "OpCapability");
    assert_eq!(capabilities, ["OpCapability Shader"]);
}

#[test]
fn a_target_that_is_too_old_is_an_error() {
    let cases = [
        (
            compute("", "%2 = wave.sum %1 : uint byte_store.0 %0, uint(0), %2"),
            (1, 0),
            "E41013: a wave operation needs SPIR-V 1.3, but the target allows only 1.0\n",
        ),
        (
            compute(
                "",
                "%2 = system_value.SV_WaveLaneIndex : uint byte_store.0 %0, uint(0), %2",
            ),
            (1, 2),
            "E41013: the capability GroupNonUniform needs SPIR-V 1.3, but the target allows only 1.2\n",
        ),
    ];
    for (source, version, message) in cases {
        assert_eq!(compile(&source, version).unwrap_err(), message);
        assert!(compile(&source, (1, 3)).is_ok());
    }
}

#[test]
fn what_cannot_be_written_is_an_error() {
    let texture = "param @t: tex<2d, float4> in handle bind(descriptor 0 1)
        param @s: sampler in handle bind(descriptor 0 2)
        param @ms: tex<2d, float4, ms, rw> in handle bind(descriptor 0 3)";
    let sample = "%2 = load @t : tex<2d, float4> %3 = load @s : sampler %4 = cast %1 : int
        %5 = make %4, %4 : int2 %6 = tex_sample.level.offset %2, %3, zero<float2>, float(0), %5 : float4";
    let cases = [
        (
            compute(texture, sample),
            "an offset that is not a constant, when sampling in SPIR-V,",
        ),
        (
            compute(
                texture,
                "%2 = load @ms : tex<2d, float4, ms, rw> tex_store %2, zero<uint2>, zero<float4>",
            ),
            "writes to multisampled textures in SPIR-V",
        ),
        (
            compute(
                "",
                "%2 = byte_load.0 %0, uint(0) : double %3 = sin %2 : double",
            ),
            "`sin` of double in SPIR-V",
        ),
        (
            compute(
                "",
                "%2 = byte_ptr %0, uint(0) : ptr<storage, float>
                %3 = atomic.compare_exchange.device %2, float(1), float(2) : float",
            ),
            "comparing and exchanging floats in one instruction in SPIR-V",
        ),
        (
            "fn main() -> void { return } entry geometry \"main\" main".to_string(),
            "geometry shaders in SPIR-V",
        ),
    ];
    for (source, what) in cases {
        let message = format!("S0001: slag does not support {what} yet\n");
        assert_eq!(compile(&source, (1, 6)).unwrap_err(), message);
    }
}

#[test]
fn spirv_val_accepts_every_module() {
    let Some(program) = std::env::var_os("SLAG_SPIRV_VAL") else {
        println!("skipped: SLAG_SPIRV_VAL does not name the validator");
        return;
    };
    let mut bad = String::new();
    for (name, source) in sources() {
        for (version, environment) in VERSIONS {
            if version < first_version(&source) {
                continue;
            }
            let words = compile(&source, version).unwrap();
            let mut child = Command::new(&program)
                .args(["--scalar-block-layout", "--target-env", environment, "-"])
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .spawn()
                .unwrap();
            let bytes: Vec<u8> = words.iter().flat_map(|w| w.to_le_bytes()).collect();
            child.stdin.take().unwrap().write_all(&bytes).unwrap();
            let out = child.wait_with_output().unwrap();
            if !out.status.success() {
                let why = String::from_utf8_lossy(&out.stderr);
                bad += &format!("{name} for {environment}: {why}");
            }
        }
    }
    assert!(bad.is_empty(), "{bad}");
}
