#version 450

layout(std430, binding = 0) buffer StructuredBuffer_uint_t_0
{
    uint _data[];
} result_0;

layout(local_size_x = 1, local_size_y = 1, local_size_z = 1) in;
void main()
{
    uint x_0 = gl_GlobalInvocationID.x + 10U;
    result_0._data[0] = x_0;
    result_0._data[1] = x_0;
}
