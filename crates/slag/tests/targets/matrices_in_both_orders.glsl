#version 450

struct Held_0
{
    vec3 rows_0[2];
    vec2 columns_0[3];
    ivec3 counts_0[2];
    ivec2 more_0[3];
};

layout(std430, binding = 0) buffer StructuredBuffer_Held_t_0
{
    Held_0 _data[];
} held_0;

struct List_0
{
    mat2x3 data_0[2];
};

void add_to_0(inout mat2x3 sum_0, mat2x3 more_1)
{
    mat2x3 _S1 = sum_0;
    sum_0 = mat2x3(_S1[0U] + more_1[0U], _S1[1U] + more_1[1U]);
}

layout(local_size_x = 1, local_size_y = 1, local_size_z = 1) in;
void main()
{
    uint _S2 = gl_GlobalInvocationID.x;
    vec3 _S3 = held_0._data[_S2].rows_0[0U];
    vec3 _S4 = held_0._data[_S2].rows_0[1U];
    mat2x3 h_0 = mat2x3(_S3, _S4);
    mat2x3 h_1 = transpose(mat3x2(held_0._data[_S2].columns_0[0U], held_0._data[_S2].columns_0[1U], held_0._data[_S2].columns_0[2U]));
    ivec3 _S5 = held_0._data[_S2].counts_0[0U];
    ivec3 _S6 = held_0._data[_S2].counts_0[1U];
    ivec2 _S7 = held_0._data[_S2].more_0[0U];
    ivec2 _S8 = held_0._data[_S2].more_0[1U];
    ivec2 _S9 = held_0._data[_S2].more_0[2U];
    ivec3 _S10 = ivec3(_S7.x, _S8.x, _S9.x);
    ivec3 _S11 = ivec3(_S7.y, _S8.y, _S9.y);
    vec3 _S12 = h_1[0U];
    vec3 _S13 = h_1[1U];
    mat2x3 sum_1 = mat2x3(_S3 + _S12, _S4 + _S13);
    mat2x3 _S14 = sum_1;
    sum_1 = mat2x3(_S14[0U] - _S12 * _S3, _S14[1U] - _S13 * _S4);
    add_to_0(sum_1, h_1);
    mat2x3 h_2;
    if(gl_GlobalInvocationID.y == 0U)
    {
        h_2 = h_1;
    }
    else
    {
        h_2 = sum_1;
    }
    ivec3 _S15 = _S5 + _S10;
    ivec3 _S16 = _S6 + _S11;
    ivec3 _S17 = mix(_S15, _S10, lessThan(_S10, _S15));
    ivec3 _S18 = mix(_S16, _S11, lessThan(_S11, _S16));
    List_0 list_0 = List_0(mat2x3[2](h_2, h_0));
    uint _S19 = gl_GlobalInvocationID.z % 2U;
    mat2x3 _S20 = sum_1;
    mat2x3 _S21 = list_0.data_0[_S19];
    list_0.data_0[_S19] = mat2x3(_S21[0U] - _S20[0U], _S21[1U] - _S20[1U]);
    mat2x3 _S22 = list_0.data_0[0];
    vec3 _S23 = _S22[1U] + vec3(_S16);
    uint _S24 = gl_GlobalInvocationID.x;
    held_0._data[_S24].rows_0[0U] = _S22[0U] + vec3(_S15);
    held_0._data[_S24].rows_0[1U] = _S23;
    mat3x2 _S25 = transpose(h_2);
    held_0._data[_S24].columns_0[0U] = _S25[0U];
    held_0._data[_S24].columns_0[1U] = _S25[1U];
    held_0._data[_S24].columns_0[2U] = _S25[2U];
    held_0._data[_S24].counts_0[0U] = _S15;
    held_0._data[_S24].counts_0[1U] = _S16;
    ivec2 _S26 = ivec2(_S17.y, _S18.y);
    ivec2 _S27 = ivec2(_S17.z, _S18.z);
    held_0._data[_S24].more_0[0U] = ivec2(_S17.x, _S18.x);
    held_0._data[_S24].more_0[1U] = _S26;
    held_0._data[_S24].more_0[2U] = _S27;
}
