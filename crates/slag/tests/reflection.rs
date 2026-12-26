//! What a host reads about a whole program.

mod common;

use common::*;
use slag::base::List;
use slag::ir::{BindClass, Lang, Platform, Stage};
use slag::layout::{Class, Shift, Size};
use slag::{CodeTarget, EntryRequest, Request, Status, Target};
use std::path::{Path, PathBuf};
use std::{env, fs, process::Command};

fn described(lang: Lang) -> Target {
    let mut t = CodeTarget::new(Platform::new(lang));
    t.only_layout = true;
    Target::Code(t)
}

fn json(request: &Request, source: &str) -> String {
    let answer = session(&[("main.slang", source)]).compile(request);
    assert_eq!(answer.status, Status::Ok, "{}", pages(&answer));
    let found = answer.outputs[0].reflection.as_ref().unwrap();
    found.json().unwrap().as_str().to_string()
}

/// The files next to the shaders are what upstream writes for them.
///
/// With `SLANG_BIN=DIR`, the `slangc` in that folder is asked again, and `UPDATE=1` stores what it says.
#[test]
fn descriptions_are_those_of_upstream() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/reflection");
    let cases = [
        ("rays", Lang::Spirv, "spirv_1_5"),
        ("rays", Lang::Hlsl, "sm_6_0"),
        ("handles", Lang::Spirv, "spirv_1_5"),
        // Without a profile the handles choose one that has heaps.
        ("handles", Lang::Hlsl, ""),
        ("optionals", Lang::Spirv, "spirv_1_5"),
        ("optionals", Lang::Hlsl, "sm_6_0"),
        ("types_without_values", Lang::Spirv, "spirv_1_5"),
        ("types_without_values", Lang::Metal, "metallib_2_4"),
        ("numbers_of_systems", Lang::Spirv, "spirv_1_5"),
        ("numbers_of_systems", Lang::Hlsl, "sm_6_0"),
    ];
    for (shader, lang, profile) in cases {
        let source = folder.join(format!("{shader}.slang"));
        let stored = folder.join(format!("{shader}.{}.json", lang.name()));
        if let Some(bin) = env::var_os("SLANG_BIN") {
            let out = env::temp_dir().join(format!("slag-{}-{shader}.json", std::process::id()));
            Command::new(PathBuf::from(bin).join("slangc"))
                .arg(&source)
                .args(["-target", lang.name()])
                .args(["-profile", profile].iter().filter(|_| !profile.is_empty()))
                .args(["-no-codegen", "-reflection-json"])
                .arg(&out)
                .output()
                .expect("slangc starts");
            let said = fs::read_to_string(&out).unwrap();
            fs::remove_file(&out).ok();
            match env::var_os("UPDATE") {
                Some(_) => fs::write(&stored, said).unwrap(),
                None => assert_eq!(fs::read_to_string(&stored).unwrap(), said),
            }
        }
        let mut target = described(lang);
        if let Target::Code(t) = &mut target {
            let numbers: Vec<u8> = profile.split('_').filter_map(|n| n.parse().ok()).collect();
            t.layout.platform.version = match numbers[..] {
                [major, minor] => (major, minor),
                _ => (0, 0),
            };
        }
        let mut request = request("main.slang");
        request.targets = List::from([target]);
        let ours = json(&request, &fs::read_to_string(source).unwrap());
        let theirs = fs::read_to_string(stored).unwrap();
        let mut lines = ours.lines().zip(theirs.lines()).enumerate();
        assert_eq!(lines.find(|(_, (a, b))| a != b), None, "{shader}");
        assert_eq!(ours.len(), theirs.len(), "{shader}");
    }
}

/// A shader that is a type has a description, but nobody can give code for it yet.
#[test]
fn a_shader_can_be_a_type() {
    let source = "import slang.raytracing.portable;
struct Color { float4 value; }
struct Scene : rt::ITraceContext
{
    typealias AccelerationStructure = rt::AccelerationStructure;
    typealias Motion = rt::NoMotion;
}
struct Beyond : rt::IPayloadContext
{
    typealias TraceContext = Scene;
    typealias Payload = Color;
    typealias Record = void;
}
struct Sky : rt::IMissShader
{
    typealias Context = Beyond;
    static void invoke(rt::MissInput<Beyond> input) { input.payload.value = 1; }
}
Texture2D stars;
";
    let mut request = request("main.slang");
    request.experimental = true;
    request.complete = true;
    request.entries.push(EntryRequest {
        module: 0,
        name: text("Sky"),
        stage: Some(Stage::Miss),
        arguments: List::new(),
    });
    request.targets = List::from([described(Lang::Spirv)]);
    let found = json(&request, source);
    assert!(found.contains("\"name\": \"stars\""), "{found}");
    assert!(found.contains("\"name\": \"Sky\""), "{found}");

    request.targets = List::from([Target::Code(CodeTarget::new(Platform::new(Lang::Spirv)))]);
    let answer = session(&[("main.slang", source)]).compile(&request);
    assert_eq!(codes(&answer), ["S0001"], "{}", pages(&answer));
}

/// Nothing in the description can say on which constant a length depends, so these arrays are like those without a length.
#[test]
fn lengths_that_the_host_sets_are_not_known() {
    let source = |elem: &str, length: &str| {
        format!(
            "[SpecializationConstant] const int COUNT = 4;
struct S {{ int n; {elem} all[{length}]; }};
ParameterBlock<S> c;
Texture2D<float4> images[{length}];
[shader(\"compute\")] [numthreads(1, 1, 1)] void main() {{}}"
        )
    };
    let mut request = request("main.slang");
    request.targets = List::from([described(Lang::Spirv)]);
    let late = json(&request, &source("Texture2D", "COUNT * 2"));
    assert_eq!(late, json(&request, &source("Texture2D", "")));
    // Only the host can say how large a block with such an array is.
    let data = json(&request, &source("float", "COUNT * 2"));
    assert!(data.contains("\"size\": \"unbounded\""), "{data}");
}

/// A host that fills vertex buffers has to know that a long vector takes two locations.
#[test]
fn long_vectors_take_two_locations() {
    let source = r#"[shader("vertex")]
float4 main(double3x2 turn, double3 at, uint64_t2 pair, float4 last) : SV_Position
{ return last + float4(mul(at, turn), pair.x, 1); }"#;
    for lang in [Lang::Spirv, Lang::Hlsl] {
        let mut request = request("main.slang");
        request.targets = List::from([described(lang)]);
        let answer = session(&[("main.slang", source)]).compile(&request);
        let found = answer.outputs[0].reflection.as_ref().unwrap();
        let layouts = &found.reflection.layouts;
        let (_, entry) = layouts.entries.iter().next().unwrap();
        let places = entry.params.iter().map(|p| {
            let count = layouts.types[p.layout].count(Class::Input);
            (p.location().unwrap(), count)
        });
        let expected = [(0, 3), (3, 2), (5, 1), (6, 1)].map(|(at, n)| (at, Size::from(n)));
        assert_eq!(places.collect::<Vec<_>>(), expected);
    }
}

/// Vulkan has no registers, so a shifted one is used when the code uses the descriptor that it has become.
#[test]
fn shifted_registers_are_used_as_descriptors() {
    let source = r#"Texture2D seen : register(t1);
Texture2D spare : register(t2);
ConstantBuffer<float4> tint : register(b0);
RWStructuredBuffer<float4> output : register(u0);
[shader("compute")] [numthreads(1, 1, 1)] void main() { output[0] = seen[uint2(0)] * tint; }"#;
    for lang in [Lang::Spirv, Lang::Glsl, Lang::Wgsl] {
        let mut target = CodeTarget::new(Platform::new(lang));
        for (class, by) in [
            (BindClass::ConstantRegister, 10),
            (BindClass::ResourceRegister, 20),
            (BindClass::UnorderedRegister, 30),
        ] {
            target.layout.shifts.push(Shift {
                class,
                set: None,
                by,
            });
        }
        let mut request = request("main.slang");
        request.targets = List::from([Target::Code(target)]);
        let json = json(&request, source);
        let (_, uses) = json.rsplit_once("\"entryPoints\"").unwrap();
        for (name, kind, index, used) in [
            ("seen", "shaderResource", 21, 1),
            ("spare", "shaderResource", 22, 0),
            ("tint", "constantBuffer", 10, 1),
            ("output", "unorderedAccess", 30, 1),
        ] {
            let binding = format!("{{\"kind\": \"{kind}\", \"index\": {index}, \"used\": {used}}}");
            let (_, said) = uses.split_once(&format!("\"name\": \"{name}\"")).unwrap();
            assert!(
                said.split('\n').take(2).any(|l| l.contains(&binding)),
                "{name}: {uses}"
            );
        }
    }
}
