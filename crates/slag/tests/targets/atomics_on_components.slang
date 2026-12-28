// targets: spirv glsl metal hlsl dxil
// The only component of a number is the number itself, also in a texel, in a buffer, and in a row of a matrix with one column.
struct Item
{
    row_major uint2x1 rows;
    column_major uint3x1 columns[2];
}
RWTexture2D<uint> image;
RWBuffer<uint> texels;
RWStructuredBuffer<uint> numbers;
RWStructuredBuffer<Item> items;

[shader("compute")]
[numthreads(1, 1, 1)]
void count(uint3 id : SV_DispatchThreadID)
{
    uint old;
    InterlockedAdd(image[id.xy].x, 1);
    InterlockedMax(texels[id.x].x, id.y, old);
    InterlockedOr(numbers[id.x].x, old);
    InterlockedAdd(items[id.x].rows[id.y].x, 2);
    InterlockedAdd(items[id.x].columns[id.y][id.z].x, 3);
    items[id.y].columns[1][id.z] = old;
}
