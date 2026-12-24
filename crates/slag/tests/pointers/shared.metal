#include <metal_stdlib>
#include <metal_math>
#include <metal_texture>
using namespace metal;

[[kernel]] void compute_main(uint3 id_0 [[thread_position_in_threadgroup]], uint index_0 [[thread_index_in_threadgroup]], float device* result_0 [[buffer(0)]])
{
    threadgroup array<int, int(16)> numbers_0;
    threadgroup float4 sums_0;
    int from_0 = int(index_0) * int(4);
    int to_0 = from_0 + int(4);
    int i_0 = from_0;
    for(;;)
    {
        if(!(i_0 < to_0))
        {
            break;
        }
        numbers_0[i_0] = i_0;
        i_0 = i_0 + int(1);
    }
    threadgroup_barrier(mem_flags::mem_threadgroup);
    if(index_0 == 0U)
    {
        int sum_0 = int(0);
        int i_1 = int(0);
        for(;;)
        {
            if(!(i_1 < int(16)))
            {
                break;
            }
            sum_0 = sum_0 + numbers_0[i_1];
            i_1 = i_1 + int(1);
        }
        (*(threadgroup packed_float4*)&sums_0)[int(1)] = sums_0.y + float(sum_0);
    }
    int old_0 = atomic_fetch_add_explicit((atomic_int threadgroup*)&numbers_0[id_0.x], int(1), memory_order_relaxed);
    result_0[id_0.x] = sums_0.y + float(old_0);
}
