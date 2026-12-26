#include <metal_stdlib>
#include <metal_math>
#include <metal_texture>
using namespace metal;

struct pixelInput_0
{
    float2 at_0 [[user(AT)]];
};

struct Painted_0
{
    float4 first_0 [[color(1)]];
    float4 chosen_0 [[color(0)]];
    float4 last_0_0 [[color(3)]];
    float4 last_1_0 [[color(4)]];
    float4 other_0 [[color(2)]];
};

[[fragment]] Painted_0 fragment_0(pixelInput_0 _S1 [[stage_in]])
{
    return Painted_0{ _S1.at_0.xyxy, _S1.at_0.yxyx, _S1.at_0.xxyy, _S1.at_0.yyxx, _S1.at_0.yxxy };
}
