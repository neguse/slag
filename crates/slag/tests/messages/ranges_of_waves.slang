// targets: hlsl wgsl
// The numbers are the fewest lanes, the most lanes, and the best number for the shader.

RWStructuredBuffer<uint> results;

[shader("compute")]
[numthreads(64, 1, 1)]
[WaveSize(8, 64, 32)]
void fits(uint i : SV_GroupIndex)
{
    results[i] = WaveActiveSum(i);
}
