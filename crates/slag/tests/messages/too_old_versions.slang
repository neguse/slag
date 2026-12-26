// targets: metal-2.3 hlsl-6.4 dxil-6.4
// The host says which version the devices have, and code that needs a later one is refused instead of written.
RaytracingAccelerationStructure scene;
RWStructuredBuffer<float> depths;

[shader("compute")]
[numthreads(8, 8, 1)]
void trace(uint3 i : SV_DispatchThreadID)
{
    RayDesc ray = { float3(i.xy, 0), 0, float3(0, 0, 1), 100 };
    RayQuery<RAY_FLAG_FORCE_OPAQUE> query;
    query.TraceRayInline(scene, 0, 0xff, ray);
    query.Proceed();
    depths[i.x] = query.CommittedRayT();
}
