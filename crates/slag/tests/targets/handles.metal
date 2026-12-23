#include <metal_stdlib>
#include <metal_math>
#include <metal_texture>
using namespace metal;

struct Material_0
{
    float scale_0;
};

struct GlobalParams_0
{
    Material_0 material_0;
};

float4 read_0(float2 at_0, texture2d<float, access::sample> material_base_0, sampler material_sampler_0)
{
    return material_base_0.sample(material_sampler_0, at_0, level(0.0f));
}

float4 read_1(uint t_0, float2 at_1, sampler material_sampler_0, array<texture2d<float, access::sample>, int(2)> details_0)
{
    return details_0[t_0].sample(material_sampler_0, at_1, level(0.0f));
}

float4 Load_0(int3 location_0, texture2d<float, access::sample> material_base_0)
{
    return material_base_0.read(uint2(location_0.xy), uint(location_0.z));
}

[[kernel]] void shade(uint3 id_0 [[thread_position_in_grid]], texture2d<float, access::sample> material_base_0 [[texture(0)]], sampler material_sampler_0 [[sampler(0)]], array<texture2d<float, access::sample>, int(2)> details_0 [[texture(1)]], float4 device* colors_0 [[buffer(1)]], GlobalParams_0 constant* globalParams_0 [[buffer(0)]])
{
    float2 at_2 = float2(id_0.xy) * float2(globalParams_0->material_0.scale_0);
    colors_0[id_0.x] = read_0(at_2, material_base_0, material_sampler_0) + read_1(id_0.x % 2U, at_2, material_sampler_0, details_0) + Load_0(int3(int2(id_0.xy), int(0)), material_base_0);
}
