//! Whole modules, printed in every language that their first line names.
//!
//! The text has to be the one of the file with the same name, where there is one.
//! With `SLAG_BLESS` set, these files are written instead.

use crate::common::{TEXTS, accepts, compile, print};
use slag_ir::Lang;
use std::fmt::Write;
use std::path::Path;

#[test]
fn modules_are_printed_as_expected() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/text");
    let mut sources: Vec<_> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|f| f.unwrap().path())
        .filter(|p| p.extension().is_some_and(|e| e == "ir"))
        .collect();
    sources.sort();
    assert!(!sources.is_empty());
    let mut wrong = String::new();
    for path in sources {
        let name = path.file_stem().unwrap().to_str().unwrap();
        let source = std::fs::read_to_string(&path).unwrap();
        let langs = source.lines().next().unwrap().trim_start_matches("//");
        for word in langs.split_whitespace() {
            let lang = TEXTS.into_iter().find(|l| l.name() == word).unwrap();
            let text = match print(&source, lang) {
                Ok(text) => text,
                Err(e) => {
                    write!(wrong, "{name} in {word}: {e}").unwrap();
                    continue;
                }
            };
            if let Err(e) = accepts(lang, name, &source, text.as_bytes()) {
                wrong.push_str(&e);
            }
            let expected = path.with_extension(word);
            if expected.exists() {
                if std::env::var_os("SLAG_BLESS").is_some() {
                    std::fs::write(&expected, &text).unwrap();
                }
                let wanted = std::fs::read_to_string(&expected).unwrap();
                if wanted != text {
                    let line = wanted.lines().zip(text.lines()).find(|(a, b)| a != b);
                    writeln!(
                        wrong,
                        "{name}.{word} has changed, first at {line:?}. SLAG_BLESS=1 accepts the new text."
                    )
                    .unwrap();
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong}");
}

/// The body of a compute shader after its globals, the languages that cannot express it, and the numbers that the first error may have.
const CASES: &[(&str, &str, &str, &str, &str)] = &[
    (
        "the length of a buffer",
        "param @b: structured<float, rw, std430> in handle bind(descriptor 0 0) bind(u 0 0) bind(buffer 0 0)",
        "%0 = load @b : structured<float, rw, std430>
         %1 = buf_len %0 : uint
         store @sink, %1",
        "metal",
        "S0001",
    ),
    (
        "counters",
        "param @b: structured<float, rw, std430> in handle bind(descriptor 0 0) bind(u 0 0) bind(buffer 0 0)",
        "%0 = load @b : structured<float, rw, std430>
         %1 = buf_count.1 %0 : uint",
        "metal wgsl",
        "S0001",
    ),
    (
        "a counter that moves by two",
        "param @b: structured<float, rw, std430> in handle bind(descriptor 0 0) bind(u 0 0) bind(buffer 0 0)",
        "%0 = load @b : structured<float, rw, std430>
         %1 = buf_count.2 %0 : uint",
        "metal wgsl hlsl",
        "S0001",
    ),
    (
        "printf",
        "",
        "printf \"%d\", int(1)",
        "wgsl",
        "E55204",
    ),
    (
        "matching waves",
        "",
        "%0 = wave.lane_index  : uint
         %1 = wave.match %0 : uint4
         %2 = swizzle.x %1 : uint
         store @sink, %2",
        "metal wgsl",
        "E55204",
    ),
    (
        "a system value of another stage",
        "",
        "%0 = system_value.SV_TessFactor  : float
         %1 = cast %0 : uint
         store @sink, %1",
        "metal wgsl hlsl glsl",
        "E55202",
    ),
    (
        "an address",
        "param @p: cbuffer<$P, std140> in handle bind(descriptor 0 0) bind(b 0 0) bind(buffer 0 0)
         struct P [std140 size 16 align 16] { at: ptr<device, uint> @0 }",
        "%0 = load @p : cbuffer<$P, std140>
         %1 = const_ptr %0 : ptr<uniform, $P>
         %2 = field_ptr.0 %1 : ptr<uniform, ptr<device, uint>>
         %3 = load %2 : ptr<device, uint>
         %4 = load %3 : uint
         store @sink, %4",
        "wgsl hlsl",
        "S0001",
    ),
    (
        "bytes that WGSL has only four at a time",
        "param @b: bytes<rw> in handle bind(descriptor 0 0) bind(u 0 0) bind(buffer 0 0)",
        "%0 = load @b : bytes<rw>
         %1 = byte_load %0, uint(2) : half
         byte_store %0, uint(4), %1",
        "wgsl",
        "E56112",
    ),
    (
        "an offset from which the components start again at zero",
        "param @b: bytes<ro> in handle bind(descriptor 0 0) bind(t 0 0) bind(buffer 0 0)",
        "%0 = load @b : bytes<ro>
         %1 = byte_load %0, uint(4294967294) : half2
         %2 = swizzle.y %1 : half
         %3 = cast %2 : uint
         store @sink, %3",
        "",
        "",
    ),
    (
        "copies of structs with atomic fields",
        "struct C [std430 size 4 align 4] { n: uint @0 }
         param @b: structured<$C, rw, std430> in handle bind(descriptor 0 0) bind(u 0 0) bind(buffer 0 0)",
        "%0 = load @b : structured<$C, rw, std430>
         %1 = buf_ptr %0, uint(0) : ptr<storage, $C>
         %2 = field_ptr.0 %1 : ptr<storage, uint>
         %3 = atomic.add %2, uint(1) : uint
         %4 = load %1 : $C
         store %1, %4",
        "wgsl",
        "S0001",
    ),
    (
        "a layout that no declaration has",
        "struct S [std430 size 8 align 4] { a: float @0, b: float @2 }
         param @b: structured<$S, rw, std430> in handle bind(descriptor 0 0) bind(u 0 0) bind(buffer 0 0)",
        "%0 = load @b : structured<$S, rw, std430>
         %1 = buf_ptr %0, uint(0) : ptr<storage, $S>
         %2 = field_ptr.1 %1 : ptr<storage, float>
         %3 = load %2 : float
         store %2, %3",
        "metal wgsl hlsl glsl",
        "E55204",
    ),
    (
        "arrays of buffers",
        "param @b: bytes<ro>[2] in handle bind(descriptor 0 0) bind(t 0 0) bind(buffer 0 0)",
        "%0 = elem_ptr @b, int(1) : ptr<handle, bytes<ro>>
         %1 = load %0 : bytes<ro>
         %2 = byte_load %1, uint(0) : uint
         store @sink, %2",
        "wgsl",
        "E56105",
    ),
    (
        "the place of a sample",
        "param @t: tex<2d, float4, ms> in handle bind(descriptor 0 0) bind(t 0 0) bind(texture 0 0)",
        "%0 = load @t : tex<2d, float4, ms>
         %1 = tex_sample_position %0, int(1) : float2
         %2 = elem %1, uint(0) : float
         %3 = cast %2 : uint
         store @sink, %3",
        "metal wgsl glsl",
        "E55204",
    ),
    (
        "reading and writing an image of a format that no device takes for both",
        "param @t: tex<2d, float4, rw> in handle bind(descriptor 0 0) bind(u 0 0) bind(texture 0 0) format(rgba16f)",
        "%0 = load @t : tex<2d, float4, rw>
         %1 = tex_load %0, zero<uint2> : float4
         tex_store %0, zero<uint2>, %1",
        "wgsl",
        "E56106",
    ),
    (
        "waves over integers of 64 bits",
        "static @wide: int64_t in private",
        "%0 = load @wide : int64_t
         %1 = wave.sum %0 : int64_t
         %2 = cast %1 : uint
         store @sink, %2",
        "metal wgsl",
        "E55204 E55200",
    ),
    (
        "integers of 16 bits",
        "static @a: int16_t in private",
        "%0 = load @a : int16_t
         %1 = cast %0 : uint
         store @sink, %1",
        "wgsl",
        "E56103",
    ),
    (
        "double",
        "static @a: double in private",
        "%0 = load @a : double
         %1 = cast %0 : uint
         store @sink, %1",
        "metal wgsl",
        "E55200",
    ),
    (
        "more buffers than there are places",
        "param @b: bytes<ro>[2] in handle bind(descriptor 0 0) bind(t 0 0) bind(buffer 0 30)",
        "%0 = elem_ptr @b, int(1) : ptr<handle, bytes<ro>>
         %1 = load %0 : bytes<ro>
         %2 = byte_load %1, uint(0) : uint
         store @sink, %2",
        "metal wgsl",
        "E55204 E56105",
    ),
    (
        "reading from a lane of a quad that only the shader knows",
        "",
        "%0 = system_value.SV_GroupIndex  : uint
         %1 = wave.quad_read_lane uint(7), %0 : uint
         store @sink, %1",
        "wgsl",
        "E55204",
    ),
    (
        "functions of double",
        "static @wide: double in private",
        "%0 = load @wide : double
         %1 = sin %0 : double
         %2 = cast %1 : uint
         store @sink, %2",
        "metal wgsl hlsl glsl",
        "E55204 E55200",
    ),
    (
        "leaving a fragment in a compute shader",
        "",
        "discard",
        "metal wgsl hlsl glsl",
        "E55204",
    ),
    (
        "a choice by a wide number",
        "static @wide: int64_t in private",
        "%0 = load @wide : int64_t
         switch^1 %0 {
           case int64_t(5000000000) { break^1 }
           case default { break^1 }
         }",
        "wgsl",
        "E55200",
    ),
    // The passes replace these two. Nothing may be left out without a word if one of them comes through.
    (
        "going on into the next region of a switch",
        "",
        "switch^0 int(1) {
           case int(1) { fallthrough }
           case default { break^0 }
         }",
        "metal wgsl hlsl glsl",
        "S0001",
    ),
    (
        "the size of the elements of a buffer",
        "param @b: structured<float, rw, std430> in handle bind(descriptor 0 0) bind(u 0 0) bind(buffer 0 0)",
        "%0 = load @b : structured<float, rw, std430>
         %1 = buf_stride %0 : uint
         store @sink, %1",
        "metal wgsl hlsl glsl",
        "E55204",
    ),
    (
        "functions that call themselves",
        "fn g() -> void {\ncall g()\nreturn\n}",
        "call g()",
        "metal wgsl hlsl glsl",
        "E55201",
    ),
];

#[test]
fn what_a_language_lacks_is_reported() {
    for (what, globals, body, missing, code) in CASES {
        let source = format!(
            "static @sink: uint in private\n{globals}\nfn f() -> void {{\n{body}\nreturn\n}}\nentry compute \"main_cs\" f threads 1 1 1\n"
        );
        for lang in TEXTS {
            let is_missing = missing.split(' ').any(|l| l == lang.name());
            match print(&source, lang) {
                Err(e) => {
                    assert!(is_missing, "{what} in {}: {e}", lang.name());
                    let known = code.split(' ').any(|c| e.starts_with(c));
                    assert!(known, "{what} in {}: {e}", lang.name());
                }
                Ok(t) => assert!(!is_missing, "{what} in {}:\n{t}", lang.name()),
            }
        }
    }
}

/// Reading and writing a value in the innermost of some blocks, whose type is an array of arrays.
fn nested(blocks: usize, arrays: usize) -> String {
    let ty = format!("float{}", "[1 by 4]".repeat(arrays));
    let (open, close) = (1..=blocks).fold((String::new(), String::new()), |(a, b), k| {
        (format!("{a}block^{k} {{\n"), format!("break^{k}\n}}\n{b}"))
    });
    format!(
        "param @b: structured<{ty}, rw, scalar> in handle bind(descriptor 0 0) bind(u 0 0) bind(buffer 0 0)
         fn f() -> void {{
         {open}%0 = load @b : structured<{ty}, rw, scalar>
         %1 = buf_ptr %0, uint(0) : ptr<storage, {ty}>
         %2 = load %1 : {ty}
         store %1, %2
         {close}return
         }}
         entry compute \"main_cs\" f threads 1 1 1\n"
    )
}

#[test]
fn nesting_that_would_exhaust_the_stack_is_reported() {
    for lang in TEXTS {
        // What the passes let through at most, all at once.
        if let Err(e) = print(&nested(180, 100), lang) {
            panic!("{}: {e}", lang.name());
        }
        let e = print(&nested(1, 3000), lang).unwrap_err();
        assert!(e.starts_with("S0001"), "{}: {e}", lang.name());
    }
}

/// Layout and passes take no such blocks from a program, except where the language has them.
/// The compiler gives them another form before, and only then is there anything to write.
#[test]
fn blocks_that_a_language_lacks_are_written_in_another_form() {
    let source = r#"
struct Totals { sum: float4, counts: uint[4] }
param @totals: storage<$Totals, rw> in handle
param @map: block<tex<2d, float4>> in handle
fn main(%0/id: uint3 sys(SV_DispatchThreadID 0)) -> void {
  %1 = swizzle.xy %0 : uint2
  %2 = load @map : block<tex<2d, float4>>
  %3 = const_ptr %2 : ptr<uniform, tex<2d, float4>>
  %4 = load %3 : tex<2d, float4>
  %5 = tex_load %4, %1, uint(0) : float4
  %6 = load @totals : storage<$Totals, rw>
  %7 = const_ptr %6 : ptr<storage, $Totals>
  %8 = field_ptr.0 %7 : ptr<storage, float4>
  store %8, %5
  return
}
entry compute "main_cs" main threads 1 1 1
"#;
    for (lang, line) in [
        (Lang::Metal, "totals_0[0U].sum_0 = map_0->map_1.read("),
        (Lang::Wgsl, "totals_0 : array<Totals_std430_0>;"),
        (Lang::Hlsl, "RWStructuredBuffer<Totals_0> totals_0 "),
        (Lang::Glsl, "buffer block_Totals_0"),
    ] {
        let code = compile(source, lang).unwrap_or_else(|e| panic!("{}: {e}", lang.name()));
        let text = std::str::from_utf8(&code).unwrap();
        assert!(text.contains(line), "{line} is not in\n{text}");
        accepts(lang, "blocks", source, &code).unwrap();
    }
}
