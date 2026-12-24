#version 450
#extension GL_KHR_memory_scope_semantics : require

shared float shared_weight_0;

shared uint taken_0;

struct Job_0
{
    uint kind_0;
    float weight_0;
};

layout(std430, binding = 0) buffer StructuredBuffer_Job_t_0
{
    Job_0 _data[];
} jobs_0;

layout(std430, binding = 1) buffer StructuredBuffer_uint_t_0
{
    uint _data[];
} state_0;

layout(std430, binding = 2) buffer StructuredBuffer_float_t_0
{
    float _data[];
} results_0;

layout(local_size_x = 8, local_size_y = 1, local_size_z = 1) in;
void main()
{
    if(gl_LocalInvocationIndex == 0U)
    {
        shared_weight_0 = jobs_0._data[gl_GlobalInvocationID.x].weight_0;
        memoryBarrier(gl_ScopeWorkgroup, gl_StorageSemanticsShared, gl_SemanticsAcquireRelease);
        atomicExchange(taken_0, 1U);
        jobs_0._data[gl_GlobalInvocationID.x + 8U].kind_0 = 7U;
        memoryBarrier(gl_ScopeDevice, gl_StorageSemanticsBuffer, gl_SemanticsAcquireRelease);
        atomicExchange(state_0._data[1], 1U);
    }
    else
    {
        uint _S1 = atomicOr(taken_0, 0U);
        memoryBarrier(gl_ScopeWorkgroup, gl_StorageSemanticsShared, gl_SemanticsAcquireRelease);
        if(_S1 != 0U)
        {
            results_0._data[gl_GlobalInvocationID.x] = shared_weight_0;
        }
    }
    memoryBarrier(gl_ScopeDevice, gl_StorageSemanticsBuffer, gl_SemanticsAcquireRelease);
    uint _S2 = atomicExchange(state_0._data[0], 2U);
    memoryBarrier(gl_ScopeDevice, gl_StorageSemanticsBuffer, gl_SemanticsAcquireRelease);
    if(_S2 == 1U)
    {
        memoryBarrier(gl_ScopeDevice, gl_StorageSemanticsBuffer, gl_SemanticsAcquireRelease);
        uint _S3 = atomicCompSwap(state_0._data[2], 3U, 4U);
        memoryBarrier(gl_ScopeDevice, gl_StorageSemanticsBuffer, gl_SemanticsAcquireRelease);
        jobs_0._data[0].kind_0 = _S3;
    }
    atomicAdd(state_0._data[3], 1U);
    if(gl_LocalInvocationIndex == 1U)
    {
        memoryBarrier(gl_ScopeDevice, gl_StorageSemanticsImage | gl_StorageSemanticsBuffer, gl_SemanticsAcquireRelease);
    }
}

#version 450
#extension GL_KHR_memory_scope_semantics : require

layout(location = 0)
out vec4 entryPointParam_paint_0;

struct Job_0
{
    uint kind_0;
    float weight_0;
};

layout(std430, binding = 0) buffer StructuredBuffer_Job_t_0
{
    Job_0 _data[];
} jobs_0;

layout(std430, binding = 1) buffer StructuredBuffer_uint_t_0
{
    uint _data[];
} state_0;

void main()
{
    uint _S1 = atomicOr(state_0._data[1], 0U);
    memoryBarrier(gl_ScopeDevice, gl_StorageSemanticsBuffer, gl_SemanticsAcquireRelease);
    if(_S1 == 0U)
    {
        discard;
    }
    entryPointParam_paint_0 = vec4(jobs_0._data[8].weight_0);
}
