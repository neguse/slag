#include <metal_stdlib>
#include <metal_math>
#include <metal_texture>
using namespace metal;

void GetDimensions_0(uint thread* width_0, uint thread* height_0, texture2d<float, access::sample> base_texture_0)
{
    uint2 size_0 = uint2(base_texture_0.get_width(), base_texture_0.get_height());
    *width_0 = size_0.x;
    *height_0 = size_0.y;
}

float4 Load_0(int3 location_0, texture2d<float, access::sample> base_texture_0)
{
    return base_texture_0.read(uint2(location_0.xy), uint(location_0.z));
}

float4 read_0(float2 at_0, texture2d<float, access::sample> base_texture_0, sampler base_sampler_0)
{
    uint width_1;
    uint height_1;
    GetDimensions_0(&width_1, &height_1, base_texture_0);
    return base_texture_0.sample(base_sampler_0, at_0, level(0.0f)) + Load_0(int3(int2(at_0 * float2(float(width_1), float(height_1))), int(0)), base_texture_0);
}

void GetDimensions_1(uint this_0, uint thread* width_2, uint thread* height_2, array<texture2d<float, access::sample>, int(3)> layers_texture_0)
{
    uint2 size_1 = uint2(layers_texture_0[this_0].get_width(), layers_texture_0[this_0].get_height());
    *width_2 = size_1.x;
    *height_2 = size_1.y;
}

float4 Load_1(uint this_1, int3 location_1, array<texture2d<float, access::sample>, int(3)> layers_texture_0)
{
    return layers_texture_0[this_1].read(uint2(location_1.xy), uint(location_1.z));
}

float4 read_1(uint t_0, float2 at_1, array<texture2d<float, access::sample>, int(3)> layers_texture_0, array<sampler, int(3)> layers_sampler_0)
{
    uint width_3;
    uint height_3;
    GetDimensions_1(t_0, &width_3, &height_3, layers_texture_0);
    return layers_texture_0[t_0].sample(layers_sampler_0[t_0], at_1, level(0.0f)) + Load_1(t_0, int3(int2(at_1 * float2(float(width_3), float(height_3))), int(0)), layers_texture_0);
}

void GetDimensions_2(uint thread* width_4, uint thread* height_4, texture2d<float, access::sample> plain_0)
{
    uint2 size_2 = uint2(plain_0.get_width(), plain_0.get_height());
    *width_4 = size_2.x;
    *height_4 = size_2.y;
}

float4 Load_2(int3 location_2, texture2d<float, access::sample> plain_0)
{
    return plain_0.read(uint2(location_2.xy), uint(location_2.z));
}

float4 read_2(float2 at_2, texture2d<float, access::sample> plain_0, sampler smooth_0)
{
    uint width_5;
    uint height_5;
    GetDimensions_2(&width_5, &height_5, plain_0);
    return plain_0.sample(smooth_0, at_2, level(0.0f)) + Load_2(int3(int2(at_2 * float2(float(width_5), float(height_5))), int(0)), plain_0);
}

[[kernel]] void mix_both(uint3 id_0 [[thread_position_in_grid]], texture2d<float, access::sample> base_texture_0 [[texture(0)]], sampler base_sampler_0 [[sampler(0)]], array<texture2d<float, access::sample>, int(3)> layers_texture_0 [[texture(1)]], array<sampler, int(3)> layers_sampler_0 [[sampler(1)]], depth2d<float, access::sample> shadow_texture_0 [[texture(4)]], sampler shadow_sampler_0 [[sampler(4)]], texture2d<float, access::sample> plain_0 [[texture(5)]], sampler smooth_0 [[sampler(5)]], float4 device* colors_0 [[buffer(0)]])
{
    float2 at_3 = float2(id_0.xy) * float2(0.25f);
    float4 _S2 = read_0(at_3, base_texture_0, base_sampler_0);
    float4 _S3 = read_1(1U, at_3, layers_texture_0, layers_sampler_0);
    float4 c_0 = _S2 + _S3;
    float4 _S4 = read_2(at_3, plain_0, smooth_0);
    colors_0[id_0.x] = (c_0 + _S4) * float4(shadow_texture_0.sample_compare(shadow_sampler_0, at_3, 0.5f, level(0.0f)));
}
