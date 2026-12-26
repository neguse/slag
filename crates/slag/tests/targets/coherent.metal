#include <metal_stdlib>
#include <metal_math>
#include <metal_texture>
using namespace metal;

struct Counts_0
{
    uint done_0;
    array<uint, int(4)> waiting_0;
};

struct images_block_0
{
    texture2d<float, access::read_write, memory_coherence_device> depth_0;
    texture2d<float, access::read> plain_0;
};

void add_0(uint i_0, float x_0, float coherent(device) device* values_0)
{
    values_0[i_0] = values_0[i_0] + x_0;
}

void add_1(uint i_1, float x_1, float device* others_0)
{
    others_0[i_1] = others_0[i_1] + x_1;
}

[[kernel]] void sweep(uint3 id_0 [[thread_position_in_grid]], Counts_0 coherent(device) device* counts_0 [[buffer(0)]], float coherent(device) device* values_0 [[buffer(1)]], float device* others_0 [[buffer(2)]], uint coherent(device) device* raw_0 [[buffer(3)]], images_block_0 constant* images_0 [[buffer(4)]], const float device* fixed_0 [[buffer(5)]])
{
    atomic_fetch_add_explicit((atomic_uint device*)&counts_0[int(0)].done_0, 1U, memory_order_relaxed);
    counts_0[int(1)].waiting_0[id_0.y] = 2U;
    add_0(id_0.x, fixed_0[id_0.x], values_0);
    add_1(id_0.x, 1.0f, others_0);
    *(uint coherent(device) device*)((uchar coherent(device) device*)raw_0 + 4U * id_0.x) = *(uint coherent(device) device*)((uchar coherent(device) device*)raw_0 + 0U) + 1U;
    images_0->depth_0.fence();
    images_0->depth_0.write(float4(images_0->depth_0.read(id_0.yx).x + images_0->plain_0.read(id_0.xy).x, 0.0f, 0.0f, 0.0f), id_0.xy);
    images_0->depth_0.fence();
    atomic_thread_fence(mem_flags::mem_device | mem_flags::mem_threadgroup | mem_flags::mem_texture, memory_order_seq_cst, thread_scope_device);
}
