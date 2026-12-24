// Before all code.

Texture2D<float4> image_0 : register(t0);

Texture2D<float4> pair_texture_0 : register(t1);

SamplerState pair_sampler_0 : register(s0);

SamplerState smooth_sampler_0 : register(s1);

float special_0(float x_0)
{
    return x_0 * 3.0f;
}

[noinline]
float with_needs_0(float x_1)
{
    return x_1 - 1.0f;
}

float4 pixel(float2 at_0 : AT, nointerpolation int2 k_0 : K) : SV_Target
{
    float whole_0;
    modf((at_0.x * 7.0f), (whole_0));
    int2 n_0 = (int2((k_0.x), (3L)));
    float a_0 = at_0.y;
    float b_0 = max(at_0.x, 0.5f);
    float2 f_0 = (float2((a_0), (b_0)));
    float4 _S1 = ((image_0).SampleLevel((smooth_sampler_0), (at_0), 0));
    float4 _S2 = ((pair_texture_0).SampleLevel((pair_sampler_0), (at_0), 0));
    float4 c_0 = _S1 + _S2;
    float _S3 = (((whole_0) * 4.0f));
    float4 _S4 = c_0 * _S3 + float4(f_0, float2(n_0));
    float _S5 = (rcp((at_0.x)));
    float4 _S6 = _S4 + _S5 * special_0(at_0.y);
    float _S7 = with_needs_0(at_0.x);
    float4 _S8 = _S6 + _S7;
    float _S9 = (((at_0.y) + 2));
    return _S8 + _S9;
}
