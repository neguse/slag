//! `-mono-ir` writes the program between the two halves of the compiler, and `slagc` goes on from such a file.

use crate::common::{Done, folder, slagc};
use std::path::Path;

const SHADER: &str = "interface IShape { float area(); }
struct Square : IShape { float side; float area() { return side * side; } }
struct Light { float3 color; float power; };
ConstantBuffer<Light> light;
Texture2D<float4> image;
SamplerState smooth;
float total<T : IShape>(T shape) { return shape.area() * light.power; }
[shader(\"vertex\")] float4 vs(float3 at : POSITION) : SV_Position { return float4(at, 1); }
[shader(\"fragment\")] float4 fs(float2 uv : TEXCOORD) : SV_Target
{
    Square q = { uv.x };
    return image.Sample(smooth, uv) * total(q);
}
";
const TARGETS: [&str; 6] = ["spirv", "metal", "wgsl", "hlsl", "glsl", "dxil"];

fn run(dir: &Path, line: &str) -> Done {
    let words: Vec<&str> = line.split_whitespace().collect();
    slagc(&dir.to_path_buf(), &words)
}

fn read(dir: &Path, name: &str) -> Vec<u8> {
    std::fs::read(dir.join(name)).expect(name)
}

/// The file has no lines of the source, so the code cannot name them either.
const PLAIN: &str = "-line-directive-mode none";

#[test]
fn the_back_half_goes_on_from_the_file() {
    let dir = folder("mono", &[("a.slang", SHADER)]);
    for target in TARGETS {
        let entry = "-entry fs -stage fragment";
        let first = run(
            &dir,
            &format!(
                "a.slang {entry} -target {target} {PLAIN} -o {target}.1 -reflection-json {target}.1.json -mono-ir {target}.mono-ir"
            ),
        );
        assert_eq!((first.code, &*first.err), (0, ""), "{target}");
        let text = String::from_utf8(read(&dir, &format!("{target}.mono-ir"))).unwrap();
        assert!(
            text.starts_with(&format!("expanded for {target} ")),
            "{text}"
        );
        // The generic function has its argument, and the names are those of the source.
        assert!(
            text.contains("fn total(%0/shape: $Square) -> float {"),
            "{text}"
        );
        let second = run(
            &dir,
            &format!(
                "{target}.mono-ir {entry} -target {target} {PLAIN} -o {target}.2 -reflection-json {target}.2.json -mono-ir {target}.again"
            ),
        );
        assert_eq!((second.code, &*second.err), (0, ""), "{target}");
        for (a, b) in [("1", "2"), ("1.json", "2.json"), ("mono-ir", "again")] {
            let [a, b] = [a, b].map(|ending| read(&dir, &format!("{target}.{ending}")));
            assert!(a == b, "{target}");
        }
    }
}

#[test]
fn a_program_can_be_changed_by_hand() {
    let dir = folder("mono_by_hand", &[("a.slang", SHADER)]);
    let text = run(
        &dir,
        "a.slang -entry fs -stage fragment -target metal -o a.metal -mono-ir -",
    );
    assert_eq!(text.code, 0, "{}", text.err);
    let changed = text.out.replace("mul %1, %5 : float", "add %1, %5 : float");
    assert_ne!(changed, text.out);
    std::fs::write(dir.join("b.txt"), changed).unwrap();
    let done = run(&dir, "-lang mono-ir b.txt -target metal");
    assert_eq!(done.code, 0, "{}", done.err);
    assert!(done.out.contains(" + "), "{}", done.out);
}

#[test]
fn several_entry_points_can_go_into_several_files() {
    let dir = folder("mono_several", &[("a.slang", SHADER)]);
    let both = "-entry vs -stage vertex -entry fs -stage fragment";
    let first = run(
        &dir,
        &format!("a.slang {both} -target glsl {PLAIN} -o a.1 -o b.1 -mono-ir a.mono-ir"),
    );
    assert_eq!(first.code, 0, "{}", first.err);
    let second = run(
        &dir,
        &format!("a.mono-ir {both} -target glsl {PLAIN} -o a.2 -o b.2"),
    );
    assert_eq!(second.code, 0, "{}", second.err);
    assert!(read(&dir, "a.1") == read(&dir, "a.2") && read(&dir, "b.1") == read(&dir, "b.2"));
}

/// This is where somebody needs it most.
#[test]
fn the_file_is_there_when_only_the_back_half_refuses_the_program() {
    let source = "struct Part { RWStructuredBuffer<float> list; };
ParameterBlock<Array<Part, 2>> parts;
RWStructuredBuffer<float> all;
[shader(\"compute\")] [numthreads(1, 1, 1)] void main(uint3 id : SV_DispatchThreadID) { all[0] = parts[id.x].list[0]; }
";
    let dir = folder("mono_refused", &[("a.slang", source)]);
    let first = run(&dir, "a.slang -target wgsl -mono-ir a.mono-ir");
    assert_eq!(first.code, 2, "{}", first.err);
    let second = run(&dir, "a.mono-ir -target wgsl");
    assert_eq!(second.code, 2);
    let what = |err: &str| err.lines().next().unwrap().to_string();
    assert_eq!(what(&first.err), what(&second.err));
    // The front half says what is wrong only once, so there must be no file without it.
    let dir = folder("mono_wrong", &[("a.slang", "void f() { int a = b; }\n")]);
    let done = run(&dir, "a.slang -target wgsl -mono-ir a.mono-ir");
    assert_eq!(done.code, 2);
    assert!(!dir.join("a.mono-ir").exists());
}
