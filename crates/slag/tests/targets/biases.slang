// targets: dxil
// Levels of a texture lie closer together than the constants 20 and -20 say, and Direct3D takes no such constant.

Texture2D<float4> albedo;
SamplerState smooth;

[shader("fragment")]
float4 blur(float2 uv : UV, float more : MORE) : SV_Target
{
    return albedo.SampleBias(smooth, uv, 20) + albedo.SampleBias(smooth, uv, -20)
        + albedo.SampleBias(smooth, uv, 3) + albedo.SampleBias(smooth, uv, more);
}
