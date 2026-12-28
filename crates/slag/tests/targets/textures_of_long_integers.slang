// targets: spirv glsl metal-3.1 hlsl-6.6 dxil-6.6
// The nearest and the farthest surface of each pixel, with the depth in the upper half of a number.
RWTexture2D<uint64_t> nearest;
RWTexture2DArray<uint64_t> farthest;
RWTexture2D<uint64_t> before;
RWTexture2D<uint64_t> after;
RWStructuredBuffer<uint2> result;

[shader("compute")]
[numthreads(1, 1, 1)]
void draw(uint3 id : SV_DispatchThreadID)
{
    uint64_t surface = (uint64_t(id.z) << 32) | id.x;
    InterlockedMax(nearest[id.xy], surface);
    InterlockedMin(farthest[id], surface);
    uint64_t old = before[id.xy];
    if (old > surface)
        after[id.yx] = old;
    result[id.x] = uint2(uint(old), uint(after[id.xy] >> 32));
}
