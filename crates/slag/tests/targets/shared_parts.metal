#include <metal_stdlib>
#include <metal_math>
#include <metal_texture>
using namespace metal;

struct Row_0
{
    float weight_0;
    array<float, int(64)> cells_0;
};

struct Row_1
{
    float weight_1;
    array<float, int(64)> cells_1;
};

[[kernel]] void spread(uint i_0 [[thread_index_in_threadgroup]], Row_1 device* rows_0 [[buffer(0)]], packed_float3 device* points_0 [[buffer(1)]], float device* result_0 [[buffer(2)]])
{
    threadgroup array<int, int(64)> ids_0;
    threadgroup Row_0 row_0;
    int i_1 = int(i_0);
    ids_0[i_1] = i_1;
    float _S2 = float(i_1) * 0.5f;
    row_0.cells_0[i_1] = _S2;
    threadgroup_barrier(mem_flags::mem_threadgroup);
    rows_0[int(0)].cells_1[i_1] = _S2;
    points_0[i_1] = float3(points_0[i_1]) * float3(2.0f);
    int _S3 = int(uint(i_1) + 1U);
    int _S4 = ids_0[i_1];
    rows_0[_S3].weight_1 = rows_0[_S3].weight_1 * 2.0f;
    result_0[_S4] = rows_0[_S3].weight_1;
    result_0[int(uint(i_1) + 64U)] = row_0.cells_0[int(63U - uint(i_1))];
}
