#version 450

layout(std430, binding = 0) buffer StructuredBuffer_int_t_0
{
    int _data[];
} out_0;

layout(std430, binding = 1) readonly buffer ByteAddressBuffer_0
{
    uint _data[];
} ids_0;

const int table_0[2][3] = int[2][3](int[3](1, 2, 3), int[3](4, 5, 6));

layout(local_size_x = 4, local_size_y = 1, local_size_z = 1) in;
void main()
{
    uint _S1 = ids_0._data[0U];
    out_0._data[_S1 % 4U] = table_0[_S1 % 2U][_S1 % 3U];
}
