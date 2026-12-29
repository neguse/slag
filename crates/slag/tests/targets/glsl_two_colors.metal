#include <metal_stdlib>
#include <metal_math>
#include <metal_texture>
using namespace metal;

struct pixelInput_0
{
    float4 tint_0 [[user(COLOR)]];
};

struct main_Result_0
{
    float4 color_0 [[color(0)]];
    float4 factor_0 [[color(0), index(1)]];
};

[[fragment]] main_Result_0 main_0(pixelInput_0 _S1 [[stage_in]])
{
    return main_Result_0{ _S1.tint_0, float4(_S1.tint_0.w) };
}
