uniform uint64_t address;
RWStructuredBuffer<int> output;

[shader("compute")] [numthreads(1, 1, 1)]
void fill()
{
    RayQuery<RAY_FLAG_NONE> query;
    RayDesc ray = { float3(0), 0, float3(0, 0, 1), 9 };
    query.TraceRayInline(RaytracingAccelerationStructure(address), 0, 0xff, ray);
    output[0] = query.CandidateGeometryIndex();
}
