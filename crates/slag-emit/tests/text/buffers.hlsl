struct Inner_0
{
    float3 a_0;
};

struct Cb_0
{
    float weights_0[4L];
    Inner_0 inner_0;
    float3 tint_0;
    uint flag_0;
    float2 last_0;
};

cbuffer cb_0 : register(b0)
{
    Cb_0 cb_0;
}

struct Item_0
{
    float3 pos_0;
    uint id_0;
    float2 uv_0;
    uint pad_0;
    uint pad_1;
};

RWStructuredBuffer<Item_0> items_0 : register(u0);

StructuredBuffer<uint> reads_0 : register(t0);

RWByteAddressBuffer raw_0 : register(u1);

struct Push_0
{
    float4 offset_0;
};

[[vk::push_constant]]
ConstantBuffer<Push_0> push_0 : register(b1);

ByteAddressBuffer ids_0 : register(t1);

float weight_0(int i_0)
{
    return cb_0.weights_0[i_0];
}

[shader("compute")]
[numthreads(8, 1, 1)]
void main_cs()
{
    uint _S1 = ids_0.Load3(0U).x;
    items_0[_S1].pos_0 = items_0[_S1].pos_0 + (cb_0.inner_0.a_0 + cb_0.tint_0);
    items_0[_S1].pos_0.y = weight_0(int(_S1));
    uint _S2 = reads_0[_S1];
    items_0[_S1].id_0 = _S2;
    uint _S3 = _S1 + 1U;
    items_0[_S3].pos_0 = items_0[_S1].pos_0;
    items_0[_S3].id_0 = items_0[_S1].id_0;
    items_0[_S3].uv_0 = items_0[_S1].uv_0;
    Item_0 _S4 = { float3(1.0f, 2.0f, 3.0f), _S2, (float2)0.0f, 0U, 0U };
    uint _S5 = _S1 + 2U;
    items_0[_S5].pos_0 = _S4.pos_0;
    items_0[_S5].id_0 = _S4.id_0;
    items_0[_S5].uv_0 = _S4.uv_0;
    uint _S6 = raw_0.Load(16U);
    raw_0.Store3(48U, asuint(asfloat(raw_0.Load3(32U)) + asfloat(raw_0.Load(_S6))));
    raw_0.Store(64U, _S6);
    raw_0.Store4(80U, asuint(push_0.offset_0));
}
