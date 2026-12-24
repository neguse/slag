// targets: metal
// The host writes the numbers of resources into buffers.
struct Surface
{
    DescriptorHandle<Texture2D<float4>> color;
    DescriptorHandle<SamplerState> filter;
    DescriptorHandle<RWStructuredBuffer<float4>> list;
    float2 scale;
};

StructuredBuffer<Surface> surfaces;
ByteAddressBuffer raw;
RWStructuredBuffer<float4> result;

// The numbers can also be the resources themselves.
struct Own
{
    Texture2D<float4> color;
    SamplerState filter;
};
StructuredBuffer<Own> own;

[shader("compute")]
[numthreads(4, 1, 1)]
void computeMain(uint3 id: SV_DispatchThreadID)
{
    Surface s = surfaces[id.x];
    float4 c = s.color.SampleLevel(s.filter, float2(id.xy) * s.scale, 0);
    s.list[id.y] = c;
    DescriptorHandle<Texture2D<float4>> other = raw.Load<DescriptorHandle<Texture2D<float4>>>(id.x * 8);
    result[id.x] = c + other[id.xy] + own[id.x].color.SampleLevel(own[id.y].filter, float2(id.xy), 0);
}
