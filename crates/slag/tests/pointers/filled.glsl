#version 450
#extension GL_EXT_buffer_reference : require
#extension GL_EXT_buffer_reference2 : require
#extension GL_EXT_shader_explicit_arithmetic_types_int64 : require

layout(buffer_reference, std430, buffer_reference_align = 4) buffer BufferPointer_int_0
{
    int _data;
};

struct Table_0
{
    BufferPointer_int_0 rows_0[2][3];
    int count_0;
};

layout(binding = 0)
layout(std140) uniform block_Table_0
{
    BufferPointer_int_0 rows_0[2][3];
    int count_0;
} table_0;

layout(std430, binding = 1) buffer StructuredBuffer_int_t_0
{
    int _data[];
} result_0;

struct Table_1
{
    BufferPointer_int_0 rows_1[2][3];
    int count_1;
};

Table_1 _S1 = Table_1(BufferPointer_int_0[2][3](BufferPointer_int_0[3](BufferPointer_int_0(uint64_t(0)), BufferPointer_int_0(uint64_t(0)), BufferPointer_int_0(uint64_t(0))), BufferPointer_int_0[3](BufferPointer_int_0(uint64_t(0)), BufferPointer_int_0(uint64_t(0)), BufferPointer_int_0(uint64_t(0)))), 0);

BufferPointer_int_0 _S2[3] = BufferPointer_int_0[3](BufferPointer_int_0(uint64_t(0)), BufferPointer_int_0(uint64_t(0)), BufferPointer_int_0(uint64_t(0)));

Table_1 none_0()
{
    return _S1;
}

Table_1 one_row_0(BufferPointer_int_0 row_0, int count_2)
{
    return Table_1(BufferPointer_int_0[2][3](BufferPointer_int_0[3](BufferPointer_int_0(uint64_t(0)), row_0, BufferPointer_int_0(uint64_t(0))), _S2), count_2);
}

layout(local_size_x = 1, local_size_y = 1, local_size_z = 1) in;
void main()
{
    Table_1 t_0;
    if(gl_GlobalInvocationID.x == 0U)
    {
        t_0 = one_row_0(table_0.rows_0[0][0], table_0.count_0);
    }
    else
    {
        t_0 = none_0();
    }
    BufferPointer_int_0 _S3[3] = t_0.rows_1[gl_GlobalInvocationID.y];
    BufferPointer_int_0 p_0 = _S3[gl_GlobalInvocationID.z];
    uint _S4 = gl_GlobalInvocationID.x;
    int _S5;
    if(uint64_t(p_0) == 0UL)
    {
        _S5 = 0;
    }
    else
    {
        _S5 = p_0._data;
    }
    result_0._data[_S4] = _S5 + t_0.count_1;
}
