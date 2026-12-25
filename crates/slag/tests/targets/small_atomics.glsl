#version 450
#extension GL_EXT_shader_explicit_arithmetic_types_float16 : require
#extension GL_EXT_shader_16bit_storage : require
#extension GL_EXT_shader_atomic_float : require
#extension GL_EXT_shader_atomic_float2 : require
#extension GL_NV_shader_atomic_fp16_vector : require

layout(std430, binding = 0) buffer StructuredBuffer_float16_t_t_0
{
    float16_t _data[];
} ones_0;

layout(std430, binding = 1) buffer StructuredBuffer_f16vec2_t_0
{
    f16vec2 _data[];
} twos_0;

layout(std430, binding = 2) buffer StructuredBuffer_f16vec4_t_0
{
    f16vec4 _data[];
} fours_0;

layout(std430, binding = 3) buffer StructuredBuffer_float_t_0
{
    float _data[];
} numbers_0;

layout(std430, binding = 4) buffer StructuredBuffer_float_t_1
{
    float _data[];
} result_0;

layout(local_size_x = 1, local_size_y = 1, local_size_z = 1) in;
void main()
{
    uint i_0 = gl_GlobalInvocationID.x;
    float16_t _S1 = atomicAdd(ones_0._data[i_0], 1.0HF);
    result_0._data[0] = float(_S1);
    f16vec2 _S2 = atomicAdd(twos_0._data[i_0], f16vec2(1.0HF, 2.0HF));
    result_0._data[1] = float(_S2.y);
    f16vec4 _S3 = atomicAdd(fours_0._data[i_0], f16vec4(1.0HF));
    result_0._data[2] = float(_S3.w);
    f16vec2 _S4 = atomicMax(twos_0._data[i_0], f16vec2(1.0HF, 2.0HF));
    result_0._data[3] = float(_S4.y);
    f16vec4 _S5 = atomicMin(fours_0._data[i_0], f16vec4(1.0HF));
    result_0._data[4] = float(_S5.w);
    f16vec2 _S6 = atomicExchange(twos_0._data[i_0], f16vec2(1.0HF));
    result_0._data[5] = float(_S6.x);
    result_0._data[6] = atomicAdd(numbers_0._data[i_0], -0.0);
}
