RaytracingAccelerationStructure scene_0 : register(t0);

RWStructuredBuffer<float4> image_0 : register(u0);

struct [raypayload] Color_0
{
    float4 value_0 : read(caller, anyhit, closesthit, miss) : write(caller, anyhit, closesthit, miss);
};

static const Color_0 _S2 = { (float4)0.0f };

struct Lamp_0
{
    float3 at_1;
    float power_0;
};

[shader("raygeneration")]
void start()
{
    uint at_0 = DispatchRaysIndex().x;
    float3 _S1 = float3(float(at_0), 0.0f, -1.0f);
    Color_0 color_0 = _S2;
    RayDesc _S3 = { _S1, 0.0099999997764825821f, float3(0.0f, 0.0f, 1.0f), 100.0f };
    TraceRay(scene_0, 1U, 255U, 0U, 0U, 0U, _S3, color_0);
    Lamp_0 lamp_0 = { color_0.value_0.xyz, 1.0f };
    CallShader(2U, lamp_0);
    image_0[at_0] = color_0.value_0 * lamp_0.power_0;
}
