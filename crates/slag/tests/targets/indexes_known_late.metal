#include <metal_stdlib>
#include <metal_math>
#include <metal_texture>
using namespace metal;

struct Pack_natural_0
{
    array<float, int(3)> list_0;
    packed_float2 pair_0;
    array<packed_float3, int(3)> grid_0;
};

[[kernel]] void compute(uint3 id_0 [[thread_position_in_grid]], float device* result_0 [[buffer(0)]], Pack_natural_0 device* packs_0 [[buffer(1)]])
{
    threadgroup array<float, int(4)> shared_0;
    uint _S2 = id_0.x;
    float p_0 = packs_0[_S2].list_0[2U];
    float3 _S3 = float3(packs_0[_S2].grid_0[0U]);
    float3 _S4 = float3(packs_0[_S2].grid_0[2U]);
    float2 p_1 = float2(packs_0[_S2].pair_0);
    p_1.y = 2.0f;
    uint _S5 = id_0.x;
    packs_0[_S5].list_0[0U] = packs_0[_S2].list_0[0U];
    packs_0[_S5].list_0[1U] = 2.0f;
    packs_0[_S5].list_0[2U] = p_0;
    packs_0[_S5].pair_0 = p_1;
    packs_0[_S5].grid_0[0U] = _S3;
    packs_0[_S5].grid_0[1U] = float3(3.0f, 4.0f, 3.0f);
    packs_0[_S5].grid_0[2U] = _S4;
    result_0[int(0)] = 0.0f + 0.0f + 0.0f + 8.0f;
    shared_0[int(2)] = 1.0f;
    result_0[int(1)] = 0.0f + shared_0[int(2)];
    float _S6 = 0.0f + 0.0f;
    result_0[int(3)] = 5.0f;
    result_0[int(2)] = _S6 + (result_0[int(3)] + packs_0[int(3)].list_0[int(1)]);
}
