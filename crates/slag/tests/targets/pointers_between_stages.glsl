#version 450
#extension GL_ARB_shader_draw_parameters : require
#extension GL_EXT_shader_explicit_arithmetic_types_int64 : require
#extension GL_EXT_buffer_reference : require
#extension GL_EXT_buffer_reference2 : require

flat layout(location = 0)
out uint64_t entryPointParam_place_item_0;

flat layout(location = 1)
out uint64_t entryPointParam_place_others_0[2][3];

layout(location = 7)
out float entryPointParam_place_weight_0;

struct Item_0
{
    vec3 color_0;
    int next_0;
};

layout(buffer_reference, std430, buffer_reference_align = 4) buffer BufferPointer_Item_0
{
    Item_0 _data;
};

struct GlobalParams_0
{
    BufferPointer_Item_0 items_0;
};

layout(binding = 0)
layout(std140) uniform block_GlobalParams_0
{
    BufferPointer_Item_0 items_0;
} globalParams_0;

const uint64_t _S2[3] = uint64_t[3](0UL, 0UL, 0UL);

void main()
{
    uint id_0 = uint(gl_VertexIndex) - uint(gl_BaseVertexARB);
    BufferPointer_Item_0 v_0 = (globalParams_0.items_0 + id_0);
    float v_1 = float(id_0);
    uint64_t _S1 = uint64_t(v_0);
    uint64_t _S3[2][3] = uint64_t[2][3](_S2, uint64_t[3](0UL, 0UL, uint64_t((v_0 + 1))));
    gl_Position = vec4(0.0);
    entryPointParam_place_item_0 = _S1;
    entryPointParam_place_others_0 = _S3;
    entryPointParam_place_weight_0 = v_1;
}

#version 450
#extension GL_EXT_shader_explicit_arithmetic_types_int64 : require
#extension GL_EXT_buffer_reference : require
#extension GL_EXT_buffer_reference2 : require

flat layout(location = 0)
in uint64_t v_item_0;

flat layout(location = 1)
in uint64_t v_others_0[2][3];

layout(location = 7)
in float v_weight_0;

layout(location = 0)
out vec4 entryPointParam_shade_0;

struct Item_0
{
    vec3 color_0;
    int next_0;
};

layout(buffer_reference, std430, buffer_reference_align = 4) buffer BufferPointer_Item_0
{
    Item_0 _data;
};

void main()
{
    entryPointParam_shade_0 = vec4(BufferPointer_Item_0(v_item_0)._data.color_0 + BufferPointer_Item_0(v_others_0[1U][2U])._data.color_0, v_weight_0);
}
