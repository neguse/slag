#include <metal_stdlib>
#include <metal_math>
#include <metal_texture>
using namespace metal;

struct Tuple_0
{
    uint value0_0;
    float value1_0;
    int2 value2_0;
};

struct Held_natural_0
{
    array<packed_float3, int(2)> columns_0;
    array<packed_float3, int(2)> rows_0;
    packed_int2 pair_0;
};

void count_0(uint thread* n_0)
{
    *n_0 = 3U;
}

[[kernel]] void main_0(uint i_0 [[thread_index_in_threadgroup]], Held_natural_0 device* held_0 [[buffer(0)]], float device* given_0 [[buffer(1)]])
{
    threadgroup matrix<float,int(2),int(3)> sums_0;
    threadgroup Tuple_0 found_0;
    switch(i_0)
    {
    case 0U:
        {
            held_0[int(0)].columns_0[int(0)].y = given_0[int(0)];
            float _S2 = given_0[int(1)];
            held_0[int(0)].rows_0[int(0)].y = given_0[int(0)];
            held_0[int(0)].rows_0[int(1)].z = _S2;
            (*(threadgroup packed_float3*)&sums_0[int(0)])[int(0)] = given_0[int(0)];
            found_0.value0_0 = 1U;
            uint _S3;
            count_0(&_S3);
            held_0[int(0)].pair_0.x = int(_S3);
            break;
        }
    case 1U:
        {
            float2 _S4 = float2(float3(held_0[int(0)].columns_0[0U]).x, float3(held_0[int(0)].columns_0[1U]).y) + float2(given_0[int(1)]);
            held_0[int(0)].columns_0[int(0)].x = _S4.x;
            held_0[int(0)].columns_0[int(1)].y = _S4.y;
            held_0[int(0)].rows_0[int(0)].z = given_0[int(1)];
            float _S5 = given_0[int(1)];
            (*(threadgroup packed_float3*)&sums_0[int(0)])[int(1)] = _S5;
            (*(threadgroup packed_float3*)&sums_0[int(1)])[int(2)] = _S5;
            float _S6 = given_0[int(0)];
            found_0.value2_0 = int2(int(1), int(2));
            found_0.value1_0 = _S6;
            uint _S7;
            count_0(&_S7);
            held_0[int(0)].pair_0.y = int(_S7);
            break;
        }
    default:
        {
            break;
        }
    }
    threadgroup_barrier(mem_flags::mem_threadgroup);
    uint _S8 = i_0 + 1U;
    matrix<float,int(2),int(3)> _S9 = sums_0;
    held_0[_S8].rows_0[0U] = _S9[0U];
    held_0[_S8].rows_0[1U] = _S9[1U];
    held_0[_S8].pair_0 = found_0.value2_0 + int2(int(found_0.value0_0)) + int2(int(found_0.value1_0));
}
