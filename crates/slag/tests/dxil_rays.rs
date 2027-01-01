//! The shaders that a ray runs, as Direct3D gets them.

use slag::base::Text;
use slag::emit::dxil;
use slag::ir::{Lang, Platform, Stage};
use slag::{Answer, Code, CodeTarget, EntryRequest, Target};

fn compile(lang: Lang, source: &str, stage: Stage, version: (u8, u8)) -> Answer {
    let mut request = crate::common::request("main.slang");
    request.entries.push(EntryRequest {
        module: 0,
        name: Text::from("run"),
        stage: Some(stage),
        arguments: Default::default(),
    });
    let mut platform = Platform::new(lang);
    platform.version = version;
    request.targets = [Target::Code(CodeTarget::new(platform))].into();
    crate::common::session(&[("main.slang", source)]).compile(&request)
}

/// The module as text, for a shader model `6.minor`, or with 0 for the oldest one that is enough.
fn accepted(source: &str, stage: Stage, minor: u8) -> String {
    let version = if minor == 0 { (0, 0) } else { (6, minor) };
    let answer = compile(Lang::Dxil, source, stage, version);
    let [Code::Dxil(container)] = &answer.outputs[0].code[..] else {
        panic!("{}", crate::common::pages(&answer));
    };
    let module = dxil::read(dxil::container::bitcode(container).unwrap()).unwrap();
    dxil::print(&module).to_string()
}

fn refused(source: &str, stage: Stage, minor: u8) -> String {
    let answer = compile(Lang::Dxil, source, stage, (6, minor));
    assert!(answer.outputs[0].code.is_empty(), "{source}");
    crate::common::pages(&answer)
}

#[track_caller]
fn has(code: &str, what: &str) {
    assert!(code.contains(what), "{what}\n{code}");
}

const PASSED: &str = "
struct Step { float3 color; bool isLit; half weight; float2x3 turn; };
struct Pay { Step last; int left[3]; };
struct Around { float2 at; uint which; };
RaytracingAccelerationStructure scene;
";

/// The shaders of a pipeline can come from different compilers, so what they pass has the layout that DXC gives it.
#[test]
fn what_a_ray_carries_is_a_struct_in_memory() {
    let source = format!(
        "{PASSED}
[shader(\"closesthit\")] void run(inout Pay p, Around around)
{{
    p.left[around.which] = 1;
    p.last.turn[1][2] = around.at.y;
    RayDesc ray = {{ float3(0), 0, float3(1), 1 }};
    TraceRay(scene, 0, 255, 0, 1, 0, ray, p);
}}"
    );
    let code = accepted(&source, Stage::ClosestHit, 0);
    has(
        &code,
        "%struct.Step_0 = type { <3 x float>, i32, half, [6 x float] }",
    );
    has(&code, "%struct.Pay_0 = type { %struct.Step_0, [3 x i32] }");
    has(
        &code,
        "define void @run(%struct.Pay_0* %0, %struct.Around_0* %1)",
    );
    // The number in the second row and the third column is the last one in either order.
    has(
        &code,
        "getelementptr %struct.Pay_0, %struct.Pay_0* %0, i32 0, i32 0, i32 3, i32 5",
    );
    // The payload goes on as it is, so a shader that runs next sees what this one has written.
    has(&code, "float 1.000000e+00, %struct.Pay_0* %0)  ; TraceRay");
    // The kind of the shader, the bytes of the payload and those of the attributes.
    has(&code, "!{i32 8, i32 10, i32 6, i32 56, i32 7, i32 12}");
    has(&code, "!{!\"lib\", i32 6, i32 3}");
}

/// Direct3D reads the memory of a variable that goes to another shader, so all code has to use the same memory.
#[test]
fn variables_that_go_to_other_shaders_are_not_copied() {
    let source = format!(
        "{PASSED}
static Pay whole;
[shader(\"raygeneration\")] void run()
{{
    RayDesc ray = {{ float3(0), 0, float3(1), 1 }};
    whole.left[0] = 7;
    TraceRay(scene, 0, 255, 0, 1, 0, ray, whole.last);
    CallShader(3, whole);
}}"
    );
    let code = accepted(&source, Stage::RayGeneration, 0);
    let variables = code.lines().filter(|l| l.contains("alloca %struct.Pay_0"));
    assert_eq!(variables.count(), 1, "{code}");
    has(&code, "@dx.op.traceRay.struct.Step_0(");
    has(
        &code,
        "@dx.op.callShader.struct.Pay_0(i32 159, i32 3, %struct.Pay_0* ",
    );
}

/// Nothing runs after these two, and DXIL wants to see that.
#[test]
fn a_shader_ends_where_it_ends_the_hit() {
    let source = format!(
        "{PASSED}
[shader(\"anyhit\")] void run(inout Pay p, Around around)
{{
    if (around.which == 0) IgnoreHit();
    p.left[0] = 1;
    AcceptHitAndEndSearch();
    p.left[0] = 2;
}}"
    );
    let code = accepted(&source, Stage::AnyHit, 0);
    for call in [
        "call void @dx.op.ignoreHit(",
        "call void @dx.op.acceptHitAndEndSearch(",
    ] {
        let mut lines = code.lines().skip_while(|l| !l.contains(call));
        lines.next();
        assert_eq!(lines.next().map(str::trim), Some("unreachable"), "{code}");
    }
    assert!(!code.contains("store i32 2"), "{code}");
}

const DESCRIBED: &str = "
[raypayload] struct Part { float seen : read(miss) : write(caller); };
[raypayload] struct Pay {
    float3 color : read(caller) : write(closesthit, miss);
    uint count : read(caller, anyhit) : write(caller, anyhit);
    Part part : read(miss) : write(caller);
};
[shader(\"miss\")] void run(inout Pay p) { p.color = p.part.seen; }";

/// Drivers of later shader models keep only what somebody reads in registers.
#[test]
fn a_payload_says_who_uses_its_fields() {
    let code = accepted(DESCRIBED, Stage::Miss, 7);
    has(&code, "!dx.dxrPayloadAnnotations = !{");
    has(&code, "%struct.Pay_0 undef, !");
    // Four bits for the caller, the closest hit, the miss and any hit. The first one means reading, the second one writing.
    for bits in [0x221, 0x3003, 0x102] {
        has(&code, &format!("= !{{i32 0, i32 {bits}}}"));
    }
    let code = accepted(DESCRIBED, Stage::Miss, 6);
    assert!(!code.contains("dxrPayloadAnnotations"), "{code}");

    // Two payloads that differ only in their users are two types.
    let twins = "
[raypayload] struct Up { float x : read(caller) : write(miss); };
namespace down { [raypayload] struct Up { float x : read(miss) : write(caller); }; }
RaytracingAccelerationStructure scene;
[shader(\"miss\")] void run(inout Up up)
{
    RayDesc ray = { float3(0), 0, float3(1), 1 };
    down::Up other = { 1 };
    TraceRay(scene, 0, 255, 0, 1, 0, ray, other);
    up.x = 1;
}";
    let code = accepted(twins, Stage::Miss, 7);
    has(&code, "define void @run(%struct.Up_");
    for (name, bits) in [("Up_0", 0x201), ("down.Up_0", 0x102)] {
        has(&code, &format!("%struct.{name} undef, !"));
        has(&code, &format!("= !{{i32 0, i32 {bits}}}"));
    }

    // HLSL refuses this for a field that is a payload itself.
    let answer = compile(Lang::Hlsl, DESCRIBED, Stage::Miss, (6, 7));
    let Code::Text(code) = &answer.outputs[0].code[0] else {
        panic!("{}", crate::common::pages(&answer));
    };
    has(code, "float seen_0 : read(miss) : write(caller);");
    has(code, " part_0;");
}

#[test]
fn what_direct3d_does_not_allow_is_reported() {
    let hit = "[shader(\"closesthit\")] void run(inout Pay p, Wide w) { p.last.color = w.x; }";
    let wide = format!("{PASSED} struct Wide {{ float4x4 m; float x; }}; {hit}");
    has(
        &refused(&wide, Stage::ClosestHit, 6),
        "error[E55204]: the attributes of a hit have 68 bytes, and Direct3D allows 32",
    );
    let report = "[shader(\"intersection\")] void run() { Wide w = {}; ReportHit(1, 2, w); }";
    let wide = format!("struct Wide {{ float4x4 m; float x; }}; {report}");
    has(&refused(&wide, Stage::Intersection, 6), "have 68 bytes");
    let old = format!("{PASSED} [shader(\"miss\")] void run(inout Pay p) {{}}");
    has(
        &refused(&old, Stage::Miss, 2),
        "a miss shader needs shader model 6.3",
    );
    let alone =
        "groupshared float g; [shader(\"miss\")] void run(inout float4 p : payload) { p = g; }";
    has(
        &refused(alone, Stage::Miss, 6),
        "error[E36107]: a miss shader cannot use the 'groupshared' variables of a group",
    );
}

/// A variable without a hit has a meaning, so code that can read it before a ray fills it has to find one there.
#[test]
fn a_hit_stands_for_no_ray_until_it_gets_one() {
    let source = |code: &str| {
        format!(
            "{PASSED} RWStructuredBuffer<uint> results;
[shader(\"raygeneration\")] void run()
{{
    RayDesc ray = {{ float3(0), 0, float3(1), 1 }};
    uint n = DispatchRaysIndex().x;
    {code}
}}"
        )
    };
    let first = |code: &str| accepted(&source(code), Stage::RayGeneration, 0);
    let made = "call %dx.types.HitObject @dx.op.hitObject_MakeNop(i32 266)";

    let code = first(
        "HitObject hit = HitObject::MakeMiss(0, n, ray); ReorderThread(hit); results[0] = hit.IsMiss();",
    );
    has(&code, "!{!\"lib\", i32 6, i32 9}");
    assert!(!code.contains(made), "{code}");
    // Without a hint none of its bits counts.
    has(&code, "i32 undef, i32 0)  ; MaybeReorderThread");

    // The variable of each pass begins without a hit.
    let code = first(
        "while (n-- > 0) { HitObject hit; if (n > 3) hit = HitObject::MakeMiss(0, n, ray); results[n] = hit.IsNop(); }",
    );
    has(&code, made);
    let kept = code
        .lines()
        .filter(|l| l.contains("store %dx.types.HitObject"));
    assert_eq!(kept.count(), 2, "{code}");

    let code = first("HitObject hits[3]; results[0] = hits[n].IsNop();");
    has(&code, "alloca [3 x %dx.types.HitObject]");
    let kept = code
        .lines()
        .filter(|l| l.contains("store %dx.types.HitObject"));
    assert_eq!(kept.count(), 3, "{code}");
}

/// A shader gets a variable that goes to other shaders as a parameter, so its body is copied. What nobody runs any more has to fit to the rest, too.
#[test]
fn hits_and_variables_that_go_to_other_shaders_do_not_disturb_each_other() {
    let source = "
layout(location = 0) rayPayloadEXT static float4 color;
RWStructuredBuffer<uint> results;
[shader(\"raygeneration\")] void run() { HitObject hit; color = results[1]; results[0] = hit.IsNop(); }";
    let code = accepted(source, Stage::RayGeneration, 0);
    has(&code, "@dx.op.hitObject_MakeNop(i32 266)");
}

#[test]
fn hits_that_direct3d_cannot_have_are_reported() {
    let source = |code: &str| {
        format!(
            "struct Wide {{ float4x4 m; float x; }}; RWStructuredBuffer<float> results;
[shader(\"raygeneration\")] void run() {{ HitObject hit; results[0] = {code}; }}"
        )
    };
    let refused = |code: &str| refused(&source(code), Stage::RayGeneration, 9);
    has(
        &refused("(float)hit.LoadLocalRootTableConstant(6)"),
        "error[E55204]: a constant of a shader record is at byte 6, which is no multiple of 4",
    );
    has(
        &refused("hit.GetAttributes<Wide>().x"),
        "error[E55204]: the attributes of a hit have 68 bytes, and Direct3D allows 32",
    );
}
