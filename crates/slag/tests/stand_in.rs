//! What a run in the place of a target promises: the target takes the program, or refuses the run as it refuses the code.
//!
//! The programs write to a buffer.
//! Direct3D 12 and WGSL have no `printf`, so with it they would refuse every program for the same reason, and nothing else would be compared.

use crate::common::*;
use slag::base::{List, Meter};
use slag::interp::{Event, Image, Options};
use slag::ir::{Cap, Format, Lang, Platform, Rules, TexShape};
use slag::{Answer, CodeTarget, EntryRequest, Inputs, Lines, Profile, Status, Target};
use slag_layout::Shape;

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

/// A target whose code may need this version at most.
fn with_version(lang: Lang, version: (u8, u8)) -> CodeTarget {
    CodeTarget::new(Platform {
        version,
        ..Platform::new(lang)
    })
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

/// What one group writes into `all`, or the number of the diagnostic that ends its run.
fn written(answer: &Answer, set: impl Fn(&mut Inputs)) -> Result<List<f32>, String> {
    written_by(answer, 0, set)
}

/// The same for one of several entry points.
fn written_by(answer: &Answer, entry: u32, set: impl Fn(&mut Inputs)) -> Result<List<f32>, String> {
    let mut inputs = Inputs::new(&answer.outputs[0], entry).unwrap();
    let all = inputs.buffer("all", &[0; 256], 0, None).unwrap().handle;
    set(&mut inputs);
    if let Err(f) = inputs.run([1; 3], &Options::default(), &mut Meter::unlimited()) {
        let program = answer.outputs[0].program.as_ref().unwrap();
        return Err(program.explain(&f)[0].code.to_string());
    }
    let bytes = &inputs.host.buffer(all).unwrap().bytes;
    let number = |b: &[u8]| f32::from_le_bytes(b.try_into().unwrap());
    Ok(bytes.chunks(4).map(number).collect())
}

/// The number of the diagnostic that ends the run of one group, after the host has decided `COUNT`.
fn fault(answer: &Answer, count: Option<i32>) -> Option<String> {
    let ran = written(answer, |inputs| {
        if let Some(count) = count {
            inputs.set("COUNT", &count.to_le_bytes()).unwrap();
        }
    });
    ran.err()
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

/// A host that asks only for the places of the parameters gets no code, but a run in the place of the target needs its verdict all the same.
#[test]
fn a_run_without_code_is_judged_too() {
    let target = CodeTarget {
        only_layout: true,
        ..usual(Lang::Spirv)
    };
    let refused = program("", "3, 2, 1", SLOPE);
    let code = asked(&refused, Target::Code(target.clone()));
    assert_eq!(code.status, Status::Ok);
    let run = asked(&refused, Target::Interpreter(target.clone()));
    assert_eq!(codes(&run), ["E31210"]);
    let taken = program("", "4, 4, 1", PLAIN);
    let run = asked(&taken, Target::Interpreter(target));
    assert_eq!(written(&run, |_| ()).unwrap()[..3], [0.0, 1.0, 2.0]);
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
    // So no target has divided the group into quads, and six threads in a row are not enough for two fours.
    let source = program("", "3, 2, 1", "float unused = ddx_fine(v); all[id.x] = v;");
    for lang in [Lang::Spirv, Lang::Glsl, Lang::Hlsl, Lang::Dxil] {
        let (codes, run) = both(&source, &usual(lang));
        assert_eq!(codes, "", "{lang:?}");
        assert_eq!(fault(&run, None).as_deref(), Some("E31211"), "{lang:?}");
    }
}

/// A program in which each thread writes the numbers of the threads beside, below and across from it in its quad.
/// The fourth number is 1 when the lanes of these are the ones that a quad has, however the program asks for its lane.
fn quads(size: [u32; 3], attribute: &str, beside: &str) -> String {
    let [x, y, z] = size;
    format!(
        "RWStructuredBuffer<float4> all;
{attribute} [numthreads({x}, {y}, {z})] void main(uint i : SV_GroupIndex, uint lane : SV_WaveLaneIndex) {{
{beside}
uint3 seen = uint3(QuadReadAcrossX(i), QuadReadAcrossY(i), QuadReadAcrossDiagonal(i));
uint3 lanes = uint3(WaveReadLaneAt(i, lane ^ 1), WaveReadLaneAt(i, lane ^ 2), WaveReadLaneAt(i, lane ^ 3));
all[i] = float4(seen, any(seen != lanes) || lane != WaveGetLaneIndex() ? 0 : 1);
}}"
    )
}

/// What the program writes in a group of 16 threads where the thread below is `below` further.
fn seen_with(below: u32) -> List<f32> {
    let of = |i: u32| [i ^ 1, i ^ below, i ^ below ^ 1, 1].map(|n| n as f32);
    (0..16).flat_map(of).collect()
}

/// The code of the target decides who is in a quad, and only what is left in the code counts.
///
/// SwiftShader, MoltenVK and the GPUs of Apple compare these threads in a group of 4 by 4.
#[test]
fn a_thread_reads_from_the_quad_that_the_code_forms() {
    let slope = "if (ddx_fine(float(i)) > 100) return;";
    let idle = "float unused = ddx_fine(float(i));";
    let (rows, squares) = ("[DerivativeGroupLinear]", "[DerivativeGroupQuad]");
    let (fours, slopes) = (Err("E55204"), Err("E36107"));
    // The thread below is two further where four threads in a row are a quad, and four further where two rows share it.
    for (attribute, beside, [vulkan, direct3d, metal, wgsl]) in [
        ("", "", [Ok(2), Ok(2), Ok(2), Ok(2)]),
        ("", slope, [Ok(4), Ok(4), slopes, slopes]),
        ("", idle, [Ok(2), Ok(2), slopes, slopes]),
        (rows, "", [Ok(2), fours, Ok(2), fours]),
        (rows, idle, [Ok(2), fours, slopes, slopes]),
        (squares, "", [Ok(4), Ok(4), fours, fours]),
    ] {
        let source = quads([4, 4, 1], attribute, beside);
        for lang in TARGETS {
            let wanted = match lang {
                Lang::Metal => metal,
                Lang::Wgsl => wgsl,
                _ if lang.is_d3d() => direct3d,
                _ => vulkan,
            };
            let (codes, run) = both(&source, &usual(lang));
            match wanted {
                Ok(below) => {
                    let seen = written(&run, |_| ());
                    assert_eq!(seen, Ok(seen_with(below)), "{lang:?} {source}");
                }
                Err(code) => assert_eq!(codes, code, "{lang:?} {source}"),
            }
        }
    }
}

/// Nobody can see quads in which no thread is compared, so they must not change who has which lane, or who comes first.
/// Tests of upstream expect these lanes from devices, for groups of these sizes.
///
/// Only the code of Vulkan and OpenGL has words for how a group is divided, and there the words alone divide it.
/// Elsewhere the driver never learns what the source says.
#[test]
fn threads_that_are_not_compared_follow_each_other() {
    let (rows, squares) = ("[DerivativeGroupLinear]", "[DerivativeGroupQuad]");
    let lane = "all[i] = WaveGetLaneIndex() + (WaveIsFirstLane() ? 100 : 0);";
    let turn =
        "uint before = count[0].add(1); all[i] = before % 32 + (before % 32 == 0 ? 100 : 0);";
    let in_order = |count: u32| -> List<f32> {
        let of = |i: u32| (i % 32 + if i.is_multiple_of(32) { 100 } else { 0 }) as f32;
        (0..count).map(of).collect()
    };
    for (size, count) in [("8, 8, 1", 64), ("4, 4, 2", 32)] {
        for (attribute, inside) in [
            ("", lane),
            ("", turn),
            (rows, lane),
            (squares, lane),
            (squares, turn),
        ] {
            let source = format!(
                "RWStructuredBuffer<float> all; RWStructuredBuffer<Atomic<uint>> count;
{attribute} [numthreads({size})] void main(uint i : SV_GroupIndex) {{ {inside} }}"
            );
            for lang in Lang::ALL {
                let run = match lang {
                    Lang::Interp => asked(&source, Target::Interpreter(usual(lang))),
                    _ => both(&source, &usual(lang)).1,
                };
                // Not every program has the second buffer.
                let count_from_zero =
                    |inputs: &mut Inputs| drop(inputs.buffer("count", &[0; 4], 0, None));
                let seen = written(&run, count_from_zero).unwrap();
                let has_words = matches!(lang, Lang::Spirv | Lang::Glsl | Lang::Interp);
                let is_divided = has_words && attribute == squares;
                let is_in_order = seen[..count as usize] == in_order(count)[..];
                assert_eq!(is_in_order, !is_divided, "{lang:?} {source}");
            }
        }
    }
}

/// Quads by the shape of the group are there for derivatives. Without one, a quad has four threads in a row on every target.
/// The interpreter in nobody's place counts the derivatives of the program itself, also those that nobody needs.
#[test]
fn only_a_derivative_divides_a_group_by_its_shape() {
    let slope = "if (ddx_fine(float(i)) > 100) return;";
    let idle = "float unused = ddx_fine(float(i));";
    for (size, by_shape) in [
        ([4, 4, 1], Some(4)),
        ([8, 2, 1], Some(8)),
        ([2, 8, 1], Some(2)),
        ([16, 1, 1], Some(2)),
        // Some targets have no fours for a derivative in these.
        ([1, 16, 1], None),
        ([4, 1, 4], None),
        ([1, 4, 4], None),
    ] {
        for lang in Lang::ALL {
            let has_slopes = !matches!(lang, Lang::Metal | Lang::Wgsl);
            let mut wanted = List::from([("", 2)]);
            if let Some(by_shape) = by_shape.filter(|_| has_slopes) {
                let of_idle = if lang == Lang::Interp { by_shape } else { 2 };
                wanted.extend([(slope, by_shape), (idle, of_idle)]);
            }
            for (beside, below) in wanted {
                let source = quads(size, "", beside);
                let run = asked(&source, Target::Interpreter(usual(lang)));
                let seen = written(&run, |_| ());
                assert_eq!(seen, Ok(seen_with(below)), "{lang:?} {source}");
            }
        }
    }
}

/// Direct3D looks at the shape of a group from shader model 6.6 on, although nothing in the program asks for it.
/// Before that, any four threads can form a quad.
#[test]
fn the_shader_model_of_the_code_decides_who_is_in_a_quad() {
    // Only shader model 6.6 and later have this attribute.
    let newer = "[WaveSize(4)]";
    for (lang, version, attribute, is_by_shape) in [
        // The oldest shader model that is enough is 6.0 for the first program, and 6.6 for the second.
        (Lang::Dxil, (0, 0), "", false),
        (Lang::Dxil, (0, 0), newer, true),
        (Lang::Dxil, (6, 5), "", false),
        (Lang::Dxil, (6, 6), "", true),
        (Lang::Dxil, (6, 8), newer, true),
        (Lang::Hlsl, (6, 5), "", false),
        (Lang::Hlsl, (6, 6), "", true),
        (Lang::Hlsl, (6, 8), newer, true),
        // The text does not say for which shader model it is, and neither does the host.
        (Lang::Hlsl, (0, 0), "", false),
        (Lang::Hlsl, (0, 0), newer, false),
    ] {
        for (size, below) in [
            ([4, 4, 1], 4),
            ([8, 2, 1], 8),
            ([2, 4, 2], 2),
            ([16, 1, 1], 2),
            // One row for each plane has no quads, and neither has one column.
            ([4, 1, 4], 2),
            ([1, 16, 1], 2),
        ] {
            let source = quads(size, attribute, "");
            let (codes, run) = both(&source, &with_version(lang, version));
            assert_eq!(codes, "", "{lang:?} {version:?} {source}");
            let wanted = seen_with(if is_by_shape { below } else { 2 });
            let seen = written(&run, |_| ());
            assert_eq!(seen, Ok(wanted), "{lang:?} {version:?} {source}");
        }
    }
}

/// The code has no instruction for a derivative that nobody needs, so Direct3D also takes a group that has no quads.
/// The interpreter still runs the derivative, and must not end there because of the shape.
#[test]
fn a_shape_without_quads_does_not_end_a_run_for_newer_shader_models() {
    let idle = "float unused = ddx_fine(float(i));";
    for lang in [Lang::Hlsl, Lang::Dxil] {
        for (size, below) in [([4, 4, 1], 4), ([1, 16, 1], 2)] {
            let source = quads(size, "", idle);
            let (codes, run) = both(&source, &with_version(lang, (6, 6)));
            assert_eq!(codes, "", "{lang:?} {source}");
            assert_eq!(
                written(&run, |_| ()),
                Ok(seen_with(below)),
                "{lang:?} {source}"
            );
        }
    }
}

/// Nothing in such code needs a derivative, so every target takes it, and the threads that are left over make a smaller quad.
/// Only what a thread asks of one that does not exist is up to the device.
#[test]
fn a_group_that_cannot_be_divided_still_has_quads() {
    for (size, inside, wanted, events) in [
        ("1, 1, 1", "QuadAny(v == 0) ? 1 : 2", &[1.0][..], 0),
        ("3, 1, 1", "QuadAny(v == 0) ? 1 : 2", &[1.0; 3], 0),
        ("3, 1, 1", "QuadAll(v == 0) ? 1 : 2", &[2.0; 3], 0),
        ("1, 1, 1", "QuadReadLaneAt(v + 5, 0)", &[5.0], 0),
        ("3, 1, 1", "QuadReadLaneAt(v + 5, 0)", &[5.0; 3], 0),
        ("3, 1, 1", "QuadReadAcrossX(v)", &[1.0, 0.0, 2.0], 1),
        // Two rows of three are one quad and two threads that have nobody below them.
        (
            "3, 2, 1",
            "QuadReadAcrossY(v)",
            &[2.0, 10.0, 0.0, 1.0, 11.0, 12.0],
            2,
        ),
    ] {
        let source = program("", size, &format!("all[id.y * 3 + id.x] = {inside};"));
        // The later shader models of Direct3D want to divide the group by its shape, but do not refuse it.
        let later = [Lang::Hlsl, Lang::Dxil].map(|lang| with_version(lang, (6, 7)));
        for target in Lang::ALL.into_iter().map(usual).chain(later) {
            let lang = target.layout.platform.lang;
            // WGSL has only the functions that read across.
            if lang == Lang::Wgsl && !inside.contains("Across") {
                continue;
            }
            let run = match lang {
                Lang::Interp => asked(&source, Target::Interpreter(target)),
                _ => both(&source, &target).1,
            };
            let seen = written(&run, |_| ()).unwrap();
            assert_eq!(seen[..wanted.len()], *wanted, "{lang:?} {source}");
            let mut inputs = Inputs::new(&run.outputs[0], 0).unwrap();
            inputs.buffer("all", &[0; 256], 0, None).unwrap();
            let report = inputs.run([1; 3], &Options::default(), &mut Meter::unlimited());
            let times = report.unwrap().times(Event::Undefined);
            assert_eq!(times, events, "{lang:?} {source}");
        }
    }
}

/// Checks how many threads further the thread below is in each entry point of one request.
///
/// Each has a group of 4 by 4 threads, and the attribute and the first statement that are given for it.
fn below_in_each<const N: usize>(target: CodeTarget, entries: [(&str, &str); N], wanted: [u32; N]) {
    let what = format!("{:?} {}", target.layout.platform.lang, target.library);
    let mut source = String::from("RWStructuredBuffer<float4> all;");
    let mut request = request_to_run("main.slang");
    let entry = request.entries.pop().unwrap();
    for (k, (attribute, beside)) in entries.into_iter().enumerate() {
        let name = format!("main{k}");
        let one = quads([4, 4, 1], attribute, beside);
        source += &one.split_once(';').unwrap().1.replace("main", &name);
        let name = text(&name);
        request.entries.push(EntryRequest {
            name,
            ..entry.clone()
        });
    }
    request.targets = List::from([Target::Interpreter(target)]);
    let answer = session(&[("main.slang", &source)]).compile(&request);
    for (k, below) in wanted.into_iter().enumerate() {
        let seen = written_by(&answer, k as u32, |_| ());
        assert_eq!(seen, Ok(seen_with(below)), "{what} {k}");
    }
}

/// A request can have many entry points, and the code divides the group of each in its own way.
#[test]
fn each_entry_point_has_the_quads_of_its_code() {
    let slope = "if (ddx_fine(float(i)) > 100) return;";
    let entries = [("", ""), ("", ""), ("", slope)];
    below_in_each(usual(Lang::Spirv), entries, [2, 2, 4]);
}

/// A library of Direct3D is one code, so what one entry point needs decides the shader model for the others too.
#[test]
fn the_entry_points_of_a_library_share_its_shader_model() {
    let entries = [("", ""), ("[WaveSize(4)]", "")];
    for (library, wanted) in [(false, [2, 4]), (true, [4, 4])] {
        let target = CodeTarget {
            library,
            ..usual(Lang::Dxil)
        };
        below_in_each(target, entries, wanted);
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

/// A program that writes one number.
fn shows(outside: &str, params: &str, value: &str) -> String {
    format!(
        "RWStructuredBuffer<float> all;
{outside}
[numthreads(1, 1, 1)] void main(uint3 id : SV_GroupID{params}) {{ all[0] = {value}; }}"
    )
}

/// The byte at which the reflection of an answer has a field of a parameter.
fn told(answer: &Answer, param: &str, field: &str) -> u64 {
    let known = answer.outputs[0].reflection.as_ref().unwrap();
    let (r, names) = (&known.reflection, &known.names);
    let is = |name: Option<_>, wanted: &str| name.is_some_and(|n| names.get(n) == wanted);
    let mut globals = r.globals.iter();
    let (g, _) = globals.find(|(_, d)| is(d.name, param)).unwrap();
    let mut layout = r.layouts.globals[g].layout;
    loop {
        layout = match &r.layouts.types[r.layouts.in_bytes(layout)].shape {
            Shape::Container { contents, .. } => contents.layout,
            Shape::Buffer { elem } => *elem,
            Shape::Struct(fields) => {
                let mut fields = fields.iter();
                let found = fields.find(|f| match f.var {
                    slag_layout::Var::Field(s, i) => {
                        is(r.structs[s].fields[i as usize].name, field)
                    }
                    _ => false,
                });
                return found.unwrap().bytes().finite().unwrap();
            }
            _ => panic!("{param} has no fields"),
        };
    }
}

/// Bytes in which the number at each place says where it is.
fn ruler() -> Vec<u8> {
    (0..64)
        .flat_map(|n| (n as f32 * 4.0).to_le_bytes())
        .collect()
}

/// The host writes the bytes that it would upload for the code. The reflection of the run says the same places as that of the code, and the program reads there.
#[test]
fn shared_memory_lies_where_the_code_finds_it() {
    let push = "[[vk::push_constant]] ConstantBuffer<S> p;";
    let c_layout = |t: &mut CodeTarget| {
        t.layout.platform.constant_rules = Some(Rules::C);
        t.layout.platform.storage_rules = Some(Rules::C);
    };
    let plain = |_: &mut CodeTarget| {};
    type Change<'a> = &'a dyn Fn(&mut CodeTarget);
    let cases: [(&str, &str, Change); 10] = [
        (
            "struct S { float a; float3 e; };",
            "ConstantBuffer<S> p;",
            &plain,
        ),
        (
            "struct S { Texture2D<float> t; float a; float e; };",
            "ConstantBuffer<S> p;",
            &plain,
        ),
        (
            "struct S { StructuredBuffer<float> b[3]; float2 a; float e; };",
            "ParameterBlock<S> p;",
            &plain,
        ),
        ("struct S { float a[2]; float e; };", push, &plain),
        (
            "struct S { [[vk::offset(0)]] float a; [[vk::offset(32)]] float e; };",
            "ConstantBuffer<S> p;",
            &plain,
        ),
        (
            "struct S { float a[2]; float e; };",
            "ConstantBuffer<S, ScalarDataLayout> p;",
            &plain,
        ),
        (
            "struct S { float a; float3 e; };",
            "StructuredBuffer<S, Std140DataLayout> p;",
            &plain,
        ),
        (
            "struct S { float a; float3 e; };",
            "StructuredBuffer<S> p;",
            &c_layout,
        ),
        (
            "struct S { float a[sizeof(StructuredBuffer<float>)]; float e; };",
            "StructuredBuffer<S> p;",
            &plain,
        ),
        (
            "struct S { bool a; bool b; float e; };",
            "StructuredBuffer<S> p;",
            &plain,
        ),
    ];
    for lang in TARGETS {
        for (s, p, change) in &cases {
            let read = match p.contains("Structured") {
                true => "p[0].e",
                false => "p.e",
            };
            let is_wide = s.contains("float3 e");
            let read = if is_wide {
                format!("{read}.x")
            } else {
                read.into()
            };
            let source = shows(&format!("{s} {p}"), "", &read);
            let mut target = usual(lang);
            change(&mut target);
            let what = format!("{lang:?} {s} {p}");
            let code = asked(&source, Target::Code(target.clone()));
            let run = asked(&source, Target::Interpreter(target));
            assert_eq!(run.status, code.status, "{what} {:?}", pages(&run));
            if code.status != Status::Ok {
                continue;
            }
            let place = told(&code, "p", "e");
            assert_eq!(told(&run, "p", "e"), place, "{what}");
            let read = written(&run, |inputs| {
                inputs.buffer("p", &ruler(), 0, None).unwrap();
            });
            assert_eq!(read.unwrap()[0], place as f32, "{what}");
        }
    }
}

/// The host writes each value of these where the reflection says, so the same reflection means the same bytes, and the program has to read what was written.
#[test]
fn parameters_of_the_entry_point_lie_where_the_code_finds_them() {
    let s = "struct S { float a[2]; float3 b; float e; };";
    let value = "p.a[1] + p.b.z + p.e";
    // The two options are independent of each other for Khronos, and only a library user can set just this one.
    for storage in [None, Some(Rules::C), Some(Rules::Scalar)] {
        for param in ["uniform S p", "uniform ConstantBuffer<S> p"] {
            let source = shows(s, &format!(", {param}"), value);
            for lang in TARGETS {
                let mut target = usual(lang);
                target.layout.platform.storage_rules = storage;
                let what = format!("{lang:?} {storage:?} {param}");
                let code = asked(&source, Target::Code(target.clone()));
                let run = asked(&source, Target::Interpreter(target));
                assert_eq!(run.status, code.status, "{what} {:?}", pages(&run));
                if code.status != Status::Ok {
                    continue;
                }
                let json = |a: &Answer| {
                    let mut known = a.outputs[0].reflection.clone().unwrap();
                    // Only code can say which parameters it uses, and that moves none of them.
                    known
                        .reflection
                        .entries
                        .iter_mut()
                        .for_each(|(_, e)| e.used = None);
                    known.json().unwrap()
                };
                assert_eq!(json(&run).as_str(), json(&code).as_str(), "{what}");
                let read = written(&run, |inputs| {
                    for (path, n) in [("p.a[1]", 1.0f32), ("p.b[2]", 20.0), ("p.e", 300.0)] {
                        inputs.set(path, &n.to_le_bytes()).unwrap();
                    }
                });
                assert_eq!(read.unwrap()[0], 321.0, "{what}");
            }
        }
    }
}

/// Raw buffers have no reflection, so the places are those that the code has in its text.
#[test]
fn raw_buffers_lie_as_the_options_for_the_code_say() {
    let struct_ = "struct B { bool a; float3 e; }; ByteAddressBuffer p;";
    let source = shows(struct_, "", "p.Load<B>(0).e.x");
    for (rules, place) in [
        (None, 4.0),
        (Some(Rules::Std430), 16.0),
        (Some(Rules::C), 4.0),
    ] {
        let mut target = usual(Lang::Spirv);
        target.layout.platform.storage_rules = rules;
        let run = asked(&source, Target::Interpreter(target));
        let read = written(&run, |inputs| {
            inputs.buffer("p", &ruler(), 0, None).unwrap();
        });
        assert_eq!(read.unwrap()[0], place, "{rules:?}");
    }
}

/// A handle is the resource itself on Metal, one number with `spvBindlessTextureNV`, and two numbers elsewhere.
/// Raw buffers have no reflection, so the places are those that the code has in its text.
#[test]
fn what_follows_a_handle_lies_where_the_code_finds_it() {
    let texture = ("Texture2D<float>.Handle", "h.Load(int3(0, 0, 0))");
    let buffer = ("StructuredBuffer<float>.Handle", "h[0]");
    let pair = ("Sampler2D<float>.Handle", "h.Load(int3(0, 0, 0))");
    let itself = ("StructuredBuffer<float>", "h[0]");
    let (items, raw) = ("StructuredBuffer<B> p;", "ByteAddressBuffer p;");
    for (lang, capability, (ty, used), kind, handle, place) in [
        (Lang::Metal, "", texture, items, 8, 16),
        (Lang::Metal, "", texture, raw, 8, 16),
        (Lang::Metal, "", buffer, items, 8, 16),
        (Lang::Metal, "", buffer, raw, 8, 16),
        (Lang::Metal, "", pair, items, 8, 24),
        (Lang::Metal, "", pair, raw, 8, 24),
        (Lang::Metal, "", itself, items, 8, 16),
        (Lang::Metal, "", itself, raw, 8, 16),
        (Lang::Spirv, "spvBindlessTextureNV", texture, items, 8, 16),
        (Lang::Spirv, "spvBindlessTextureNV", texture, raw, 8, 16),
        (Lang::Spirv, "spvBindlessTextureNV", buffer, raw, 4, 12),
        (Lang::Spirv, "", texture, items, 8, 16),
        (Lang::Spirv, "", texture, raw, 4, 12),
        (Lang::Glsl, "", texture, raw, 4, 12),
    ] {
        let what = format!("{lang:?} {capability} {ty} {kind}");
        let element = if kind == raw { "p.Load<B>(0)" } else { "p[0]" };
        let outside = format!("struct B {{ float a; {ty} h; float e; }}; {kind}");
        let value = format!("{element}.e + {element}.{used}");
        let mut target = usual(lang);
        target.capabilities = Cap::find(capability).into_iter().collect();
        let (said, run) = both(&shows(&outside, "", &value), &target);
        assert_eq!(run.status, Status::Ok, "{what} {said}");
        let read = written(&run, |inputs| {
            let found = match used.starts_with("h[") {
                true => inputs.host.add_buffer(&1000.0f32.to_le_bytes()),
                false => inputs.host.add_image(texel(1000.0)),
            };
            let mut bytes = ruler();
            bytes[handle..handle + 8].copy_from_slice(&found.0.to_le_bytes());
            inputs.buffer("p", &bytes, 0, None).unwrap();
        });
        assert_eq!(read.unwrap()[0], 1000.0 + place as f32, "{what}");
    }
}

/// One number has its high half first in the order, and two numbers begin with the low one.
#[test]
fn handles_are_ordered_as_in_the_code() {
    let handle = "Texture2D<float>.Handle";
    let less = format!("{handle}(uint2(2, 1)) < {handle}(uint2(1, 2)) ? 1.0 : 0.0");
    let native = "usesNativeSpirvDescriptorHandle<Texture2D<float>>() ? 10.0 : 0.0";
    for (capability, wanted) in [("", 0.0), ("spvBindlessTextureNV", 11.0)] {
        let mut target = usual(Lang::Spirv);
        target.capabilities = Cap::find(capability).into_iter().collect();
        let (said, run) = both(&shows("", "", &format!("({less}) + ({native})")), &target);
        assert_eq!(said, "");
        assert_eq!(written(&run, |_| ()).unwrap()[0], wanted, "{capability}");
    }
}

/// No parameter leads to a pointer that comes from a number, so no reflection says what is behind it.
/// SPIR-V states these places in its decorations, and the padding that C puts behind `Inner` tells the rules apart.
#[test]
fn pointers_from_numbers_lead_to_the_places_of_the_code() {
    let outside = "struct Inner { bool a; uint64_t b; float3 c; };
struct Item { Inner inner; float e; };
StructuredBuffer<uint64_t> addresses;";
    let source = shows(outside, "", "((Item*)addresses[0])->e");
    for (rules, place) in [(None, 28.0), (Some(Rules::C), 32.0)] {
        let mut target = usual(Lang::Spirv);
        target.layout.platform.storage_rules = rules;
        let run = asked(&source, Target::Interpreter(target));
        let read = written(&run, |inputs| {
            let item = inputs.host.add_buffer(&ruler());
            let address = inputs.host.address(item).to_le_bytes();
            inputs.buffer("addresses", &address, 0, None).unwrap();
        });
        assert_eq!(read.unwrap()[0], place, "{rules:?}");
    }
}

/// A texture with one texel.
fn texel(n: f32) -> Image {
    let format = Format::from_name("r32f").unwrap();
    let mut image = Image::new(TexShape::D2, format, [1, 1, 1], 1, 1, 1).unwrap();
    image.texels.copy_from_slice(&n.to_le_bytes());
    image
}

/// A target gives resources no bytes, so the host names them. Each of them is found again, also one of an array and one inside of a buffer.
#[test]
fn resources_are_found_by_their_names() {
    let outside =
        "struct Inner { Texture2D<float> one; float scale; StructuredBuffer<float> many[2]; };
struct S { float first; Inner inner[2]; Texture2D<float> last; };
ParameterBlock<S> p;";
    let value = "p.inner[1].one.Load(int3(0, 0, 0)) * p.inner[1].scale + p.inner[0].many[1][2] + p.last.Load(int3(0, 0, 0)) + p.first";
    for lang in TARGETS {
        let (messages, run) = both(&shows(outside, "", value), &usual(lang));
        if run.status != Status::Ok {
            assert_ne!(messages, "", "{lang:?}");
            continue;
        }
        let read = written(&run, |inputs| {
            inputs.texture("p.last", texel(1000.0)).unwrap();
            inputs.texture("p.inner[1].one", texel(3.0)).unwrap();
            inputs.texture("p.inner[0].one", texel(5.0)).unwrap();
            inputs
                .set("p.inner[1].scale", &7.0f32.to_le_bytes())
                .unwrap();
            inputs.set("p.first", &0.5f32.to_le_bytes()).unwrap();
            let words: Vec<u8> = [1.0f32, 2.0, 100.0]
                .iter()
                .flat_map(|n| n.to_le_bytes())
                .collect();
            inputs
                .buffer("p.inner[0].many[1]", &words, 0, None)
                .unwrap();
        });
        assert_eq!(read.unwrap()[0], 1121.5, "{lang:?}");
    }
}

/// Such a pointer is only an address once it has been moved or kept, so nothing but its type says what is there.
#[test]
fn pointers_into_the_memory_of_a_group_can_be_moved_and_kept() {
    let outside = "groupshared float row[4]; groupshared float2 pairs[2];
typealias At<T> = Ptr<T, Access::ReadWrite, AddressSpace::GroupShared>;
struct Kept { float before; At<float> one; }";
    let inside = "At<float> first = __getAddress(row[0]);
first[2] = 5;
Kept kept = { 1, first + 3 };
*kept.one = 30;
At<float2> pair = __getAddress(pairs[0]);
pair[1] = float2(200, 1000);
all[0] = row[2] + row[3] + pairs[1].x + (pair + 1).y + kept.before;";
    let source = program(outside, "1, 1, 1", inside);
    let own = asked(
        &source,
        Target::Interpreter(CodeTarget::interpreter(Rules::Scalar)),
    );
    assert_eq!(own.status, Status::Ok, "{:?}", pages(&own));
    assert_eq!(written(&own, |_| {}).unwrap()[0], 1236.0);
    for lang in TARGETS {
        let (messages, run) = both(&source, &usual(lang));
        if run.status != Status::Ok {
            assert_ne!(messages, "", "{lang:?}");
            continue;
        }
        assert_eq!(written(&run, |_| {}).unwrap()[0], 1236.0, "{lang:?}");
    }
}
