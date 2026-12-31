//! What `slagc` says about command lines with mistakes, as a person reads it.
//!
//! With `SLAG_BLESS=1` the page is written anew. What changes has to be read then, because these texts are what a user sees.
#![cfg(unix)]

use crate::common::{folder, slagc};
use std::os::unix::fs::PermissionsExt;
use std::path::Path;

const SHADER: &str = "RWStructuredBuffer<int> b;
[shader(\"compute\")] [numthreads(1, 1, 1)] void main() { b[0] = 7; }
";
const TWO: &str = "[shader(\"compute\")] [numthreads(1, 1, 1)] void a() {}
[shader(\"compute\")] [numthreads(1, 1, 1)] void b() {}
";
const SHAPES: &str = "interface IShape { float area(); }
interface IScale { float of(float x); }
struct Square : IShape { float side; float area() { return side * side; } }
struct Box : IShape { float2 size; float area() { return size.x * size.y; } }
struct By : IScale { float n; float of(float x) { return n * x; } }
StructuredBuffer<IShape> shapes;
RWStructuredBuffer<float> result;
[shader(\"compute\")] [numthreads(4, 1, 1)]
void cs(uint3 id : SV_DispatchThreadID, uniform IScale by) { result[id.x] = by.of(shapes[id.x].area()); }
";
/// Stands for the compiler of a target, and finds something wrong with all code.
const JUDGE: &str = "#!/bin/sh\necho 'code:1:1: error: too dark'\nexit 1\n";

/// A program as `-mono-ir` writes it, after the line with its target.
const MONO: &str = "param @b: structured<int, rw, target> in handle
fn main() -> void {
  %0 = load @b : structured<int, rw, target>
  %1 = buf_ptr %0, int(0) : ptr<storage, int>
  store %1, int(7)
  return
}
";
const START: &str = "entry compute \"main\" main threads 1 1 1\n";

const LINES: &[&str] = &[
    // The files.
    "a.car",
    "a",
    "a.cu",
    "b.slang-module",
    "missing.slang",
    "-- -",
    "-lang slang -- - -",
    "-target hlsl",
    "-target hlsl -lang bogus a.slang",
    "-target hlsl -lang cuda a.slang",
    "a.slang -target hlsl -r b.slang-module",
    "a.slang -target glsl -allow-glsl",
    "-target glsl -allow-glsl -lang slang a.slang",
    // The targets.
    "a.slang -target bogus",
    "a.slang -target cuda",
    "a.slang -target dxbc -o a.dxbc",
    "a.slang -target hlsl -target metal -target hlsl",
    // The profiles.
    "a.slang -target hlsl -profile nothing",
    "a.slang -target hlsl -profile sm_6_0 -profile sm_5_0",
    "a.slang -target hlsl -profile sm_6_0 -profile sm_6_0",
    "a.slang -profile sm_6_0 -profile glsl_450",
    "a.slang -profile spirv_1_3",
    "a.slang -profile sm_6_0 -target hlsl -target metal",
    "a.slang -target hlsl -capability atomic64 -profile sm_6_0",
    "a.slang -fp-mode precise",
    "a.slang -fp-mode precise -target hlsl -target metal",
    // The entry points.
    "a.slang -target hlsl -entry main -stage compute -stage vertex",
    "a.slang -target hlsl -entry main -stage compute -stage compute",
    "a.slang -target hlsl -stage vertex -profile cs_6_0",
    "a.slang -target hlsl -entry main -stage pixel_shader",
    "-target glsl -entry main a.vert a.frag",
    "a.hlsl b.hlsl -target hlsl -stage compute",
    "two.slang -target hlsl -stage compute -entry a -entry b",
    "a.frag -target glsl -entry main -stage vertex",
    "a.slang -target hlsl -conformance Thing",
    "shapes.slang -target hlsl -entry cs -specialize Square",
    "shapes.slang -target hlsl -entry cs -specialize By , By",
    "shapes.slang -target hlsl -entry cs -conformance Round:IShape",
    "shapes.slang -target hlsl -entry cs -conformance By:IShape",
    "shapes.slang -target hlsl -entry cs -conformance By:IScale -conformance Square:IShape=1 -conformance Box:IShape=1",
    // The outputs. What is wrong with the files is said before what slag does not write.
    "a.slang -target dxbc -target spirv -o a.dxbc -o b.xyz",
    "a.slang -target dxbc -target spirv -o a.hlsl",
    "a.slang -target hlsl -o a.slang-module",
    "a.slang -target hlsl -o a.zip",
    "a.slang -target metal -o none/a.metal",
    "two.slang -entry a -entry b -o a.dxbc",
    "two.slang -entry a -entry b -o a.glsl",
    // Only the source tells how many entry points these have.
    "two.slang -o a.glsl",
    "none.slang -o a.glsl",
    "none.slang -target metal -o a.metal",
    "two.slang -entry a -o a.spv -o a.spv",
    "two.slang -target cuda -o a.cu -o b.cu",
    "two.slang -entry a -entry b -o a.spv -o b.spv -o c.spv",
    "a.slang -target hlsl -depfile a -depfile b",
    "a.slang -reflection-json a.json",
    "a.slang -target hlsl -source-embed-language hlsl",
    "a.slang -target hlsl -separate-debug-info-output a.dbg.spv",
    "a.slang -target spirv -separate-debug-info",
    "a.slang -target spirv -separate-debug-info -o -",
    "a.slang -target spirv -debug-info-include-source",
    "a.slang -target hlsl -debug-info-include-source",
    "a.slang -target hlsl -separate-debug-info",
    "a.slang -target spirv -separate-debug-info -o a.spv -separate-debug-info-output a.spv",
    "two.slang -target spirv -separate-debug-info -entry a -entry b -o a.spv -o b.spv -separate-debug-info-output c.spv",
    "a.slang -target spirv -spirv-resource-heap-stride -8",
    "a.slang -target spirv -spirv-resource-heap-stride 8 -spirv-unified-descriptor-heap-stride",
    // The program between the two halves of the compiler.
    "a.slang -mono-ir a.mono-ir",
    "a.slang -target hlsl -target metal -mono-ir a.mono-ir",
    "missing.mono-ir -target metal",
    "metal.mono-ir -target hlsl",
    "metal.mono-ir -target metal -profile metallib_3_0",
    "no_target.mono-ir -target metal",
    "bad_word.mono-ir -target metal",
    "bad_type.mono-ir -target metal",
    "no_entry.mono-ir -target metal",
    "metal.mono-ir -target metal -entry other",
    "metal.mono-ir -target metal -entry main -stage vertex",
    "metal.mono-ir -target metal -profile cs_6_0",
    "metal.mono-ir -target metal -DX=1",
    "metal.mono-ir -run-main",
    "metal.mono-ir a.slang -target metal",
    "metal.mono-ir no_entry.mono-ir -target metal",
    "metal.mono-ir -target metal -o a.metal -o b.metal",
    // The other options.
    "a.slang -target hlsl -bogus",
    "a.slang -target hlsl -O9",
    "a.slang -target hlsl -gfoo",
    "a.slang -target hlsl -std 1999",
    "a.slang -target hlsl -file-system bogus",
    "a.slang -target hlsl -line-directive-mode bogus",
    "a.slang -target hlsl -diagnostic-format bogus",
    "a.slang -target hlsl -warnings-disable bogus",
    "a.slang -target hlsl -notes-disable 39999",
    "a.slang -target hlsl -warnings-disable 40011",
    "a.slang -target hlsl -notes-disable 41010",
    "a.slang -target hlsl -notes-disable bogus",
    "a.slang -target hlsl -dump-ast",
    "a.slang -target hlsl -msvc-style-bitfield-packing",
    "a.slang -target hlsl -msvc-style-bitfield-packing -bitfield-packing-rules msvc",
    "a.slang -target hlsl -fvk-b-shift many 0",
    "a.slang -target hlsl -g -obfuscate",
    // The compilers for the targets.
    "a.slang -target hlsl -default-downstream-compiler bogus dxc",
    "a.slang -target hlsl -default-downstream-compiler hlsl bogus",
    "a.slang -target hlsl -skip-spirv-validation -validate-with-downstream-compiler",
    "a.slang -target hlsl -profile sm_5_0 -validate-with-downstream-compiler",
    "a.slang -target hlsl -validate-with-downstream-compiler -dxc-path .",
    "a.slang -target dxil -Xdxc -Vd -Xdxc -Zi",
    "a.slang -target hlsl -Xslang -O0",
    "a.slang -target hlsl -Xdxc",
    "a.slang -target hlsl -Xdxc... -Xfxc... -O",
    "a.slang -target hlsl -X.",
    "a.slang -target hlsl -X -O",
];

/// The exit code is 1 when the command line is wrong, 2 when the program is, and 77 when slag lacks something.
#[test]
fn wrong_command_lines_are_explained() {
    let mono = |code: &str| format!("expanded for metal with {{metal}}\n{code}");
    let files = [
        ("metal.mono-ir", &*mono(&(MONO.to_string() + START))),
        ("no_target.mono-ir", &*(MONO.to_string() + START)),
        (
            "bad_word.mono-ir",
            &*mono(&MONO.replace("%1, int", "%2, int")),
        ),
        (
            "bad_type.mono-ir",
            &*mono(&(MONO.replace("int(7)", "true") + START)),
        ),
        ("no_entry.mono-ir", &*mono(MONO)),
        ("a.slang", SHADER),
        ("two.slang", TWO),
        ("none.slang", "void f() {}\n"),
        ("shapes.slang", SHAPES),
        ("a.vert", "void main() {}\n"),
        ("a.frag", "void main() {}\n"),
        ("a.hlsl", SHADER),
        ("b.hlsl", TWO),
        ("dxc", JUDGE),
    ];
    let dir = folder("command_lines", &files);
    std::fs::set_permissions(dir.join("dxc"), std::fs::Permissions::from_mode(0o755)).unwrap();
    let mut page = String::new();
    for line in LINES {
        let words: Vec<&str> = line.split(' ').collect();
        let done = slagc(&dir, &words);
        // Whoever puts the output into a file must not get half of it.
        // Code that another compiler refuses is whole, and one has to look at it to see why.
        let is_whole = done.code == 0 || line.contains("-validate-with-downstream-compiler");
        assert!(is_whole || done.out.is_empty(), "{line}: {}", done.out);
        page += &format!("$ slagc {line}\n{}exit code {}\n\n", done.err, done.code);
    }
    let expected = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/messages.txt");
    if std::env::var_os("SLAG_BLESS").is_some() {
        std::fs::write(&expected, &page).unwrap();
        return;
    }
    let wanted = std::fs::read_to_string(&expected).unwrap();
    for (i, (a, b)) in page.lines().zip(wanted.lines()).enumerate() {
        assert_eq!(a, b, "line {} of messages.txt", i + 1);
    }
    assert_eq!(page, wanted);
}
