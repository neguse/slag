#include <metal_stdlib>
#include <metal_math>
#include <metal_texture>
using namespace metal;

float4 shade(float4 m_tint_0, texture2d<float, access::sample> m_color_0, sampler m_smooth_0, float2 at_0)
{
    return m_tint_0 * m_color_0.sample(m_smooth_0, at_0, level(0.0f));
}

float4 blend(float4 pair_first_tint_0, texture2d<float, access::sample> pair_first_color_0, sampler pair_first_smooth_0, float4 pair_second_tint_0, texture2d<float, access::sample> pair_second_color_0, sampler pair_second_smooth_0, float pair_part_0, float2 at_1)
{
    return mix(pair_first_tint_0 * pair_first_color_0.sample(pair_first_smooth_0, at_1, level(0.0f)), pair_second_tint_0 * pair_second_color_0.sample(pair_second_smooth_0, at_1, level(0.0f)), float4(pair_part_0));
}

float4 seen(texture2d<float, access::sample> image_0, sampler smooth_0, float2 at_2)
{
    return image_0.sample(smooth_0, at_2);
}

float red(texture2d<float, access::sample> image_texture_0, sampler image_sampler_0, float2 at_3)
{
    return image_texture_0.sample(image_sampler_0, at_3, level(1.0f)).x;
}

float4 passed_on(texture2d_array<float, access::sample> layers_0, uint3 at_4)
{
    return layers_0.read(at_4.xy, at_4.z, uint(int(0))) * float4(2.0f);
}

void put(texture2d<float, access::write> image_1, uint2 at_5, float4 value_0)
{
    image_1.write(value_0, at_5);
}
