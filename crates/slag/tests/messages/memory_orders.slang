// targets: spirv wgsl metal-3.1
RWStructuredBuffer<Atomic<uint>> state;
RWStructuredBuffer<uint> data;

[shader("compute")]
[numthreads(8, 1, 1)]
void run(uint3 id : SV_DispatchThreadID)
{
    data[id.x] = 1;
    state[0].store(1, MemoryOrder.Release);
    state[1].add(1, MemoryOrder.SeqCst);
    state[2].add(1);
}
