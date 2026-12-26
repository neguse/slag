#version 450
#extension GL_EXT_shader_explicit_arithmetic_types_float16 : require
#extension GL_EXT_shader_16bit_storage : require
#extension GL_EXT_shader_atomic_float : require
#extension GL_EXT_shader_atomic_float2 : require
#extension GL_NV_shader_atomic_fp16_vector : require

layout(std430, binding = 3) buffer ByteAddressBuffer_0
{
    uint _data[];
} raw_0;

layout(std430, binding = 3) buffer ByteAddressBuffer_1
{
    f16vec2 _data[];
} raw_1;

layout(std430, binding = 3) buffer ByteAddressBuffer_2
{
    f16vec4 _data[];
} raw_2;

layout(std430, binding = 3) buffer ByteAddressBuffer_3
{
    float16_t _data[];
} raw_3;

layout(local_size_x = 1, local_size_y = 1, local_size_z = 1) in;
void main()
{
    f16vec2 _S1 = atomicAdd(raw_1._data[raw_0._data[0U] / 4U], f16vec2(1.0HF, 2.0HF));
    f16vec4 _S2 = atomicMax(raw_2._data[1U], f16vec4(0.0HF));
    float16_t _S3 = atomicAdd(raw_3._data[10U], 1.0HF);
    raw_3._data[12U] = _S1.x;
    raw_3._data[13U] = _S1.y;
    raw_3._data[16U] = _S2.x;
    raw_3._data[17U] = _S2.y;
    raw_3._data[18U] = _S2.z;
    raw_3._data[19U] = _S2.w;
    raw_3._data[20U] = _S3;
}
