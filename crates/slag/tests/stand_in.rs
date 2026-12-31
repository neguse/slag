//! What a run in the place of a target promises: the target takes the program, or refuses the run as it refuses the code.
//!
//! The programs write to a buffer.
//! Direct3D 12 and WGSL have no `printf`, so with it they would refuse every program for the same reason, and nothing else would be compared.

use crate::common::*;
use slag::base::{List, Meter};
use slag::interp::Options;
use slag::ir::{Lang, Platform};
use slag::{Answer, CodeTarget, EntryRequest, Inputs, Lines, Profile, Status, Target};

const TARGETS: [Lang; 6] = [
    Lang::Spirv,
    Lang::Glsl,
    Lang::Hlsl,
    Lang::Dxil,
    Lang::Metal,
    Lang::Wgsl,
];
const COUNT: &str = "[SpecializationConstant] const int COUNT = 4;";
const IMAGE: &str = "Texture2D<float> image; SamplerState s;";
const SLOPE: &str = "all[id.y * 8 + id.x] = ddx_fine(v);";
const PLAIN: &str = "all[id.y * 8 + id.x] = v;";

/// A program in which `v` is one more in the thread on the right, and ten more in the one below.
fn program(outside: &str, size: &str, inside: &str) -> String {
    format!(
        "RWStructuredBuffer<float> all;
{outside}
[numthreads({size})] void main(uint3 id : SV_DispatchThreadID) {{
float v = id.x + id.y * 10.0;
{inside}
}}"
    )
}

fn usual(lang: Lang) -> CodeTarget {
    CodeTarget::new(Platform::new(lang))
}

fn asked(source: &str, target: Target) -> Answer {
    let mut request = request_to_run("main.slang");
    request.targets = List::from([target]);
    session(&[("main.slang", source)]).compile(&request)
}

/// Asks for the code of a target, and for a run in its place with the same options.
/// What refuses the first has to refuse the second with the same words. Gives the numbers of all messages, and the answer to the second.
fn both(source: &str, target: &CodeTarget) -> (String, Answer) {
    let code = asked(source, Target::Code(target.clone()));
    let run = asked(source, Target::Interpreter(target.clone()));
    let what = format!("{:?} {source}", target.layout.platform.lang);
    assert_eq!(run.status, code.status, "{what}");
    assert_eq!(pages(&run), pages(&code), "{what}");
    let runs = run.outputs[0].program.is_some();
    assert_eq!(runs, code.status == Status::Ok, "{what}");
    (codes(&code).join(" "), run)
}

/// The number of the diagnostic that ends the run of one group, after the host has decided `COUNT`.
fn fault(answer: &Answer, count: Option<i32>) -> Option<String> {
    let mut inputs = Inputs::new(&answer.outputs[0], 0).unwrap();
    inputs.buffer("all", &[0; 256], 0, None).unwrap();
    if let Some(count) = count {
        inputs.set("COUNT", &count.to_le_bytes()).unwrap();
    }
    let ran = inputs.run([1; 3], &Options::default(), &mut Meter::unlimited());
    let program = answer.outputs[0].program.as_ref().unwrap();
    let page = |f| program.explain(&f)[0].code.to_string();
    ran.err().map(page)
}

/// Whoever tries a shader out in the interpreter must not find out later that the target does not take it.
#[test]
fn a_target_refuses_a_run_in_its_place_as_it_refuses_the_code() {
    let never = "if (id.z > 5) all[0] = ddx_fine(v);";
    let block = "all[id.x] = spirv_asm { result:$$float = OpDPdxFine $v };";
    let level = "all[id.x] = image.Sample(s, float2(0.5));";
    let rows = "[DerivativeGroupLinear]";
    let wide = "RWStructuredBuffer<double> wide;";
    for (outside, size, inside, wanted) in [
        ("", "3, 2, 1", PLAIN, ""),
        ("", "4, 4, 1", SLOPE, "metal E36107, wgsl E36107"),
        (
            "",
            "3, 2, 1",
            SLOPE,
            "spirv E31210, glsl E31210, dxil E31210, metal E36107, wgsl E36107",
        ),
        (
            "",
            "4, 1, 2",
            SLOPE,
            "dxil E31210, metal E36107, wgsl E36107",
        ),
        (
            "",
            "3, 2, 1",
            never,
            "spirv E31210, glsl E31210, dxil E31210, metal E36107, wgsl E36107",
        ),
        (
            "",
            "4, 4, 1",
            block,
            "spirv E36107, glsl S0508, hlsl S0508, dxil S0508, metal S0508, wgsl S0508",
        ),
        (
            IMAGE,
            "3, 2, 1",
            level,
            "spirv E31210, glsl E31210, dxil E31210, wgsl E36107",
        ),
        (
            IMAGE,
            "1, 1, 1",
            level,
            "spirv E31211, glsl E31211, dxil E31211, wgsl E36107",
        ),
        (
            rows,
            "4, 4, 1",
            SLOPE,
            "hlsl E55204, dxil E55204, metal E36107, wgsl E36107",
        ),
        (
            COUNT,
            "4, COUNT, 1",
            PLAIN,
            "hlsl E39019 E55205, dxil E39019 E55205",
        ),
        (wide, "1, 1, 1", "wide[0] = v;", "metal E55200, wgsl E55200"),
        (
            "",
            "4, 4, 1",
            "printf(\"%g\\n\", v);",
            "dxil E55204, wgsl E36107",
        ),
    ] {
        let source = program(outside, size, inside);
        let mut refused = List::new();
        for lang in TARGETS {
            let (codes, run) = both(&source, &usual(lang));
            if run.status != Status::Ok {
                refused.push(format!("{} {codes}", lang.name()));
            }
        }
        assert_eq!(refused.join(", "), wanted, "{source}");
    }
}

/// The host asks for a run with the options that it has for the code, and some of them decide what the target takes.
#[test]
fn the_options_for_the_code_count_for_the_run() {
    let waves = program("", "4, 4, 1", "all[id.x] = WaveActiveSum(v);");
    for (profile, wanted) in [("sm_5_0", "E41013"), ("sm_6_0", "")] {
        let target = CodeTarget {
            profile: Profile::named(profile),
            ..usual(Lang::Hlsl)
        };
        assert_eq!(both(&waves, &target).0, wanted, "{profile}");
    }
    // A debugger can step into every function, so a call stays in the code although nobody needs what it gives.
    let outside = "float slope(float v) { return ddx_fine(v); }";
    let called = program(
        outside,
        "3, 2, 1",
        "float unused = slope(v); all[id.x] = v;",
    );
    for (lines, wanted) in [(Lines::None, ""), (Lines::Full, "E31210")] {
        let target = CodeTarget {
            lines,
            ..usual(Lang::Spirv)
        };
        assert_eq!(both(&called, &target).0, wanted, "{lines:?}");
    }
}

/// A run starts one entry point, so it does not matter that the code for all of them does not fit into one file.
#[test]
fn a_run_needs_no_file_for_all_entry_points() {
    let source = "RWStructuredBuffer<float> all;
[numthreads(1, 1, 1)] void main() { all[0] = 1; }
[numthreads(1, 1, 1)] void other() { all[0] = 2; }";
    let mut request = request_to_run("main.slang");
    request.entries.push(EntryRequest {
        name: text("other"),
        ..request.entries[0].clone()
    });
    let mut ask = |target| {
        request.targets = List::from([target]);
        session(&[("main.slang", source)]).compile(&request).status
    };
    assert_eq!(ask(Target::Code(usual(Lang::Glsl))), Status::Failed);
    assert_eq!(ask(Target::Interpreter(usual(Lang::Glsl))), Status::Ok);
}

/// What a target takes can still end the run, because the interpreter finds nobody to compare a thread with.
#[test]
fn a_run_ends_where_only_the_run_can_tell() {
    // The compiler of HLSL checks the size of a group itself, so slag only warns.
    let (codes, run) = both(&program("", "3, 2, 1", SLOPE), &usual(Lang::Hlsl));
    assert_eq!(codes, "E31210");
    assert_eq!(fault(&run, None).as_deref(), Some("E31210"));
    // The host decides how many threads there are after the target has taken the program.
    let source = program(COUNT, "4, COUNT, 1", SLOPE);
    for lang in [Lang::Spirv, Lang::Glsl] {
        let (codes, run) = both(&source, &usual(lang));
        assert_eq!(codes, "", "{lang:?}");
        assert_eq!(fault(&run, Some(1)).as_deref(), Some("E31210"), "{lang:?}");
        assert_eq!(fault(&run, Some(2)), None, "{lang:?}");
    }
    // The code has no instruction for a value that nobody needs, but the interpreter runs the program as it is written.
    let source = program("", "3, 2, 1", "float unused = ddx_fine(v); all[id.x] = v;");
    for lang in [Lang::Spirv, Lang::Glsl, Lang::Hlsl, Lang::Dxil] {
        let (codes, run) = both(&source, &usual(lang));
        assert_eq!(codes, "", "{lang:?}");
        assert_eq!(fault(&run, None).as_deref(), Some("E31210"), "{lang:?}");
    }
}

/// The verdict of the target is kept between the calls, and belongs to one output of the request.
#[test]
fn a_run_in_pieces_and_beside_other_targets_gives_the_same_answer() {
    let outside = "float kind() { __target_switch { case spirv: return 1; case metal: return 2; default: return 3; } }";
    for (size, inside) in [
        ("4, 4, 1", "all[id.x] = kind() * sin(v);"),
        ("3, 2, 1", "all[id.x] = kind() * ddx_fine(v);"),
    ] {
        let source = program(outside, size, inside);
        let mut request = request_to_run("main.slang");
        request.targets = TARGETS.map(|l| Target::Interpreter(usual(l)))[..].into();
        let files = [("main.slang", &source)];
        let all = session(&files).compile(&request);
        for (target, output) in request.targets.iter().zip(&all.outputs) {
            assert_eq!(output.status, asked(&source, target.clone()).status);
        }
        for work in [1, 1000] {
            let (pieces, calls) = in_pieces(&mut session(&files), &request, work);
            assert!(calls > 1);
            assert_same(&pieces, &all, size);
        }
    }
}
