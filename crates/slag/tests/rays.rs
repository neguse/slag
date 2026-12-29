//! Programs that trace rays.

mod common;

use common::*;
use slag::base::List;
use slag::ir::{Lang, Platform, Stage};
use slag::{CodeTarget, EntryRequest, Status, Target};

const ALL: [Lang; 5] = [Lang::Spirv, Lang::Glsl, Lang::Hlsl, Lang::Metal, Lang::Wgsl];

fn compile(lang: Lang, stage: Stage, source: &str) -> slag::Answer {
    let mut r = request("m.slang");
    r.entries.push(EntryRequest {
        module: 0,
        name: text("run"),
        stage: Some(stage),
        arguments: List::new(),
    });
    r.targets = List::from([Target::Code(CodeTarget::new(Platform::new(lang)))]);
    session(&[("m.slang", source)]).compile(&r)
}

/// Many programs import a module that can trace rays and use only its types.
#[test]
fn what_nobody_calls_needs_no_rays() {
    let source = "
struct Hit { float t; uint instance; }
struct Payload { float4 color; Hit hit; }
RaytracingAccelerationStructure scene;
RWStructuredBuffer<float> results;

RayDesc make_ray(float3 from, float3 to) { return { from, 0.01, normalize(to - from), 1000 }; }
Hit nearest(RayDesc ray)
{
    RayQuery<RAY_FLAG_FORCE_OPAQUE> q;
    q.TraceRayInline(scene, RAY_FLAG_CULL_BACK_FACING_TRIANGLES, 0xff, ray);
    q.Proceed();
    if (q.CommittedStatus() != COMMITTED_TRIANGLE_HIT) return {};
    return { q.CommittedRayT(), q.CommittedInstanceIndex() };
}
void shade(inout Payload p, RayDesc ray) { TraceRay(scene, 0, 0xff, 0, 0, 0, ray, p); }
void sorted(RayDesc ray, inout Payload p)
{
    HitObject hit = HitObject::TraceRay(scene, 0, 0xff, 0, 0, 0, ray, p);
    ReorderThread(hit);
    HitObject::Invoke(scene, hit, p);
}
[shader(\"miss\")] void sky(inout Payload p) { p.color = float4(WorldRayDirection(), 1); }

[shader(\"compute\")] [numthreads(1, 1, 1)]
void run() { let ray = make_ray(1, 2); results[0] = ray.Direction.y * ray.TMax; }
";
    for lang in ALL {
        let answer = compile(lang, Stage::Compute, source);
        assert_eq!(answer.status, Status::Ok, "{}", pages(&answer));
        assert_eq!(answer.messages.len(), 0, "{}", pages(&answer));
    }
}

#[test]
fn a_target_without_an_answer_about_a_ray_says_so() {
    let source = |asked: &str| {
        format!(
            "RaytracingAccelerationStructure scene;
RWStructuredBuffer<float> results;
[shader(\"compute\")] [numthreads(1, 1, 1)] void run()
{{
    RayDesc ray = {{ float3(0), 0, float3(1), 1 }};
    RayQuery<RAY_FLAG_NONE> query;
    query.TraceRayInline(scene, RAY_FLAG_NONE, 0xff, ray);
    query.Proceed();
    results[0] = query.{asked};
}}"
        )
    };
    let record = "CommittedInstanceContributionToHitGroupIndex()";
    for (lang, asked, code, what) in [
        (
            Lang::Hlsl,
            "CommittedClusterID()",
            "E55204",
            "of a ray query",
        ),
        (Lang::Metal, record, "E36107", record.trim_end_matches("()")),
        (Lang::Wgsl, "CommittedRayT()", "E36107", "TraceRayInline"),
    ] {
        let answer = compile(lang, Stage::Compute, &source(asked));
        let said = pages(&answer);
        assert_eq!(answer.status, Status::Failed, "{said}");
        assert!(said.contains(code) && said.contains(what), "{said}");
    }
}
