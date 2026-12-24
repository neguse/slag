#version 450
#extension GL_KHR_memory_scope_semantics : require

shared uint most_0;

layout(std430, binding = 1) buffer StructuredBuffer_uint_t_0
{
    uint _data[];
} first_0;

layout(std430, binding = 2) buffer StructuredBuffer_uint_t_1
{
    uint _data[];
} other_0;

layout(std430, binding = 0) buffer block_SLANG_ParameterGroup_Results_0
{
    uint total_0;
    uint cells_0[];
} results_0;

uint step_0(uint counter_0)
{
    uint _S1 = atomicAdd(first_0._data[counter_0], 1U);
    return _S1;
}

layout(local_size_x = 8, local_size_y = 1, local_size_z = 1) in;
void main()
{
    uint _S2 = step_0(3U);
    uint _S3 = atomicAdd(first_0._data[4U], 4294967295U);
    uint _S4 = _S2 + (_S3 - 1U);
    uint _S5 = atomicAdd(other_0._data[0U], 4U);
    uint n_0 = _S4 + _S5;
    if(n_0 > 0U)
    {
        atomicMax(most_0, n_0);
    }
    uint by_0 = first_0._data[3U];
    if(by_0 > 0U)
    {
        atomicMax(results_0.cells_0[gl_LocalInvocationIndex], by_0);
    }
    controlBarrier(gl_ScopeWorkgroup, gl_ScopeWorkgroup, gl_StorageSemanticsShared, gl_SemanticsAcquireRelease);
    uint _S6 = most_0;
    uint _S7 = atomicCompSwap(first_0._data[4U], 1U, 2U);
    results_0.total_0 = _S6 + _S7;
}
