// The offset of a sample has to be a constant, so the index that finds it in a table has to be one, too.

Texture2D<float4> image;
SamplerState smooth;
static const int2 around[4] = { int2(-1, 0), int2(1, 0), int2(0, -1), int2(0, 1) };

[shader("fragment")]
float4 chosen(float2 uv : UV, nointerpolation uint which : WHICH) : SV_Target
{
    return image.Sample(smooth, uv, around[which]);
}

[shader("fragment")]
float4 up_to_the_host(float2 uv : UV, uniform uint count) : SV_Target
{
    float4 sum = 0;
    for (uint i = 0; i < count; i++)
        sum += image.SampleLevel(smooth, uv, 0, around[i]);
    return sum;
}

[shader("fragment")]
float4 written_out(float2 uv : UV) : SV_Target
{
    float4 sum = 0;
    for (uint i = 0; i < 4; i++)
        sum += image.Sample(smooth, uv, around[i]);
    return sum;
}
