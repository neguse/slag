#include <metal_stdlib>
#include <metal_math>
#include <metal_texture>
using namespace metal;

struct vertexInput_0
{
    float4 at_0 [[attribute(0)]];
};

struct Seen_0
{
    float4 position_0 [[position]];
    uint view_1 [[user(VIEW)]];
};

struct pixelInput_0
{
    uint view_2 [[user(VIEW)]] [[flat]];
};

struct pixelOutput_0
{
    float4 output_0 [[color(0)]];
};

[[vertex]] Seen_0 place(vertexInput_0 _S1 [[stage_in]], uint view_0 [[amplification_id]])
{
    return Seen_0{ _S1.at_0 + float4(float(view_0)), view_0 };
}

[[fragment]] pixelOutput_0 shade(pixelInput_0 _S2 [[stage_in]], float4 seen_position_0 [[position]], uint view_3 [[amplification_id]])
{
    return pixelOutput_0{ float4(float(_S2.view_2), float(view_3), 0.0f, 1.0f) };
}
