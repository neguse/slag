#version 450
#extension GL_EXT_buffer_reference : require
#extension GL_EXT_buffer_reference2 : require
#extension GL_EXT_scalar_block_layout : require
#extension GL_EXT_shader_explicit_arithmetic_types_int64 : require

layout(buffer_reference) buffer BufferPointer_Node_0;

struct Node_0
{
    uint value_0;
    vec3 turn_0[3];
    BufferPointer_Node_0 next_0;
};

layout(buffer_reference, scalar, buffer_reference_align = 8) buffer BufferPointer_Node_0
{
    Node_0 _data;
};

struct Holder_0
{
    BufferPointer_Node_0 first_0;
    int count_0;
};

Holder_0 held_0 = Holder_0(BufferPointer_Node_0(uint64_t(0)), 3);

struct List_0
{
    BufferPointer_Node_0 data_0[2];
};

List_0 nodes_0 = List_0(BufferPointer_Node_0[2](BufferPointer_Node_0(uint64_t(0)), BufferPointer_Node_0(uint64_t(0))));

Holder_0 table_0[2] = Holder_0[2](Holder_0(BufferPointer_Node_0(uint64_t(0)), 4), Holder_0(BufferPointer_Node_0(uint64_t(0)), 5));

layout(std430, binding = 1) buffer StructuredBuffer_uint_t_0
{
    uint _data[];
} result_0;

struct GlobalParams_0
{
    BufferPointer_Node_0 start_0;
    int k_0;
};

layout(binding = 0)
layout(std140) uniform block_GlobalParams_0
{
    BufferPointer_Node_0 start_0;
    int k_0;
} globalParams_0;

void step_0()
{
    if(uint64_t(held_0.first_0) == 0UL)
    {
        held_0.first_0 = globalParams_0.start_0;
        held_0.count_0 = held_0.count_0 + 1;
    }
    else
    {
        nodes_0.data_0[globalParams_0.k_0] = held_0.first_0._data.next_0;
    }
}

layout(local_size_x = 1, local_size_y = 1, local_size_z = 1) in;
void main()
{
    step_0();
    step_0();
    result_0._data[0] = uint(held_0.count_0);
    int _S1 = globalParams_0.k_0 ^ 1;
    uint _S2;
    if(uint64_t(nodes_0.data_0[_S1]) == 0UL)
    {
        _S2 = 7U;
    }
    else
    {
        _S2 = nodes_0.data_0[_S1]._data.value_0;
    }
    result_0._data[1] = _S2;
    result_0._data[2] = uint(table_0[globalParams_0.k_0].count_0);
    result_0._data[3] = uint(uint64_t(table_0[globalParams_0.k_0].first_0) == 0UL ? 1 : 2);
}
