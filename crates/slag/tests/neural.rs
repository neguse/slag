//! Networks whose products the threads of a wave calculate together.
//!
//! Every program compares them with the same network in single threads, where nothing is cut into tiles or goes through shared memory.
//! All numbers are small and whole, so the results have to be equal.

mod common;

use common::*;
use slag::base::Meter;
use slag::interp::{Options, Order};
use slag::ir::{Lang, Platform};
use slag::{Answer, Code, CodeTarget, Inputs, Status, Target};

/// It prints how many results differ, the numbers of the converter, and one derivative, which is the sum of `(i % 5 - 2) * ((i * 3 + 5) % 7 - 3)` for the 64 threads.
const PROGRAM: &str = "
import slang.neural;

static const int Threads = 64;
typealias Memory = SharedMemorySize<Number, TargetEnum.SPIR_V, ExecutionMode.Training, Wave, Threads / Wave, In, Out>;
typealias Tangled<let N : int> = WaveTangledVector<Number, Memory, N, Wave, Threads / Wave>;
typealias Alone<let N : int> = InlineVector<Number, N>;
typealias Address = BindlessAddress<Number>;
typealias Converter = NetworkParameterLayoutConverter<Number, 1, In, Out>;

// The weights and their derivatives: row by row for single threads, in the layout of the test for waves, and the latter row by row again.
uniform RWStructuredBuffer<Number>.Handle weights;
uniform RWStructuredBuffer<Number>.Handle changes;
uniform RWStructuredBuffer<Number>.Handle waveWeights;
uniform RWStructuredBuffer<Number>.Handle waveChanges;
uniform RWStructuredBuffer<Number>.Handle foundChanges;
groupshared Atomic<uint> wrong;

[Differentiable]
Alone<Out> layerAlone(Alone<In> x, Address address)
{
    return FFLayer<Number, Alone<In>, Alone<Out>, LinearLayout, IdentityActivation<Number>>().eval<Address>(x, address);
}
[Differentiable]
Tangled<Out> layerTogether(Tangled<In> x, Address address)
{
    return FFLayer<Number, Tangled<In>, Tangled<Out>, Layout, IdentityActivation<Number>>().eval<Address>(x, address);
}

[shader(\"compute\")]
[numthreads(Threads, 1, 1)]
void main(uint id : SV_GroupIndex)
{
    if (id == 0)
        wrong.store(0);
    for (uint i = id; i < Converter.ElementCountLogical; i += Threads)
    {
        weights[i] = Number(int(i * 7 % 13) - 6);
        if (!Filled)
            waveWeights[i] = weights[i];
    }
    AllMemoryBarrierWithGroupSync();
    if (Filled)
        Converter.toOptimalLayout(Address(weights), Address(waveWeights), id, Threads);
    AllMemoryBarrierWithGroupSync();

    Number data[In];
    for (int i = 0; i < In; i++)
        data[i] = Number(int((id * 3 + i * 5) % 7) - 3);
    Number change[Out];
    for (int i = 0; i < Out; i++)
        change[i] = Number(int((id + i) % 5) - 2);

    let alone = layerAlone(Alone<In>(data), Address(weights));
    let together = layerTogether(Tangled<In>(data), Address(waveWeights));
    for (int i = 0; i < Out; i++)
        if (alone[i] != together[i])
            wrong.add(1);

    var x = diffPair(Alone<In>(data));
    bwd_diff(layerAlone)(x, DifferentialPtrPair<Address>(Address(weights), Address(changes)), Alone<Out>(change));
    var y = diffPair(Tangled<In>(data));
    bwd_diff(layerTogether)(y, DifferentialPtrPair<Address>(Address(waveWeights), Address(waveChanges)), Tangled<Out>(change));
    for (int i = 0; i < In; i++)
        if (x.d[i] != y.d[i])
            wrong.add(1 << 10);
    AllMemoryBarrierWithGroupSync();

    if (Filled)
        Converter.toPortableLayout(Address(waveChanges), Address(foundChanges), id, Threads);
    AllMemoryBarrierWithGroupSync();
    for (uint i = id; i < Converter.ElementCountLogical; i += Threads)
        if (changes[i] != (Filled ? foundChanges[i] : waveChanges[i]))
            wrong.add(1 << 20);
    AllMemoryBarrierWithGroupSync();
    if (id == 0)
        printf(\"%d wrong, %d %d %g\\n\", wrong.load(), Converter.ElementCountLogical, Converter.ElementCountPhysical, float(changes[1]));
}
";

fn program(number: &str, layout: &str, wave: u32, inputs: u32, outputs: u32) -> String {
    let filled = layout == "OptimalLayout";
    format!(
        "typealias Number = {number};\ntypealias Layout = {layout};\nstatic const bool Filled = {filled};\nstatic const int Wave = {wave};\nstatic const int In = {inputs};\nstatic const int Out = {outputs};\n{PROGRAM}"
    )
}

fn answer_for(source: &str, targets: &[Target]) -> Answer {
    let mut request = request_to_run("test.slang");
    request.experimental = true;
    request.complete = true;
    if !targets.is_empty() {
        request.targets = targets.iter().cloned().collect();
    }
    session(&[("test.slang", source)]).compile(&request)
}

fn compile(source: &str, targets: &[Target]) -> Answer {
    let answer = answer_for(source, targets);
    assert_eq!(answer.status, Status::Ok, "{}", pages(&answer));
    answer
}

fn run_group(source: &str, options: &Options) -> String {
    let answer = compile(source, &[]);
    let mut inputs = Inputs::new(&answer.outputs[0], 0).unwrap();
    for name in [
        "weights",
        "changes",
        "waveWeights",
        "waveChanges",
        "foundChanges",
    ] {
        inputs.buffer(name, &[0; 1 << 14], 0, None).unwrap();
    }
    let report = inputs.run([1; 3], options, &mut Meter::unlimited());
    let program = answer.outputs[0].program.as_ref().unwrap();
    let report = report.unwrap_or_else(|f| panic!("{:?}", program.explain(&f)));
    assert!(report.events.is_empty(), "{:?}", report.events);
    report.text.as_str().into()
}

fn run_with(number: &str, layout: &str, inputs: u32, outputs: u32) -> String {
    let source = program(number, layout, 32, inputs, outputs);
    run_group(&source, &Options::default())
}

#[test]
fn rows_in_memory() {
    let run = |number, inputs, outputs| run_with(number, "LinearLayout", inputs, outputs);
    // Sizes with a part of a tile left over, and sizes whose tiles are loaded from where they are.
    assert_eq!(run("float", 5, 3), "0 wrong, 18 272 2\n");
    assert_eq!(run("half", 17, 33), "0 wrong, 594 1584 2\n");
    assert_eq!(run("float", 16, 32), "0 wrong, 544 544 2\n");
}

#[test]
fn tiles_in_memory() {
    let run = |number, inputs, outputs| run_with(number, "OptimalLayout", inputs, outputs);
    assert_eq!(run("half", 5, 3), "0 wrong, 18 272 2\n");
    assert_eq!(run("float", 33, 17), "0 wrong, 578 1568 2\n");
}

/// A tile has 16 rows, so waves of 8 threads leave some of them without a thread.
/// Waves of 64 need several tiles for one matrix.
#[test]
fn waves_of_other_sizes() {
    for (wave, by_wave) in [(8, false), (8, true), (16, true), (64, false)] {
        let order = Order {
            reversed: by_wave,
            by_wave,
        };
        let options = Options {
            wave,
            order,
            ..Options::default()
        };
        for number in ["half", "float"] {
            let source = program(number, "LinearLayout", wave, 18, 5);
            assert_eq!(
                run_group(&source, &options),
                "0 wrong, 95 528 2\n",
                "{wave}"
            );
        }
    }
}

/// Tiles of `float` do not fit into the memory for `half`.
/// Without the message threads would write over the numbers of others.
#[test]
fn too_little_memory() {
    let source = program("float", "LinearLayout", 32, 16, 16)
        .replace("SharedMemorySize<Number,", "SharedMemorySize<half,")
        .replace("ExecutionMode.Training", "ExecutionMode.Inference");
    let answer = answer_for(&source, &[]);
    let found = pages(&answer);
    assert!(found.contains("error[E41400]"), "{found}");
    assert!(found.contains("has too few bytes"), "{found}");
}

/// Products of `half` and sums of `float` need nothing from a vendor, only the extension that several have.
#[test]
fn only_common_capabilities() {
    let source = program("float", "OptimalLayout", 32, 5, 3);
    let (source, _) = source
        .split_once("    if (id == 0)\n        printf")
        .unwrap();
    let metal = Platform {
        // Older versions cannot add floats atomically.
        version: (3, 0),
        ..Platform::new(Lang::Metal)
    };
    let targets = [Platform::new(Lang::Spirv), metal].map(|p| Target::Code(CodeTarget::new(p)));
    let answer = compile(&format!("{source}}}"), &targets);
    let Code::Spirv(words) = &answer.outputs[0].code[0] else {
        panic!("SPIR-V was asked for");
    };
    let options = slag::emit::spirv::TextOptions::default();
    let text = slag::emit::spirv::disassemble(words, options).unwrap();
    let extensions: Vec<&str> = text
        .as_str()
        .lines()
        .filter_map(|l| l.trim().strip_prefix("OpExtension "))
        .collect();
    assert_eq!(
        extensions,
        [
            "\"SPV_EXT_shader_atomic_float_add\"",
            "\"SPV_KHR_cooperative_matrix\""
        ]
    );
}
