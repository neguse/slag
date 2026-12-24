#version 450
#extension GL_EXT_buffer_reference : require
#extension GL_EXT_buffer_reference2 : require
#extension GL_EXT_shader_explicit_arithmetic_types_int64 : require
#extension GL_EXT_shader_explicit_arithmetic_types_int8 : require
#extension GL_EXT_shader_8bit_storage : require

layout(std430, binding = 1) buffer StructuredBuffer_uint_t_0
{
    uint _data[];
} result_0;

layout(buffer_reference, std430, buffer_reference_align = 8) buffer BufferPointer_Mesh_0
{
    int count_0;
    uint64_t data_0[];
};

layout(buffer_reference, std430, buffer_reference_align = 1) buffer BufferPointer_Packed_0
{
    uint8_t head_0;
    uint8_t rest_0[];
};

struct GlobalParams_0
{
    BufferPointer_Mesh_0 mesh_0;
    BufferPointer_Packed_0 bytes_0;
};

layout(binding = 0)
layout(std140) uniform block_GlobalParams_0
{
    BufferPointer_Mesh_0 mesh_0;
    BufferPointer_Packed_0 bytes_0;
} globalParams_0;

layout(local_size_x = 1, local_size_y = 1, local_size_z = 1) in;
void main()
{
    result_0._data[0] = uint(globalParams_0.mesh_0.data_0[gl_GlobalInvocationID.x]) + uint(globalParams_0.mesh_0.count_0);
    result_0._data[1] = uint(globalParams_0.bytes_0.rest_0[gl_GlobalInvocationID.y]);
}
