#version 450
#extension GL_EXT_null_initializer : require

layout(std430, binding = 0) buffer StructuredBuffer_int_t_0
{
    int _data[];
} out_0;

layout(std430, binding = 1) readonly buffer ByteAddressBuffer_0
{
    uint _data[];
} ids_0;

int[5000] zeros_0()
{
    int x[5000] = {};
    return x;
}

struct List_0
{
    int numbers_0[5000];
    int count_0;
};

List_0 fixed_0 = List_0(zeros_0(), 7);

List_0 changed_0 = List_0(zeros_0(), 8);

layout(local_size_x = 4, local_size_y = 1, local_size_z = 1) in;
void main()
{
    uint _S1 = ids_0._data[0U];
    out_0._data[_S1] = fixed_0.numbers_0[_S1] + changed_0.count_0;
}
