struct Nothing { }
RaytracingAccelerationStructure scene;
RWStructuredBuffer<float> output;

[shader("compute")] [numthreads(1, 1, 1)]
void fill()
{
    RayDesc ray = { float3(0), 0, float3(0, 0, 1), 9 };
    Nothing payload;
    TraceRay(scene, 0, 0xff, 0, 0, 0, ray, payload);
    CallShader(0, payload);
    output[0] = 1;
}
