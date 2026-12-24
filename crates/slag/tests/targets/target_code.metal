#include <metal_stdlib>
#include <metal_math>
#include <metal_texture>
using namespace metal;
// Before all code.

struct pixelInput_0
{
    float2 at_0 [[user(AT)]];
    [[flat]] int2 k_0 [[user(K)]];
};

struct pixelOutput_0
{
    float4 output_0 [[color(0)]];
};

float special_0(float x_0)
{
    return x_0 * 3.0f;
}

__attribute__((noinline))
float with_needs_0(float x_1)
{
    return x_1 - 1.0f;
}

[[fragment]] pixelOutput_0 pixel(pixelInput_0 _S1 [[stage_in]], texture2d<float, access::sample> image_0 [[texture(0)]], texture2d<float, access::sample> pair_texture_0 [[texture(1)]], sampler pair_sampler_0 [[sampler(0)]], sampler smooth_sampler_0 [[sampler(1)]])
{
    float whole_0;
    modf((_S1.at_0.x * 7.0f), *(&whole_0));
    int2 n_0 = (vec<int, 2>((_S1.k_0.x), (int(3))));
    float a_0 = _S1.at_0.y;
    float b_0 = max(_S1.at_0.x, 0.5f);
    float2 f_0 = (vec<float, 2>((a_0), (b_0)));
    float4 _S2 = ((image_0).sample((smooth_sampler_0), (_S1.at_0), level(0)));
    float4 _S3 = ((pair_texture_0).sample((pair_sampler_0), (_S1.at_0), level(0)));
    float4 c_0 = _S2 + _S3;
    float _S4 = (((whole_0) * 4.0f));
    float4 _S5 = c_0 * float4(_S4) + float4(f_0, float2(n_0));
    float _S6 = (fract((_S1.at_0.x)));
    float4 _S7 = _S5 + float4(_S6 * special_0(_S1.at_0.y));
    float _S8 = with_needs_0(_S1.at_0.x);
    float4 _S9 = _S7 + float4(_S8);
    float _S10 = (((_S1.at_0.y) + 2));
    return pixelOutput_0{ _S9 + float4(_S10) };
}
