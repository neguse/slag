#version 450
#extension GL_KHR_memory_scope_semantics : require

shared int ids_0[64];

struct Row_0
{
    float weight_0;
    float cells_0[64];
};

shared Row_0 row_0;

struct Row_1
{
    float weight_1;
    float cells_1[64];
};

layout(std430, binding = 0) buffer StructuredBuffer_Row_t_0
{
    Row_1 _data[];
} rows_0;

layout(std430, binding = 1) buffer StructuredBuffer_vec3_t_0
{
    vec3 _data[];
} points_0;

layout(std430, binding = 2) buffer StructuredBuffer_float_t_0
{
    float _data[];
} result_0;

layout(local_size_x = 64, local_size_y = 1, local_size_z = 1) in;
void main()
{
    int i_0 = int(gl_LocalInvocationIndex);
    ids_0[i_0] = i_0;
    float _S1 = float(i_0) * 0.5;
    row_0.cells_0[i_0] = _S1;
    controlBarrier(gl_ScopeWorkgroup, gl_ScopeWorkgroup, gl_StorageSemanticsShared, gl_SemanticsAcquireRelease);
    rows_0._data[0].cells_1[i_0] = _S1;
    points_0._data[i_0] = points_0._data[i_0] * 2.0;
    int _S2 = int(uint(i_0) + 1U);
    int _S3 = ids_0[i_0];
    rows_0._data[_S2].weight_1 = rows_0._data[_S2].weight_1 * 2.0;
    result_0._data[_S3] = rows_0._data[_S2].weight_1;
    result_0._data[int(uint(i_0) + 64U)] = row_0.cells_0[int(63U - uint(i_0))];
}
