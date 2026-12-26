#version 450

struct Row_0
{
    vec4 head_0;
    float last_0;
};

struct SLANG_ParameterGroup_Given_0
{
    float factor_0;
    Row_0 row_0;
};

layout(binding = 0)
layout(std140) uniform block_SLANG_ParameterGroup_Given_0
{
    float factor_0;
    Row_0 row_0;
} Given_0;

struct Row_1
{
    vec4 head_1;
    float last_1;
};

layout(std430, binding = 1) buffer StructuredBuffer_Row_t_0
{
    Row_1 _data[];
} rows_0;

layout(std430, binding = 2) buffer StructuredBuffer_float_t_0
{
    float _data[];
} result_0;

layout(local_size_x = 1, local_size_y = 1, local_size_z = 1) in;
void main()
{
    float sum_0 = Given_0.factor_0 + Given_0.row_0.last_0 + (0.0 + 0.0);
    rows_0._data[gl_GlobalInvocationID.x].last_1 = 0.0 + 0.0;
    result_0._data[0] = sum_0 + rows_0._data[gl_GlobalInvocationID.y].last_1;
}
