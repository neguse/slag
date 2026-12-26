RWStructuredBuffer<uint> counts_0 : register(u1);

RWTexture2D<float4> painted_0 : register(u2);

float4 fragment(float4 at_0 : SV_Position) : SV_Target
{
    counts_0[int(0)] = 1U;
    painted_0[uint2(at_0.xy)] = (float4)1.0f;
    DeviceMemoryBarrier();
    DeviceMemoryBarrier();
    return (float4)float(counts_0[1L]);
}

[shader("compute")]
[numthreads(4, 1, 1)]
void compute(uint i_0 : SV_GroupIndex)
{
    counts_0[i_0] = 1U;
    AllMemoryBarrier();
    counts_0[i_0 + 4U] = counts_0[i_0 ^ 1U];
}
