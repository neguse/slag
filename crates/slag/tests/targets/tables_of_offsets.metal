#include <metal_stdlib>
#include <metal_math>
#include <metal_texture>
using namespace metal;

struct pixelInput_0
{
    float2 uv_0 [[user(UV)]];
};

struct pixelOutput_0
{
    float4 output_0 [[color(0)]];
};

[[fragment]] pixelOutput_0 blur(pixelInput_0 _S1 [[stage_in]], float4 at_0 [[position]], texture2d<float, access::sample> image_0 [[texture(0)]], texture2d_array<float, access::sample> images_0 [[texture(1)]], sampler smooth_0 [[sampler(0)]])
{
    float4 sum_0 = float4(0.0f) + image_0.sample(smooth_0, _S1.uv_0, level(0.0f), int2(int(-1), int(0))) + image_0.sample(smooth_0, _S1.uv_0, level(0.0f), int2(int(1), int(0))) + image_0.sample(smooth_0, _S1.uv_0, level(0.0f), int2(int(0), int(-1))) + image_0.sample(smooth_0, _S1.uv_0, level(0.0f), int2(int(0), int(1)));
    float3 _S2 = float3(_S1.uv_0, 0.0f);
    float3 _S3 = float3(_S1.uv_0, 1.0f);
    float3 _S4 = float3(_S1.uv_0, 2.0f);
    float4 sum_1 = sum_0 + float4(images_0.sample(smooth_0, _S2.xy, uint(rint(_S2.z)), level(0.0f), int2(int(-1))).x * 0.25f) + float4(images_0.sample(smooth_0, _S3.xy, uint(rint(_S3.z)), level(0.0f), int2(int(0))).x * 0.5f) + float4(images_0.sample(smooth_0, _S4.xy, uint(rint(_S4.z)), level(0.0f), int2(int(1))).x * 0.25f);
    int2 _S5 = int2(at_0.xy);
    return pixelOutput_0{ sum_1 + image_0.read(uint2(_S5 + int2(int(2), int(3))), uint(int(0))) + image_0.read(uint2(_S5 + int2(int(-2), int(-3))), uint(int(0))) };
}
