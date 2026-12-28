#ifndef __HLSL_ENABLE_16_BIT
#error "compile this with the option -enable-16bit-types"
#endif

struct Item_0
{
    uint64_t id_0;
    half weight_0;
};

struct Pair_0
{
    Item_0 first_0;
    float tail_0;
    Item_0 last_0;
};

StructuredBuffer<Pair_0> pairs_0 : register(t0);

struct Turn_0
{
    uint on_0;
    float3 by_0[3L];
    half part_0;
};

StructuredBuffer<Turn_0> turns_0 : register(t1);

RWStructuredBuffer<Item_0> items_0 : register(u0);

RWStructuredBuffer<Turn_0> copies_0 : register(u1);

[shader("compute")]
[numthreads(4, 1, 1)]
void gather(uint3 i_0 : SV_DispatchThreadID)
{
    uint i_1 = i_0.x;
    half _S1 = pairs_0[i_1].first_0.weight_0;
    float _S2 = pairs_0[i_1].tail_0;
    half _S3 = pairs_0[i_1].last_0.weight_0;
    items_0[i_1].id_0 = pairs_0[i_1].first_0.id_0 + pairs_0[i_1].last_0.id_0;
    items_0[i_1].weight_0 = half(_S2 + float(_S1) + float(_S3));
    float3 _S4 = turns_0[i_1].by_0[0U];
    float3 _S5 = turns_0[i_1].by_0[1U];
    float3 _S6 = turns_0[i_1].by_0[2U];
    half _S7 = turns_0[i_1].part_0;
    copies_0[i_1].on_0 = uint(bool(turns_0[i_1].on_0));
    copies_0[i_1].by_0[0U] = _S4;
    copies_0[i_1].by_0[1U] = _S5;
    copies_0[i_1].by_0[2U] = _S6;
    copies_0[i_1].part_0 = _S7;
}
