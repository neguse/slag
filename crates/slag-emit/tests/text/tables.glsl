#version 450

layout(std430, binding = 0) buffer StructuredBuffer_int_t_0
{
    int _data[];
} out_0;

const int table_0[2][3] = int[2][3](int[3](1, 2, 3), int[3](4, 5, 6));

layout(local_size_x = 4, local_size_y = 1, local_size_z = 1) in;
void main()
{
    out_0._data[gl_LocalInvocationIndex % 4U] = table_0[gl_LocalInvocationIndex % 2U][gl_LocalInvocationIndex % 3U];
}
