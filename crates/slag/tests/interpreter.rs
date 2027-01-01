//! Which threads of a compute shader the interpreter compares for a derivative, and what it says when a group has none to compare.

use crate::common::*;
use slag::base::{List, Meter};
use slag::interp::{Batch, Image, Options, Order, Sampler};
use slag::ir::{EntryId, Format, Lang, Platform, Stage, TexShape};
use slag::{Answer, CodeTarget, Inputs, Status, Target, interp};

/// The interpreter for nobody, and the targets that have derivatives in compute shaders.
const WITH_SLOPES: [Lang; 5] = [
    Lang::Interp,
    Lang::Spirv,
    Lang::Glsl,
    Lang::Hlsl,
    Lang::Dxil,
];
const COUNT: &str = "[SpecializationConstant] const int COUNT = 4;";
const IMAGE: &str = "Texture2D<float> image; SamplerState s;";
const SLOPES: &str = "printf(\"%g %g\\n\", ddx_fine(v), ddy_fine(v));";
/// The places that the threads read are 4 texels apart to the right and 16 texels apart below.
const LEVELS: &str = "float2 at = float2(id.x * 4 + 1, id.y * 16 + 1) / 256;
    float2 seen = float2(image.Sample(s, at), image.SampleBias(s, at, 2));";

/// A program in which `v` is one more in the thread on the right, and ten more in the one below.
fn program(outside: &str, size: &str, inside: &str) -> String {
    format!(
        "{outside}
[numthreads({size})] void main(uint3 id : SV_DispatchThreadID) {{
float v = id.x + id.y * 10.0;
{inside}
}}"
    )
}

/// Compiles for the interpreter in the place of a target. For [`Lang::Interp`] it stands for nobody.
fn compile(source: &str, lang: Lang, stage: Stage) -> Answer {
    let mut request = request_to_run("main.slang");
    request.entries[0].stage = Some(stage);
    request.targets = List::from([Target::Interpreter(CodeTarget::new(Platform::new(lang)))]);
    let answer = session(&[("main.slang", source)]).compile(&request);
    assert_eq!(answer.status, Status::Ok, "{lang:?} {}", pages(&answer));
    answer
}

/// A texture of which each level holds its own number.
fn levels() -> Image {
    let format = Format::from_name("r32f").unwrap();
    let mut image = Image::new(TexShape::D2, format, [256, 256, 1], 1, 9, 1).unwrap();
    for level in 0..9 {
        let [from, to] = [level, level + 1].map(|l| image.level_start(l).unwrap() as usize);
        for texel in image.texels[from..to].chunks_mut(4) {
            texel.copy_from_slice(&(level as f32).to_le_bytes());
        }
    }
    image
}

fn inputs(answer: &Answer) -> Inputs<'_> {
    let mut inputs = Inputs::new(&answer.outputs[0], 0).unwrap();
    // A program that does not read the texture has no such parameters.
    let _ = inputs.texture("image", levels());
    let _ = inputs.sampler("s", Sampler::default());
    inputs
}

/// What one group prints, or the page of the fault that ends its run.
fn run_with(
    source: &str,
    lang: Lang,
    count: Option<i32>,
    options: &Options,
) -> Result<String, String> {
    let answer = compile(source, lang, Stage::Compute);
    let mut inputs = inputs(&answer);
    if let Some(count) = count {
        inputs.set("COUNT", &count.to_le_bytes()).unwrap();
    }
    match inputs.run([1; 3], options, &mut Meter::unlimited()) {
        Ok(report) => Ok(report.text.as_str().into()),
        Err(fault) => {
            let program = answer.outputs[0].program.as_ref().unwrap();
            Err(format!("{}\n", program.explain(&fault)[0].page))
        }
    }
}

fn run_for(lang: Lang, source: &str) -> Result<String, String> {
    run_with(source, lang, None, &Options::default())
}

/// The two numbers called `seen` in each thread of one group of 4 by 4. They come from a buffer, because Direct3D 12 has no `printf`.
fn seen_for(lang: Lang, outside: &str, inside: &str) -> List<[f32; 2]> {
    let outside = format!("RWStructuredBuffer<float2> all; {outside}");
    let inside = format!("{inside} all[id.y * 4 + id.x] = seen;");
    let answer = compile(&program(&outside, "4, 4, 1", &inside), lang, Stage::Compute);
    let mut inputs = inputs(&answer);
    let all = inputs.buffer("all", &[0; 128], 0, None).unwrap().handle;
    let ran = inputs.run([1; 3], &Options::default(), &mut Meter::unlimited());
    assert_eq!(ran.unwrap().events.len(), 0, "{lang:?}");
    let bytes = &inputs.host.buffer(all).unwrap().bytes;
    let number = |b: &[u8]| f32::from_le_bytes(b.try_into().unwrap());
    let pair = |b: &[u8]| [number(&b[..4]), number(&b[4..])];
    bytes.chunks(8).map(pair).collect()
}

/// The number of the fault that ends a run.
fn fault(ran: Result<String, String>) -> String {
    let page = ran.expect_err("the group has no threads to compare");
    page.split(['[', ']']).nth(1).unwrap().into()
}

#[test]
fn a_thread_is_compared_with_those_beside_it_and_below_it() {
    for lang in WITH_SLOPES {
        let seen = seen_for(lang, "", "float2 seen = float2(ddx_fine(v), ddy_fine(v));");
        assert_eq!(seen[..], [[1.0, 10.0]; 16], "{lang:?}");
    }
    let source = program("", "4, 4, 1", SLOPES);
    // Threads that are compared run together, however small the waves are.
    for reversed in [false, true] {
        let order = Order {
            reversed,
            by_wave: true,
        };
        let options = Options {
            order,
            wave: 2,
            ..Options::default()
        };
        let printed = run_with(&source, Lang::Interp, None, &options);
        assert_eq!(printed.as_deref(), Ok(&*"1 10\n".repeat(16)));
    }
}

/// Quads decide who runs first, but nobody who reads the text should have to know that.
#[test]
fn threads_print_in_the_order_of_their_numbers() {
    let wanted: String = (0..16)
        .map(|i| format!("{}\n", i / 4 * 10 + i % 4))
        .collect();
    let slope = "if (ddx_fine(v) > 100) return;";
    for beside in ["", slope] {
        let source = program("", "4, 4, 1", &format!("{beside} printf(\"%g\\n\", v);"));
        for lang in [Lang::Interp, Lang::Spirv, Lang::Glsl] {
            let printed = run_for(lang, &source);
            assert_eq!(printed.as_deref(), Ok(&*wanted), "{lang:?} {beside}");
        }
    }
}

/// Without a second direction, all four threads are in one row, so the third is compared with the first.
#[test]
fn threads_in_one_row_are_compared_four_by_four() {
    for size in ["8, 1, 1", "4, 1, 2"] {
        let printed = run_for(Lang::Interp, &program("", size, SLOPES));
        assert_eq!(printed.as_deref(), Ok(&*"1 2\n".repeat(8)), "{size}");
    }
}

/// The program is complete before the host says how many threads there are.
#[test]
fn a_group_whose_size_the_host_decides_has_the_same_neighbours() {
    for word in ["", "[DerivativeGroupQuad]"] {
        let source = program(&format!("{COUNT} {word}"), "COUNT, 2, 1", SLOPES);
        let run = |count| run_with(&source, Lang::Interp, Some(count), &Options::default());
        assert_eq!(run(6).as_deref(), Ok(&*"1 10\n".repeat(12)), "{word}");
        for count in [1, 3] {
            assert_eq!(fault(run(count)), "E31210", "{word} {count}");
        }
    }
    // The targets have divided the group into quads before the host gives it a single row.
    let source = program(COUNT, "4, COUNT, 1", SLOPES);
    let one = run_with(&source, Lang::Interp, Some(1), &Options::default());
    assert_eq!(fault(one), "E31210");
}

/// The run ends with the words that the targets have for the same program.
#[test]
fn a_derivative_ends_the_run_of_a_group_that_cannot_be_divided() {
    for (size, wanted) in [
        ("3, 2, 1", "E31210"),
        ("5, 1, 1", "E31211"),
        ("1, 1, 1", "E31211"),
    ] {
        let source = program("", size, "printf(\"%g\\n\", ddx_fine(v));");
        let page = run_for(Lang::Interp, &source).unwrap_err();
        assert!(page.contains(wanted), "{size} {page}");
        for lang in [Lang::Spirv, Lang::Glsl] {
            let mut request = request_to_run("main.slang");
            request.targets = List::from([Target::Code(CodeTarget::new(Platform::new(lang)))]);
            let answer = session(&[("main.slang", &source)]).compile(&request);
            assert_eq!(pages(&answer), page, "{lang:?} {size}");
        }
    }
}

#[test]
fn a_derivative_that_no_thread_computes_ends_no_run() {
    let outside = "float slope(float v) { return ddy_fine(v); }
        float unused(float v) { return ddx_fine(v); }";
    let inside = "if (id.z > 5) printf(\"%g %g\\n\", ddx_fine(v), slope(v));
        printf(\"%g\\n\", v);";
    for (size, wanted) in [
        ("3, 2, 1", "0\n1\n2\n10\n11\n12\n"),
        ("5, 1, 1", "0\n1\n2\n3\n4\n"),
        ("1, 1, 1", "0\n"),
    ] {
        let printed = run_for(Lang::Interp, &program(outside, size, inside));
        assert_eq!(printed.as_deref(), Ok(wanted), "{size}");
    }
}

#[test]
fn a_block_of_spirv_compares_the_same_threads() {
    let inside = "float x = spirv_asm { result:$$float = OpDPdxFine $v };
        float y = spirv_asm { result:$$float = OpDPdyFine $v };
        printf(\"%g %g\\n\", x, y);";
    let printed = run_for(Lang::Interp, &program("", "4, 4, 1", inside));
    assert_eq!(printed.as_deref(), Ok(&*"1 10\n".repeat(16)));
    let odd = run_for(Lang::Interp, &program("", "3, 2, 1", inside));
    assert_eq!(fault(odd), "E31210");
}

#[test]
fn the_level_of_a_texture_depends_on_the_neighbours() {
    for lang in WITH_SLOPES {
        assert_eq!(
            seen_for(lang, IMAGE, LEVELS)[..],
            [[4.0, 6.0]; 16],
            "{lang:?}"
        );
    }
}

/// GPUs of Apple read the largest level in a compute shader, and count the bias from there.
#[test]
fn metal_finds_the_level_of_a_texture_without_neighbours() {
    let quads = format!("{IMAGE} [DerivativeGroupQuad]");
    let levels = format!("{LEVELS} printf(\"%g %g\\n\", seen.x, seen.y);");
    for (outside, size, threads) in [
        (IMAGE, "1, 1, 1", 1),
        (IMAGE, "3, 2, 1", 6),
        (IMAGE, "4, 4, 1", 16),
        (&quads, "4, 4, 1", 16),
    ] {
        let printed = run_for(Lang::Metal, &program(outside, size, &levels));
        assert_eq!(printed.as_deref(), Ok(&*"0 2\n".repeat(threads)), "{size}");
    }
    let asked = "printf(\"%g\\n\", image.CalculateLevelOfDetail(s, float2(id.xy) / 16));";
    let printed = run_for(Lang::Metal, &program(IMAGE, "4, 4, 1", asked));
    assert_eq!(printed.as_deref(), Ok(&*"0\n".repeat(16)));
}

/// Only compute shaders have groups. The pixels of a fragment shader are compared on every target.
#[test]
fn a_fragment_shader_for_metal_has_neighbours() {
    let source =
        format!("{IMAGE} float main(float2 at : AT) : SV_Target {{ return image.Sample(s, at); }}");
    let square = [[1, 1], [5, 1], [1, 17], [5, 17]];
    let places: List<u64> = square
        .iter()
        .flatten()
        .map(|&k| (k as f32 / 256.0).to_bits() as u64)
        .collect();
    for lang in Lang::ALL {
        let answer = compile(&source, lang, Stage::Fragment);
        let program = answer.outputs[0].program.as_ref().unwrap();
        let program = program.prepare().unwrap();
        let batch = Batch {
            threads: 4,
            inputs: core::slice::from_ref(&places),
            ..Batch::default()
        };
        let (options, mut meter) = (Options::default(), Meter::unlimited());
        let mut host = inputs(&answer).host;
        let shaded = interp::draw(&program, EntryId(0), batch, &mut host, &options, &mut meter);
        let four = List::from([4f32.to_bits() as u64; 4]);
        assert_eq!(shaded.unwrap().outputs[0], four, "{lang:?}");
    }
}

#[test]
fn direct3d_divides_a_group_by_its_shape() {
    // The third direction counts as a second one, so Direct3D wants quads where Vulkan takes rows.
    // The compiler of HLSL checks the size of a group itself, so slag only warns there, and the run finds nobody to compare.
    let deep = program("", "4, 1, 2", SLOPES);
    assert_eq!(fault(run_for(Lang::Hlsl, &deep)), "E31210");
    let one = program(IMAGE, "1, 1, 1", LEVELS);
    assert_eq!(fault(run_for(Lang::Hlsl, &one)), "E31211");
    for lang in [Lang::Hlsl, Lang::Dxil] {
        let slopes = "float2 seen = float2(ddx_fine(v), ddy_fine(v));";
        let seen = seen_for(lang, "[DerivativeGroupQuad]", slopes);
        assert_eq!(seen[..], [[1.0, 10.0]; 16], "{lang:?}");
        // It has no word for rows, but without a derivative that anybody needs, no order matters.
        let idle = "float unused = ddx_fine(v); float2 seen = 1;";
        let seen = seen_for(lang, "[DerivativeGroupLinear]", idle);
        assert_eq!(seen[..], [[1.0; 2]; 16], "{lang:?}");
    }
    let rows = program("[DerivativeGroupLinear]", "4, 4, 1", SLOPES);
    let printed = run_for(Lang::Interp, &rows);
    assert_eq!(printed.as_deref(), Ok(&*"1 2\n".repeat(16)));
}

#[test]
fn a_host_that_asks_for_the_code_of_the_interpreter_is_told_what_to_ask_for() {
    let mut request = request_to_run("main.slang");
    let target = CodeTarget::new(Platform::new(Lang::Interp));
    request.targets = List::from([Target::Code(target)]);
    let answer = session(&[("main.slang", program("", "4, 4, 1", ""))]).compile(&request);
    assert_eq!(answer.status, Status::Failed);
    let page = pages(&answer);
    assert!(
        page.contains("help: ask for a program that the interpreter runs"),
        "{page}"
    );
}

/// Upstream overlooks the value where it also says the type, and lets every thread write it.
#[test]
fn a_shared_variable_without_a_type_starts_with_its_value() {
    let outside = "groupshared let fixed = float2(1, 2); groupshared var count = 5; \
        static const int start = 3; groupshared var later = count + start;";
    let inside = "GroupMemoryBarrierWithGroupSync(); InterlockedAdd(count, 1); \
        GroupMemoryBarrierWithGroupSync(); \
        if (id.x == 0) printf(\"%g %d %d\\n\", fixed.x + fixed.y, count, later);";
    let source = program(outside, "4, 1, 1", inside);
    for lang in [Lang::Interp, Lang::Spirv, Lang::Hlsl, Lang::Metal] {
        assert_eq!(run_for(lang, &source).as_deref(), Ok("3 9 8\n"), "{lang:?}");
    }
}
