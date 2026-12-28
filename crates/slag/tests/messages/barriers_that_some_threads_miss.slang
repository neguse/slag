// targets: metal wgsl
RWStructuredBuffer<uint> results;
groupshared uint shared[8];

[shader("compute")]
[numthreads(8, 1, 1)]
void branch(uint i : SV_GroupIndex)
{
    shared[i] = i;
    if (i > 2)
        GroupMemoryBarrierWithGroupSync();
    results[i] = shared[7 - i];
}

void meet()
{
    GroupMemoryBarrierWithGroupSync();
}

// Each thread leaves this loop in a round of its own.
[shader("compute")]
[numthreads(8, 1, 1)]
void rounds(uint i : SV_GroupIndex)
{
    for (uint k = 0; k < i; k++)
    {
        meet();
        results[i] += shared[7 - i];
    }
}

[shader("compute")]
[numthreads(8, 1, 1)]
void leaves(uint3 id : SV_DispatchThreadID)
{
    if (id.x > 100)
        return;
    shared[id.x & 7] = id.x;
    GroupMemoryBarrierWithGroupSync();
    results[id.x] = shared[0];
}

// This waits for nobody in HLSL, but WGSL has no such barrier.
[shader("compute")]
[numthreads(8, 1, 1)]
void orders(uint i : SV_GroupIndex)
{
    results[i] = i;
    if (i > 2)
        DeviceMemoryBarrier();
    results[i]++;
}

// Every thread arrives, but only a barrier tells that the memory is the same for all, and WGSL does not know this.
[shader("compute")]
[numthreads(8, 1, 1)]
void counted(uint i : SV_GroupIndex)
{
    for (uint k = 0; k < shared[0]; k++)
        GroupMemoryBarrierWithGroupSync();
}

// Nothing is wrong with these.
[shader("compute")]
[numthreads(8, 1, 1)]
void together(uint3 id : SV_DispatchThreadID, uint3 group : SV_GroupID, uint i : SV_GroupIndex)
{
    if (group.x > 3)
        return;
    for (uint k = 0; k < group.y; k++)
    {
        shared[i] = k;
        GroupMemoryBarrierWithGroupSync();
        if (i > 2)
            results[id.x] = shared[7 - i];
    }
    for (uint k = 0; k < i; k++)
        results[id.x]++;
    GroupMemoryBarrierWithGroupSync();
}

[shader("compute")]
[numthreads(8, 1, 1)]
void asked(uint i : SV_GroupIndex)
{
    if (workgroupUniformLoad(shared[0]) > 3)
        GroupMemoryBarrierWithGroupSync();
}
