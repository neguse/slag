#version 450
#extension GL_EXT_samplerless_texture_functions : require

vec4 shade(vec4 m_tint_0, texture2D m_color_0, sampler m_smooth_0, vec2 at_0)
{
    return m_tint_0 * textureLod(sampler2D(m_color_0, m_smooth_0), at_0, 0.0);
}

vec4 blend(vec4 pair_first_tint_0, texture2D pair_first_color_0, sampler pair_first_smooth_0, vec4 pair_second_tint_0, texture2D pair_second_color_0, sampler pair_second_smooth_0, float pair_part_0, vec2 at_1)
{
    return mix(pair_first_tint_0 * textureLod(sampler2D(pair_first_color_0, pair_first_smooth_0), at_1, 0.0), pair_second_tint_0 * textureLod(sampler2D(pair_second_color_0, pair_second_smooth_0), at_1, 0.0), vec4(pair_part_0));
}

vec4 seen(texture2D image_0, sampler smooth_0, vec2 at_2)
{
    return texture(sampler2D(image_0, smooth_0), at_2);
}

float red(sampler2D image_1, vec2 at_3)
{
    return textureLod(image_1, at_3, 1.0).x;
}

vec4 passed_on(texture2DArray layers_0, uvec3 at_4)
{
    return texelFetch(layers_0, ivec3(at_4), 0) * 2.0;
}

void put(writeonly image2D image_2, uvec2 at_5, vec4 value_0)
{
    imageStore(image_2, ivec2(at_5), value_0);
}
