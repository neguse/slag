#version 450

layout(std430, binding = 0) buffer StructuredBuffer_uint_t_0
{
    uint _data[];
} out_0;

layout(local_size_x_id = 3, local_size_y_id = 4, local_size_z = 2) in;
layout(local_size_x = 8) in;
void main()
{
    out_0._data[0U] = 1U;
}
