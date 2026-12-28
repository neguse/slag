#include <metal_stdlib>
#include <metal_math>
#include <metal_texture>
using namespace metal;

uint threads_0(uint3 thread* group_size_0)
{
    int3 s_0 = int3(*group_size_0);
    return uint(s_0.x) * uint(s_0.y) * uint(s_0.z);
}

[[kernel]] void small(uint3 id_0 [[thread_position_in_grid]], uint3 group_count_0 [[threadgroups_per_grid]], uint device* result_0 [[buffer(0)]])
{
    uint3 group_size_0;
    uint3 group_count_1;
    group_size_0 = uint3(4U, 2U, 1U);
    group_count_1 = group_count_0;
    result_0[id_0.x] = threads_0(&group_size_0) * group_count_1.x;
}

[[kernel]] void large(uint3 id_1 [[thread_position_in_grid]], uint i_0 [[thread_index_in_threadgroup]], uint device* result_0 [[buffer(0)]])
{
    threadgroup uint limit_0;
    threadgroup uint hits_0;
    uint3 group_size_0;
    group_size_0 = uint3(8U, 1U, 1U);
    if(i_0 == 0U)
    {
        limit_0 = id_1.y;
    }
    atomic_fetch_add_explicit((atomic_uint threadgroup*)&hits_0, 1U, memory_order_relaxed);
    threadgroup_barrier(mem_flags::mem_threadgroup);
    result_0[id_1.x] = threads_0(&group_size_0) + limit_0 + atomic_load_explicit((atomic_uint threadgroup*)&hits_0, memory_order_relaxed);
}
