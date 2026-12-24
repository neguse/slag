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

struct pixelInput_1
{
    float2 uv_1 [[user(UV)]];
    [[flat]] int key_0 [[user(KEY)]];
};

struct pixelOutput_1
{
    float4 output_1 [[color(0)]];
};

[[fragment]] pixelOutput_0 blur(pixelInput_0 _S1 [[stage_in]], texture2d<float, access::sample> image_0 [[texture(0)]], sampler taps_0 [[sampler(0)]])
{
    return pixelOutput_0{ float4(0.0f) + image_0.sample(taps_0, _S1.uv_0, level(0.0f), int2(int(-1), int(0))) * float4(0.25f) + image_0.sample(taps_0, _S1.uv_0, level(0.0f), int2(int(0))) * float4(0.5f) + image_0.sample(taps_0, _S1.uv_0, level(0.0f), int2(int(1), int(0))) * float4(0.25f) };
}

[[fragment]] pixelOutput_1 find(pixelInput_1 _S2 [[stage_in]], texture2d<float, access::sample> image_0 [[texture(0)]], sampler taps_0 [[sampler(0)]], const int device* keys_0 [[buffer(0)]])
{
    int found_0;
    if(keys_0[int(0)] == _S2.key_0)
    {
        found_0 = int(0);
    }
    else
    {
        if(keys_0[int(1)] == _S2.key_0)
        {
            found_0 = int(1);
        }
        else
        {
            if(keys_0[int(2)] == _S2.key_0)
            {
                found_0 = int(2);
            }
            else
            {
                found_0 = int(-1);
            }
        }
    }
    return pixelOutput_1{ (float4(0.0f) + image_0.sample(taps_0, _S2.uv_1, level(1.0f), int2(int(0), int(1))) + image_0.sample(taps_0, _S2.uv_1, level(2.0f), int2(int(0), int(2))) + image_0.sample(taps_0, _S2.uv_1, level(2.0f), int2(int(1), int(2)))) * float4(float(found_0)) };
}
