// targets: spirv metal hlsl
// A chosen resource puts a branch around what uses it, and there some instructions miss the other threads.

Texture2D<float4> grass;
Texture2D<float4> stone;
Texture2D<float4> tiles[2];
SamplerState near;
SamplerState far;
RWStructuredBuffer<float4> colors;

// The texture and the sampler are one question each, and this is still one use.
[shader("fragment")]
float4 sampled(float2 uv: UV): SV_Target
{
    Texture2D<float4> image = uv.x > 0.5 ? grass : stone;
    SamplerState how = uv.y > 0.5 ? near : far;
    return image.Sample(how, uv);
}

[noinline]
float4 edges(Texture2D<float4> image, float2 uv)
{
    return fwidth(image.SampleLevel(near, uv, 0));
}

[shader("fragment")]
float4 in_a_function(float2 uv: UV): SV_Target
{
    Texture2D<float4> image = uv.x > 0.5 ? grass : stone;
    return edges(image, uv);
}

[noinline]
float4 total(Texture2D<float4> image)
{
    return WaveActiveSum(image.Load(int3(0)));
}

[shader("compute")]
[numthreads(4, 4, 1)]
void of_a_wave(uint3 id: SV_DispatchThreadID)
{
    colors[id.x] = total(id.x > 1 ? grass : stone);
}

// Nothing here looks at another thread.
[noinline]
float4 bright(Texture2D<float4> image, float2 uv, float2 x, float2 y)
{
    return abs(image.SampleGrad(near, uv, x, y)) + image.Gather(near, uv);
}

[shader("fragment")]
float4 alone(float2 uv: UV): SV_Target
{
    Texture2D<float4> image = uv.x > 0.5 ? grass : stone;
    float4 sum = bright(image, uv, ddx(uv), ddy(uv));
    return sum + image.SampleLevel(near, uv, 0) + image.Load(int3(0));
}

// An index into an array needs no branch.
[shader("fragment")]
float4 of_an_array(float2 uv: UV): SV_Target
{
    Texture2D<float4> image = uv.x > 0.5 ? tiles[0] : tiles[1];
    return image.Sample(near, uv);
}
