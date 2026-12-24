#version 450
#extension GL_KHR_memory_scope_semantics : require

shared int hits_0;

shared int bits_0[4];

struct Histogram_0
{
    int total_0;
    int lanes_0[8];
};

shared Histogram_0 sums_0;

struct Histogram_1
{
    int total_1;
    int lanes_1[8];
};

layout(std430, binding = 0) buffer StructuredBuffer_Histogram_t_0
{
    Histogram_1 _data[];
} histograms_0;

layout(std430, binding = 1) buffer StructuredBuffer_int_t_0
{
    int _data[];
} result_0;

layout(local_size_x = 64, local_size_y = 1, local_size_z = 1) in;
void main()
{
    int i_0 = int(gl_LocalInvocationIndex);
    atomicAdd(hits_0, 1);
    atomicAdd(hits_0, 1);
    int _S1 = i_0 / 32;
    atomicOr(bits_0[_S1 - 4 * (_S1 / 4)], 1 << ((i_0 - 32 * (i_0 / 32)) & 31));
    int lane_0 = i_0 - 8 * (i_0 / 8);
    atomicAdd(sums_0.total_0, 1);
    atomicAdd(sums_0.lanes_0[lane_0], 1);
    int lane_1 = i_0 - 8 * (i_0 / 8);
    atomicAdd(histograms_0._data[1].total_1, 1);
    atomicAdd(histograms_0._data[1].lanes_1[lane_1], 1);
    atomicAdd(result_0._data[0], 1);
    controlBarrier(gl_ScopeWorkgroup, gl_ScopeWorkgroup, gl_StorageSemanticsShared, gl_SemanticsAcquireRelease);
    result_0._data[i_0 + 1] = hits_0 + bits_0[0] + sums_0.total_0;
}
