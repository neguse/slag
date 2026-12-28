#include <metal_stdlib>
#include <metal_math>
#include <metal_texture>
using namespace metal;

[[kernel]] void main_0(uint3 id_0 [[thread_position_in_grid]], texture2d<float, access::sample> image_0 [[texture(0)]], packed_float4 device* result_0 [[buffer(0)]])
{
    int3 _S2 = int3(id_0);
    result_0[int(0)] = image_0.read(uint2(_S2.xy), uint(_S2.z));
}
