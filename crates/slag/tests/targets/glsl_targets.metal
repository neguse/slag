#include <metal_stdlib>
#include <metal_math>
#include <metal_texture>
using namespace metal;

struct pixelInput_0
{
    float2 at_0 [[user(COLOR)]];
};

struct main_Result_0
{
    float4 glow_0 [[color(2)]];
    float4 color_0 [[color(0)]];
    float2 motion_0_0 [[color(4)]];
    float2 motion_1_0 [[color(5)]];
};

[[fragment]] main_Result_0 main_0(pixelInput_0 _S1 [[stage_in]])
{
    return main_Result_0{ float4(_S1.at_0, 0.0f, 1.0f), float4(1.0f, _S1.at_0, 0.5f), _S1.at_0, -_S1.at_0 };
}
