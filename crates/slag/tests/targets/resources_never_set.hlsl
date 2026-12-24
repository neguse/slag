Texture2D<float4> grass_0 : register(t0);

SamplerState near_0 : register(s0);

struct Item_0
{
    float4 color_0;
    uint count_0;
};

cbuffer day_0 : register(b1)
{
    Item_0 day_0;
}

struct Item_1
{
    float4 color_1;
    uint count_1;
};

RWStructuredBuffer<Item_1> items_0 : register(u0);

RWStructuredBuffer<float4> colors_0 : register(u1);

struct GlobalParams_0
{
    int kind_0;
};

cbuffer globalParams_0 : register(b0)
{
    GlobalParams_0 globalParams_0;
}

float4 shade_0(float m_0, float2 uv_0)
{
    float4 sum_0 = grass_0.SampleLevel(near_0, uv_0, 0.0f) * m_0;
    float4 sum_1;
    if(globalParams_0.kind_0 == 7L)
    {
        sum_1 = sum_0 + 0.0f;
    }
    else
    {
        sum_1 = sum_0;
    }
    return sum_1;
}

float4 Load_0(int3 location_0)
{
    return grass_0.Load(location_0.xyz);
}

float4 Load_1(int3 location_1)
{
    return (float4)0.0f;
}

[shader("compute")]
[numthreads(4, 4, 1)]
void main(uint3 id_0 : SV_DispatchThreadID)
{
    float4 sum_2 = shade_0(0.5f, float2(id_0.xy) * 0.25f);
    float4 sum_3;
    if(globalParams_0.kind_0 == 1L)
    {
        sum_3 = sum_2 + Load_1(int3(int2(id_0.xy), int(0)));
    }
    else
    {
        sum_3 = sum_2;
    }
    float4 sum_4;
    if(globalParams_0.kind_0 == 2L)
    {
        sum_4 = sum_3 + 0.0f;
    }
    else
    {
        sum_4 = sum_3;
    }
    float4 sum_5;
    if(globalParams_0.kind_0 == 3L)
    {
        sum_5 = sum_4 + 0.0f;
    }
    else
    {
        sum_5 = sum_4;
    }
    float4 sum_6 = sum_5 + day_0.color_0;
    float4 sum_7;
    if(globalParams_0.kind_0 == 4L)
    {
        sum_7 = sum_6 + 0.0f;
    }
    else
    {
        sum_7 = sum_6;
    }
    float4 sum_8 = sum_7 + Load_0(int3(int2(id_0.xy), 1L));
    items_0[id_0.x].count_1 = 1U;
    colors_0[id_0.x] = sum_8;
}
