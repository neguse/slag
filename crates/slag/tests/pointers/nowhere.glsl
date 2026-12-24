#version 450
#extension GL_EXT_buffer_reference : require
#extension GL_EXT_buffer_reference2 : require
#extension GL_EXT_shader_explicit_arithmetic_types_int64 : require

layout(buffer_reference, std430, buffer_reference_align = 4) buffer BufferPointer_int_0
{
    int _data;
};

struct Node_0
{
    BufferPointer_int_0 next_0;
    vec2 at_0;
};

struct Pair_0
{
    Node_0 nodes_0[2];
    int count_0;
};

Pair_0 pair_0 = Pair_0(Node_0[2](Node_0(BufferPointer_int_0(uint64_t(0)), vec2(0.0)), Node_0(BufferPointer_int_0(uint64_t(0)), vec2(0.0))), 0);

BufferPointer_int_0 last_0 = BufferPointer_int_0(uint64_t(0));

Node_0 chain_0[3];

struct Node_1
{
    BufferPointer_int_0 next_1;
    vec2 at_1;
};

layout(buffer_reference, std430, buffer_reference_align = 8) buffer BufferPointer_Node_0
{
    Node_1 _data;
};

struct Push_0
{
    BufferPointer_int_0 data_0;
    BufferPointer_Node_0 nodes_1;
    int count_1;
};

layout(std430, push_constant) uniform block_Push_0
{
    BufferPointer_int_0 data_0;
    BufferPointer_Node_0 nodes_1;
    int count_1;
} push_0;

layout(std430, binding = 0) buffer StructuredBuffer_int_0
{
    int _data[];
} numbers_0;

Node_0 _S1 = Node_0(BufferPointer_int_0(uint64_t(0)), vec2(1.0));

Node_0 _S2 = Node_0(BufferPointer_int_0(uint64_t(0)), vec2(2.0));

BufferPointer_int_0 x24init_0(uint64_t val_0)
{
    return BufferPointer_int_0(val_0);
}

Node_0[3] chain_1()
{
    return Node_0[3](_S1, _S2, Node_0(x24init_0(16UL), vec2(3.0)));
}

bool x3Dx3D_0(BufferPointer_int_0 p1_0, BufferPointer_int_0 p2_0)
{
    return uint64_t(p1_0) == uint64_t(p2_0);
}

int read_0(BufferPointer_int_0 p_0)
{
    int _S3;
    if(x3Dx3D_0(p_0, BufferPointer_int_0(uint64_t(0))))
    {
        _S3 = -1;
    }
    else
    {
        _S3 = p_0._data;
    }
    return _S3;
}

BufferPointer_int_0 pick_0(int n_0)
{
    if(n_0 > 3)
    {
        return BufferPointer_int_0(uint64_t(0));
    }
    return (push_0.data_0 + n_0);
}

Node_0 lonely_0()
{
    return _S1;
}

layout(local_size_x = 1, local_size_y = 1, local_size_z = 1) in;
void main()
{
    chain_0 = chain_1();
    Node_0 list_0[3] = Node_0[3](Node_0(BufferPointer_int_0(uint64_t(0)), vec2(0.0)), Node_0(BufferPointer_int_0(uint64_t(0)), vec2(0.0)), Node_0(BufferPointer_int_0(uint64_t(0)), vec2(0.0)));
    BufferPointer_int_0 p_1;
    BufferPointer_int_0 n_1;
    if(gl_GlobalInvocationID.x > 2U)
    {
        BufferPointer_int_0 p_2 = push_0.data_0;
        BufferPointer_Node_0 _S4 = (push_0.nodes_1 + 1);
        BufferPointer_int_0 n_2 = _S4._data.next_1;
        Node_0 _S5 = Node_0(n_2, _S4._data.at_1);
        list_0[gl_GlobalInvocationID.y] = _S5;
        pair_0.nodes_0[1] = _S5;
        last_0 = p_2;
        p_1 = p_2;
        n_1 = n_2;
    }
    else
    {
        p_1 = BufferPointer_int_0(uint64_t(0));
        n_1 = BufferPointer_int_0(uint64_t(0));
    }
    numbers_0._data[0] = read_0(p_1) + read_0(n_1) + read_0(list_0[gl_GlobalInvocationID.z].next_0);
    numbers_0._data[1] = read_0(pick_0(push_0.count_1)) + read_0(lonely_0().next_0) + read_0(BufferPointer_int_0(uint64_t(0)));
    numbers_0._data[2] = read_0(pair_0.nodes_0[gl_GlobalInvocationID.x].next_0) + read_0(last_0);
    numbers_0._data[3] = read_0(chain_0[gl_GlobalInvocationID.x].next_0) + int(chain_0[gl_GlobalInvocationID.y].at_0.y);
    BufferPointer_Node_0 _S6 = (push_0.nodes_1 + 0);
    _S6._data.next_1 = BufferPointer_int_0(uint64_t(0));
    _S6._data.at_1 = vec2(0.0);
    (push_0.nodes_1 + 2)._data.next_1 = BufferPointer_int_0(uint64_t(0));
}
