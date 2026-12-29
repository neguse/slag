// targets: metal
// All buffers of an entry point share one kind of number, and so do textures and samplers.
ConstantBuffer<int4> from_host : register(b0);
RWStructuredBuffer<int> result : register(u0);
StructuredBuffer<int> list : register(t1);
Texture2D<float4> image : register(t0, space0);
Texture2D<float4> other : register(t0, space1);
RWTexture2D<float4> drawn : register(u3);
SamplerState near : register(s40);
ConstantBuffer<int4> far : register(b31);

[shader("compute")]
[numthreads(1, 1, 1)]
void run()
{
    result[0] = from_host.x + list[0] + far.x;
    float4 color = image.SampleLevel(near, float2(0), 0) + other.SampleLevel(near, float2(0), 0);
    drawn[uint2(0)] = color;
}
