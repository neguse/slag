#include <metal_stdlib>
#include <metal_math>
#include <metal_texture>
using namespace metal;

struct pixelInput_0
{
    float3 at_0 [[user(AT)]];
};

struct pixelOutput_0
{
    float4 output_0 [[color(0)]];
};

void _Texture_GetDimensions_0(uint mipLevel_0, uint thread* width_0, uint thread* height_0, uint thread* numberOfLevels_0, depth2d<float, access::sample> shadows_0)
{
    uint2 size_0 = uint2(shadows_0.get_width(mipLevel_0), shadows_0.get_height(mipLevel_0));
    *width_0 = size_0.x;
    *height_0 = size_0.y;
    *numberOfLevels_0 = shadows_0.get_num_mip_levels();
}

[[fragment]] pixelOutput_0 shade(pixelInput_0 _S1 [[stage_in]], depth2d<float, access::sample> depths_0 [[texture(0)]], depth2d<float, access::sample> shadows_0 [[texture(1)]], depth2d<float, access::sample> both_texture_0 [[texture(2)]], sampler both_sampler_0 [[sampler(0)]], sampler plain_0 [[sampler(1)]], sampler comparing_0 [[sampler(2)]])
{
    float compared_0 = depths_0.sample_compare(comparing_0, _S1.at_0.xy, _S1.at_0.z) + shadows_0.sample_compare(comparing_0, _S1.at_0.xy, _S1.at_0.z);
    float together_0 = both_texture_0.sample_compare(both_sampler_0, _S1.at_0.xy, _S1.at_0.z);
    float level_0 = shadows_0.calculate_clamped_lod(plain_0, _S1.at_0.xy);
    uint width_1;
    uint height_1;
    uint levels_0;
    _Texture_GetDimensions_0(0U, &width_1, &height_1, &levels_0, shadows_0);
    return pixelOutput_0{ float4(compared_0, together_0, level_0, float(levels_0)) };
}
