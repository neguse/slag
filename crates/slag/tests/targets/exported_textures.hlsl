export
float4 shade(float4 m_tint_0, Texture2D<float4> m_color_0, SamplerState m_smooth_0, float2 at_0)
{
    return m_tint_0 * m_color_0.SampleLevel(m_smooth_0, at_0, 0.0f);
}

export
float4 blend(float4 pair_first_tint_0, Texture2D<float4> pair_first_color_0, SamplerState pair_first_smooth_0, float4 pair_second_tint_0, Texture2D<float4> pair_second_color_0, SamplerState pair_second_smooth_0, float pair_part_0, float2 at_1)
{
    return lerp(pair_first_tint_0 * pair_first_color_0.SampleLevel(pair_first_smooth_0, at_1, 0.0f), pair_second_tint_0 * pair_second_color_0.SampleLevel(pair_second_smooth_0, at_1, 0.0f), (float4)pair_part_0);
}

export
float4 seen(Texture2D<float4> image_0, SamplerState smooth_0, float2 at_2)
{
    return image_0.Sample(smooth_0, at_2);
}

export
float red(Texture2D<float4> image_texture_0, SamplerState image_sampler_0, float2 at_3)
{
    return image_texture_0.SampleLevel(image_sampler_0, at_3, 1.0f).x;
}

export
float4 passed_on(Texture2DArray<float4> layers_0, uint3 at_4)
{
    return layers_0.Load(int4(at_4, int(0))) * 2.0f;
}

export
void put(RWTexture2D<float4> image_1, uint2 at_5, float4 value_0)
{
    image_1[at_5] = value_0;
}
