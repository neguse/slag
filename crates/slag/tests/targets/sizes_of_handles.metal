#include <metal_stdlib>
#include <metal_math>
#include <metal_texture>
using namespace metal;

[[kernel]] void main_0(packed_uint2 device* result_0 [[buffer(0)]])
{
    result_0[int(0)] = uint2(8U);
    result_0[int(1)] = uint2(8U);
    result_0[int(2)] = uint2(8U);
    result_0[int(3)] = uint2(8U);
    result_0[int(4)] = uint2(8U);
}
