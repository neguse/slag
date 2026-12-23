// What a host has to know to build pipelines for ray tracing.

interface IColor { float3 get(); }
struct Plain : IColor { float3 color; float3 get() { return color; } }
struct Material<T : IColor> { T color; float roughness; }

struct Payload { float4 color; uint depth; float2 spread[2]; }
struct Bent { float3 normal; uint kind; }
struct Light { float3 at; float power; }

RaytracingAccelerationStructure scene;
RaytracingAccelerationStructure levels[2];
RWTexture2D<float4> image;
ConstantBuffer<Material<Plain>> common;
[[vk::shader_record]] ConstantBuffer<Light> record;

[shader("raygeneration")]
void start(uniform float3 eye, uniform Texture2D sky)
{
    RayDesc ray = { eye, 0, float3(0, 0, 1), 100 };
    Payload p = {};
    TraceRay(scene, 0, 0xff, 0, 1, 0, ray, p);
    TraceRay(levels[1], 0, 0xff, 0, 1, 0, ray, p);
    image[DispatchRaysIndex().xy] = p.color + sky[uint2(0)] * common.roughness;
}

[shader("miss")]
void miss(inout Payload p) { p.color = float4(common.color.get(), 1); }

[shader("closesthit")]
void shade(uniform ParameterBlock<Material<Plain>> own, inout Payload p, in BuiltInTriangleIntersectionAttributes at)
{
    p.color = float4(own.color.get(), at.barycentrics.x);
    Light light = record;
    CallShader(0, light);
}

[shader("anyhit")]
void filter(inout Payload p, Bent hit) { if (hit.kind == 0) IgnoreHit(); }

[shader("intersection")]
void bend(uniform float radius) { Bent hit = {}; ReportHit(radius, 0, hit); }

[shader("callable")]
void lamp(inout Light light, uniform Light own) { light = own; }
