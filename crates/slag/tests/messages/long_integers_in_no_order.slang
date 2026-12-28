// targets: metal-3.1
// Metal has no atomic instruction that reads or writes a texel of this size, and nothing puts an ordinary one in order with the others.

RWTexture2D<uint64_t> nearest;
RWTexture2D<uint64_t> cleared;
RWTexture2D<uint64_t> apart;
RWStructuredBuffer<uint64_t> result;

uint64_t look(uint2 at) { return nearest[at]; }

[shader("compute")]
[numthreads(1, 1, 1)]
void draw(uint3 id : SV_DispatchThreadID)
{
    InterlockedMax(nearest[id.xy], id.z);
    result[0] = look(id.xy) + look(id.yx);
    cleared[id.xy] = 0;
    InterlockedMin(cleared[id.xy], id.z);
    InterlockedMin(apart[id.xy], id.z);
}

[shader("compute")]
[numthreads(1, 1, 1)]
void show(uint3 id : SV_DispatchThreadID)
{
    result[id.x] = apart[id.xy];
}
