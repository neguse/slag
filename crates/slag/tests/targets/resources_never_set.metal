#include <metal_stdlib>
#include <metal_math>
#include <metal_texture>
using namespace metal;

struct GlobalParams_0
{
    int kind_0;
};

struct Item_0
{
    float4 color_0;
    uint count_0;
};

struct Item_natural_0
{
    packed_float4 color_1;
    uint count_1;
};

__attribute__((noinline))
float4 shade_0(float m_0, float2 uv_0, texture2d<float, access::sample> grass_0, sampler near_0, GlobalParams_0 constant* globalParams_0)
{
    float4 sum_0 = grass_0.sample(near_0, uv_0, level(0.0f)) * float4(m_0);
    float4 sum_1;
    if(globalParams_0->kind_0 == int(7))
    {
        sum_1 = sum_0 + float4(0.0f);
    }
    else
    {
        sum_1 = sum_0;
    }
    return sum_1;
}

[[kernel]] void main_0(uint3 id_0 [[thread_position_in_grid]], texture2d<float, access::sample> grass_0 [[texture(0)]], sampler near_0 [[sampler(0)]], Item_0 constant* day_0 [[buffer(1)]], Item_natural_0 device* items_0 [[buffer(2)]], packed_float4 device* colors_0 [[buffer(3)]], GlobalParams_0 constant* globalParams_0 [[buffer(0)]])
{
    float4 sum_2 = shade_0(0.5f, float2(id_0.xy) * float2(0.25f), grass_0, near_0, globalParams_0);
    float4 sum_3;
    if(globalParams_0->kind_0 == int(1))
    {
        sum_3 = sum_2 + float4(0.0f);
    }
    else
    {
        sum_3 = sum_2;
    }
    float4 sum_4;
    if(globalParams_0->kind_0 == int(2))
    {
        sum_4 = sum_3 + float4(0.0f);
    }
    else
    {
        sum_4 = sum_3;
    }
    float4 sum_5;
    if(globalParams_0->kind_0 == int(3))
    {
        sum_5 = sum_4 + float4(0.0f);
    }
    else
    {
        sum_5 = sum_4;
    }
    float4 sum_6 = sum_5 + day_0->color_0;
    float4 sum_7;
    if(globalParams_0->kind_0 == int(4))
    {
        sum_7 = sum_6 + float4(0.0f);
    }
    else
    {
        sum_7 = sum_6;
    }
    float4 sum_8 = sum_7 + grass_0.read(uint2(int2(id_0.xy)), uint(int(1)));
    items_0[id_0.x].count_1 = 1U;
    colors_0[id_0.x] = sum_8;
}
