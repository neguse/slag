#include <metal_stdlib>
#include <metal_math>
#include <metal_texture>
using namespace metal;

struct Item_0
{
    array<float4, int(2)> weights_0;
    int count_0;
};

struct Item_1
{
    array<packed_float4, int(2)> weights_1;
    int count_1;
};

struct GlobalParams_0
{
    int kind_0;
    uint layer_0;
};

float4 Load_0(int3 location_0, texture2d<float, access::sample> stone_0)
{
    return stone_0.read(uint2(location_0.xy), uint(location_0.z));
}

float4 Load_1(int3 location_1, texture2d<float, access::sample> grass_0)
{
    return grass_0.read(uint2(location_1.xy), uint(location_1.z));
}

float4 Load_2(uint this_0, int3 location_2, array<texture2d<float, access::sample>, int(4)> layers_0)
{
    return layers_0[this_0].read(uint2(location_2.xy), uint(location_2.z));
}

[[kernel]] void main_0(uint3 id_0 [[thread_position_in_grid]], texture2d<float, access::sample> grass_0 [[texture(0)]], texture2d<float, access::sample> stone_0 [[texture(1)]], array<texture2d<float, access::sample>, int(4)> layers_0 [[texture(2)]], sampler near_0 [[sampler(0)]], sampler far_0 [[sampler(1)]], texture2d<float, access::sample> sky_texture_0 [[texture(6)]], sampler sky_sampler_0 [[sampler(2)]], texture2d<float, access::sample> ground_texture_0 [[texture(7)]], sampler ground_sampler_0 [[sampler(3)]], Item_0 constant* day_0 [[buffer(1)]], Item_0 constant* night_0 [[buffer(2)]], Item_1 device* first_0 [[buffer(3)]], Item_1 device* second_0 [[buffer(4)]], float4 device* colors_0 [[buffer(5)]], GlobalParams_0 constant* globalParams_0 [[buffer(0)]])
{
    bool _S2 = globalParams_0->kind_0 > int(2);
    float m_0 = _S2 ? 0.5f : 1.0f;
    float2 _S3 = float2(id_0.xy) * float2(0.25f);
    float4 _S4;
    if(_S2)
    {
        _S4 = grass_0.sample(near_0, _S3, level(0.0f));
    }
    else
    {
        _S4 = stone_0.sample(far_0, _S3, level(0.0f));
    }
    float4 sum_0 = _S4 * float4(m_0);
    bool _S5;
    uint _S6;
    switch(id_0.x)
    {
    case 0U:
        {
            _S5 = true;
            break;
        }
    case 1U:
        {
            _S5 = false;
            _S6 = globalParams_0->layer_0;
            break;
        }
    default:
        {
            _S5 = false;
            _S6 = 2U;
            break;
        }
    }
    int3 _S7 = int3(int2(id_0.xy), int(0));
    float4 _S8;
    if(_S5)
    {
        _S8 = Load_1(_S7, grass_0);
    }
    else
    {
        _S8 = Load_2(_S6, _S7, layers_0);
    }
    bool _S9 = true;
    float4 sum_1 = sum_0 + _S8;
    int i_0 = int(0);
    for(;;)
    {
        if(!(i_0 < globalParams_0->kind_0))
        {
            break;
        }
        int3 _S10 = int3(i_0, int(0), int(0));
        float4 _S11;
        if(_S9)
        {
            _S11 = Load_1(_S10, grass_0);
        }
        else
        {
            _S11 = Load_0(_S10, stone_0);
        }
        _S9 = !_S9;
        sum_1 = sum_1 + _S11;
        i_0 = i_0 + int(1);
    }
    uint _S12 = globalParams_0->layer_0 & 1U;
    float4 _S13;
    if(globalParams_0->kind_0 == int(1))
    {
        _S13 = day_0->weights_0[_S12];
    }
    else
    {
        _S13 = night_0->weights_0[_S12];
    }
    float4 sum_2 = sum_1 + _S13;
    float4 _S14;
    if(globalParams_0->layer_0 > 7U)
    {
        _S14 = sky_texture_0.sample(sky_sampler_0, float2(0.5f), level(0.0f));
    }
    else
    {
        _S14 = ground_texture_0.sample(ground_sampler_0, float2(0.5f), level(0.0f));
    }
    float4 sum_3 = sum_2 + _S14;
    bool _S15 = globalParams_0->kind_0 > int(3);
    uint _S16 = id_0.x;
    uint _S17 = id_0.y & 1U;
    float4 _S18;
    if(_S15)
    {
        _S18 = float4(first_0[_S16].weights_1[_S17]);
    }
    else
    {
        _S18 = float4(second_0[_S16].weights_1[_S17]);
    }
    float4 _S19 = _S18 + sum_3;
    if(_S15)
    {
        first_0[_S16].weights_1[_S17] = _S19;
    }
    else
    {
        second_0[_S16].weights_1[_S17] = _S19;
    }
    uint _S20 = id_0.x;
    int _S21 = globalParams_0->kind_0;
    if(_S15)
    {
        first_0[_S20].count_1 = _S21;
    }
    else
    {
        second_0[_S20].count_1 = _S21;
    }
    colors_0[id_0.x] = sum_3;
}
