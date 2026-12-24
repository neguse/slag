struct Material_0
{
    float4 tint_0;
};

cbuffer material_0 : register(b0, space1)
{
    Material_0 material_0;
}

Texture2D<float4> material_albedo_texture_0 : register(t0, space1);

SamplerState material_albedo_sampler_0 : register(s0, space1);

Texture2D<float4> material_layers_color_texture_0[2L] : register(t1, space1);

SamplerState material_layers_color_sampler_0[2L] : register(s1, space1);

Texture2D<float4> material_layers_mask_0[2L] : register(t3, space1);

SamplerState material_nearest_0 : register(s3, space1);

Texture2D<float> shadows_texture_0 : register(t0);

SamplerComparisonState shadows_sampler_0 : register(s0);

TextureCube<float4> sky_texture_0 : register(t1);

SamplerState sky_sampler_0 : register(s1);

float4 Material_blend_0(float2 uv_0, uint i_0)
{
    return lerp(material_albedo_texture_0.Sample(material_albedo_sampler_0, uv_0) * material_0.tint_0, material_layers_color_texture_0[i_0].Sample(material_layers_color_sampler_0[i_0], uv_0), (float4)material_layers_mask_0[i_0].Sample(material_nearest_0, uv_0).x);
}

void _Texture_GetDimensions_0(uint mipLevel_0, out uint width_0, out uint height_0, out uint numberOfLevels_0)
{
    uint2 size_0;
    uint _S1;
    sky_texture_0.GetDimensions(mipLevel_0, size_0.x, size_0.y, _S1);
    width_0 = size_0.x;
    height_0 = size_0.y;
    uint _S2;
    uint _S3;
    uint _S4;
    sky_texture_0.GetDimensions(0U, _S3, _S4, _S2);
    numberOfLevels_0 = _S2;
}

float3 reflected_0(float3 direction_0, float roughness_0)
{
    uint width_1;
    uint height_1;
    uint levels_0;
    _Texture_GetDimensions_0(0U, width_1, height_1, levels_0);
    return sky_texture_0.SampleLevel(sky_sampler_0, direction_0, roughness_0 * float(levels_0)).xyz;
}

float4 fragment_main(float2 uv_1 : TEXCOORD, float3 direction_1 : TEXCOORD1, float3 light_0 : TEXCOORD2, nointerpolation uint layer_0 : LAYER) : SV_Target
{
    float4 base_0 = Material_blend_0(uv_1, layer_0);
    float3 _S5 = base_0.xyz * shadows_texture_0.SampleCmp(shadows_sampler_0, light_0.xy, light_0.z);
    float3 _S6 = reflected_0(direction_1, 0.5f);
    return float4(_S5 + _S6, base_0.w);
}
