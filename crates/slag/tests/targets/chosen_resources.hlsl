Texture2D<float4> grass_0 : register(t0);

Texture2D<float4> stone_0 : register(t1);

Texture2D<float4> layers_0[4L] : register(t2);

SamplerState near_0 : register(s0);

SamplerState far_0 : register(s1);

Texture2D<float4> sky_texture_0 : register(t6);

SamplerState sky_sampler_0 : register(s2);

Texture2D<float4> ground_texture_0 : register(t7);

SamplerState ground_sampler_0 : register(s3);

struct Item_0
{
    float4 weights_0[2L];
    int count_0;
};

cbuffer day_0 : register(b1)
{
    Item_0 day_0;
}

cbuffer night_0 : register(b2)
{
    Item_0 night_0;
}

struct Item_1
{
    float4 weights_1[2L];
    int count_1;
};

RWStructuredBuffer<Item_1> first_0 : register(u0);

RWStructuredBuffer<Item_1> second_0 : register(u1);

RWStructuredBuffer<float4> colors_0 : register(u2);

struct GlobalParams_0
{
    int kind_0;
    uint layer_0;
};

cbuffer globalParams_0 : register(b0)
{
    GlobalParams_0 globalParams_0;
}

float4 Load_0(int3 location_0)
{
    return stone_0.Load(location_0.xyz);
}

float4 Load_1(int3 location_1)
{
    return grass_0.Load(location_1.xyz);
}

float4 Load_2(uint this_0, int3 location_2)
{
    return layers_0[NonUniformResourceIndex(this_0)].Load(location_2.xyz);
}

[shader("compute")]
[numthreads(4, 4, 1)]
void main(uint3 id_0 : SV_DispatchThreadID)
{
    bool _S1 = globalParams_0.kind_0 > 2L;
    float m_0 = _S1 ? 0.5f : 1.0f;
    float2 _S2 = float2(id_0.xy) * 0.25f;
    float4 _S3;
    if(_S1)
    {
        _S3 = grass_0.SampleLevel(near_0, _S2, 0.0f);
    }
    else
    {
        _S3 = stone_0.SampleLevel(far_0, _S2, 0.0f);
    }
    float4 sum_0 = _S3 * m_0;
    bool _S4;
    uint _S5;
    switch(id_0.x)
    {
    case 0U:
        {
            _S4 = true;
            break;
        }
    case 1U:
        {
            _S4 = false;
            _S5 = globalParams_0.layer_0;
            break;
        }
    default:
        {
            _S4 = false;
            _S5 = 2U;
            break;
        }
    }
    int3 _S6 = int3(int2(id_0.xy), int(0));
    float4 _S7;
    if(_S4)
    {
        _S7 = Load_1(_S6);
    }
    else
    {
        _S7 = Load_2(_S5, _S6);
    }
    bool _S8 = true;
    float4 sum_1 = sum_0 + _S7;
    int i_0 = int(0);
    for(;;)
    {
        if(!(i_0 < globalParams_0.kind_0))
        {
            break;
        }
        int3 _S9 = int3(i_0, int(0), int(0));
        float4 _S10;
        if(_S8)
        {
            _S10 = Load_1(_S9);
        }
        else
        {
            _S10 = Load_0(_S9);
        }
        _S8 = !_S8;
        sum_1 = sum_1 + _S10;
        i_0 = i_0 + 1L;
    }
    uint _S11 = globalParams_0.layer_0 & 1U;
    float4 _S12;
    if(globalParams_0.kind_0 == 1L)
    {
        _S12 = day_0.weights_0[_S11];
    }
    else
    {
        _S12 = night_0.weights_0[_S11];
    }
    float4 sum_2 = sum_1 + _S12;
    float4 _S13;
    if(globalParams_0.layer_0 > 7U)
    {
        _S13 = sky_texture_0.SampleLevel(sky_sampler_0, (float2)0.5f, 0.0f);
    }
    else
    {
        _S13 = ground_texture_0.SampleLevel(ground_sampler_0, (float2)0.5f, 0.0f);
    }
    float4 sum_3 = sum_2 + _S13;
    bool _S14 = globalParams_0.kind_0 > 3L;
    uint _S15 = id_0.x;
    uint _S16 = id_0.y & 1U;
    float4 _S17;
    if(_S14)
    {
        _S17 = first_0[_S15].weights_1[_S16];
    }
    else
    {
        _S17 = second_0[_S15].weights_1[_S16];
    }
    float4 _S18 = _S17 + sum_3;
    if(_S14)
    {
        first_0[_S15].weights_1[_S16] = _S18;
    }
    else
    {
        second_0[_S15].weights_1[_S16] = _S18;
    }
    uint _S19 = id_0.x;
    int _S20 = globalParams_0.kind_0;
    if(_S14)
    {
        first_0[_S19].count_1 = _S20;
    }
    else
    {
        second_0[_S19].count_1 = _S20;
    }
    colors_0[id_0.x] = sum_3;
}
