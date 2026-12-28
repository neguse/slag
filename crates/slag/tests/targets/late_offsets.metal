#include <metal_stdlib>
#include <metal_math>
#include <metal_texture>
using namespace metal;

struct pixelInput_0
{
    float2 uv_0 [[user(UV)]];
    [[flat]] int4 offset_0 [[user(OFFSET)]];
};

struct pixelOutput_0
{
    float4 output_0 [[color(0)]];
};

[[fragment]] pixelOutput_0 shade(pixelInput_0 _S1 [[stage_in]], texture2d<float, access::sample> image_0 [[texture(0)]], texture2d_array<float, access::sample> images_0 [[texture(1)]], depth2d<float, access::sample> depths_0 [[texture(2)]], sampler smooth_0 [[sampler(0)]], sampler nearer_0 [[sampler(1)]])
{
    float3 _S2 = float3(_S1.uv_0, 1.0f);
    return pixelOutput_0{ image_0.gather(smooth_0, _S1.uv_0, _S1.offset_0.xy, component::y) + images_0.gather(smooth_0, _S2.xy, uint(rint(_S2.z)), _S1.offset_0.zw) + depths_0.gather_compare(nearer_0, _S1.uv_0, 0.5f, _S1.offset_0.yz) };
}
