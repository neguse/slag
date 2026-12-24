#include <metal_stdlib>
#include <metal_math>
#include <metal_texture>
using namespace metal;

[[kernel]] void main_cs(uint groupIndex_0 [[thread_index_in_threadgroup]], packed_uint2 device* buffer_0 [[buffer(0)]])
{
    threadgroup uint4 sum_0;
    uint _S2 = atomic_fetch_add_explicit((atomic_uint device*)&buffer_0[groupIndex_0] + 1U, 1U, memory_order_relaxed);
    uint _S3 = groupIndex_0 & 3U;
    uint _S4 = atomic_fetch_add_explicit((atomic_uint threadgroup*)&sum_0 + _S3, _S2, memory_order_relaxed);
    buffer_0[groupIndex_0].y = _S4;
    (*(threadgroup packed_uint4*)&sum_0)[2U] = _S3;
    (*(threadgroup packed_uint4*)&sum_0).xw = uint2(1U, 2U);
    buffer_0[groupIndex_0].y = groupIndex_0;
}
