// targets: spirv glsl
// Operations over neighbouring threads of a wave, and those over sets that HLSL lacks.

RWStructuredBuffer<uint> values;
RWStructuredBuffer<half> halves;

[shader("compute")]
[numthreads(64, 1, 1)]
void clusters(uint3 id : SV_DispatchThreadID)
{
    uint i = id.x;
    uint x = values[i];
    uint4 set = WaveMatch(x);
    values[i] = WaveClusteredSum(x, 4) + WaveClusteredMax(uint2(x, i), 8).y + WaveClusteredBitAnd(x, 2);
    values[i] += WaveRotate(x, i) + WaveClusteredRotate(x, 1, 4);
    values[i] += WaveMultiProduct(x, set) + WaveMultiPrefixInclusiveMin(x, set) + WaveMultiPrefixExclusiveMax(int(x), set);
    values[i] += uint(WaveMultiBitXor(x > 2, set));
    halves[i] = WaveMultiMin(halves[i], set);
}
