#version 450
#extension GL_EXT_buffer_reference : require
#extension GL_EXT_buffer_reference2 : require
#extension GL_EXT_scalar_block_layout : require
#extension GL_EXT_debug_printf : require
#extension GL_EXT_shader_explicit_arithmetic_types_int64 : require

layout(buffer_reference) buffer BufferPointer_Node_0;

struct Node_0
{
    BufferPointer_Node_0 next_0;
    int value_0;
};

layout(buffer_reference, scalar, buffer_reference_align = 8) buffer BufferPointer_Node_0
{
    Node_0 _data;
};

struct GlobalParams_0
{
    BufferPointer_Node_0 first_0;
};

layout(binding = 0)
layout(std140) uniform block_GlobalParams_0
{
    BufferPointer_Node_0 first_0;
} globalParams_0;

layout(local_size_x = 1, local_size_y = 1, local_size_z = 1) in;
void main()
{
    debugPrintfEXT("%p: %d", globalParams_0.first_0, globalParams_0.first_0._data.value_0);
    debugPrintfEXT("%p", globalParams_0.first_0._data.next_0);
    debugPrintfEXT("%p", BufferPointer_Node_0(uint64_t(0)));
    debugPrintfEXT("%p", BufferPointer_Node_0(uint64_t(0)));
}
