#version 450
#extension GL_KHR_memory_scope_semantics : require

layout(location = 0)
out vec4 entryPointParam_fragment_0;

layout(std430, binding = 0) buffer StructuredBuffer_uint_t_0
{
    uint _data[];
} counts_0;

layout(rgba32f)
layout(binding = 1)
uniform writeonly image2D painted_0;

void main()
{
    counts_0._data[0] = 1U;
    imageStore(painted_0, ivec2(uvec2(gl_FragCoord.xy)), vec4(1.0));
    memoryBarrier(gl_ScopeDevice, gl_StorageSemanticsImage | gl_StorageSemanticsBuffer, gl_SemanticsAcquireRelease);
    memoryBarrier(gl_ScopeDevice, gl_StorageSemanticsImage | gl_StorageSemanticsBuffer, gl_SemanticsAcquireRelease);
    entryPointParam_fragment_0 = vec4(float(counts_0._data[1]));
}

#version 450
#extension GL_KHR_memory_scope_semantics : require

layout(std430, binding = 0) buffer StructuredBuffer_uint_t_0
{
    uint _data[];
} counts_0;

layout(local_size_x = 4, local_size_y = 1, local_size_z = 1) in;
void main()
{
    counts_0._data[gl_LocalInvocationIndex] = 1U;
    memoryBarrier(gl_ScopeDevice, gl_StorageSemanticsShared | gl_StorageSemanticsImage | gl_StorageSemanticsBuffer, gl_SemanticsAcquireRelease);
    counts_0._data[gl_LocalInvocationIndex + 4U] = counts_0._data[gl_LocalInvocationIndex ^ 1U];
}
