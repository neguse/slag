#version 450

layout(std430, binding = 1) buffer StructuredBuffer_float_t_0
{
    float _data[];
} result_0;

struct GlobalParams_0
{
    float weights_0[4];
};

layout(binding = 0)
layout(std140) uniform block_GlobalParams_0
{
    float weights_0[4];
} globalParams_0;

layout(local_size_x = 1, local_size_y = 1, local_size_z = 1) in;
void main()
{
    result_0._data[0] = globalParams_0.weights_0[gl_GlobalInvocationID.x] + globalParams_0.weights_0[2U];
}
