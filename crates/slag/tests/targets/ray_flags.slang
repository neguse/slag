// targets: spirv glsl dxil
// Some flags belong to features that a module has to name, also when only a part of the flags is known.
RaytracingAccelerationStructure scene;
RWStructuredBuffer<float> results;
struct Payload { float distance; }

RayDesc ray() { return { float3(0.0), 0.0, float3(0.0, 0.0, 1.0), 100.0 }; }

[shader("compute")] [numthreads(1, 1, 1)]
void ask(uint3 id : SV_DispatchThreadID)
{
    RayQuery<RAY_FLAG_FORCE_OMM_2_STATE> query;
    query.TraceRayInline(scene, id.x, 0xff, ray());
    query.Proceed();
    results[0] = query.CommittedRayT();
}

[shader("raygeneration")]
void start()
{
    Payload payload = { 0.0 };
    TraceRay(scene, RAY_FLAG_SKIP_TRIANGLES, 0xff, 0, 0, 0, ray(), payload);
    results[1] = payload.distance;
}
