RWTexture2D<uint64_t> nearest_0 : register(u0);

RWTexture2DArray<uint64_t> farthest_0 : register(u1);

RWTexture2D<uint64_t> before_0 : register(u2);

RWTexture2D<uint64_t> after_0 : register(u3);

RWStructuredBuffer<uint2> result_0 : register(u4);

[shader("compute")]
[numthreads(1, 1, 1)]
void draw(uint3 id_0 : SV_DispatchThreadID)
{
    uint64_t surface_0 = (uint64_t(id_0.z) << 32ULL) | uint64_t(id_0.x);
    InterlockedMax(nearest_0[id_0.xy], surface_0);
    InterlockedMin(farthest_0[id_0], surface_0);
    uint64_t old_0 = before_0[id_0.xy];
    if(old_0 > surface_0)
    {
        after_0[id_0.yx] = old_0;
    }
    result_0[id_0.x] = uint2(uint(old_0), uint(after_0[id_0.xy] >> 32ULL));
}
