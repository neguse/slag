#include <metal_stdlib>
#include <metal_math>
#include <metal_texture>
using namespace metal;

struct Item_0
{
    ulong id_0;
    half weight_0;
};

struct Pair_0
{
    Item_0 first_0;
    float tail_0;
    Item_0 last_0;
};

struct Turn_natural_0
{
    uchar on_0;
    array<packed_float3, int(3)> by_0;
    half part_0;
};

[[kernel]] void gather(uint3 i_0 [[thread_position_in_grid]], const Pair_0 device* pairs_0 [[buffer(0)]], const Turn_natural_0 device* turns_0 [[buffer(1)]], Item_0 device* items_0 [[buffer(2)]], Turn_natural_0 device* copies_0 [[buffer(3)]])
{
    uint i_1 = i_0.x;
    half _S2 = pairs_0[i_1].first_0.weight_0;
    float _S3 = pairs_0[i_1].tail_0;
    half _S4 = pairs_0[i_1].last_0.weight_0;
    items_0[i_1].id_0 = pairs_0[i_1].first_0.id_0 + pairs_0[i_1].last_0.id_0;
    items_0[i_1].weight_0 = half(_S3 + float(_S2) + float(_S4));
    float3 _S5 = float3(turns_0[i_1].by_0[0U]);
    float3 _S6 = float3(turns_0[i_1].by_0[1U]);
    float3 _S7 = float3(turns_0[i_1].by_0[2U]);
    half _S8 = turns_0[i_1].part_0;
    copies_0[i_1].on_0 = uchar(bool(turns_0[i_1].on_0));
    copies_0[i_1].by_0[0U] = _S5;
    copies_0[i_1].by_0[1U] = _S6;
    copies_0[i_1].by_0[2U] = _S7;
    copies_0[i_1].part_0 = _S8;
}
