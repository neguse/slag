// targets: spirv glsl metal-3.2 hlsl
// No target calculates with the bits of a float atomically, and only some compare floats.

RWStructuredBuffer<float> sums;
RWStructuredBuffer<uint> found;

[shader("compute")]
[numthreads(4, 1, 1)]
void change(uint i : SV_GroupIndex)
{
    float old;
    InterlockedAnd(sums[i], 1.5, old);
    __atomic_compare_exchange(sums[i], old, 2.5);
}
