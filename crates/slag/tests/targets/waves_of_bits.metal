#include <metal_stdlib>
#include <metal_math>
#include <metal_texture>
using namespace metal;

[[kernel]] void exchange(uint thread_0 [[thread_index_in_threadgroup]], uint quadLaneIndex_0 [[thread_index_in_quadgroup]], const packed_int3 device* numbers_0 [[buffer(0)]], packed_int4 device* results_0 [[buffer(1)]])
{
    int3 own_0 = int3(numbers_0[thread_0]);
    bool2 first_0 = bool2(simd_broadcast_first(uint2(own_0.xy > int2(int(9)))));
    bool beside_0 = bool(quad_shuffle(uint(first_0.y), ushort(quadLaneIndex_0 ^ 1U)));
    results_0[thread_0] = int4(simd_and(own_0), bool(simd_or(uint(first_0.x))) && beside_0 ? int(1) : int(0));
}
