#include <metal_stdlib>
#include <metal_math>
#include <metal_texture>
using namespace metal;

struct layers_item_0
{
    texture2d<float, access::sample> texture_1;
    sampler sampler_1;
    texture2d<float, access::sample> mask_0;
};

struct Material_0
{
    float4 tint_0;
    texture2d<float, access::sample> texture_0;
    sampler sampler_0;
    array<layers_item_0, int(2)> layers_0;
    sampler nearest_0;
};

struct pixelInput_0
{
    float2 uv_1 [[user(TEXCOORD)]];
    float3 direction_1 [[user(TEXCOORD_1)]];
    float3 light_0 [[user(TEXCOORD_2)]];
    [[flat]] uint layer_0 [[user(LAYER)]];
};

struct pixelOutput_0
{
    float4 output_0 [[color(0)]];
};

float4 Material_blend_0(float2 uv_0, uint i_0, Material_0 constant* material_0)
{
    return mix(material_0->texture_0.sample(material_0->sampler_0, uv_0) * material_0->tint_0, material_0->layers_0[i_0].texture_1.sample(material_0->layers_0[i_0].sampler_1, uv_0), float4(material_0->layers_0[i_0].mask_0.sample(material_0->nearest_0, uv_0).x));
}

void _Texture_GetDimensions_0(uint mipLevel_0, uint thread* width_0, uint thread* height_0, uint thread* numberOfLevels_0, texturecube<float, access::sample> sky_texture_0)
{
    uint2 size_0 = uint2(sky_texture_0.get_width(mipLevel_0), sky_texture_0.get_height(mipLevel_0));
    *width_0 = size_0.x;
    *height_0 = size_0.y;
    *numberOfLevels_0 = sky_texture_0.get_num_mip_levels();
}

float3 reflected_0(float3 direction_0, float roughness_0, texturecube<float, access::sample> sky_texture_0, sampler sky_sampler_0)
{
    uint width_1;
    uint height_1;
    uint levels_0;
    _Texture_GetDimensions_0(0U, &width_1, &height_1, &levels_0, sky_texture_0);
    return sky_texture_0.sample(sky_sampler_0, direction_0, level(roughness_0 * float(levels_0))).xyz;
}

[[fragment]] pixelOutput_0 fragment_main(pixelInput_0 _S1 [[stage_in]], Material_0 constant* material_0 [[buffer(0)]], depth2d<float, access::sample> shadows_texture_0 [[texture(0)]], sampler shadows_sampler_0 [[sampler(0)]], texturecube<float, access::sample> sky_texture_0 [[texture(1)]], sampler sky_sampler_0 [[sampler(1)]])
{
    float4 base_0 = Material_blend_0(_S1.uv_1, _S1.layer_0, material_0);
    float3 _S2 = base_0.xyz * float3(shadows_texture_0.sample_compare(shadows_sampler_0, _S1.light_0.xy, _S1.light_0.z));
    float3 _S3 = reflected_0(_S1.direction_1, 0.5f, sky_texture_0, sky_sampler_0);
    return pixelOutput_0{ float4(_S2 + _S3, base_0.w) };
}
