// targets: hlsl dxil
// Direct3D can move a float atomically, but it calculates only with integers.

RWStructuredBuffer<Atomic<float>> sums;
RWByteAddressBuffer raw;

[shader("compute")]
[numthreads(4, 1, 1)]
void add(uint i : SV_GroupIndex)
{
    sums[i].add(1.5);
    float old;
    raw.InterlockedAddF32(4 * i, 1.5, old);
    sums[i + 1].store(sums[i].max(old));
}
