//! Programs that look for what rays hit, in scenes that are small enough to calculate the answers by hand.
//!
//! The order in which a query finds its candidates is open, so no test relies on it.

use crate::common::*;
use slag::Inputs;
use slag::base::{List, Meter};
use slag::interp::{Event, Geometry, Instance, Options, Order, Primitives, Report, Scene};

/// At a place along z, with the corners in the direction of the clock for someone who looks along z.
fn triangle(z: f32) -> [[f32; 3]; 3] {
    [[0.0, 0.0, z], [0.0, 1.0, z], [1.0, 0.0, z]]
}

fn triangles(is_opaque: bool, all: &[[[f32; 3]; 3]]) -> Geometry {
    Geometry {
        primitives: Primitives::Triangles(List::from(all)),
        is_opaque,
    }
}

fn boxes(is_opaque: bool, all: &[[[f32; 3]; 2]]) -> Geometry {
    Geometry {
        primitives: Primitives::Boxes(List::from(all)),
        is_opaque,
    }
}

fn scene<const M: usize, const N: usize>(
    models: [&[Geometry]; M],
    instances: [Instance; N],
) -> Scene {
    Scene {
        models: models.into_iter().map(List::from).collect(),
        instances: List::from(instances),
    }
}

/// Runs a program whose parameter `scene` is a scene.
fn trace(source: &str, scene: Option<Scene>, options: &Options) -> Report {
    let answer = session(&[("test.slang", source)]).compile(&request_to_run("test.slang"));
    let program = answer.outputs[0].program.as_ref();
    let program = program.unwrap_or_else(|| panic!("{}", pages(&answer)));
    let mut inputs = Inputs::new(&answer.outputs[0], 0).unwrap();
    match scene {
        Some(s) => _ = inputs.scene("scene", s).unwrap(),
        // A buffer is something else, so nothing that a ray could hit is there.
        None => _ = inputs.buffer("scene", &[], 0, None).unwrap(),
    }
    let report = inputs.run([1; 3], options, &mut Meter::unlimited());
    report.unwrap_or_else(|f| panic!("{:?}", program.explain(&f)))
}

const START: &str = "
RaytracingAccelerationStructure scene;
RayDesc along_z(float x, float y) { return { float3(x, y, -1), 0, float3(0, 0, 1), 100 }; }
";

/// Checks what a program prints, and that it asks for nothing without a meaning.
fn check(source: &str, scene: Scene, expected: &str) {
    let report = trace(
        &format!("{START}{source}"),
        Some(scene),
        &Options::default(),
    );
    assert_eq!(report.text.as_str(), expected);
    assert!(report.events.is_empty(), "{:?}", report.events);
}

#[test]
fn a_query_says_everything_about_what_it_finds() {
    // The ray goes through (0.5, 0.25), and the second instance shows its model twice as large and one further on.
    // So the ray starts at (0.25, 0.125, -1) there, and what is at z in the model is at the distance (2z + 2) / 2.
    let source = "
struct Seen
{
    uint2 names; uint4 place; float distance; float2 weights; bool is_front;
    float3 origin; float3 direction; float4x3 there; float3x4 back;
}
Seen candidate<let F : uint>(RayQuery<F> q)
{
    Seen s;
    s.names = uint2(q.CandidateInstanceID(), q.CandidateInstanceContributionToHitGroupIndex());
    s.place = uint4(q.CandidateInstanceIndex(), q.CandidateGeometryIndex(), q.CandidatePrimitiveIndex(), q.CandidateType());
    s.distance = 0; s.weights = 0; s.is_front = false;
    if (q.CandidateType() == CANDIDATE_NON_OPAQUE_TRIANGLE)
    {
        s.distance = q.CandidateTriangleRayT();
        s.weights = q.CandidateTriangleBarycentrics();
        s.is_front = q.CandidateTriangleFrontFace();
    }
    s.origin = q.CandidateObjectRayOrigin();
    s.direction = q.CandidateObjectRayDirection();
    s.there = q.CandidateObjectToWorld4x3();
    s.back = q.CandidateWorldToObject3x4();
    return s;
}
Seen committed<let F : uint>(RayQuery<F> q)
{
    Seen s;
    s.names = uint2(q.CommittedInstanceID(), q.CommittedInstanceContributionToHitGroupIndex());
    s.place = uint4(q.CommittedInstanceIndex(), q.CommittedGeometryIndex(), q.CommittedPrimitiveIndex(), q.CommittedStatus());
    s.distance = q.CommittedRayT(); s.weights = 0; s.is_front = false;
    if (q.CommittedStatus() == COMMITTED_TRIANGLE_HIT)
    {
        s.weights = q.CommittedTriangleBarycentrics();
        s.is_front = q.CommittedTriangleFrontFace();
    }
    s.origin = q.CommittedObjectRayOrigin();
    s.direction = q.CommittedObjectRayDirection();
    s.there = q.CommittedObjectToWorld4x3();
    s.back = q.CommittedWorldToObject3x4();
    return s;
}
void show(Seen s)
{
    printf(\"id %u record %u at %u %u %u kind %u\\n\", s.names.x, s.names.y, s.place.x, s.place.y, s.place.z, s.place.w);
    printf(\"  %g from (%g %g %g) to (%g %g %g), weights %g %g, front %d\\n\", s.distance, s.origin.x, s.origin.y, s.origin.z,
        s.direction.x, s.direction.y, s.direction.z, s.weights.x, s.weights.y, int(s.is_front));
    for (int k = 0; k < 4; k++)
        printf(\"  %g %g %g, %g %g %g\\n\", s.there[k].x, s.there[k].y, s.there[k].z, s.back[0][k], s.back[1][k], s.back[2][k]);
}
[shader(\"compute\")] [numthreads(1, 1, 1)]
void main()
{
    RayQuery<RAY_FLAG_NONE> q;
    q.TraceRayInline(scene, RAY_FLAG_NONE, 0xff, { float3(0.5, 0.25, -1), 0, float3(0, 0, 2), 100 });
    Seen seen[3];
    float3 corners[3];
    while (q.Proceed())
    {
        uint geometry = q.CandidateGeometryIndex();
        // Whether this one is found depends on what has been committed before.
        if (geometry == 2) continue;
        seen[geometry + q.CandidatePrimitiveIndex() + (geometry == 1 ? 1 : 0)] = candidate(q);
        if (geometry == 0 && q.CandidatePrimitiveIndex() == 1) corners = q.CandidateGetIntersectionTriangleVertexPositions();
        if (geometry == 1 && q.CandidateProceduralPrimitiveNonOpaque()) q.CommitProceduralPrimitiveHit(3.5);
    }
    for (int i = 0; i < 3; i++) show(seen[i]);
    printf(\"corners (%g %g %g) (%g %g %g) (%g %g %g)\\n\", corners[0].x, corners[0].y, corners[0].z,
        corners[1].x, corners[1].y, corners[1].z, corners[2].x, corners[2].y, corners[2].z);
    show(committed(q));
    // The same again without boxes, so that the opaque triangle is the closest hit.
    q.TraceRayInline(scene, RAY_FLAG_SKIP_PROCEDURAL_PRIMITIVES, 0xff, { float3(0.5, 0.25, -1), 0, float3(0, 0, 2), 100 });
    while (q.Proceed()) {}
    show(committed(q));
    float3 o = q.WorldRayOrigin(), d = q.WorldRayDirection();
    printf(\"ray (%g %g %g) (%g %g %g) from %g, flags %x\\n\", o.x, o.y, o.z, d.x, d.y, d.z, q.RayTMin(), q.RayFlags());
}
";
    let away = [
        [1.0, 0.0, 0.0, 0.0],
        [0.0, 1.0, 0.0, 0.0],
        [0.0, 0.0, 1.0, 8.0],
    ];
    let twice = [
        [2.0, 0.0, 0.0, 0.0],
        [0.0, 2.0, 0.0, 0.0],
        [0.0, 0.0, 2.0, 1.0],
    ];
    let turned = [[0.0, 0.0, 1.0], [1.0, 0.0, 1.0], [0.0, 1.0, 1.0]];
    let second = [
        triangles(false, &[triangle(0.0), turned]),
        boxes(false, &[[[0.0, 0.0, 2.0], [1.0, 1.0, 3.0]]]),
        boxes(true, &[[[0.0, 0.0, 4.0], [1.0, 1.0, 5.0]]]),
    ];
    let scene = scene(
        [&[triangles(true, &[triangle(0.0)])], &second],
        [
            Instance {
                transform: away,
                id: 70,
                record_offset: 3,
                ..Instance::default()
            },
            Instance {
                model: 1,
                transform: twice,
                id: 71,
                record_offset: 5,
                ..Instance::default()
            },
        ],
    );
    let of_second = "  2 0 0, 0.5 0 0
  0 2 0, 0 0.5 0
  0 0 2, 0 0 0.5
  0 0 1, 0 0 -0.5
";
    let expected = format!(
        "id 71 record 5 at 1 0 0 kind 0
  1 from (0.25 0.125 -1) to (0 0 1), weights 0.125 0.25, front 1
{of_second}id 71 record 5 at 1 0 1 kind 0
  2 from (0.25 0.125 -1) to (0 0 1), weights 0.25 0.125, front 0
{of_second}id 71 record 5 at 1 1 0 kind 1
  0 from (0.25 0.125 -1) to (0 0 1), weights 0 0, front 0
{of_second}corners (0 0 1) (1 0 1) (0 1 1)
id 71 record 5 at 1 1 0 kind 2
  3.5 from (0.25 0.125 -1) to (0 0 1), weights 0 0, front 0
{of_second}id 70 record 3 at 0 0 0 kind 1
  4.5 from (0.5 0.25 -9) to (0 0 2), weights 0.25 0.5, front 1
  1 0 0, 1 0 0
  0 1 0, 0 1 0
  0 0 1, 0 0 1
  0 0 8, 0 0 -8
ray (0.5 0.25 -1) (0 0 2) from 0, flags 200
"
    );
    check(source, scene, &expected);
}

/// Four things behind each other: an opaque triangle and one that is not, each seen from the front, and two such boxes.
fn row() -> Scene {
    let at = |z: f32| [[0.0, 0.0, z], [1.0, 1.0, z + 0.5]];
    scene(
        [&[
            triangles(true, &[triangle(0.0)]),
            triangles(false, &[triangle(1.0)]),
            boxes(true, &[at(2.0)]),
            boxes(false, &[at(3.0)]),
        ]],
        [Instance::default()],
    )
}

/// Prints for each way to ask which geometries were candidates, as a sum of powers of two, and the geometry of the closest hit.
const FLAGS: &str = "
void ask(uint flags, uint mask)
{
    RayQuery q;
    q.TraceRayInline(scene, flags, mask, along_z(0.25, 0.25));
    uint found = 0;
    while (q.Proceed()) found |= 1 << q.CandidateGeometryIndex();
    int hit = q.CommittedStatus() == COMMITTED_NOTHING ? -1 : int(q.CommittedGeometryIndex());
    printf(\"%u:%d \", found, hit);
}
";

fn ask(scene: Scene, calls: &str, expected: &str) {
    let main = "[shader(\"compute\")] [numthreads(1, 1, 1)] void main()";
    check(&format!("{FLAGS}{main} {{ {calls} }}"), scene, expected);
}

#[test]
fn flags_leave_things_out() {
    // The opaque triangle is the closest, so nothing behind it is a candidate for sure. Rays that leave it out find the others.
    let behind = |flags: &str| format!("ask(RAY_FLAG_CULL_OPAQUE | {flags}, 0xff);");
    ask(row(), &behind("RAY_FLAG_NONE"), "10:-1 ");
    ask(row(), &behind("RAY_FLAG_SKIP_TRIANGLES"), "8:-1 ");
    let boxes = "RAY_FLAG_SKIP_PROCEDURAL_PRIMITIVES";
    ask(row(), &behind(boxes), "2:-1 ");
    ask(row(), &behind("RAY_FLAG_CULL_NON_OPAQUE"), "0:-1 ");
    ask(row(), &format!("ask({boxes}, 0xff);"), "0:0 ");
    // Even an opaque box is for the shader to judge.
    let calls = "ask(RAY_FLAG_SKIP_TRIANGLES | RAY_FLAG_CULL_NON_OPAQUE, 0xff);";
    ask(row(), calls, "4:-1 ");
    // Without anything opaque, both triangles are candidates.
    let calls = &format!("ask(RAY_FLAG_FORCE_NON_OPAQUE | {boxes}, 0xff);");
    ask(row(), calls, "3:-1 ");
    let calls = &format!("ask(RAY_FLAG_FORCE_OPAQUE | {boxes}, 0xff);");
    ask(row(), calls, "0:0 ");
}

#[test]
fn instances_say_which_rays_see_them_and_how() {
    let one = |of: Instance, z: f32| {
        scene(
            [&[
                triangles(true, &[triangle(z)]),
                triangles(false, &[triangle(z + 1.0)]),
            ]],
            [of],
        )
    };
    let own = Instance::default;
    let calls = "ask(0, 0x81); ask(0, 0x42); ask(0, 0xffffff00);";
    ask(
        one(
            Instance {
                mask: 0x82,
                ..own()
            },
            0.0,
        ),
        calls,
        "0:0 0:0 0:-1 ",
    );

    let calls = "ask(0, 1); ask(RAY_FLAG_FORCE_NON_OPAQUE, 1); ask(RAY_FLAG_FORCE_OPAQUE, 1);";
    let is_opaque = Some(false);
    ask(
        one(Instance { is_opaque, ..own() }, 0.0),
        calls,
        "3:-1 3:-1 0:0 ",
    );
    let is_opaque = Some(true);
    ask(
        one(Instance { is_opaque, ..own() }, 0.0),
        calls,
        "0:0 3:-1 0:0 ",
    );

    let calls = "ask(RAY_FLAG_CULL_BACK_FACING_TRIANGLES, 1); ask(RAY_FLAG_CULL_FRONT_FACING_TRIANGLES, 1);";
    ask(one(own(), 0.0), calls, "0:0 0:-1 ");
    let is_flipped = true;
    ask(
        one(
            Instance {
                is_flipped,
                ..own()
            },
            0.0,
        ),
        calls,
        "0:-1 0:0 ",
    );
    let is_two_sided = true;
    ask(
        one(
            Instance {
                is_two_sided,
                ..own()
            },
            0.0,
        ),
        calls,
        "0:0 0:0 ",
    );
    // A mirror does not change the side, because the corners count in the space of the model.
    let mirror = [
        [0.0, 1.0, 0.0, 0.0],
        [1.0, 0.0, 0.0, 0.0],
        [0.0, 0.0, 1.0, 0.0],
    ];
    let transform = mirror;
    ask(
        one(Instance { transform, ..own() }, 0.0),
        calls,
        "0:0 0:-1 ",
    );
    // Nothing can be seen of an instance without an extent, or behind the start of the ray.
    let transform = [mirror[0], mirror[1], [0.0; 4]];
    ask(
        one(Instance { transform, ..own() }, 0.0),
        calls,
        "0:-1 0:-1 ",
    );
    ask(one(own(), -3.0), calls, "0:-1 0:-1 ");
}

#[test]
fn a_search_can_end_early() {
    let source = "
void show<let F : uint>(RayQuery<F> q) { printf(\"%u %g \", q.CommittedStatus(), q.CommittedRayT()); }
[shader(\"compute\")] [numthreads(1, 1, 1)]
void main()
{
    // The first hit is one of the two, whichever comes first.
    RayQuery<RAY_FLAG_ACCEPT_FIRST_HIT_AND_END_SEARCH | RAY_FLAG_SKIP_PROCEDURAL_PRIMITIVES> q;
    q.TraceRayInline(scene, 0, 0xff, along_z(0.25, 0.25));
    uint times = 0;
    while (q.Proceed()) { q.CommitNonOpaqueTriangleHit(); times++; }
    printf(\"%d %d %d \", int(q.CommittedStatus()), int(times <= 1), int(q.CommittedRayT() <= 2));

    // What was committed stays, and nothing new comes.
    RayQuery<> r;
    r.TraceRayInline(scene, RAY_FLAG_SKIP_TRIANGLES, 0xff, along_z(0.25, 0.25));
    show(r);
    while (r.Proceed()) { r.CommitProceduralPrimitiveHit(3.25); r.Abort(); }
    show(r);
    printf(\"%d\\n\", int(r.Proceed()));
}
";
    check(source, row(), "1 1 1 0 100 2 3.25 0\n");
}

#[test]
fn each_thread_has_a_query_of_its_own() {
    // Every thread looks at another cell of a grid, in which the triangle lies as far away as the number of the cell.
    let source = "
struct Finder
{
    RayQuery<RAY_FLAG_FORCE_OPAQUE> q;
    [mutating] void start(float x) { q.TraceRayInline(scene, 0, 0xff, along_z(x, 0.25)); }
    [mutating] float distance() { q.Proceed(); return q.CommittedRayT(); }
}
[shader(\"compute\")] [numthreads(8, 1, 1)]
void main(uint3 id : SV_DispatchThreadID)
{
    Finder all[2];
    all[0].start(id.x + 0.25);
    if (id.x % 3 != 0) all[1].start(7.25 - id.x);
    float own = all[0].distance();
    if (id.x % 3 != 0) own = own * 10 + all[1].distance();
    printf(\"%g \", own);
}
";
    let source = format!("{START}{source}");
    let at = |k: u32| Instance {
        transform: [
            [1.0, 0.0, 0.0, k as f32],
            [0.0, 1.0, 0.0, 0.0],
            [0.0, 0.0, 1.0, k as f32],
        ],
        ..Instance::default()
    };
    let grid = Scene {
        models: List::from([List::from([triangles(false, &[triangle(0.0)])])]),
        instances: (0..8).map(at).collect(),
    };
    for reversed in [false, true] {
        let options = Options {
            order: Order {
                reversed,
                by_wave: false,
            },
            ..Options::default()
        };
        let report = trace(&source, Some(grid.clone()), &options);
        assert_eq!(report.text.as_str(), "1 27 36 4 54 63 7 81 ");
        assert!(report.events.is_empty(), "{:?}", report.events);
    }
}

#[test]
fn questions_without_a_meaning_are_counted() {
    let source = "
[shader(\"compute\")] [numthreads(1, 1, 1)]
void main()
{
    RayQuery<> q;
    #if CASE == 0
    printf(\"%d\", int(q.Proceed()));
    #else
    q.TraceRayInline(scene, RAY_FLAG_CULL_OPAQUE | RAY_FLAG_SKIP_TRIANGLES, 0xff, along_z(0.25, 0.25));
    #if CASE == 1
    printf(\"%u\", q.CommittedInstanceIndex());
    #elif CASE == 2
    q.Proceed();
    printf(\"%g\", q.CandidateTriangleRayT());
    #elif CASE == 3
    q.Proceed();
    q.CommitProceduralPrimitiveHit(101);
    printf(\"%u\", q.CommittedStatus());
    #elif CASE == 4
    q.Proceed();
    q.CommitNonOpaqueTriangleHit();
    printf(\"%u\", q.CommittedStatus());
    #else
    printf(\"%d\", int(q.Proceed()));
    #endif
    #endif
}
";
    for (case, event) in [
        (0, Event::Undefined),
        (1, Event::Undefined),
        (2, Event::Undefined),
        (3, Event::Undefined),
        (4, Event::Undefined),
        (5, Event::MissingResource),
    ] {
        let source = format!("#define CASE {case}\n{START}{source}");
        let scene = (event == Event::Undefined).then(row);
        let report = trace(&source, scene, &Options::default());
        assert_eq!(report.text.as_str(), "0", "{case}");
        assert!(report.times(event) > 0, "{case}: {:?}", report.events);
    }
}

#[test]
fn a_scene_has_an_address() {
    let source = format!(
        "{START}
RWStructuredBuffer<uint> unused;
[shader(\"compute\")] [numthreads(1, 1, 1)]
void main(uniform uint2 address)
{{
    RayQuery<RAY_FLAG_FORCE_OPAQUE> q;
    q.TraceRayInline(RaytracingAccelerationStructure(bit_cast<uint64_t>(address)), 0, 0xff, along_z(0.25, 0.25));
    q.Proceed();
    printf(\"%u %g\\n\", q.CommittedStatus(), q.CommittedRayT());
}}"
    );
    let answer = session(&[("test.slang", &*source)]).compile(&request_to_run("test.slang"));
    let mut inputs =
        Inputs::new(&answer.outputs[0], 0).unwrap_or_else(|| panic!("{}", pages(&answer)));
    let scene = inputs.scene("scene", row()).unwrap();
    let address = inputs.host.address(scene);
    inputs.set("address", &address.to_le_bytes()).unwrap();
    let report = inputs.run([1; 3], &Options::default(), &mut Meter::unlimited());
    assert_eq!(report.unwrap().text.as_str(), "1 1\n");
}

#[test]
fn a_ray_through_many_things_can_be_stopped() {
    let many = scene(
        [&[triangles(true, &vec![triangle(-5.0); 100_000])]],
        [Instance::default()],
    );
    let source = format!(
        "{START}[shader(\"compute\")] [numthreads(1, 1, 1)] void main()
        {{ RayQuery<> q; q.TraceRayInline(scene, 0, 0xff, along_z(0.25, 0.25)); q.Proceed(); }}"
    );
    let answer = session(&[("test.slang", &*source)]).compile(&request_to_run("test.slang"));
    let mut inputs = Inputs::new(&answer.outputs[0], 0).unwrap();
    inputs.scene("scene", many).unwrap();
    let mut meter = Meter::unlimited();
    meter.begin_request(Some(10_000));
    assert!(inputs.run([1; 3], &Options::default(), &mut meter).is_err());
    assert!(meter.used() < 11_000);
}
