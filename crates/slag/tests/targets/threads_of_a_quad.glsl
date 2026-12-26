#version 450
#extension GL_KHR_shader_subgroup_quad : require

layout(std430, binding = 0) readonly buffer StructuredBuffer_vec2x5B2x5D_t_0
{
    vec2 _data[][2];
} turns_0;

layout(std430, binding = 1) readonly buffer StructuredBuffer_int_t_0
{
    int _data[];
} chosen_0;

layout(std430, binding = 2) buffer StructuredBuffer_vec2_t_0
{
    vec2 _data[];
} results_0;

layout(local_size_x = 8, local_size_y = 8, local_size_z = 1) in;
void main()
{
    mat2x2 result_0;
    int i_0 = 0;
    for(;;)
    {
        if(!(i_0 < 2))
        {
            break;
        }
        result_0[i_0] = subgroupQuadBroadcast(turns_0._data[gl_LocalInvocationIndex][i_0], 3U);
        i_0 = i_0 + 1;
    }
    vec2 _S1 = result_0[0];
    uint _S2 = uint(chosen_0._data[gl_LocalInvocationIndex]);
    vec2 _S3 = subgroupQuadBroadcast(_S1, 0U);
    vec2 _S4 = subgroupQuadBroadcast(_S1, 1U);
    vec2 _S5 = _S2 == 1U ? _S4 : _S3;
    vec2 _S6 = subgroupQuadBroadcast(_S1, 2U);
    vec2 _S7 = _S2 == 2U ? _S6 : _S5;
    vec2 _S8 = subgroupQuadBroadcast(_S1, 3U);
    results_0._data[gl_LocalInvocationIndex] = _S2 == 3U ? _S8 : _S7;
}
