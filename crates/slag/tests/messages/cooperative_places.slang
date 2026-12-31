// targets: spirv
// Vulkan has cooperative vectors and matrices only in variables of one thread.
groupshared CoopVec<float, 4> shared_vector;
RaytracingAccelerationStructure scene;
RWStructuredBuffer<float> result;

struct Carried
{
    CoopVec<float, 4> numbers;
}

[shader("compute")]
[numthreads(1, 1, 1)]
void in_shared_memory(uint3 id : SV_DispatchThreadID)
{
    CoopVec<float, 4> own = CoopVec<float, 4>(float(id.x));
    shared_vector = own;
    result[0] = own[1];
}

[shader("raygeneration")]
void in_a_payload()
{
    Carried carried;
    carried.numbers = CoopVec<float, 4>(1.0);
    RayDesc ray = {};
    TraceRay(scene, 0, 255, 0, 0, 0, ray, carried);
    result[1] = carried.numbers[2];
}
