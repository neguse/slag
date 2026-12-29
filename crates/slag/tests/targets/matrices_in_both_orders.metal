#include <metal_stdlib>
#include <metal_math>
#include <metal_texture>
using namespace metal;

struct Held_natural_0
{
    array<packed_float3, int(2)> rows_0;
    array<packed_float2, int(3)> columns_0;
    array<packed_int3, int(2)> counts_0;
    array<packed_int2, int(3)> more_1;
};

struct List_0
{
    array<matrix<float,int(2),int(3)>, int(2)> data_0;
};

void add_to_0(matrix<float,int(2),int(3)> thread* sum_0, matrix<float,int(2),int(3)> more_0)
{
    matrix<float,int(2),int(3)> _S1 = *sum_0;
    *sum_0 = matrix<float,int(2),int(3)>(_S1[0U] + more_0[0U], _S1[1U] + more_0[1U]);
}

[[kernel]] void calculate(uint3 id_0 [[thread_position_in_grid]], Held_natural_0 device* held_0 [[buffer(0)]])
{
    uint _S3 = id_0.x;
    float3 _S4 = float3(held_0[_S3].rows_0[0U]);
    float3 _S5 = float3(held_0[_S3].rows_0[1U]);
    matrix<float,int(2),int(3)> h_0 = matrix<float,int(2),int(3)>(_S4, _S5);
    matrix<float,int(2),int(3)> h_1 = transpose(matrix<float,int(3),int(2)>(float2(held_0[_S3].columns_0[0U]), float2(held_0[_S3].columns_0[1U]), float2(held_0[_S3].columns_0[2U])));
    int3 _S6 = int3(held_0[_S3].counts_0[0U]);
    int3 _S7 = int3(held_0[_S3].counts_0[1U]);
    int2 _S8 = int2(held_0[_S3].more_1[0U]);
    int2 _S9 = int2(held_0[_S3].more_1[1U]);
    int2 _S10 = int2(held_0[_S3].more_1[2U]);
    int3 _S11 = int3(_S8.x, _S9.x, _S10.x);
    int3 _S12 = int3(_S8.y, _S9.y, _S10.y);
    float3 _S13 = h_1[0U];
    float3 _S14 = h_1[1U];
    matrix<float,int(2),int(3)> sum_1 = matrix<float,int(2),int(3)>(_S4 + _S13, _S5 + _S14);
    matrix<float,int(2),int(3)> _S15 = sum_1;
    sum_1 = matrix<float,int(2),int(3)>(_S15[0U] - _S13 * _S4, _S15[1U] - _S14 * _S5);
    add_to_0(&sum_1, h_1);
    matrix<float,int(2),int(3)> h_2;
    if(id_0.y == 0U)
    {
        h_2 = h_1;
    }
    else
    {
        h_2 = sum_1;
    }
    int3 _S16 = _S6 + _S11;
    int3 _S17 = _S7 + _S12;
    int3 _S18 = select(_S16, _S11, _S11 < _S16);
    int3 _S19 = select(_S17, _S12, _S12 < _S17);
    List_0 list_0 = List_0{ array<matrix<float,int(2),int(3)>, int(2)>{ h_2, h_0 } };
    uint _S20 = id_0.z % 2U;
    matrix<float,int(2),int(3)> _S21 = sum_1;
    matrix<float,int(2),int(3)> _S22 = list_0.data_0[_S20];
    list_0.data_0[_S20] = matrix<float,int(2),int(3)>(_S22[0U] - _S21[0U], _S22[1U] - _S21[1U]);
    matrix<float,int(2),int(3)> _S23 = list_0.data_0[int(0)];
    float3 _S24 = _S23[1U] + float3(_S17);
    uint _S25 = id_0.x;
    held_0[_S25].rows_0[0U] = _S23[0U] + float3(_S16);
    held_0[_S25].rows_0[1U] = _S24;
    matrix<float,int(3),int(2)> _S26 = transpose(h_2);
    held_0[_S25].columns_0[0U] = _S26[0U];
    held_0[_S25].columns_0[1U] = _S26[1U];
    held_0[_S25].columns_0[2U] = _S26[2U];
    held_0[_S25].counts_0[0U] = _S16;
    held_0[_S25].counts_0[1U] = _S17;
    int2 _S27 = int2(_S18.y, _S19.y);
    int2 _S28 = int2(_S18.z, _S19.z);
    held_0[_S25].more_1[0U] = int2(_S18.x, _S19.x);
    held_0[_S25].more_1[1U] = _S27;
    held_0[_S25].more_1[2U] = _S28;
}
