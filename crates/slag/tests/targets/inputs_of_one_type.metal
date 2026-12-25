#include <metal_stdlib>
#include <metal_math>
#include <metal_texture>
using namespace metal;

struct vertexInput_0
{
    float4 at_0 [[attribute(0)]];
    float size_0 [[attribute(1)]];
    float4 at_1_0 [[attribute(2)]];
    float size_1_0 [[attribute(3)]];
};

struct vertexOutput_0
{
    float4 output_0 [[position]];
};

[[vertex]] vertexOutput_0 mixes(vertexInput_0 _S1 [[stage_in]])
{
    return vertexOutput_0{ _S1.at_0 * float4(_S1.size_0) + _S1.at_1_0 * float4(_S1.size_1_0) };
}
