// targets: spirv glsl hlsl dxil metal
// Rays that a shader follows by itself, with queries in every place where a program can have one.

struct Scene
{
    RaytracingAccelerationStructure geometry;
    float reach;
};

struct Search
{
    RayQuery<RAY_FLAG_ACCEPT_FIRST_HIT_AND_END_SEARCH | RAY_FLAG_SKIP_PROCEDURAL_PRIMITIVES> query;
    uint steps;
};

RaytracingAccelerationStructure scene;
ParameterBlock<Scene> far;
RWStructuredBuffer<float4> results;
static RayQuery<RAY_FLAG_NONE> shared;

RayDesc ray_to(float3 place, float reach)
{
    RayDesc ray;
    ray.Origin = 0;
    ray.TMin = 0.01;
    ray.Direction = normalize(place);
    ray.TMax = reach;
    return ray;
}

RayQuery<RAY_FLAG_NONE> started(float3 place)
{
    RayQuery<RAY_FLAG_NONE> query;
    query.TraceRayInline(scene, RAY_FLAG_CULL_BACK_FACING_TRIANGLES, 0xff, ray_to(place, 100));
    return query;
}

void finish(inout Search search)
{
    while (search.query.Proceed())
        search.steps++;
}

bool is_hidden(float3 place)
{
    Search search;
    search.steps = 0;
    search.query.TraceRayInline(far.geometry, RAY_FLAG_NONE, 0x0f, ray_to(place, far.reach));
    finish(search);
    return search.query.CommittedStatus() != COMMITTED_NOTHING && search.steps < 10;
}

float4 describe<let flags : RAY_FLAG>(RayQuery<flags> query)
{
    float4 text = float4(query.CommittedRayT(), query.CommittedTriangleBarycentrics(), query.RayFlags());
    text.xyz += mul(float4(query.CommittedObjectRayOrigin(), 1), query.CommittedObjectToWorld4x3());
    text.xyz += mul(query.CommittedWorldToObject3x4(), float4(query.WorldRayDirection(), query.RayTMin()));
    text.w += query.CommittedInstanceIndex() + query.CommittedInstanceID() * 2;
    text.w += query.CommittedPrimitiveIndex() + query.CommittedGeometryIndex() * 2;
    return query.CommittedTriangleFrontFace() ? text : -text;
}

[shader("compute")]
[numthreads(8, 8, 1)]
void nearest(uint3 id : SV_DispatchThreadID)
{
    RayQuery<RAY_FLAG_NONE> query = started(id);
    while (query.Proceed())
    {
        if (query.CandidateType() == CANDIDATE_NON_OPAQUE_TRIANGLE)
        {
            if (query.CandidateTriangleRayT() > 1 && query.CandidateTriangleBarycentrics().x < 0.5)
                query.CommitNonOpaqueTriangleHit();
        }
        else if (query.CandidateObjectRayDirection().y > 0)
            query.CommitProceduralPrimitiveHit(length(query.CandidateObjectRayOrigin()));
        else if (query.CandidatePrimitiveIndex() == 7)
            query.Abort();
    }
    results[id.x] = query.CommittedStatus() == COMMITTED_TRIANGLE_HIT ? describe(query) : 0;
}

[shader("compute")]
[numthreads(1, 1, 1)]
void several(uint3 id : SV_DispatchThreadID)
{
    RayQuery<RAY_FLAG_FORCE_OPAQUE> queries[3];
    for (int i = 0; i < 3; i++)
    {
        queries[i].TraceRayInline(scene, RAY_FLAG_NONE, 0xff, ray_to(id + i, 10));
        queries[i].Proceed();
    }
    shared.TraceRayInline(scene, RAY_FLAG_NONE, 0xff, ray_to(id, 10));
    shared.Proceed();
    results[id.x] = describe(queries[id.x % 3]) + describe(shared);
}

[shader("fragment")]
float4 shade(float3 place : PLACE) : SV_Target
{
    return is_hidden(place) ? 0.2 : 1;
}
