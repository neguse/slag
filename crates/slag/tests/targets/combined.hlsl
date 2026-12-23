Texture2D<float4> base_texture_0 : register(t0);

SamplerState base_sampler_0 : register(s0);

Texture2D<float4> layers_texture_0[3L] : register(t1);

SamplerState layers_sampler_0[3L] : register(s1);

Texture2D<float> shadow_texture_0 : register(t4);

SamplerComparisonState shadow_sampler_0 : register(s4);

Texture2D<float4> plain_0 : register(t5);

SamplerState smooth_0 : register(s5);

RWStructuredBuffer<float4> colors_0 : register(u0);

void GetDimensions_0(out uint width_0, out uint height_0)
{
    uint2 size_0;
    base_texture_0.GetDimensions(size_0.x, size_0.y);
    width_0 = size_0.x;
    height_0 = size_0.y;
}

float4 Load_0(int3 location_0)
{
    return base_texture_0.Load(location_0.xyz);
}

float4 read_0(float2 at_0)
{
    uint width_1;
    uint height_1;
    GetDimensions_0(width_1, height_1);
    return base_texture_0.SampleLevel(base_sampler_0, at_0, 0.0f) + Load_0(int3(int2(at_0 * float2(float(width_1), float(height_1))), int(0)));
}

void GetDimensions_1(uint this_0, out uint width_2, out uint height_2)
{
    uint2 size_1;
    layers_texture_0[this_0].GetDimensions(size_1.x, size_1.y);
    width_2 = size_1.x;
    height_2 = size_1.y;
}

float4 Load_1(uint this_1, int3 location_1)
{
    return layers_texture_0[this_1].Load(location_1.xyz);
}

float4 read_1(uint t_0, float2 at_1)
{
    uint width_3;
    uint height_3;
    GetDimensions_1(t_0, width_3, height_3);
    return layers_texture_0[t_0].SampleLevel(layers_sampler_0[t_0], at_1, 0.0f) + Load_1(t_0, int3(int2(at_1 * float2(float(width_3), float(height_3))), int(0)));
}

void GetDimensions_2(out uint width_4, out uint height_4)
{
    uint2 size_2;
    plain_0.GetDimensions(size_2.x, size_2.y);
    width_4 = size_2.x;
    height_4 = size_2.y;
}

float4 Load_2(int3 location_2)
{
    return plain_0.Load(location_2.xyz);
}

float4 read_2(float2 at_2)
{
    uint width_5;
    uint height_5;
    GetDimensions_2(width_5, height_5);
    return plain_0.SampleLevel(smooth_0, at_2, 0.0f) + Load_2(int3(int2(at_2 * float2(float(width_5), float(height_5))), int(0)));
}

[shader("compute")]
[numthreads(4, 1, 1)]
void mix_both(uint3 id_0 : SV_DispatchThreadID)
{
    float2 at_3 = float2(id_0.xy) * 0.25f;
    float4 _S1 = read_0(at_3);
    float4 _S2 = read_1(1U, at_3);
    float4 c_0 = _S1 + _S2;
    float4 _S3 = read_2(at_3);
    colors_0[id_0.x] = (c_0 + _S3) * shadow_texture_0.SampleCmpLevelZero(shadow_sampler_0, at_3, 0.5f);
}
