#include <metal_stdlib>
#include <metal_math>
#include <metal_texture>
using namespace metal;

[[kernel]] void compute(uint3 id_0 [[thread_position_in_grid]], texture2d<float, access::sample> image_0 [[texture(0)]], texture2d_array<float, access::sample> images_0 [[texture(1)]], texture3d<int, access::sample> solid_0 [[texture(2)]], packed_float4 device* results_0 [[buffer(0)]])
{
    int3 _S2 = int3(id_0) + int3(int(-100), int(0), int(0));
    results_0[id_0.x] = image_0.read(uint2(int2(id_0.xy) + int2(int(8), int(-9))), uint(int(0))) + float4(images_0.read(uint2(_S2.xy), uint(_S2.z), uint(int(1))).x) + float4(solid_0.read(uint3(int3(id_0) + int3(int(1), int(2), int(300))), uint(int(0)))) + image_0.read(uint2(int2(id_0.xy) + int2(int(-8), int(7))), uint(int(1)));
}
