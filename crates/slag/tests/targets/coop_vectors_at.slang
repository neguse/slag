// targets: spirv
// Cooperative vectors at addresses, and in shared memory whose elements have another type.

struct Places
{
    float* weights;
    half* small;
}
ConstantBuffer<Places> places;
RWStructuredBuffer<half> halves;
groupshared float4 rows[8];
groupshared uint words[16];

[shader("compute")]
[numthreads(8, 1, 1)]
void run(uint3 id: SV_DispatchThreadID)
{
    let x = CoopVec<float, 8>.load(places.weights, int(id.x) * 32);
    (x * 2.0).store(places.weights, 64);
    CoopVec<half, 6>(coopVecLoad<6, float>(places.weights)).store(places.small);

    // Other groups see these at once.
    let seen = CoopVec<float, 8>.loadCoherent(places.weights, 128, MemoryScope.Device);
    seen.storeCoherent(places.weights, 256, MemoryScope.Workgroup);

    if (id.x == 0)
    {
        x.storeAny(rows, 32);
        x.storeAny(words, 0);
    }
    GroupMemoryBarrierWithGroupSync();
    let back = CoopVec<float, 8>.loadAny(rows, 32) + CoopVec<float, 8>.loadAny(words, 0);
    CoopVec<half, 8>(back).store(halves, 16);
}
