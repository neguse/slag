// targets: spirv glsl
// capabilities: spvShaderInvocationReorderNV spvRayTracingMotionBlurNV GL_NV_shader_invocation_reorder GL_NV_ray_tracing_motion_blur

struct Path { float4 color; };
struct Ball { float3 normal; };

RaytracingAccelerationStructure scene;
RWStructuredBuffer<float4> results;

[shader("raygeneration")]
void known()
{
    Path path = { float4(0) };
    RayDesc ray = { float3(0), 0.01, float3(1), 100 };
    HitObject hit = HitObject::MakeHit(scene, 1, 2, 3, 4, 5, 6, ray, Ball(float3(1)));
    HitObject::Invoke(hit, path);
    hit = HitObject::MakeHit(9, scene, 1, 2, 3, 4, ray, float2(1));
    HitObject::Invoke(hit, path);
    hit = HitObject::MakeMiss(1, ray);
    HitObject::Invoke(hit, path);
    results[0] = path.color;
}

[shader("raygeneration")]
void moving()
{
    Path path = { float4(0) };
    RayDesc ray = { float3(0), 0.01, float3(1), 100 };
    HitObject hit = HitObject::TraceMotionRay(scene, RAY_FLAG_NONE, 0xff, 0, 1, 0, ray, 0.5, path);
    results[0] = hit.GetCurrentTime();
    hit = HitObject::MakeMotionHit(scene, 1, 2, 3, 4, 5, 6, ray, 0.25, Ball(float3(1)));
    ReorderThread(hit);
    hit = HitObject::MakeMotionHit(9, scene, 1, 2, 3, 4, ray, 0.75, Ball(float3(1)));
    HitObject::Invoke(hit, path);
    hit = HitObject::MakeMotionMiss(1, ray, 0.5);
    HitObject::Invoke(hit, path);
    results[1] = path.color;
}
