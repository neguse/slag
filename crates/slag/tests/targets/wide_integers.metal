#include <metal_stdlib>
#include <metal_math>
#include <metal_texture>
using namespace metal;

struct vertexInput_0
{
    uint4 pair_0 [[attribute(0)]];
    uint4 many_0_0 [[attribute(1)]];
    uint2 many_1_0 [[attribute(2)]];
    float4 at_0 [[attribute(3)]];
};

struct Passed_0
{
    float4 position_0 [[position]];
    uint4 many_0_1 [[user(MANY)]];
    uint4 many_1_1 [[user(MANY_1)]];
    uint4 lines_0_0_0 [[user(LINES)]];
    uint2 lines_0_1_0 [[user(LINES_1)]];
    uint4 lines_1_0_0 [[user(LINES_2)]];
    uint2 lines_1_1_0 [[user(LINES_3)]];
    float2 after_0 [[user(AFTER)]];
};

struct pixelInput_0
{
    [[flat]] uint4 many_0_2 [[user(MANY)]];
    [[flat]] uint4 many_1_2 [[user(MANY_1)]];
    [[flat]] uint4 lines_0_0_1 [[user(LINES)]];
    [[flat]] uint2 lines_0_1_1 [[user(LINES_1)]];
    [[flat]] uint4 lines_1_0_1 [[user(LINES_2)]];
    [[flat]] uint2 lines_1_1_1 [[user(LINES_3)]];
    float2 after_1 [[user(AFTER)]];
};

struct pixelOutput_0
{
    float4 output_0 [[color(0)]];
};

[[vertex]] Passed_0 vertices(vertexInput_0 _S1 [[stage_in]])
{
    ulong2 _S2 = as_type<ulong2>(_S1.many_0_0);
    ulong3 many_0 = ulong3(_S2, as_type<ulong>(_S1.many_1_0));
    long4 p_0 = long4(ulong4(many_0, as_type<ulong2>(_S1.pair_0).x));
    return Passed_0{ _S1.at_0, as_type<uint4>(p_0.xy), as_type<uint4>(p_0.zw), _S1.many_0_0, _S1.many_1_0, as_type<uint4>(many_0.zxy.xy), as_type<uint2>(_S2.y), _S1.at_0.xy };
}

[[fragment]] pixelOutput_0 pixels(pixelInput_0 _S3 [[stage_in]], float4 p_position_0 [[position]])
{
    return pixelOutput_0{ float4(_S3.after_1, float(long(ulong(as_type<long2>(_S3.many_1_2).y) + ulong(as_type<long2>(_S3.many_0_2).x))), float(as_type<ulong>(_S3.lines_1_1_1))) };
}
