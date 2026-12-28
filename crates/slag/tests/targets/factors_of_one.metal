#include <metal_stdlib>
#include <metal_math>
#include <metal_texture>
using namespace metal;

[[kernel]] void multiply(uint3 id_0 [[thread_position_in_grid]], const float device* ones_0 [[buffer(0)]], const array<packed_float3, int(1)> device* wide_0 [[buffer(1)]], const array<float, int(3)> device* tall_0 [[buffer(2)]], const int device* counts_0 [[buffer(3)]], const array<packed_int2, int(1)> device* pairs_0 [[buffer(4)]], packed_float4 device* result_0 [[buffer(5)]])
{
    uint i_0 = id_0.x;
    result_0[int(0)].xyz = float3(ones_0[i_0]) * float3(wide_0[i_0][0U]);
    result_0[int(1)].xyz = float3(ones_0[i_0]) * float3(tall_0[i_0][0U], tall_0[i_0][1U], tall_0[i_0][2U]);
    result_0[int(2)].xy = float2(int2(counts_0[i_0]) * int2(pairs_0[i_0][0U]));
    float3 _S2 = float3(wide_0[i_0][0U]);
    result_0[int(3)].x = ones_0[i_0] * (_S2.x * tall_0[i_0][0U] + _S2.y * tall_0[i_0][1U] + _S2.z * tall_0[i_0][2U]);
}
