// targets: spirv metal hlsl wgsl
// Each of these works in other stages, or on other targets.

RWStructuredBuffer<uint> counts;
RWStructuredBuffer<Atomic<uint>> numbers;
Texture2D<float4> image;
SamplerState smooth;
groupshared uint together[4];

// Two shaders use it, and only one of them can.
void order()
{
    GroupMemoryBarrierWithGroupSync();
}

[shader("compute")]
[numthreads(4, 1, 1)]
void waiting(uint i : SV_GroupIndex)
{
    together[i] = i;
    order();
    counts[i] = together[i ^ 1];
}

[shader("fragment")]
float4 alone(float2 at : AT) : SV_Target
{
    order();
    return at.xyxy;
}

[shader("vertex")]
float4 sharing(uint i : SV_VertexID) : SV_Position
{
    return together[i];
}

[shader("vertex")]
float4 squares(float4 at : AT) : SV_Position
{
    return QuadReadAcrossX(at);
}

[shader("vertex")]
float4 waves(float4 at : AT) : SV_Position
{
    return WaveActiveSum(at) + WaveGetLaneIndex();
}

[shader("vertex")]
float4 numbered(float4 at : AT) : SV_Position
{
    return at * numbers[0].load();
}

[shader("compute")]
[numthreads(4, 1, 1)]
void sampling(uint i : SV_GroupIndex)
{
    counts[i] = uint(image.Sample(smooth, float2(i)).x);
}
