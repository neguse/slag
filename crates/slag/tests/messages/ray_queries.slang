// What no target can do with a ray query.

struct Search { RayQuery<RAY_FLAG_NONE> query; uint steps; };

RaytracingAccelerationStructure scene;
RWStructuredBuffer<float> results;
static Search shared;

[shader("compute")]
[numthreads(1, 1, 1)]
void nearest(uint3 id : SV_DispatchThreadID)
{
    RayDesc ray = { float3(id), 0.01, float3(0, 0, 1), 100 };
    shared.query.TraceRayInline(scene, RAY_FLAG_NONE, 0xff, ray);
    RayQuery<RAY_FLAG_NONE> first;
    first.TraceRayInline(scene, RAY_FLAG_NONE, 0xff, ray);
    RayQuery<RAY_FLAG_NONE> second = first;
    first.Proceed();
    results[0] = second.CommittedRayT() + shared.query.CommittedRayT();
}
