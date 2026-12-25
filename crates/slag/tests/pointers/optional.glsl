#version 450
#extension GL_EXT_buffer_reference : require
#extension GL_EXT_buffer_reference2 : require
#extension GL_EXT_scalar_block_layout : require
#extension GL_EXT_shader_explicit_arithmetic_types_int64 : require

struct Paint_0
{
    vec2 uv_0;
    int count_0;
};

layout(buffer_reference, scalar, buffer_reference_align = 4) buffer BufferPointer_Paint_0
{
    Paint_0 _data;
};

struct Held_0
{
    float first_0;
    BufferPointer_Paint_0 paint_0;
    float last_0;
};

layout(binding = 1)
layout(std140) uniform block_Held_0
{
    float first_0;
    BufferPointer_Paint_0 paint_0;
    float last_0;
} block_0;

struct Held_1
{
    float first_1;
    BufferPointer_Paint_0 paint_1;
    float last_1;
};

layout(std430, binding = 2) readonly buffer StructuredBuffer_Held_t_0
{
    Held_1 _data[];
} held_0;

layout(std430, binding = 3) buffer StructuredBuffer_Held_t_1
{
    Held_1 _data[];
} kept_0;

layout(std430, binding = 4) buffer StructuredBuffer_float_t_0
{
    float _data[];
} result_0;

layout(buffer_reference, std430, buffer_reference_align = 4) buffer BufferPointer_int_0
{
    int _data;
};

struct GlobalParams_0
{
    BufferPointer_Paint_0 loose_0;
    BufferPointer_int_0 beside_0;
};

layout(binding = 0)
layout(std140) uniform block_GlobalParams_0
{
    BufferPointer_Paint_0 loose_0;
    BufferPointer_int_0 beside_0;
} globalParams_0;

BufferPointer_Paint_0 find_0(uint i_0)
{
    if(held_0._data[i_0].last_1 > 0.0)
    {
        return held_0._data[i_0].paint_1;
    }
    return BufferPointer_Paint_0(uint64_t(0));
}

layout(local_size_x = 1, local_size_y = 1, local_size_z = 1) in;
void main()
{
    BufferPointer_Paint_0 paint_2 = globalParams_0.loose_0;
    float sum_0;
    if(uint64_t(paint_2) != 0UL)
    {
        sum_0 = 0.0 + paint_2._data.uv_0.x;
    }
    else
    {
        sum_0 = 0.0;
    }
    BufferPointer_int_0 number_0 = globalParams_0.beside_0;
    float sum_1;
    if(uint64_t(number_0) != 0UL)
    {
        sum_1 = sum_0 + float(number_0._data);
    }
    else
    {
        sum_1 = sum_0;
    }
    BufferPointer_Paint_0 paint_3 = block_0.paint_0;
    float sum_2;
    if(uint64_t(paint_3) != 0UL)
    {
        sum_2 = sum_1 + (paint_3._data.uv_0.y + block_0.last_0);
    }
    else
    {
        sum_2 = sum_1;
    }
    BufferPointer_Paint_0 found_0 = find_0(gl_GlobalInvocationID.x);
    float sum_3;
    if(uint64_t(found_0) != 0UL)
    {
        sum_3 = sum_2 + float(found_0._data.count_0);
    }
    else
    {
        sum_3 = sum_2;
    }
    kept_0._data[0].first_1 = sum_3;
    kept_0._data[0].paint_1 = BufferPointer_Paint_0(uint64_t(0));
    kept_0._data[0].last_1 = 2.0;
    kept_0._data[1].first_1 = sum_3;
    kept_0._data[1].paint_1 = found_0;
    kept_0._data[1].last_1 = 2.0;
    result_0._data[gl_GlobalInvocationID.x] = sum_3;
}
