#include <metal_stdlib>
#include <metal_math>
#include <metal_texture>
using namespace metal;

struct SLANG_ParameterGroup_Light_natural_0
{
    packed_float3 direction_0;
    float power_0;
    array<uint, int(1)> pad_0;
    packed_float2 size_0;
    array<uint, int(5)> pad_1;
    float3 color_0;
    array<uint, int(1)> pad_2;
    packed_float3 shade_0;
};

[[kernel]] void light(SLANG_ParameterGroup_Light_natural_0 constant* Light_0 [[buffer(0)]], packed_float4 device* results_0 [[buffer(1)]])
{
    results_0[int(0)] = float4(float3(Light_0->direction_0), Light_0->power_0);
    results_0[int(1)] = float4(Light_0->color_0, float2(Light_0->size_0).x);
    results_0[int(2)] = float4(float3(Light_0->shade_0), float2(Light_0->size_0).y);
}
