RWStructuredBuffer<uint> counts_0 : register(u1);

float4 fragment(nointerpolation uint i_0 : NUMBER) : SV_Target
{
    counts_0[i_0] = WaveGetLaneIndex();
    DeviceMemoryBarrier();
    return (float4)float(counts_0[i_0 ^ 1U]);
}

[shader("compute")]
[numthreads(4, 1, 1)]
void compute(uint i_1 : SV_GroupIndex)
{
    counts_0[i_1] = i_1;
    AllMemoryBarrier();
    counts_0[i_1 + 4U] = counts_0[i_1 ^ 1U];
}
