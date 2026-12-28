#version 450

layout(std430, binding = 0) readonly buffer StructuredBuffer_float_t_0
{
    float _data[];
} ones_0;

layout(std430, binding = 1) readonly buffer StructuredBuffer_vec3x5B1x5D_t_0
{
    vec3 _data[][1];
} wide_0;

layout(std430, binding = 2) readonly buffer StructuredBuffer_floatx5B3x5D_t_0
{
    float _data[][3];
} tall_0;

layout(std430, binding = 3) readonly buffer StructuredBuffer_int_t_0
{
    int _data[];
} counts_0;

layout(std430, binding = 4) readonly buffer StructuredBuffer_ivec2x5B1x5D_t_0
{
    ivec2 _data[][1];
} pairs_0;

layout(std430, binding = 5) buffer StructuredBuffer_vec4_t_0
{
    vec4 _data[];
} result_0;

layout(local_size_x = 1, local_size_y = 1, local_size_z = 1) in;
void main()
{
    uint i_0 = gl_GlobalInvocationID.x;
    result_0._data[0].xyz = ones_0._data[i_0] * wide_0._data[i_0][0U];
    result_0._data[1].xyz = ones_0._data[i_0] * vec3(tall_0._data[i_0][0U], tall_0._data[i_0][1U], tall_0._data[i_0][2U]);
    result_0._data[2].xy = vec2(counts_0._data[i_0] * pairs_0._data[i_0][0U]);
    vec3 _S1 = wide_0._data[i_0][0U];
    result_0._data[3].x = ones_0._data[i_0] * (_S1.x * tall_0._data[i_0][0U] + _S1.y * tall_0._data[i_0][1U] + _S1.z * tall_0._data[i_0][2U]);
}
