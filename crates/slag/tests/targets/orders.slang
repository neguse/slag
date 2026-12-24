// targets: spirv metal-3.2 glsl hlsl dxil
// Only SPIR-V has atomic operations that order other accesses. The others get barriers around weak ones.

struct Job { uint kind; float weight; };

RWStructuredBuffer<Job> jobs;
RWStructuredBuffer<Atomic<uint>> state;
RWStructuredBuffer<float> results;
groupshared Atomic<uint> taken;
groupshared float shared_weight;

[shader("compute")]
[numthreads(8, 1, 1)]
void work(uint3 id : SV_DispatchThreadID, uint at : SV_GroupIndex)
{
    if (at == 0)
    {
        shared_weight = jobs[id.x].weight;
        taken.store(1, MemoryOrder.Release);
        jobs[id.x + 8].kind = 7;
        state[1].store(1, MemoryOrder.Release);
    }
    else if (taken.load(MemoryOrder.Acquire) != 0)
    {
        results[id.x] = shared_weight;
    }
    if (state[0].exchange(2, MemoryOrder.AcquireRelease) == 1)
        jobs[0].kind = state[2].compareExchange(3, 4, MemoryOrder.AcquireRelease, MemoryOrder.Acquire);
    state[3].add(1);
    // A single thread passes this one.
    if (at == 1)
        DeviceMemoryBarrier();
}

[shader("fragment")]
float4 paint() : SV_Target
{
    if (state[1].load(MemoryOrder.Acquire) == 0)
        discard;
    return jobs[8].weight;
}
