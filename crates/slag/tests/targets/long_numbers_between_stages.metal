#include <metal_stdlib>
#include <metal_math>
#include <metal_texture>
using namespace metal;

struct vertexInput_0
{
    uint2 mark_0 [[attribute(0)]];
};

struct Vertex_0
{
    float4 position_0 [[position]];
    uint2 id_1 [[user(ID)]];
    uint4 place_0 [[user(PLACE)]];
    uint2 marks_0_0 [[user(MARKS)]];
    uint2 marks_1_0 [[user(MARKS_1)]];
};

struct pixelInput_0
{
    [[flat]] uint2 id_2 [[user(ID)]];
    [[flat]] uint4 place_1 [[user(PLACE)]];
    [[flat]] uint2 marks_0_1 [[user(MARKS)]];
    [[flat]] uint2 marks_1_1 [[user(MARKS_1)]];
};

struct pixelOutput_0
{
    float4 output_0 [[color(0)]];
};

[[vertex]] Vertex_0 place(vertexInput_0 _S1 [[stage_in]], uint id_0 [[vertex_id]])
{
    return Vertex_0{ float4(0.0f), as_type<uint2>(as_type<ulong>(_S1.mark_0) + ulong(id_0)), as_type<uint4>(long2(long(id_0), -1LL)), uint2(0U), _S1.mark_0 };
}

[[fragment]] pixelOutput_0 shade(pixelInput_0 _S2 [[stage_in]], float4 v_position_0 [[position]])
{
    long2 _S3 = as_type<long2>(_S2.place_1);
    return pixelOutput_0{ float4(float(as_type<ulong>(_S2.id_2)), float(_S3.x), float(_S3.y), float(as_type<ulong>(_S2.marks_0_1) + as_type<ulong>(_S2.marks_1_1))) };
}
