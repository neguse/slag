#version 450
#extension GL_EXT_buffer_reference : require
#extension GL_EXT_buffer_reference2 : require

layout(buffer_reference, std430, buffer_reference_align = 4) buffer BufferPointer_intx5Bx5D_0
{
    int _data[];
};

shared BufferPointer_intx5Bx5D_0 shared_pointer_0;

layout(std430, binding = 1) buffer StructuredBuffer_BufferPointer_intx5Bx5D_0_t_0
{
    BufferPointer_intx5Bx5D_0 _data[];
} list_0;

layout(std430, binding = 2) buffer StructuredBuffer_int_t_0
{
    int _data[];
} result_0;

layout(buffer_reference, std430, buffer_reference_align = 4) buffer BufferPointer_vec4x5Bx5Dx5B2x5Dx5B3x5D_0
{
    vec4 _data[][2][3];
};

layout(buffer_reference, std430, buffer_reference_align = 8) buffer BufferPointer_BufferPointer_intx5Bx5D_0_0
{
    BufferPointer_intx5Bx5D_0 _data;
};

struct GlobalParams_0
{
    BufferPointer_intx5Bx5D_0 numbers_0;
    BufferPointer_vec4x5Bx5Dx5B2x5Dx5B3x5D_0 pairs_0;
    BufferPointer_BufferPointer_intx5Bx5D_0_0 deep_0;
};

layout(binding = 0)
layout(std140) uniform block_GlobalParams_0
{
    BufferPointer_intx5Bx5D_0 numbers_0;
    BufferPointer_vec4x5Bx5Dx5B2x5Dx5B3x5D_0 pairs_0;
    BufferPointer_BufferPointer_intx5Bx5D_0_0 deep_0;
} globalParams_0;

layout(buffer_reference, std430, buffer_reference_align = 4) buffer BufferPointer_int_0
{
    int _data;
};

void put_0(BufferPointer_intx5Bx5D_0 to_0, int i_0)
{
    to_0._data[i_0] = 7;
}

layout(local_size_x = 1, local_size_y = 1, local_size_z = 1) in;
void main()
{
    result_0._data[0] = int(uint(globalParams_0.numbers_0._data[gl_GlobalInvocationID.y]) + uint(BufferPointer_intx5Bx5D_0((BufferPointer_int_0(globalParams_0.numbers_0) + 1))._data[gl_GlobalInvocationID.y]));
    result_0._data[1] = int(globalParams_0.pairs_0._data[gl_GlobalInvocationID.x][1][2].w);
    put_0(globalParams_0.deep_0._data, 2);
    put_0(list_0._data[1], 3);
    BufferPointer_intx5Bx5D_0 _S1;
    if(gl_GlobalInvocationID.x > 1U)
    {
        _S1 = globalParams_0.numbers_0;
    }
    else
    {
        _S1 = list_0._data[0];
    }
    shared_pointer_0 = _S1;
    put_0(BufferPointer_intx5Bx5D_0((BufferPointer_int_0(shared_pointer_0) + gl_GlobalInvocationID.y)), 4);
}
