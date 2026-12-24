// targets: spirv glsl
// These targets have a texture with its own sampler only as a whole.
Sampler2D<float4> first;
Sampler2D<float4> second;
Texture2D<float4> plain;

[shader("fragment")]
float4 sampler_of_one(float2 uv : TEXCOORD) : SV_Target
{
    return plain.SampleLevel(first.__getSampler(), uv, 0);
}

[shader("fragment")]
float4 sampler_of_two(float2 uv : TEXCOORD) : SV_Target
{
    Sampler2D<float4> chosen = uv.x > 0.5 ? first : second;
    SamplerState sampler = chosen.__getSampler();
    return plain.SampleLevel(sampler, uv, 0);
}

// SPIR-V can do this.
[shader("fragment")]
float4 texture_of_two(float2 uv : TEXCOORD) : SV_Target
{
    Sampler2D<float4> chosen = uv.x > 0.5 ? first : second;
    return chosen.__getTexture().Load(int3(0));
}
