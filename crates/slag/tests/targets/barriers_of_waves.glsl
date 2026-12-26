#version 450
#extension GL_KHR_shader_subgroup_basic : require

flat layout(location = 0)
in uint i_0;

layout(location = 0)
out vec4 entryPointParam_fragment_0;

layout(std430, binding = 0) buffer StructuredBuffer_uint_t_0
{
    uint _data[];
} counts_0;

void main()
{
    counts_0._data[i_0] = gl_SubgroupInvocationID;
    subgroupBarrier();
    entryPointParam_fragment_0 = vec4(float(counts_0._data[i_0 ^ 1U]));
}

#version 450
#extension GL_KHR_shader_subgroup_basic : require

layout(std430, binding = 0) buffer StructuredBuffer_uint_t_0
{
    uint _data[];
} counts_0;

layout(local_size_x = 4, local_size_y = 1, local_size_z = 1) in;
void main()
{
    counts_0._data[gl_LocalInvocationIndex] = gl_LocalInvocationIndex;
    subgroupBarrier();
    counts_0._data[gl_LocalInvocationIndex + 4U] = counts_0._data[gl_LocalInvocationIndex ^ 1U];
}
