#version 450

uvec3 group_size_0;

layout(std430, binding = 0) buffer StructuredBuffer_uint_t_0
{
    uint _data[];
} result_0;

uint threads_0()
{
    ivec3 s_0 = ivec3(group_size_0);
    return uint(s_0.x) * uint(s_0.y) * uint(s_0.z);
}

layout(local_size_x = 4, local_size_y = 2, local_size_z = 1) in;
void main()
{
    group_size_0 = uvec3(4U, 2U, 1U);
    result_0._data[gl_GlobalInvocationID.x] = threads_0() * gl_NumWorkGroups.x;
}

#version 450
#extension GL_KHR_memory_scope_semantics : require

shared uint limit_0;

shared uint hits_0;

uvec3 group_size_0;

layout(std430, binding = 0) buffer StructuredBuffer_uint_t_0
{
    uint _data[];
} result_0;

uint threads_0()
{
    ivec3 s_0 = ivec3(group_size_0);
    return uint(s_0.x) * uint(s_0.y) * uint(s_0.z);
}

layout(local_size_x = 8, local_size_y = 1, local_size_z = 1) in;
void main()
{
    group_size_0 = uvec3(8U, 1U, 1U);
    if(gl_LocalInvocationIndex == 0U)
    {
        limit_0 = gl_GlobalInvocationID.y;
    }
    atomicAdd(hits_0, 1U);
    controlBarrier(gl_ScopeWorkgroup, gl_ScopeWorkgroup, gl_StorageSemanticsShared, gl_SemanticsAcquireRelease);
    result_0._data[gl_GlobalInvocationID.x] = threads_0() + limit_0 + atomicOr(hits_0, 0U);
}
