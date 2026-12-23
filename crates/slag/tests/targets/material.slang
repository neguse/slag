// Textures with their own samplers: alone, compared, in a function, in a struct, in an array of structs and in a parameter block.

struct Layer
{
    Sampler2D color;
    Texture2D mask;
}

struct Material
{
    float4 tint;
    Sampler2D albedo;
    Layer layers[2];
    SamplerState nearest;

    float4 blend(float2 uv, uint i)
    {
        float amount = layers[i].mask.Sample(nearest, uv).x;
        return lerp(albedo.Sample(uv) * tint, layers[i].color.Sample(uv), amount);
    }
}

ParameterBlock<Material> material;
Sampler2DShadow shadows;
SamplerCube sky;

float3 reflected(SamplerCube map, float3 direction, float roughness)
{
    uint width, height, levels;
    map.GetDimensions(0, width, height, levels);
    return map.SampleLevel(direction, roughness * levels).rgb;
}

[shader("fragment")]
float4 fragment_main(float2 uv : TEXCOORD0, float3 direction : TEXCOORD1, float3 light : TEXCOORD2, nointerpolation uint layer : LAYER) : SV_Target
{
    float4 base = material.blend(uv, layer);
    float lit = shadows.SampleCmp(light.xy, light.z);
    return float4(base.rgb * lit + reflected(sky, direction, 0.5), base.a);
}
