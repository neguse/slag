#version 450
#extension GL_EXT_shader_explicit_arithmetic_types_int64 : require
#extension GL_EXT_shader_explicit_arithmetic_types_float16 : require
#extension GL_EXT_shader_16bit_storage : require

struct Item_0
{
    uint64_t id_0;
    float16_t weight_0;
};

struct Pair_0
{
    Item_0 first_0;
    float tail_0;
    Item_0 last_0;
};

layout(std430, binding = 0) readonly buffer StructuredBuffer_Pair_t_0
{
    Pair_0 _data[];
} pairs_0;

struct Turn_0
{
    uint on_0;
    vec3 by_0[3];
    float16_t part_0;
};

layout(std430, binding = 1) readonly buffer StructuredBuffer_Turn_t_0
{
    Turn_0 _data[];
} turns_0;

layout(std430, binding = 2) buffer StructuredBuffer_Item_t_0
{
    Item_0 _data[];
} items_0;

layout(std430, binding = 3) buffer StructuredBuffer_Turn_t_1
{
    Turn_0 _data[];
} copies_0;

layout(local_size_x = 4, local_size_y = 1, local_size_z = 1) in;
void main()
{
    uint i_0 = gl_GlobalInvocationID.x;
    float16_t _S1 = pairs_0._data[i_0].first_0.weight_0;
    float _S2 = pairs_0._data[i_0].tail_0;
    float16_t _S3 = pairs_0._data[i_0].last_0.weight_0;
    items_0._data[i_0].id_0 = pairs_0._data[i_0].first_0.id_0 + pairs_0._data[i_0].last_0.id_0;
    items_0._data[i_0].weight_0 = float16_t(_S2 + float(_S1) + float(_S3));
    vec3 _S4 = turns_0._data[i_0].by_0[0U];
    vec3 _S5 = turns_0._data[i_0].by_0[1U];
    vec3 _S6 = turns_0._data[i_0].by_0[2U];
    float16_t _S7 = turns_0._data[i_0].part_0;
    copies_0._data[i_0].on_0 = uint(bool(turns_0._data[i_0].on_0));
    copies_0._data[i_0].by_0[0U] = _S4;
    copies_0._data[i_0].by_0[1U] = _S5;
    copies_0._data[i_0].by_0[2U] = _S6;
    copies_0._data[i_0].part_0 = _S7;
}
