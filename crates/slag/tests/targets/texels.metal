#include <metal_stdlib>
#include <metal_math>
#include <metal_texture>
using namespace metal;

struct images_block_0
{
    texture2d<uint, access::read_write> count_0;
    array<texture2d_array<int, access::read_write>, int(2)> layers_0;
};

uint add_0(uint2 at_0, uint n_0, images_block_0 constant* images_0)
{
    images_0->count_0.atomic_fetch_add(at_0, uint4(n_0)).x;
    uint _S1 = images_0->count_0.atomic_load(at_0).x;
    return _S1;
}

[[kernel]] void count(uint3 id_0 [[thread_position_in_grid]], images_block_0 constant* images_0 [[buffer(0)]], texture3d<uint, access::read_write> room_0 [[texture(0)]], texture_buffer<uint, access::read_write> list_0 [[texture(1)]], texture2d<float, access::read_write> shade_0 [[texture(2)]], uint device* o_0 [[buffer(1)]])
{
    images_0->count_0.atomic_store(uint4(1U), id_0.xy);
    uint sum_0 = add_0(id_0.xy, id_0.x, images_0);
    threadgroup_barrier(mem_flags::mem_device | mem_flags::mem_threadgroup | mem_flags::mem_texture);
    uint _S3 = images_0->count_0.atomic_load(id_0.yx).x;
    uint sum_1 = sum_0 + _S3;
    images_0->layers_0[id_0.x & 1U].atomic_fetch_max(id_0.xy, id_0.z, int4(int(7))).x;
    int _S4 = images_0->layers_0[1U].atomic_load(id_0.xy, id_0.z).x;
    images_0->layers_0[1U].atomic_store(int4(int(uint(_S4) + 2U)), id_0.xy, id_0.z);
    room_0.atomic_fetch_or(id_0, uint4(4U)).x;
    uint _S5 = room_0.atomic_load(id_0).x;
    room_0.atomic_store(uint4(_S5 ^ 1U), id_0);
    uint old_0;
    uint4 _S6 = uint4(3U);
    while(!list_0.atomic_compare_exchange_weak(id_0.x, &_S6, uint4(4U)) && _S6.x == 3U)
    {
    }
    old_0 = _S6.x;
    uint _S7 = id_0.x;
    uint _S8 = list_0.atomic_load(id_0.y).x;
    list_0.atomic_store(uint4(old_0 + _S8), _S7);
    float before_0 = shade_0.read(id_0.xy).x;
    shade_0.fence();
    shade_0.write(float4(float(sum_1), 0.0f, 0.0f, 0.0f), id_0.xy);
    shade_0.fence();
    o_0[id_0.x] = as_type<uint>(before_0 + shade_0.read(id_0.xy).x);
}

[[kernel]] void show(uint3 id_1 [[thread_position_in_grid]], images_block_0 constant* images_0 [[buffer(0)]], texture_buffer<uint, access::read_write> list_0 [[texture(1)]], uint device* o_0 [[buffer(1)]])
{
    o_0[id_1.x] = images_0->count_0.read(id_1.xy).x + list_0.read(id_1.x).x;
}
