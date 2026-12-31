#include <metal_stdlib>
#include <metal_math>
#include <metal_texture>
using namespace metal;

[[kernel]] void main_cs(uint3 thread_0 [[thread_position_in_grid]], uint3 group_0 [[threadgroup_position_in_grid]], uint3 local_0 [[thread_position_in_threadgroup]], uint index_0 [[thread_index_in_threadgroup]], uint device* out_0 [[buffer(0)]])
{
    out_0[index_0] = ((thread_0 + group_0) * local_0).y;
}
