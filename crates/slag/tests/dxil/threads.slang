// Memory that a group shares, barriers, atomic operations and waves.
StructuredBuffer<uint> input : register(t0);
RWStructuredBuffer<uint> output : register(u0);

groupshared uint table[8][2];
groupshared int highest;
groupshared float2 pairs[8];

[shader("compute")]
[numthreads(4, 2, 1)]
void main(uint3 group : SV_GroupID, uint3 inside : SV_GroupThreadID, uint n : SV_GroupIndex, uint3 id : SV_DispatchThreadID)
{
    if (n == 0)
        highest = -100;
    table[n][0] = input[n] >> 8;
    table[n][1] = 0;
    pairs[n] = float2(n, inside.y);
    GroupMemoryBarrierWithGroupSync();
    int old;
    InterlockedMax(highest, int(input[n] & 0xff) - 128, old);
    InterlockedAdd(table[(n + 1) & 7][1], n + 1);
    uint before;
    InterlockedCompareExchange(table[n][0], input[n] >> 8, 5, before);
    GroupMemoryBarrierWithGroupSync();
    uint at = group.x * 40 + n * 4;
    output[at] = table[(n + 3) & 7][0] + table[n][1];
    output[at + 1] = uint(highest) + (before & 1);
    output[at + 2] = asuint(pairs[n ^ 1].x + pairs[n ^ 4].y) + id.y;
    output[at + 3] = WaveActiveSum(n) + WavePrefixSum(1u) * 100 + (WaveActiveAnyTrue(n == 3) ? 1000 : 0);
    uint ignored;
    InterlockedOr(output[group.x * 40 + 32], 1u << n, ignored);
    InterlockedMin(output[group.x * 40 + 33], input[n], ignored);
    let far = WaveReadLaneAt(n * 3, 5);
    if (WaveIsFirstLane())
        output[group.x * 40 + 34] = far;
    else if ((n & 1) == 0)
        output[group.x * 40 + 34 + n] = WaveActiveMax(input[n]) + WaveReadLaneFirst(n);
}
