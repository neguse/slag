#version 450
#extension GL_EXT_shader_explicit_arithmetic_types_float16 : require
#extension GL_EXT_shader_16bit_storage : require
#extension GL_EXT_shader_explicit_arithmetic_types_int16 : require

struct Block_0
{
    vec4 first_0;
    uvec4 pad_0[2];
    uint pad_1;
    float after_0;
    uint pad_2;
    uint pad_3;
    uvec4 pad_4[6];
    vec4 far_0;
    uvec4 pad_5[90];
    uint pad_6;
    uint pad_7;
    vec2 last_0;
};

layout(binding = 0)
layout(std140) uniform block_Block_0
{
    vec4 first_0;
    uvec4 pad_0[2];
    uint pad_1;
    float after_0;
    uint pad_2;
    uint pad_3;
    uvec4 pad_4[6];
    vec4 far_0;
    uvec4 pad_5[90];
    uint pad_6;
    uint pad_7;
    vec2 last_0;
} block_0;

struct Item_0
{
    uint pad_8;
    float one_0;
    uint pad_9[13];
    float two_0;
    uint pad_10[34];
    vec2 three_0;
};

layout(std430, binding = 1) buffer StructuredBuffer_Item_t_0
{
    Item_0 _data[];
} items_0;

struct Tight_0
{
    float16_t one_1;
    uint16_t pad_11;
    uint pad_12;
    float16_t two_1;
    uint16_t pad_13;
    uint16_t pad_14;
    uint16_t three_1;
    uint pad_15;
    float four_0;
};

layout(std430, binding = 2) buffer StructuredBuffer_Tight_t_0
{
    Tight_0 _data[];
} tights_0;

layout(local_size_x = 1, local_size_y = 1, local_size_z = 1) in;
void main()
{
    float _S1 = block_0.after_0;
    float _S2 = (block_0.first_0 + block_0.far_0).x;
    Item_0 _S3 = Item_0(0U, _S2, uint[13](0U, 0U, 0U, 0U, 0U, 0U, 0U, 0U, 0U, 0U, 0U, 0U, 0U), _S1, uint[34](0U, 0U, 0U, 0U, 0U, 0U, 0U, 0U, 0U, 0U, 0U, 0U, 0U, 0U, 0U, 0U, 0U, 0U, 0U, 0U, 0U, 0U, 0U, 0U, 0U, 0U, 0U, 0U, 0U, 0U, 0U, 0U, 0U, 0U), block_0.last_0);
    items_0._data[3U] = _S3;
    float16_t _S4 = float16_t(_S2);
    tights_0._data[1U] = Tight_0(_S4, uint16_t(0U), 0U, _S4, uint16_t(0U), uint16_t(0U), uint16_t(7), 0U, _S1);
}
