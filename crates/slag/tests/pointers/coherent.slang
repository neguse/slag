// Loads and stores that name the threads that see them. `validate.py` does not find this file, because not every target can compile it.

groupshared int turn;
RWStructuredBuffer<int> result;
RWByteAddressBuffer raw;
uniform int4* place;

[numthreads(4, 1, 1)]
void compute_main(uint index : SV_GroupIndex)
{
    if (index == 0)
        storeCoherent<4, MemoryScope::Workgroup>(&turn, 7);
    GroupMemoryBarrierWithGroupSync();
    int mine = loadCoherent<4, MemoryScope::Workgroup>(&turn);
    storeCoherent<16, MemoryScope::Device>(place + index, int4(mine));
    int4 other = loadCoherent<16, MemoryScope::QueueFamily>(place + (index ^ 1));
    storeCoherent<4, MemoryScope::Subgroup>(&result[index], other.x);
    int old;
    InterlockedAdd(result[4], 1, old);
    raw.Store(index * 4, raw.Load(16) + old);
    result[index + 5] = turn;
    AllMemoryBarrier();
}
