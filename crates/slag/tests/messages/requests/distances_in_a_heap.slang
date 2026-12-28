RWStructuredBuffer<float> result;

[shader("raygeneration")]
void main(uniform DescriptorHandle<RaytracingAccelerationStructure> scene)
{
    float payload = 1;
    RayDesc ray = { float3(0), 0, float3(1), 1 };
    TraceRay(scene, RAY_FLAG_NONE, 0xff, 0, 0, 0, ray, payload);
    result[0] = payload;
}
