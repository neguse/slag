#include <metal_stdlib>
#include <metal_math>
#include <metal_texture>
using namespace metal;

struct Item_natural_0
{
    array<uint, int(2)> rows_0;
    array<array<packed_uint3, int(1)>, int(2)> columns_0;
};

[[kernel]] void count(uint3 id_0 [[thread_position_in_grid]], texture2d<uint, access::read_write> image_0 [[texture(0)]], texture_buffer<uint, access::read_write> texels_0 [[texture(1)]], uint device* numbers_0 [[buffer(0)]], Item_natural_0 device* items_0 [[buffer(1)]])
{
    image_0.atomic_fetch_add(id_0.xy, uint4(1U)).x;
    uint old_0 = texels_0.atomic_fetch_max(id_0.x, uint4(id_0.y)).x;
    atomic_fetch_or_explicit((atomic_uint device*)&numbers_0[id_0.x], old_0, memory_order_relaxed);
    atomic_fetch_add_explicit((atomic_uint device*)&items_0[id_0.x].rows_0[id_0.y], 2U, memory_order_relaxed);
    atomic_fetch_add_explicit((atomic_uint device*)&items_0[id_0.x].columns_0[id_0.y][0U] + id_0.z, 3U, memory_order_relaxed);
    items_0[id_0.y].columns_0[int(1)][0U][id_0.z] = old_0;
}
