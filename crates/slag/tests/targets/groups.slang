// targets: spirv glsl wgsl metal
// What a compute shader knows about its groups.

RWStructuredBuffer<uint> result;
groupshared uint limit;
groupshared Atomic<uint> hits;

uint threads() { int3 s = WorkgroupSize(); return s.x * s.y * s.z; }

[shader("compute")]
[numthreads(4, 2, 1)]
void small(uint3 id : SV_DispatchThreadID)
{
    result[id.x] = threads() * WorkgroupCount().x;
}

[shader("compute")]
[numthreads(8, 1, 1)]
void large(uint3 id : SV_DispatchThreadID, uint i : SV_GroupIndex)
{
    if (i == 0)
        limit = id.y;
    hits.add(1);
    GroupMemoryBarrierWithGroupSync();
    result[id.x] = threads() + workgroupUniformLoad(limit) + workgroupUniformLoad(hits);
}
