#version 450
#extension GL_EXT_buffer_reference : require
#extension GL_EXT_buffer_reference2 : require
#extension GL_EXT_scalar_block_layout : require
#extension GL_EXT_shader_explicit_arithmetic_types_int64 : require

struct Spaced_0
{
    vec3 value;
    uint pad_0;
};

struct Spaced_1
{
    vec2 value;
    uint pad_3;
    uint pad_4;
};

struct Part_0
{
    vec3 color_0;
    uint count_0;
    uint first_0;
    uint second_0;
    uint pad_1;
    uint pad_2;
    Spaced_0 turn_0[2];
    Spaced_1 corners_0[2];
};

layout(buffer_reference, scalar, buffer_reference_align = 16) buffer BufferPointer_Part_0
{
    Part_0 _data;
};

struct Part_1
{
    vec3 color_1;
    uint count_1;
    uint first_1;
    uint second_1;
    uint pad_5;
    uint pad_6;
    Spaced_0 turn_1[2];
    vec2 corners_1[2];
};

layout(buffer_reference, std430, buffer_reference_align = 16) buffer BufferPointer_Part_1
{
    Part_1 _data;
};

struct Part_2
{
    vec3 color_2;
    uint count_2;
    uint first_2;
    uint second_2;
    vec3 turn_2[2];
    vec2 corners_2[2];
};

layout(buffer_reference, scalar, buffer_reference_align = 4) buffer BufferPointer_Part_2
{
    Part_2 _data;
};

layout(buffer_reference, std430, buffer_reference_align = 4) buffer BufferPointer_vec3_0
{
    vec3 _data;
};

struct SLANG_ParameterGroup_Places_0
{
    BufferPointer_Part_0 std140_0;
    BufferPointer_Part_1 std430_0;
    BufferPointer_Part_2 scalar_0;
    BufferPointer_vec3_0 padded_0;
    BufferPointer_vec3_0 dense_0;
};

layout(binding = 0)
layout(std140) uniform block_SLANG_ParameterGroup_Places_0
{
    BufferPointer_Part_0 std140_0;
    BufferPointer_Part_1 std430_0;
    BufferPointer_Part_2 scalar_0;
    BufferPointer_vec3_0 padded_0;
    BufferPointer_vec3_0 dense_0;
} Places_0;

layout(std430, binding = 1) buffer StructuredBuffer_float_t_0
{
    float _data[];
} result_0;

float read_0(BufferPointer_Part_0 p_0, uint i_0)
{
    BufferPointer_Part_0 _S1 = (p_0 + i_0);
    return _S1._data.color_0.x + float(_S1._data.count_0) + float(bool(_S1._data.second_0) ? 1 : 2) + (p_0 + 1)._data.turn_0[1].value.y + p_0._data.corners_0[i_0].value.y;
}

float read_1(BufferPointer_Part_1 p_1, uint i_1)
{
    BufferPointer_Part_1 _S2 = (p_1 + i_1);
    return _S2._data.color_1.x + float(_S2._data.count_1) + float(bool(_S2._data.second_1) ? 1 : 2) + (p_1 + 1)._data.turn_1[1].value.y + p_1._data.corners_1[i_1].y;
}

float read_2(BufferPointer_Part_2 p_2, uint i_2)
{
    BufferPointer_Part_2 _S3 = (p_2 + i_2);
    return _S3._data.color_2.x + float(_S3._data.count_2) + float(bool(_S3._data.second_2) ? 1 : 2) + (p_2 + 1)._data.turn_2[1].y + p_2._data.corners_2[i_2].y;
}

layout(local_size_x = 1, local_size_y = 1, local_size_z = 1) in;
void main()
{
    result_0._data[0] = read_0(Places_0.std140_0, gl_GlobalInvocationID.x);
    result_0._data[1] = read_1(Places_0.std430_0, gl_GlobalInvocationID.x);
    result_0._data[2] = read_2(Places_0.scalar_0, gl_GlobalInvocationID.x);
    uint64_t _S4 = uint64_t(Places_0.padded_0);
    result_0._data[4] = BufferPointer_vec3_0(_S4 + uint64_t(gl_GlobalInvocationID.x) * 16UL)._data.z + (Places_0.dense_0 + gl_GlobalInvocationID.x)._data.z + BufferPointer_vec3_0(_S4 + 32UL)._data.y;
    Places_0.std430_0._data.count_1 = 4U;
    BufferPointer_Part_1 _S5 = Places_0.std430_0;
    uint _S6 = _S5._data.count_1;
    bool _S7 = bool(_S5._data.first_1);
    bool _S8 = bool(_S5._data.second_1);
    vec3 _S9 = _S5._data.turn_1[0U].value;
    vec3 _S10 = _S5._data.turn_1[1U].value;
    vec2 _S11 = _S5._data.corners_1[0U];
    vec2 _S12 = _S5._data.corners_1[1U];
    BufferPointer_Part_2 _S13 = Places_0.scalar_0;
    _S13._data.color_2 = _S5._data.color_1;
    _S13._data.count_2 = _S6;
    _S13._data.first_2 = uint(_S7);
    _S13._data.second_2 = uint(_S8);
    _S13._data.turn_2[0U] = _S9;
    _S13._data.turn_2[1U] = _S10;
    _S13._data.corners_2[0U] = _S11;
    _S13._data.corners_2[1U] = _S12;
}
