StructuredBuffer<int3> numbers_0 : register(t0);

RWStructuredBuffer<int4> results_0 : register(u0);

[shader("compute")]
[numthreads(8, 8, 1)]
void exchange(uint thread_0 : SV_GroupIndex)
{
    int3 own_0 = numbers_0[thread_0];
    bool2 first_0 = WaveReadLaneFirst(own_0.xy > 9L);
    bool beside_0 = QuadReadAcrossX(first_0.y);
    results_0[thread_0] = int4(int3(WaveActiveBitAnd(uint3(own_0))), bool(WaveActiveBitOr(uint(first_0.x))) && beside_0 ? 1L : int(0));
}
