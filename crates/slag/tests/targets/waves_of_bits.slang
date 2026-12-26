// targets: metal wgsl hlsl dxil
// Which values threads can exchange differs from target to target, so some go as other numbers and come back.
StructuredBuffer<int3> numbers;
RWStructuredBuffer<int4> results;

[shader("compute")]
[numthreads(8, 8, 1)]
void exchange(uint thread : SV_GroupIndex)
{
    int3 own = numbers[thread];
    bool2 is_large = own.xy > 9;
    bool2 first = WaveReadLaneFirst(is_large);
    bool some = WaveActiveBitOr(first.x);
    bool beside = QuadReadAcrossX(first.y);
    int3 same = WaveActiveBitAnd(own);
    results[thread] = int4(same, some && beside ? 1 : 0);
}
