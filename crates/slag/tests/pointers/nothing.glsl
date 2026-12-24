#version 450
#extension GL_EXT_buffer_reference : require
#extension GL_EXT_buffer_reference2 : require
#extension GL_EXT_scalar_block_layout : require
#extension GL_EXT_shader_explicit_arithmetic_types_int64 : require

layout(std430, binding = 1) buffer StructuredBuffer_float_t_0
{
    float _data[];
} numbers_0;

struct GlobalParams_0
{
    int kind_0;
};

layout(binding = 0)
layout(std140) uniform block_GlobalParams_0
{
    int kind_0;
} globalParams_0;

layout(buffer_reference) buffer BufferPointer_Node_0;

struct Node_0
{
    uint value_0;
    vec3 at_0;
    int list_0[2];
    BufferPointer_Node_0 next_0;
    vec3 turn_0[3];
};

layout(buffer_reference, scalar, buffer_reference_align = 8) buffer BufferPointer_Node_0
{
    Node_0 _data;
};

BufferPointer_Node_0 _S1 = BufferPointer_Node_0(uint64_t(0));

layout(buffer_reference, std430, buffer_reference_align = 4) buffer BufferPointer_uint_0
{
    uint _data;
};

BufferPointer_uint_0 _S3 = BufferPointer_uint_0(uint64_t(0));

layout(buffer_reference, std430, buffer_reference_align = 4) buffer BufferPointer_int_0
{
    int _data;
};

layout(buffer_reference, std430, buffer_reference_align = 4) buffer BufferPointer_vec3_0
{
    vec3 _data;
};

BufferPointer_vec3_0 _S5 = BufferPointer_vec3_0(uint64_t(0));

layout(local_size_x = 1, local_size_y = 1, local_size_z = 1) in;
void main()
{
    switch(globalParams_0.kind_0)
    {
    case 0:
        {
            numbers_0._data[0] = _S1._data.at_0.y + float(_S1._data.value_0) + float((_S1 + globalParams_0.kind_0)._data.list_0[globalParams_0.kind_0]);
            break;
        }
    case 1:
        {
            _S1._data.turn_0[1].z = 3.0;
            _S1._data.at_0.zy = vec2(1.0, 2.0);
            _S1._data.value_0 = _S1._data.value_0 + 4U;
            break;
        }
    case 2:
        {
            numbers_0._data[1] = float(_S1._data.next_0._data.next_0._data.value_0 + _S1._data.value_0 + _S1._data.value_0);
            break;
        }
    case 3:
        {
            BufferPointer_Node_0 _S2 = BufferPointer_Node_0(4096UL);
            BufferPointer_int_0 _S4 = BufferPointer_int_0(8192UL);
            numbers_0._data[2] = _S2._data.at_0.x + float((_S3 + 2)._data) + float(_S4._data);
            break;
        }
    case 4:
        {
            numbers_0._data[3] = float(_S1._data.value_0 + 3U);
            break;
        }
    case 5:
        {
            _S3._data = 1U;
            _S5._data.y = float(bool(_S3._data) ? 1 : 2);
            numbers_0._data[4] = (_S5 + 1)._data.x;
            break;
        }
    default:
        {
            vec3 _S6 = _S1._data.at_0;
            int _S7 = _S1._data.list_0[0U];
            int _S8 = _S1._data.list_0[1U];
            BufferPointer_Node_0 _S9 = _S1._data.next_0;
            vec3 _S10 = _S1._data.turn_0[0U];
            vec3 _S11 = _S1._data.turn_0[1U];
            vec3 _S12 = _S1._data.turn_0[2U];
            _S1._data.value_0 = _S1._data.value_0;
            _S1._data.at_0 = _S6;
            _S1._data.list_0[0U] = _S7;
            _S1._data.list_0[1U] = _S8;
            _S1._data.next_0 = _S9;
            _S1._data.turn_0[0U] = _S10;
            _S1._data.turn_0[1U] = _S11;
            _S1._data.turn_0[2U] = _S12;
            break;
        }
    }
}
