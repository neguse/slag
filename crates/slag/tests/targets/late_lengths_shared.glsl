#version 450
#extension GL_KHR_memory_scope_semantics : require

layout(constant_id = 0)
const int COUNT_0 = 4;

shared float values_0[COUNT_0];

const int _S1 = 2 * COUNT_0 + (COUNT_0 - 3 * (COUNT_0 / 3));

shared int sums_0[_S1];

layout(constant_id = 1)
const bool HAS_MANY_0 = true;

const int _S2 = HAS_MANY_0 ? COUNT_0 : 2;

shared uvec2 pairs_0[_S2][3];

layout(std430, binding = 0) buffer StructuredBuffer_float_t_0
{
    float _data[];
} written_0;

float read_0(int i_0)
{
    return values_0[i_0];
}

layout(local_size_x = 4, local_size_y = 1, local_size_z = 1) in;
void main()
{
    values_0[gl_LocalInvocationIndex] = float(gl_LocalInvocationIndex);
    values_0[gl_LocalInvocationIndex] = values_0[gl_LocalInvocationIndex] + 1.0;
    sums_0[gl_LocalInvocationIndex] = 2;
    pairs_0[gl_LocalInvocationIndex][1].y = gl_LocalInvocationIndex;
    controlBarrier(gl_ScopeWorkgroup, gl_ScopeWorkgroup, gl_StorageSemanticsShared, gl_SemanticsAcquireRelease);
    written_0._data[gl_LocalInvocationIndex] = read_0(int(gl_LocalInvocationIndex)) + float(sums_0[0]) + float(pairs_0[gl_LocalInvocationIndex][1].y);
}
