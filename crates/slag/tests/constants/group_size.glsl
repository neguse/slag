#version 450

layout(constant_id = 0)
const int columns_0 = 4;

layout(std430, binding = 0) buffer StructuredBuffer_uint_t_0
{
    uint _data[];
} result_0;

layout(local_size_x_id = 0, local_size_y_id = 1, local_size_z = 2) in;
layout(local_size_x = 4, local_size_y = 8) in;
void main()
{
    result_0._data[gl_GlobalInvocationID.x] = gl_LocalInvocationIndex * uint(columns_0);
}
