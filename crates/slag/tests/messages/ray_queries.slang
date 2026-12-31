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

RayQuery<RAY_FLAG_NONE> begin(float3 at)
{
    RayQuery<RAY_FLAG_NONE> query;
    RayDesc ray = { at, 0.01, float3(0, 0, 1), 100 };
    query.TraceRayInline(scene, RAY_FLAG_NONE, 0xff, ray);
    return query;
}

[shader("compute")]
[numthreads(1, 1, 1)]
void in_two_variables(uint3 id : SV_DispatchThreadID)
{
    RayQuery<RAY_FLAG_NONE> first;
    RayQuery<RAY_FLAG_NONE> second;
    first = second = begin(float3(id));
    first.Proceed();
    results[0] = second.CommittedRayT();
}
