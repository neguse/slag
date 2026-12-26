#include <metal_stdlib>
#include <metal_math>
#include <metal_texture>
using namespace metal;

struct vertexInput_0
{
    char2 at_0 [[attribute(0)]];
    uchar3 parts_0 [[attribute(1)]];
};

struct Passed_0
{
    float4 place_0 [[position]];
    char depth_0 [[user(DEPTH)]];
    uchar3 parts_0_0 [[user(PARTS)]];
    uchar3 parts_1_0 [[user(PARTS_1)]];
};

struct pixelInput_0
{
    [[flat]] char depth_1 [[user(DEPTH)]];
    [[flat]] uchar3 parts_0_1 [[user(PARTS)]];
    [[flat]] uchar3 parts_1_1 [[user(PARTS_1)]];
};

struct Painted_0
{
    int depth_2 [[color(0)]];
    uint3 parts_1 [[color(1)]];
};

[[vertex]] Passed_0 place(vertexInput_0 _S1 [[stage_in]])
{
    return Passed_0{ float4(float(_S1.at_0.x), float(_S1.at_0.y), 0.0f, 1.0f), _S1.at_0.x, _S1.parts_0, _S1.parts_0.zyx };
}

[[fragment]] Painted_0 paint(pixelInput_0 _S2 [[stage_in]], float4 p_place_0 [[position]])
{
    return Painted_0{ int(_S2.depth_1), uint3(_S2.parts_1_1) };
}
