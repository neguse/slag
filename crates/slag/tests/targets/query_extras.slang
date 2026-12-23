// targets: spirv glsl
// What only some devices know about the hit of a ray query.

RaytracingAccelerationStructure scene;
RWStructuredBuffer<float4> results;

[shader("compute")]
[numthreads(1, 1, 1)]
void main(uint3 id : SV_DispatchThreadID)
{
    RayDesc ray = { float3(0), 0, float3(0, 0, 1), 100 };
    RayQuery<RAY_FLAG_NONE> query;
    query.TraceRayInline(scene, RAY_FLAG_NONE, 0xff, ray);
    while (query.Proceed())
    {
        if (query.CandidateIsNonOpaqueSphereNV())
            query.CommitProceduralPrimitiveHit(query.CandidateSphereObjectPositionAndRadiusNV().w);
        else if (query.CandidateProceduralPrimitiveNonOpaque())
            query.CommitProceduralPrimitiveHit(1);
    }
    float3 corners[3] = query.CommittedGetIntersectionTriangleVertexPositions();
    results[0] = float4(corners[id.x], query.CommittedClusterID());
    results[1] = query.CommittedInstanceContributionToHitGroupIndex();
    if (query.CommittedIsLssNV())
        results[2] = query.CommittedLssObjectPositionsAndRadiiNV()[1] * query.CommittedLssHitParameterNV();
}
