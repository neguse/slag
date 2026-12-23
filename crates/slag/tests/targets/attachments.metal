#include <metal_stdlib>
#include <metal_math>
#include <metal_texture>
using namespace metal;

struct pixelInput_0
{
    float2 uv_0 [[user(UV)]];
};

struct pixelOutput_0
{
    float4 output_0 [[color(0)]];
};

float3 read_0(float scale_0, float4 thread* albedo_0)
{
    return (*albedo_0).xyz * float3(scale_0);
}

float4 Load_0(int3 location_0, texture2d<float, access::sample> tints_0)
{
    return tints_0.read(uint2(location_0.xy), uint(location_0.z));
}

float2 both_0(float2 more_0, float thread* depths_0)
{
    return more_0 + float2(*depths_0);
}

[[fragment]] pixelOutput_0 resolve(pixelInput_0 _S1 [[stage_in]], float4 place_0 [[position]], int4 ids_0 [[color(0)]], float4 albedo_1 [[color(1)]], float depths_1 [[color(2)]], texture2d<float, access::sample> tints_0 [[texture(3)]])
{
    int4 ids_1;
    float4 albedo_0;
    float depths_0;
    ids_1 = ids_0;
    albedo_0 = albedo_1;
    depths_0 = depths_1;
    int4 id_0 = ids_1;
    return pixelOutput_0{ float4(read_0(_S1.uv_0.x, &albedo_0), float(id_0.y)) + Load_0(int3(int2(place_0.xy), id_0.x), tints_0) + both_0(_S1.uv_0, &depths_0).xyxy };
}
