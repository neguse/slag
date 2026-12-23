#include <metal_stdlib>
#include <metal_math>
#include <metal_texture>
using namespace metal;

struct pixelOutput_0
{
    float4 output_0 [[color(0)]];
};

[[fragment]] pixelOutput_0 resolve(uint i_0 [[sample_id]], float2 flows_0 [[color(1)]])
{
    float2 flows_1;
    flows_1 = flows_0;
    return pixelOutput_0{ flows_1.xyxy };
}
