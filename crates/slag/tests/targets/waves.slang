// targets: spirv glsl hlsl dxil
// Operations over the threads of a wave that have the same key.

RWStructuredBuffer<uint> keys;
RWStructuredBuffer<float> sums;
RWStructuredBuffer<uint> bits;

[shader("compute")]
[numthreads(64, 1, 1)]
void sets(uint3 id : SV_DispatchThreadID)
{
    uint i = id.x;
    uint4 set = WaveMatch(keys[i]);
    float x = sums[i];
    sums[i] = WaveMultiPrefixSum(x, set) + WaveMultiPrefixInclusiveProduct(float2(x, 2), set).y;
    bits[i] = WaveMultiPrefixBitAnd(i, set) + WaveMultiPrefixInclusiveBitOr(i, set);
    AllMemoryBarrierWithWaveSync();
    bits[i] += WavePrefixBitXor(i) + WaveMaskPrefixSum(WaveGetActiveMask(), i);
    GroupMemoryBarrierWithWaveMaskSync(3);
    sums[i] += WaveMaskSum(5, float2x2(x))[1].x;
}
