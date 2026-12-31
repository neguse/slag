#ifndef __HLSL_ENABLE_16_BIT
#error "compile this with the option -enable-16bit-types"
#endif

struct Block_0
{
    float4 first_0;
    uint4 pad_0[2];
    uint pad_1;
    float after_0;
    uint pad_2;
    uint pad_3;
    uint4 pad_4[6];
    float4 far_0;
    uint4 pad_5[90];
    uint pad_6;
    uint pad_7;
    float2 last_0;
};

cbuffer block_0 : register(b0)
{
    Block_0 block_0;
}

struct Item_0
{
    uint pad_8;
    float one_0;
    uint pad_9[13];
    float two_0;
    uint pad_10[34];
    float2 three_0;
};

RWStructuredBuffer<Item_0> items_0 : register(u0);

struct Tight_0
{
    half one_1;
    uint16_t pad_11;
    uint pad_12;
    half two_1;
    uint16_t pad_13;
    uint16_t pad_14;
    uint16_t three_1;
    uint pad_15;
    float four_0;
};

RWStructuredBuffer<Tight_0> tights_0 : register(u0, space1);

[shader("compute")]
[numthreads(1, 1, 1)]
void main_cs()
{
    float _S1 = block_0.after_0;
    float _S2 = (block_0.first_0 + block_0.far_0).x;
    Item_0 _S3 = { 0U, _S2, (uint[13])0, _S1, (uint[34])0, block_0.last_0 };
    items_0[3U].one_0 = _S3.one_0;
    items_0[3U].two_0 = _S3.two_0;
    items_0[3U].three_0 = _S3.three_0;
    half _S4 = half(_S2);
    Tight_0 _S5 = { _S4, 0U, 0U, _S4, 0U, 0U, uint16_t(7), 0U, _S1 };
    tights_0[1U].one_1 = _S5.one_1;
    tights_0[1U].two_1 = _S5.two_1;
    tights_0[1U].three_1 = _S5.three_1;
    tights_0[1U].four_0 = _S5.four_0;
}
