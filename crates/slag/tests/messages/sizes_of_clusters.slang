// targets: spirv glsl
RWStructuredBuffer<uint> values;
[shader("compute")]
[numthreads(64, 1, 1)]
void clusters(uint3 id : SV_DispatchThreadID)
{
    uint x = values[id.x];
    values[id.x] = WaveClusteredSum(x, 3) + WaveClusteredMax(uint2(x, 1), 0).y + WaveClusteredBitAnd(x, 4);
    values[id.x] += WaveClusteredRotate(x, 1, 6) + WaveClusteredRotate(x, 1, 8);
}
