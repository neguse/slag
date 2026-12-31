// targets: spirv hlsl-6.9
// A hit object belongs to the shader that made it, so a ray cannot carry it to another one.
struct Seen { HitObject last; float4 color; }
RaytracingAccelerationStructure scene;
RWStructuredBuffer<float4> results;

[shader("raygeneration")]
void send()
{
    RayDesc ray = { float3(0), 0, float3(1), 1 };
    HitObject hit = HitObject::MakeMiss(1, ray);
    HitObject other = HitObject::MakeNop();
    HitObject::Invoke(hit, other);
    TraceRay(scene, 0, 255, 0, 1, 0, ray, other);
    Seen seen;
    TraceRay(scene, 0, 255, 0, 1, 0, ray, seen);
    results[0] = other.IsMiss() ? 1 : seen.color;
}
