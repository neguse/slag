// targets: spirv
// capabilities: spvDescriptorHeapEXT
// Resources from the two heaps that the device binds as a whole.

struct Object
{
    RWStructuredBuffer<float>.Handle values;
    ConstantBuffer<Light>.Handle light;
    Sampler2D<float4>.Handle color;
    Sampler2DShadow.Handle shadow;
    uint counts;
}
struct Light
{
    float3x4 place;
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
    o.values[group] += o.light->power;
    uint length, stride;
    o.values.GetDimensions(length, stride);

    float4 c = o.color.SampleLevel(float2(0.5), 0) + o.light->place[1];
    c.x *= o.shadow.SampleCmpLevelZero(float2(0.5), 0.25) + o.shadow.SampleLevelZero(float2(0.25));

    RWTexture2D<uint> counts = ResourceDescriptorHeap[o.counts];
    InterlockedAdd(counts[id.xy], length);
    RWTexture2D<float4> image = id.y > 2 ? RWTexture2D<float4>(ResourceDescriptorHeap[1]) : RWTexture2D<float4>(ResourceDescriptorHeap[id.z]);
    image[id.xy] = c;

    // Two types see the bytes of one buffer.
    RWByteAddressBuffer raw = ResourceDescriptorHeap[id.z];
    raw.Store(0, raw.Load<float4>(16));
    raw.InterlockedMax(4, id.z);
    colors[id.x] = c * pick(ResourceDescriptorHeap[7], SamplerDescriptorHeap[0]);
}
