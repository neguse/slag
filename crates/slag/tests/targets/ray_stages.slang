// targets: spirv glsl hlsl dxil
// Shaders that rays run, with a record for each and values that go from one to the next.

struct Payload { float4 color; uint depth; }
struct Sphere { float3 center; float radius; }
struct Hit { float3 normal; }
struct Light { float3 at; float3 color; }

RaytracingAccelerationStructure scene;
RWTexture2D<float4> image;
StructuredBuffer<Sphere> spheres;
[[vk::shader_record]] ConstantBuffer<Sphere> record;

float4 follow(float3 from, float3 to, uint depth)
{
    RayDesc ray = { from, 0.01, normalize(to - from), 1000 };
    Payload p = { float4(0), depth };
    TraceRay(scene, RAY_FLAG_CULL_BACK_FACING_TRIANGLES, 0xff, 0, 1, 0, ray, p);
    return p.color;
}

[shader("raygeneration")]
void start(uniform float3 eye)
{
    let at = DispatchRaysIndex().xy;
    let to = float3(float2(at) / DispatchRaysDimensions().xy, 1);
    image[at] = follow(eye, to, 0);
}

[shader("miss")]
void sky(inout Payload p) { p.color = float4(WorldRayDirection(), RayTMin()); }

[shader("closesthit")]
void shade(inout Payload p, in Hit hit)
{
    let at = WorldRayOrigin() + WorldRayDirection() * RayTCurrent();
    let normal = mul((float3x3)ObjectToWorld3x4(), hit.normal);
    Light light = { at, 0 };
    CallShader(InstanceID(), light);
    p.color.rgb = light.color * dot(normal, normalize(light.at - at));
    if (p.depth < 3)
        p.color += follow(at, reflect(WorldRayDirection(), normal), p.depth + 1);
}

[shader("anyhit")]
void filter(inout Payload p, in BuiltInTriangleIntersectionAttributes at)
{
    p.depth++;
    if (at.barycentrics.x < 0.1) IgnoreHit();
    if (HitKind() == HIT_KIND_TRIANGLE_BACK_FACE || (RayFlags() & RAY_FLAG_FORCE_OPAQUE) != 0)
        AcceptHitAndEndSearch();
    p.color.a = InstanceIndex() + GeometryIndex();
}

[shader("intersection")]
void intersect()
{
    let sphere = spheres[PrimitiveIndex()];
    let away = ObjectRayOrigin() - sphere.center;
    let b = dot(away, ObjectRayDirection());
    let root = b * b - dot(away, away) + sphere.radius * record.radius;
    if (root < 0) return;
    let near = -b - sqrt(root);
    if (!ReportHit(near, 1, Hit(away + near * ObjectRayDirection())))
        ReportHit(near + 2 * sqrt(root), 2, Hit(-away * RayTCurrent()));
}

[shader("callable")]
void lamp(inout Light light) { light.color = record.center / dot(light.at, light.at); }
