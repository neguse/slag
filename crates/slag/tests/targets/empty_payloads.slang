// targets: spirv glsl
// A shader that is called with nothing still needs a variable to be called with, also when a helper passes it on.
struct Nothing {}
struct Holder { Nothing inside; }
struct Hit { float distance; }

RaytracingAccelerationStructure scene;
RWStructuredBuffer<float> result;

[noinline]
void follow(RayDesc ray, inout Nothing payload)
{
    TraceRay(scene, 0, 0xff, 0, 0, 0, ray, payload);
}

[shader("raygeneration")]
void start()
{
    RayDesc ray = { float3(0), 0, float3(0, 0, 1), 100 };
    Nothing nothing;
    follow(ray, nothing);
    TraceRay(scene, 0, 0xff, 1, 0, 1, ray, nothing);
    Holder holder;
    TraceRay(scene, 0, 0xff, 2, 0, 2, ray, holder);
    Hit hit = { 1 };
    TraceRay(scene, 0, 0xff, 3, 0, 3, ray, hit);
    CallShader(4, nothing);
    result[0] = hit.distance;
}

[shader("miss")]
void sky(inout Nothing payload) { result[1] = 1; }
