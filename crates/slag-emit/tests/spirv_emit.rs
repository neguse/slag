//! Modules in SPIR-V, made from the text form of the IR.
//!
//! `SLAG_SPIRV_VAL` names the program `spirv-val`, which then checks every module.
//! `SLAG_UPDATE` writes the expected texts anew.

use slag_base::{Diags, Loc, Names, Sources, Span, Text};
use slag_emit::spirv::{Debug, Options, TextOptions, assemble, disassemble, emit};
use slag_ir::{EntryId, Lang, Module, Op, Platform, Target, parse, verify};
use std::ffi::OsStr;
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
const TEXTS: [&str; 14] = [
    "bindless",
    "buffers",
    "compute_derivatives",
    "control",
    "fragment",
    "fragment_rare",
    "null_pointers",
    "ordered",
    "pointers",
    "quads",
    "specialization",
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

fn read(source: &str) -> (Module<Target>, Names) {
    let mut names = Names::new();
    let m: Module<Target> = parse(source, &mut names).unwrap();
    let problems = verify(&m, &names);
    assert!(problems.is_empty(), "{problems:#?}");
    (m, names)
}

/// The binary, or the diagnostics as text.
fn compile(source: &str, version: (u8, u8)) -> Result<Vec<u32>, String> {
    let (m, names) = read(source);
    write(&m, &names, version, Debug::None)
}

fn write(
    m: &Module<Target>,
    names: &Names,
    version: (u8, u8),
    debug: Debug,
) -> Result<Vec<u32>, String> {
    let mut platform = Platform::new(Lang::Spirv);
    platform.version = version;
    let entries: Vec<EntryId> = m.entries.ids().collect();
    let mut diags = Diags::new();
    match emit(
        m,
        &platform,
        &entries,
        &Options {
            debug,
            ..Options::default()
        },
        names,
        &mut diags,
    ) {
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
fn numbers_at_the_limits_are_written() {
    // The bytes of a value that starts at the end of the address space go on at its beginning.
    let narrow = "%2 = byte_load.0 %0, uint(4294967295) : uint16_t2 %3 = bitcast %2 : uint byte_store.0 %0, uint(0), %3";
    let words = compile(&compute("", narrow), (1, 5)).unwrap();
    let text = text(&words);
    assert!(text.contains("%raw %int_0 %uint_1073741823\n"));
    assert!(text.contains("%raw %int_0 %uint_0\n"));
    let bodies = [
        "%2 = byte_load.0 %0, int(-4) : uint4 byte_store.0 %0, uint(0), %2",
        "byte_store.0 %0, int(-1), const<uint8_t3>{uint8_t(1), uint8_t(2), uint8_t(3)}",
        "%2 = var : ptr<local, uint[4]> store %2, zero<uint[4]> %3 = elem_ptr %2, int(-1) : ptr<local, uint> %4 = load %3 : uint byte_store.0 %0, uint(0), %4",
    ];
    for body in bodies {
        assert!(compile(&compute("", body), (1, 5)).is_ok(), "{body}");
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
            "fn main() -> void { return } entry raygeneration \"main\" main".to_string(),
            "raygeneration shaders in SPIR-V",
        ),
        (
            "output @far: float[1000000000] in output sys(SV_ClipDistance 0)
            fn main() -> void { store @far, zero<float[1000000000]> return } entry vertex \"main\" main"
                .to_string(),
            "more than 64 numbers in SV_ClipDistance in SPIR-V",
        ),
        (
            compute(
                "",
                "%2 = splat %1 : uint[4000000000] %3 = elem %2, uint(1) : uint byte_store.0 %0, uint(0), %3",
            ),
            "an instruction with more than 65535 words in SPIR-V",
        ),
    ];
    for (source, what) in cases {
        let message = format!("S0001: slag does not support {what} yet\n");
        assert_eq!(compile(&source, (1, 6)).unwrap_err(), message);
    }
}

const SHADER: &str = "RWByteAddressBuffer dst;
struct P { float a; int2 b; };
float twice(float x, inout P p) {
  float y = x * 2;
  if (y > 3) p.a = y;
  return y;
}
[numthreads(1, 1, 1)]
void main(uint3 id : SV_DispatchThreadID) { P p; dst.Store(0, twice(id.x, p)); }
";

/// What the front end makes of [`SHADER`], with the place in the source of each kind of instruction.
fn placed(sources: &mut Sources, text: &str) -> (Module<Target>, Names) {
    let (mut m, names) = read(
        "struct P { a: float, b: int2 }
        param @dst: bytes<rw> in handle bind(descriptor 0 0)
        input @id: uint3 in input sys(SV_DispatchThreadID 0)
        fn twice(%0/x: float, %1/p: inout ptr<local, $P>) -> float {
          %2/y = mul %0, float(2) : float
          %3 = gt %2, float(3) : bool
          if^1 %3 { %4 = field_ptr.0 %1 : ptr<local, float> store %4, %2 break^1 } else { break^1 }
          return %2
        }
        fn main() -> void {
          %0 = var \"p\" : ptr<local, $P>
          %1 = load @id : uint3
          %2 = swizzle.x %1 : uint
          %3 = cast %2 : float
          %4 = call twice(%3, %0) : float
          %5 = load @dst : bytes<rw>
          byte_store.0 %5, uint(0), %4
          return
        }
        entry compute \"main\" main threads 1 1 1",
    );
    let file = sources.add_file("shader.slang", Text::from(text));
    let start = sources.start_of(file);
    let at = |what: &str| start.offset(text.find(what).unwrap());
    for (_, f) in m.funcs.iter_mut() {
        let name = names.get(f.name);
        f.span = Span::at(at(&format!("{name}(")), name.len());
        for (_, i) in f.body.insts.iter_mut() {
            i.loc = match i.op {
                Op::Mul => at("y = x * 2"),
                Op::Gt | Op::If => at("if"),
                Op::FieldPtr | Op::Store => at("p.a = y"),
                Op::Return if name == "twice" => at("return y"),
                Op::Var => at("p; dst"),
                Op::Call | Op::Swizzle | Op::Cast => at("twice(id.x"),
                Op::ByteStore => at("dst.Store"),
                _ => Loc::NONE,
            };
        }
    }
    for (_, g) in m.globals.iter_mut() {
        let name = names.get(g.name);
        g.span = Span::at(at(name), name.len());
    }
    for (_, s) in m.structs.iter_mut() {
        s.span = Span::at(at("P {"), 1);
    }
    (m, names)
}

#[test]
fn lines_of_the_source_are_told() {
    let mut sources = Sources::new();
    let (m, names) = placed(&mut sources, SHADER);
    let words = write(&m, &names, (1, 5), Debug::Lines(&sources)).unwrap();
    assert_eq!(
        lines_with(&words, "OpString"),
        ["%12 = OpString \"shader.slang\""]
    );
    // The place is told again after each jump, because it holds only up to the end of a block.
    let told = [
        "OpLine %12 4 9",
        "OpLine %12 5 3",
        "OpLine %12 5 14",
        "OpLine %12 6 3",
        "OpLine %12 9 47",
        "OpLine %12 9 63",
        "OpLine %12 9 50",
    ];
    assert_eq!(lines_with(&words, "OpLine"), told);
}

#[test]
fn a_line_directive_changes_what_is_told() {
    let mut sources = Sources::new();
    let (m, names) = placed(&mut sources, SHADER);
    let second = m.funcs.iter().next().unwrap().1.span.start;
    sources.set_line(second, 100, Some(Text::from("other.slang")));
    let words = write(&m, &names, (1, 5), Debug::Lines(&sources)).unwrap();
    let first = &lines_with(&words, "OpLine")[0];
    assert!(first.ends_with(" 100 9"), "{first}");
    assert_eq!(lines_with(&words, "OpString \"other.slang\"").len(), 1);

    let words = write(&m, &names, (1, 5), Debug::Full(&sources)).unwrap();
    // The text of the file belongs to its own path only.
    let files = lines_with(&words, " DebugSource ");
    let operands = |l: &str| l.split(" DebugSource ").nth(1).unwrap().split(' ').count();
    let counts: Vec<usize> = files.iter().map(|l| operands(l)).collect();
    assert_eq!(counts, [2, 1], "{files:?}");
}

#[test]
fn debug_information_has_the_expected_text() {
    let mut sources = Sources::new();
    let (m, names) = placed(&mut sources, SHADER);
    let words = write(&m, &names, (1, 5), Debug::Full(&sources)).unwrap();
    let got = text(&words);
    let path = folder().join("../debug.spvasm");
    if std::env::var_os("SLAG_UPDATE").is_some() {
        std::fs::write(&path, &got).unwrap();
    }
    assert_eq!(got, std::fs::read_to_string(&path).unwrap());
}

#[test]
fn a_long_source_is_told_in_parts() {
    // A character of two bytes begins at the last byte that would fit.
    let long = format!("{SHADER}//{}\n", "é".repeat(200_000));
    let mut sources = Sources::new();
    let (m, names) = placed(&mut sources, &long);
    let words = write(&m, &names, (1, 5), Debug::Full(&sources)).unwrap();
    assert_eq!(lines_with(&words, " DebugSourceContinued ").len(), 1);
    let written = text(&words);
    assert_eq!(written.matches('é').count(), 200_000);
}

#[test]
fn old_devices_get_the_size_of_a_group_in_a_form_that_they_know() {
    let source = std::fs::read_to_string(folder().join("specialization.ir")).unwrap();
    let words = compile(&source, (1, 3)).unwrap();
    assert!(lines_with(&words, "LocalSizeId").is_empty());
    let text = text(&words);
    let size = "%gl_WorkGroupSize = OpSpecConstantComposite %v3uint %width";
    assert!(text.contains(size), "{text}");
    assert!(text.contains("LocalSize 8 4 2"), "{text}");
    // It would speak for the other entry point too.
    let two =
        source + "fn other() -> void {\n  return\n}\nentry compute \"other\" other threads 1 1 1\n";
    let words = compile(&two, (1, 3)).unwrap();
    assert_eq!(lines_with(&words, "LocalSizeId").len(), 1);
    assert!(compile(&two, (1, 0)).unwrap_err().contains("41013"));
}

#[test]
fn spirv_val_accepts_every_module() {
    let Some(program) = std::env::var_os("SLAG_SPIRV_VAL") else {
        println!("skipped: SLAG_SPIRV_VAL does not name the validator");
        return;
    };
    let mut bad = String::new();
    for (name, source) in sources() {
        let (mut m, names) = read(&source);
        let sources = place_everything(&mut m, &source);
        for (version, environment) in VERSIONS {
            if version < first_version(&source) {
                continue;
            }
            for debug in [Debug::None, Debug::Lines(&sources), Debug::Full(&sources)] {
                let words = write(&m, &names, version, debug).unwrap();
                if let Err(why) = validate(&program, &words, environment) {
                    bad += &format!("{name} for {environment}: {why}");
                }
            }
        }
    }
    assert!(bad.is_empty(), "{bad}");
}

/// Gives every instruction and every declaration some place in the text, a different one for most of them.
fn place_everything(m: &mut Module<Target>, text: &str) -> Sources {
    let mut sources = Sources::new();
    let file = sources.add_file("module.ir", Text::from(text));
    let start = sources.start_of(file);
    let mut offset = 0;
    let mut next = || {
        offset = (offset + 7) % text.len();
        start.offset(offset)
    };
    for (_, s) in m.structs.iter_mut() {
        s.span = Span::at(next(), 1);
    }
    for (_, g) in m.globals.iter_mut() {
        g.span = Span::at(next(), 1);
    }
    for (_, f) in m.funcs.iter_mut() {
        f.span = Span::at(next(), 1);
        for (_, i) in f.body.insts.iter_mut() {
            i.loc = next();
        }
    }
    sources
}

fn validate(program: &OsStr, words: &[u32], environment: &str) -> Result<(), String> {
    // A host that allows these versions is expected to have the extension for `LocalSizeId`.
    let has_size_id = ["vulkan1.2", "vulkan1.3"].contains(&environment);
    let mut child = Command::new(program)
        .args(["--scalar-block-layout", "--target-env", environment, "-"])
        .args(has_size_id.then_some("--allow-localsizeid"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let bytes: Vec<u8> = words.iter().flat_map(|w| w.to_le_bytes()).collect();
    child.stdin.take().unwrap().write_all(&bytes).unwrap();
    let out = child.wait_with_output().unwrap();
    if out.status.success() {
        return Ok(());
    }
    Err(String::from_utf8_lossy(&out.stderr).into_owned())
}
