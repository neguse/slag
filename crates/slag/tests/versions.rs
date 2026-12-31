//! A shader needs the same shader model as HLSL and as DXIL.

use crate::common::*;
use slag::base::List;
use slag::ir::Denormal;
use slag::ir::{Lang, Platform, Stage};
use slag::{Answer, CodeTarget, EntryRequest, Request, Target};
use std::path::Path;

/// The names of the functions that a source marks as shaders, with their stages.
fn shaders(source: &str) -> Vec<(&str, Stage)> {
    let marked = source.split("[shader(\"").skip(1).map(|s| {
        let (stage, mut rest) = s.split_once("\")]").unwrap();
        while let Some(other) = rest.trim_start().strip_prefix('[') {
            rest = other.split_once(']').unwrap().1;
        }
        let head = rest.split_once('(').unwrap().0;
        let name = head.rsplit(|c: char| !c.is_alphanumeric() && c != '_');
        (
            name.into_iter().next().unwrap(),
            Stage::from_name(stage).unwrap(),
        )
    });
    marked.collect()
}

fn compile(source: &str, shader: (&str, Stage), lang: Lang, version: (u8, u8)) -> Answer {
    session(&[("main.slang", source)]).compile(&request_for(source, shader, lang, version))
}

fn request_for(
    source: &str,
    (name, stage): (&str, Stage),
    lang: Lang,
    version: (u8, u8),
) -> Request {
    let mut r = request("main.slang");
    r.entries.push(EntryRequest {
        module: 0,
        name: text(name),
        stage: Some(stage),
        arguments: List::new(),
    });
    let mut platform = Platform::new(lang);
    platform.version = version;
    let mut target = CodeTarget::new(platform);
    target.separate = lang == Lang::Dxil;
    r.targets = List::from([Target::Code(target)]);
    r.experimental = source.contains("import experimental.") || source.contains("import slang.");
    r
}

/// The first shader model, 6.x, in which a shader compiles, found by doing what the messages say.
///
/// Mistakes that start with one of `ignored` do not count.
fn needed(source: &str, shader: (&str, Stage), lang: Lang, ignored: &[&str]) -> u8 {
    let mut minor = 0;
    loop {
        let answer = compile(source, shader, lang, (6, minor));
        let counts = |text: &str| !ignored.iter().any(|i| text.starts_with(i));
        let too_old = answer.messages.iter();
        let too_old = too_old.filter(|m| m.code.to_string() == "E41013" && counts(&m.text));
        let named = too_old.map(|m| {
            let (_, name) = m.help[0].split_once("the profile 'sm_6_").unwrap();
            name.split_once('\'').unwrap().0.parse().unwrap()
        });
        let Some(newest) = named.max() else {
            return minor;
        };
        assert!(newest > minor, "{}", pages(&answer));
        minor = newest;
    }
}

/// Each of them can still be in a program of its own.
#[test]
fn no_shader_model_has_both_nodes_and_cooperative_matrices() {
    let source = r#"
        import experimental.workgraph;
        using namespace linalg;
        typealias Sum = CoopMat<float, MemoryScope.Workgroup, 4, 16, CoopMatMatrixUse.MatrixAccumulator>;
        RWByteAddressBuffer numbers;

        [shader("node")] [NodeLaunch("thread")]
        void starts() { numbers.Store(0, 1); }

        [shader("compute")] [numthreads(32, 1, 1)]
        void sums() { Sum(1).Store<CoopMatMatrixLayout.RowMajor>(numbers, 256, 16); }
    "#;
    for lang in [Lang::Hlsl, Lang::Dxil] {
        for separate in [false, true] {
            let mut target = CodeTarget::new(Platform::new(lang));
            target.separate = separate;
            let mut r = request("main.slang");
            r.targets = List::from([Target::Code(target)]);
            (r.complete, r.experimental) = (true, true);
            let answer = session(&[("main.slang", source)]).compile(&r);
            let made = answer.outputs.first().map_or(0, |o| o.code.len());
            let expected = if separate { 2 } else { 0 };
            assert_eq!(made, expected, "{}: {}", lang.name(), pages(&answer));
        }
    }
}

/// HLSL calculates `half` with 32 bits in the first shader models, and its compiler finds out itself which pixels are helpers.
const ONLY_IN_DXIL: [&str; 2] = ["a type with 16 bits", "IsHelperLane"];

#[test]
fn comparing_with_the_first_level_needs_no_later_shader_model() {
    let source = |level: &str| {
        format!(
            "Texture2D<float> depth; SamplerComparisonState less;
            static const float FIRST = 0;
            [shader(\"fragment\")] float4 main(float2 uv : UV) : SV_Target {{
                return depth.SampleCmpLevel(less, uv, 0.5, {level}, int2(1, 2));
            }}"
        )
    };
    let shader = ("main", Stage::Fragment);
    let needed = |level, lang| needed(&source(level), shader, lang, &[]);
    for lang in [Lang::Hlsl, Lang::Dxil] {
        assert_eq!(needed("0", lang), 0);
        assert_eq!(needed("FIRST", lang), 0);
        assert_eq!(needed("1", lang), 7);
        assert_eq!(needed("uv.x", lang), 7);
    }
    let code = whole(&compile(&source("0"), shader, Lang::Hlsl, (5, 0)));
    let call = "depth_0.SampleCmpLevelZero(less_0, uv_0, 0.5f, ";
    assert!(code.contains(call), "{code}");
    // Such a texture has its sampler in it, which is no operand of its own.
    let with_sampler = "
        Sampler2DShadow depth;
        [shader(\"fragment\")] float4 compare(float2 uv : UV) : SV_Target {
            return depth.SampleCmpLevel(uv, 0.5, 0) + depth.SampleCmpLevel(uv, 0.5, 0, int2(1, 2));
        }";
    for lang in [Lang::Spirv, Lang::Glsl, Lang::Hlsl, Lang::Dxil, Lang::Metal] {
        let shader = ("compare", Stage::Fragment);
        assert_eq!(pages(&compile(with_sampler, shader, lang, (0, 0))), "");
    }
}

#[test]
fn a_profile_from_before_dxil_allows_what_its_first_version_has() {
    let source =
        "[shader(\"fragment\")] float4 main(float2 uv : UV) : SV_Target { return uv.xyxy; }";
    let shader = ("main", Stage::Fragment);
    let code = |version| {
        let a = compile(source, shader, Lang::Dxil, version);
        assert_eq!(pages(&a), "");
        a.outputs[0].code[0].bytes().to_vec()
    };
    assert_eq!(code((5, 1)), code((6, 0)));
    let mut r = request_for(source, shader, Lang::Dxil, (5, 1));
    r.denormals.f32 = Denormal::Flush;
    let said = pages(&session(&[("main.slang", source)]).compile(&r));
    let what =
        "a choice for denormal numbers needs shader model 6.2, but the target allows only 6.0";
    assert!(said.contains(what), "{said}");
}

#[test]
fn both_languages_of_direct3d_need_the_same_shader_model() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/targets");
    let mut tried = 0;
    let mut wrong = Vec::new();
    for file in std::fs::read_dir(folder).unwrap() {
        let path = file.unwrap().path();
        if path.extension().is_none_or(|e| e != "slang") {
            continue;
        }
        let source = std::fs::read_to_string(&path).unwrap();
        let first = source.lines().next().unwrap_or_default();
        if first.starts_with("// targets:") && !(first.contains("hlsl") && first.contains("dxil")) {
            continue;
        }
        for shader in shaders(&source) {
            tried += 1;
            let hlsl = needed(&source, shader, Lang::Hlsl, &[]);
            let dxil = needed(&source, shader, Lang::Dxil, &[]);
            if hlsl == dxil || hlsl == needed(&source, shader, Lang::Dxil, &ONLY_IN_DXIL) {
                continue;
            }
            let name = path.file_name().unwrap().display();
            let shader = shader.0;
            wrong.push(format!(
                "{shader} in {name}: 6.{hlsl} for HLSL, 6.{dxil} for DXIL"
            ));
        }
    }
    assert!(tried > 100, "only {tried} shaders were tried");
    assert!(wrong.is_empty(), "{wrong:#?}");
}
