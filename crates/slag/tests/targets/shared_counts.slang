// targets: spirv metal glsl hlsl dxil
// Threads count in the same memory through parameters, so no function may count in a copy.

struct Histogram
{
    int total;
    int lanes[8];

    [mutating]
    void add(int lane, int by)
    {
        InterlockedAdd(total, by);
        InterlockedAdd(lanes[lane], by);
    }
};

groupshared int hits;
groupshared int bits[4];
groupshared Histogram sums;
RWStructuredBuffer<Histogram> histograms;
RWStructuredBuffer<int> result;

[noinline]
void count(inout int n)
{
    InterlockedAdd(n, 1);
}

[noinline]
void countTwice(inout int n)
{
    count(n);
    count(n);
}

[noinline]
void mark(inout int all[4], int i)
{
    InterlockedOr(all[i / 32 % 4], 1 << i % 32);
}

[noinline]
void add(inout Histogram h, int lane)
{
    h.add(lane, 1);
}

[shader("compute")]
[numthreads(64, 1, 1)]
void tally(int i : SV_GroupIndex)
{
    countTwice(hits);
    mark(bits, i);
    add(sums, i % 8);
    add(histograms[1], i % 8);
    count(result[0]);
    GroupMemoryBarrierWithGroupSync();
    result[i + 1] = hits + bits[0] + sums.total;
}
