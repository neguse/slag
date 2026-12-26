// targets: spirv glsl hlsl dxil metal
// The threads of a wave can wait for each other in every stage, also where there is no group.

RWStructuredBuffer<uint> counts;

[shader("fragment")]
float4 fragment(nointerpolation uint i : NUMBER) : SV_Target
{
    counts[i] = WaveGetLaneIndex();
    AllMemoryBarrierWithWaveSync();
    return counts[i ^ 1];
}

[shader("compute")]
[numthreads(4, 1, 1)]
void compute(uint i : SV_GroupIndex)
{
    counts[i] = i;
    AllMemoryBarrierWithWaveSync();
    counts[i + 4] = counts[i ^ 1];
}
