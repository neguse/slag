#include <metal_stdlib>
#include <metal_math>
#include <metal_texture>
using namespace metal;

[[kernel]] void main_cs(uint groupIndex_0 [[thread_index_in_threadgroup]], packed_uint2 device* buffer_0 [[buffer(0)]])
{
    threadgroup uint4 sum_0;
    uint _S2 = atomic_fetch_add_explicit((atomic_uint device*)&buffer_0[groupIndex_0] + 1U, 1U, memory_order_relaxed);
    uint _S3 = atomic_fetch_add_explicit((atomic_uint threadgroup*)&sum_0 + (groupIndex_0 & 3U), _S2, memory_order_relaxed);
    buffer_0[groupIndex_0].y = _S3;
}
