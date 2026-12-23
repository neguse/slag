struct Lamp_0
{
    float3 color_0;
    float power_0;
    float reach_0[2L];
};

ConstantBuffer<Lamp_0> lamps_0[3L] : register(b0);

struct Tint_0
{
    float amount_0;
};

ConstantBuffer<Tint_0> tints_0[2L] : register(b3);

struct Content_float4_0
{
    float4 _data;
};

ConstantBuffer<Content_float4_0> plain_0[2L] : register(b5);

RWStructuredBuffer<float4> result_0 : register(u0);

struct Lamp_1
{
    float3 color_1;
    float power_1;
    float reach_1[2L];
};

float3 shine_0(Lamp_1 lamp_0, float distance_0)
{
    float t_0;
    if(distance_0 < lamp_0.reach_1[int(0)])
    {
        t_0 = 1.0f;
    }
    else
    {
        t_0 = lamp_0.reach_1[1L];
    }
    return lamp_0.color_1 * (lamp_0.power_1 * t_0);
}

[shader("compute")]
[numthreads(4, 1, 1)]
void main(uint3 id_0 : SV_DispatchThreadID)
{
    uint _S1 = id_0.y;
    Lamp_1 first_0 = { lamps_0[_S1].color_0, lamps_0[_S1].power_0, { lamps_0[_S1].reach_0[0U], lamps_0[_S1].reach_0[1U] } };
    uint _S2 = id_0.z;
    Lamp_1 _S3 = { lamps_0[_S2].color_0, lamps_0[_S2].power_0, { lamps_0[_S2].reach_0[0U], lamps_0[_S2].reach_0[1U] } };
    result_0[id_0.x] = float4(shine_0(first_0, 1.0f) + shine_0(_S3, 2.0f), lamps_0[0U].power_0);
    uint _S4 = id_0.x;
    result_0[_S4] = result_0[_S4] * (plain_0[id_0.y]._data * tints_0[id_0.y].amount_0);
}
