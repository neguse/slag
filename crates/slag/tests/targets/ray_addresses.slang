// targets: spirv glsl hlsl dxil
// Vulkan names what rays can hit by an address, and Direct3D by a place in the heap.
struct Node
{
    DescriptorHandle<RaytracingAccelerationStructure> scene;
    uint mask;
}
StructuredBuffer<Node> nodes;
uniform DescriptorHandle<RaytracingAccelerationStructure> world;
RWStructuredBuffer<float> distances;

float nearest(RaytracingAccelerationStructure scene, uint mask)
{
    RayDesc ray = { float3(0.0), 0.0, float3(0.0, 0.0, 1.0), 100.0 };
    RayQuery<RAY_FLAG_FORCE_OPAQUE> query;
    query.TraceRayInline(scene, 0, mask, ray);
    query.Proceed();
    return query.CommittedRayT();
}

[shader("compute")] [numthreads(1, 1, 1)]
void main(uint3 id : SV_DispatchThreadID)
{
    RaytracingAccelerationStructure scene = world;
    if (nodes[id.x].mask != 0)
        scene = nodes[id.x].scene;
    distances[id.x] = nearest(scene, 0xff);
}
