groupshared int hits_0;

groupshared int bits_0[4L];

struct Histogram_0
{
    int total_0;
    int lanes_0[8L];
};

groupshared Histogram_0 sums_0;

struct Histogram_1
{
    int total_1;
    int lanes_1[8L];
};

RWStructuredBuffer<Histogram_1> histograms_0 : register(u0);

RWStructuredBuffer<int> result_0 : register(u1);

[shader("compute")]
[numthreads(64, 1, 1)]
void tally(uint i_0 : SV_GroupIndex)
{
    int i_1 = int(i_0);
    InterlockedAdd(hits_0, 1L);
    InterlockedAdd(hits_0, 1L);
    InterlockedOr(bits_0[i_1 / 32L % 4L], 1L << (i_1 % 32L));
    int lane_0 = i_1 % 8L;
    InterlockedAdd(sums_0.total_0, 1L);
    InterlockedAdd(sums_0.lanes_0[lane_0], 1L);
    InterlockedAdd(histograms_0[1L].total_1, 1L);
    InterlockedAdd(histograms_0[1L].lanes_1[lane_0], 1L);
    InterlockedAdd(result_0[int(0)], 1L);
    GroupMemoryBarrierWithGroupSync();
    result_0[int(uint(i_1) + 1U)] = int(uint(hits_0) + uint(bits_0[int(0)]) + uint(sums_0.total_0));
}
