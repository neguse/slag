RWTexture2D<uint> image_0 : register(u0);

RWBuffer<uint> texels_0 : register(u1);

RWStructuredBuffer<uint> numbers_0 : register(u2);

struct Item_0
{
    uint rows_0[2L];
    uint3 columns_0[2L][1L];
};

RWStructuredBuffer<Item_0> items_0 : register(u3);

[shader("compute")]
[numthreads(1, 1, 1)]
void count(uint3 id_0 : SV_DispatchThreadID)
{
    InterlockedAdd(image_0[id_0.xy], 1U);
    uint old_0;
    InterlockedMax(texels_0[id_0.x], id_0.y, old_0);
    InterlockedOr(numbers_0[id_0.x], old_0);
    InterlockedAdd(items_0[id_0.x].rows_0[id_0.y], 2U);
    InterlockedAdd(items_0[id_0.x].columns_0[id_0.y][0U][id_0.z], 3U);
    items_0[id_0.y].columns_0[1L][0U][id_0.z] = old_0;
}
