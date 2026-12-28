diagnostic(off, derivative_uniformity);

fn shade(m_tint_0 : vec4<f32>, m_color_0 : texture_2d<f32>, m_smooth_0 : sampler, at_0 : vec2<f32>) -> vec4<f32>
{
    return m_tint_0 * textureSampleLevel(m_color_0, m_smooth_0, at_0, 0.0f);
}

fn blend(pair_first_tint_0 : vec4<f32>, pair_first_color_0 : texture_2d<f32>, pair_first_smooth_0 : sampler, pair_second_tint_0 : vec4<f32>, pair_second_color_0 : texture_2d<f32>, pair_second_smooth_0 : sampler, pair_part_0 : f32, at_1 : vec2<f32>) -> vec4<f32>
{
    return mix(pair_first_tint_0 * textureSampleLevel(pair_first_color_0, pair_first_smooth_0, at_1, 0.0f), pair_second_tint_0 * textureSampleLevel(pair_second_color_0, pair_second_smooth_0, at_1, 0.0f), vec4<f32>(pair_part_0));
}

fn seen(image_0 : texture_2d<f32>, smooth_0 : sampler, at_2 : vec2<f32>) -> vec4<f32>
{
    return textureSample(image_0, smooth_0, at_2);
}

fn red(image_texture_0 : texture_2d<f32>, image_sampler_0 : sampler, at_3 : vec2<f32>) -> f32
{
    return textureSampleLevel(image_texture_0, image_sampler_0, at_3, 1.0f).x;
}

fn passed_on(layers_0 : texture_2d_array<f32>, at_4 : vec3<u32>) -> vec4<f32>
{
    return textureLoad(layers_0, at_4.xy, at_4.z, i32(0)) * vec4<f32>(2.0f);
}

fn put(image_1 : texture_storage_2d<rgba32float, write>, at_5 : vec2<u32>, value_0 : vec4<f32>)
{
    textureStore(image_1, at_5, value_0);
}
