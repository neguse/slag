//! What the threads of a stage cannot do.

mod common;

use common::*;
use slag_base::Diags;
use slag_ir::*;
use slag_passes::*;

/// What stands in the way of the entry points, and the functions after it.
fn settled(text: &str, lang: Lang) -> (Vec<String>, String) {
    let (mut m, names) = read(text);
    let mut diags = Diags::new();
    let order = calls::callees_first(&m, &names, &mut diags).unwrap();
    abilities::settle(&mut m, &order, &newest(lang), &mut diags);
    let said = diags.iter().map(|d| format!("{} {}", d.code, d.message));
    (said.collect(), print(&m, &names).to_string())
}

fn entry(stage: Stage, function: &str) -> String {
    let groups = matches!(stage, Stage::Compute | Stage::Mesh | Stage::Amplification);
    let threads = if groups { " threads 4 1 1" } else { "" };
    format!("entry {} \"x\" {function}{threads}\n", stage.name())
}

const STAGES: [Stage; 9] = [
    Stage::Vertex,
    Stage::Hull,
    Stage::Domain,
    Stage::Geometry,
    Stage::Fragment,
    Stage::Compute,
    Stage::Mesh,
    Stage::Amplification,
    Stage::RayGeneration,
];

/// The stages in which the target has an instruction.
fn stages_with(instruction: &str, lang: Lang) -> String {
    let can = |s: &&Stage| {
        let entry = entry(**s, "f");
        let text = format!(
            r#"
shared @few: uint in shared
param @image: tex<2d, float4> in handle bind(descriptor 0 0)
param @smooth: sampler in handle bind(descriptor 0 1)
fn f() -> void {{
  {instruction}
  return
}}
{entry}"#
        );
        settled(&text, lang).0.is_empty()
    };
    let names: Vec<&str> = STAGES.iter().filter(can).map(|s| s.name()).collect();
    names.join(" ")
}

/// The documents of the targets say this in many places. The validators of most targets agree.
#[test]
fn each_target_has_its_own_stages_for_an_instruction() {
    use Lang::*;
    let all = STAGES.map(|s| s.name()).join(" ");
    let groups = "compute mesh amplification";
    for (instruction, stages) in [
        (
            "%0 = ddx float(1.0) : float",
            [
                (Spirv, "fragment compute"),
                (Glsl, "fragment compute"),
                (Hlsl, "fragment compute mesh amplification"),
                (Dxil, "fragment compute mesh amplification"),
                (Wgsl, "fragment"),
                (Metal, "fragment"),
            ],
        ),
        (
            "%0 = load @image : tex<2d, float4>
  %1 = load @smooth : sampler
  %2 = tex_lod %0, %1, zero<float2> : float",
            [
                (Spirv, "fragment compute"),
                (Glsl, "fragment compute"),
                (Hlsl, "fragment compute mesh amplification"),
                (Dxil, "fragment compute mesh amplification"),
                (Wgsl, "fragment"),
                (Metal, &all),
            ],
        ),
        (
            "barrier.sync.shared",
            [
                (Spirv, "hull compute mesh amplification"),
                (Glsl, "hull compute mesh amplification"),
                (Hlsl, groups),
                (Dxil, groups),
                (Wgsl, groups),
                (Metal, "fragment compute mesh amplification"),
            ],
        ),
        (
            "store @few, uint(1)",
            [
                (Spirv, groups),
                (Glsl, groups),
                (Hlsl, groups),
                (Dxil, groups),
                (Wgsl, groups),
                (Metal, groups),
            ],
        ),
        (
            "%0 = wave.quad_any true : bool",
            [
                (Spirv, &all),
                (Glsl, &all),
                (Hlsl, "fragment compute mesh amplification"),
                (Dxil, "fragment compute mesh amplification"),
                (Wgsl, "fragment compute"),
                (Metal, &all[all.find("hull").unwrap()..]),
            ],
        ),
        (
            "%0 = target_samples : uint",
            [Spirv, Glsl, Hlsl, Dxil, Wgsl, Metal].map(|l| (l, "fragment")),
        ),
        (
            "dispatch_mesh uint(1), uint(1), uint(1), @few",
            [Spirv, Glsl, Hlsl, Dxil, Wgsl, Metal].map(|l| (l, "amplification")),
        ),
        (
            "mesh_counts uint(1), uint(1)",
            [Spirv, Glsl, Hlsl, Dxil, Wgsl, Metal].map(|l| (l, "mesh")),
        ),
    ] {
        for (lang, expected) in stages {
            assert_eq!(
                stages_with(instruction, lang),
                expected,
                "{instruction} for {lang:?}"
            );
        }
        assert_eq!(stages_with(instruction, Interp), all, "{instruction}");
    }
}

/// The points of a patch are done one after another, unless all of them stop at the same place.
#[test]
fn the_points_of_a_patch_wait_outside_of_all_regions() {
    let wait = |body: &str| {
        let text = format!(
            r#"
fn wait() -> void {{
  barrier.sync
  return
}}
fn main(%0/k: uint sys(SV_OutputControlPointID 0)) -> void {{
  %1 = eq %0, uint(0) : bool
  {body}
  return
}}
entry hull "x" main setup(takes point, vertices 3, domain tri)
"#
        );
        settled(&text, Lang::Glsl).0
    };
    assert_eq!(wait("barrier.sync"), [""; 0]);
    let refused = "E36107 a hull shader cannot wait for the other threads of a group";
    for body in [
        "call wait()",
        "if^0 %1 {\n    barrier.sync\n    break^0\n  } else { break^0 }",
    ] {
        let said = wait(body);
        assert!(
            said.len() == 1 && said[0].starts_with(refused),
            "{body}: {said:?}"
        );
    }
}

/// The other shaders of a program may use the same function.
#[test]
fn only_the_shader_that_cannot_do_it_is_told() {
    let entries = entry(Stage::Vertex, "f") + &entry(Stage::Fragment, "f");
    let text = format!(
        r#"
fn slope(%0: float) -> float {{
  %1 = ddx %0 : float
  %2 = ddx %1 : float
  return %2
}}
fn f() -> void {{
  %0 = call slope(float(1.0)) : float
  %1 = call slope(float(2.0)) : float
  return
}}
{entries}"#
    );
    assert_eq!(
        settled(&text, Lang::Spirv).0,
        ["E36107 a vertex shader cannot compare neighbours for a derivative"]
    );
}

/// `AllMemoryBarrier` names the memory of a group, whether there is one or not.
#[test]
fn a_barrier_leaves_out_memory_that_no_shader_has() {
    let text = |stage: Stage, barrier: &str| {
        let entry = entry(stage, "main");
        format!(
            "fn order() -> void {{\n  {barrier}\n  return\n}}\nfn main() -> void {{\n  call order()\n  return\n}}\n{entry}"
        )
    };
    let everything = "barrier.shared.buffers.images.device";
    for lang in [Lang::Hlsl, Lang::Dxil, Lang::Spirv] {
        let (said, made) = settled(&text(Stage::Fragment, everything), lang);
        assert_eq!(said, [""; 0]);
        assert!(made.contains("  barrier.buffers.images.device\n"), "{made}");
        let (_, made) = settled(&text(Stage::Compute, everything), lang);
        assert!(made.contains(everything), "{made}");
        // Without it nothing would be left of this one.
        let (said, _) = settled(&text(Stage::Fragment, "barrier.shared"), lang);
        assert_eq!(said.len(), 1, "{said:?}");
    }
}
