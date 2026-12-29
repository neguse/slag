#include <metal_stdlib>
#include <metal_math>
#include <metal_texture>
using namespace metal;

struct pixelInput_0
{
    float2 at_0 [[user(AT)]];
};

struct paint_Result_0
{
    float4 color_0 [[color(3)]];
    float4 glow_0 [[color(4)]];
    float4 free_0 [[color(0)]];
    float4 near_0 [[color(1)]];
};

struct pixelInput_1
{
    float2 at_1 [[user(AT)]];
};

struct Named_0
{
    float4 one_0 [[color(0)]];
    float4 two_0 [[color(2)]];
};

[[fragment]] paint_Result_0 paint(pixelInput_0 _S1 [[stage_in]])
{
    return paint_Result_0{ _S1.at_0.xyxy, _S1.at_0.yxyx, _S1.at_0.xxyy, _S1.at_0.yyxx };
}

[[fragment]] Named_0 name(pixelInput_1 _S2 [[stage_in]])
{
    return Named_0{ _S2.at_1.xyxy, _S2.at_1.yxyx };
}
