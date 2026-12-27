RWTexture2D<uint> images_count_0 : register(u0);

RWTexture2DArray<int> images_layers_0[2L] : register(u1);

RWTexture3D<uint> room_0 : register(u3);

RWBuffer<uint> list_0 : register(u4);

RWTexture2D<float> shade_0 : register(u5);

RWStructuredBuffer<uint> o_0 : register(u6);

uint add_0(uint2 at_0, uint n_0)
{
    InterlockedAdd(images_count_0[at_0], n_0);
    return images_count_0[at_0];
}

[shader("compute")]
[numthreads(8, 8, 1)]
void count(uint3 id_0 : SV_DispatchThreadID)
{
    images_count_0[id_0.xy] = 1U;
    uint sum_0 = add_0(id_0.xy, id_0.x);
    AllMemoryBarrierWithGroupSync();
    uint sum_1 = sum_0 + images_count_0[id_0.yx];
    InterlockedMax(images_layers_0[id_0.x & 1U][id_0], 7L);
    images_layers_0[1U][id_0] = int(uint(images_layers_0[1U][id_0]) + 2U);
    InterlockedOr(room_0[id_0], 4U);
    room_0[id_0] = room_0[id_0] ^ 1U;
    uint old_0;
    InterlockedCompareExchange(list_0[id_0.x], 3U, 4U, old_0);
    list_0[id_0.x] = old_0 + list_0[id_0.y];
    float before_0 = shade_0[id_0.xy];
    shade_0[id_0.xy] = float(sum_1);
    o_0[id_0.x] = asuint(before_0 + shade_0[id_0.xy]);
}

[shader("compute")]
[numthreads(8, 8, 1)]
void show(uint3 id_1 : SV_DispatchThreadID)
{
    o_0[id_1.x] = images_count_0[id_1.xy] + list_0[id_1.x];
}
