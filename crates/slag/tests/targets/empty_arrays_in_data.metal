#include <metal_stdlib>
#include <metal_math>
#include <metal_texture>
using namespace metal;

struct Light_0
{
    float far_0;
};

struct Settings_0
{
    array<float4, int(8)> many_0;
    array<Light_0, int(2)> lights_0;
};

struct Corner_0
{
    float4 place_0 [[position]];
    float lights_0_far_0 [[user(_SLANG_ATTR)]];
    float lights_1_far_0 [[user(_SLANG_ATTR_1)]];
    float share_0 [[user(_SLANG_ATTR_2)]];
};

struct pixelInput_0
{
    float lights_0_far_1 [[user(_SLANG_ATTR)]];
    float lights_1_far_1 [[user(_SLANG_ATTR_1)]];
    float share_1 [[user(_SLANG_ATTR_2)]];
};

struct pixelOutput_0
{
    float4 output_0 [[color(0)]];
};

[[vertex]] Corner_0 corner(uint id_0 [[vertex_id]], Settings_0 constant* settings_0 [[buffer(0)]])
{
    float _S2 = settings_0->many_0[id_0].x;
    float _S3;
    if(id_0 < 0U)
    {
        _S3 = 0.0f + 0.0f;
    }
    else
    {
        _S3 = 0.0f;
    }
    return Corner_0{ settings_0->many_0[id_0], 0.0f, 0.0f, _S2 + _S3 };
}

[[fragment]] pixelOutput_0 colour(pixelInput_0 _S4 [[stage_in]], float4 c_place_0 [[position]])
{
    return pixelOutput_0{ float4(_S4.share_1 + _S4.lights_1_far_1) };
}
