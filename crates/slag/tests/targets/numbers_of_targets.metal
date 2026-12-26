#include <metal_stdlib>
#include <metal_math>
#include <metal_texture>
using namespace metal;

struct pixelInput_0
{
    float4 at_0 [[user(AT)]];
};

struct Painted_0
{
    uint2 flags_0 [[color(0)]];
    float2 rows_0_0 [[color(1)]];
    float2 rows_1_0 [[color(2)]];
    uint count_0 [[color(3)]];
};

[[fragment]] Painted_0 paint(pixelInput_0 _S1 [[stage_in]])
{
    return Painted_0{ uint2(_S1.at_0.xy > float2(0.0f)), _S1.at_0.xy, _S1.at_0.zw, uint(_S1.at_0.x) };
}
