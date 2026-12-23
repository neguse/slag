// targets: spirv glsl hlsl dxil
// Resources that the host names by numbers in memory.

struct Object
{
    RWStructuredBuffer<float>.Handle values;
    ConstantBuffer<Light>.Handle light;
    uint texture;
}
struct Light
{
    float3 color;
    float power;
}

StructuredBuffer<Object> objects;
RWStructuredBuffer<float4> colors;

float4 pick(Texture2D<float4> t, SamplerState s) { return t.SampleLevel(s, float2(0.5), 0); }

[shader("compute")]
[numthreads(4, 1, 1)]
void gather(uint3 id : SV_DispatchThreadID, uint group : SV_GroupIndex)
{
    Object o = objects[id.x];
    RWStructuredBuffer<float> values = nonuniform(o.values);
    values[group] += o.light->power;
    Texture2D<float4> t = ResourceDescriptorHeap[o.texture];
    float4 c = pick(t, SamplerDescriptorHeap[0]);
    ByteAddressBuffer raw = ResourceDescriptorHeap[NonUniformResourceIndex(id.y)];
    colors[id.x] = c * float4((*o.light).color, raw.Load<float>(4));
    if (all(uint2(o.values) == uint2(0)))
        colors[id.x] = 0;
}
