#version 450

struct Box_0
{
    float after_0;
};

shared Box_0 shared_0[3];

struct Box_1
{
    float after_1;
};

struct SLANG_ParameterGroup_Given_0
{
    Box_1 given_0;
    float factor_0;
};

layout(binding = 0)
layout(std140) uniform block_SLANG_ParameterGroup_Given_0
{
    Box_1 given_0;
    float factor_0;
} Given_0;

layout(std430, binding = 1) buffer StructuredBuffer_float_t_0
{
    float _data[];
} result_0;

struct Box_2
{
    float after_2;
};

layout(std430, binding = 2) buffer StructuredBuffer_Box_t_0
{
    Box_2 _data[];
} boxes_0;

void take_0(inout float y_0)
{
    y_0 = y_0 + 1.0;
}

void change_0(float y_1)
{
    result_0._data[1] = y_1;
}

layout(local_size_x = 1, local_size_y = 1, local_size_z = 1) in;
void main()
{
    float sum_0 = Given_0.given_0.after_1 * Given_0.factor_0;
    take_0(sum_0);
    change_0(sum_0);
    shared_0[gl_GlobalInvocationID.x % 3U].after_0 = 2.0;
    boxes_0._data[gl_GlobalInvocationID.x].after_2 = shared_0[0].after_0;
    result_0._data[0] = boxes_0._data[1].after_2 + 0.0;
}
