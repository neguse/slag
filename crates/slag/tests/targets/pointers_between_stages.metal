#include <metal_stdlib>
#include <metal_math>
#include <metal_texture>
using namespace metal;

struct Item_natural_0
{
    packed_float3 color_0;
    int next_0;
};

struct GlobalParams_0
{
    Item_natural_0 device* items_0;
};

struct Vertex_0
{
    float4 position_0 [[position]];
    uint2 item_0 [[user(_SLANG_ATTR)]];
    uint2 others_0_0_0 [[user(_SLANG_ATTR_1)]];
    uint2 others_0_1_0 [[user(_SLANG_ATTR_2)]];
    uint2 others_0_2_0 [[user(_SLANG_ATTR_3)]];
    uint2 others_1_0_0 [[user(_SLANG_ATTR_4)]];
    uint2 others_1_1_0 [[user(_SLANG_ATTR_5)]];
    uint2 others_1_2_0 [[user(_SLANG_ATTR_6)]];
    float weight_0 [[user(_SLANG_ATTR_7)]];
};

struct pixelInput_0
{
    [[flat]] uint2 item_1 [[user(_SLANG_ATTR)]];
    [[flat]] uint2 others_0_0_1 [[user(_SLANG_ATTR_1)]];
    [[flat]] uint2 others_0_1_1 [[user(_SLANG_ATTR_2)]];
    [[flat]] uint2 others_0_2_1 [[user(_SLANG_ATTR_3)]];
    [[flat]] uint2 others_1_0_1 [[user(_SLANG_ATTR_4)]];
    [[flat]] uint2 others_1_1_1 [[user(_SLANG_ATTR_5)]];
    [[flat]] uint2 others_1_2_1 [[user(_SLANG_ATTR_6)]];
    float weight_1 [[user(_SLANG_ATTR_7)]];
};

struct pixelOutput_0
{
    float4 output_0 [[color(0)]];
};

[[vertex]] Vertex_0 place(uint id_0 [[vertex_id]], GlobalParams_0 constant* globalParams_0 [[buffer(0)]])
{
    Item_natural_0 device* v_0 = (globalParams_0->items_0 + id_0);
    return Vertex_0{ float4(0.0f), as_type<uint2>(ulong(v_0)), uint2(0U), uint2(0U), uint2(0U), uint2(0U), uint2(0U), as_type<uint2>(ulong((v_0 + int(1)))), float(id_0) };
}

[[fragment]] pixelOutput_0 shade(pixelInput_0 _S2 [[stage_in]], float4 v_position_0 [[position]])
{
    return pixelOutput_0{ float4(float3(((Item_natural_0 device*)as_type<ulong>(_S2.item_1))->color_0) + float3(((Item_natural_0 device*)as_type<ulong>(_S2.others_1_2_1))->color_0), _S2.weight_1) };
}
