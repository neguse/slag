#include <metal_stdlib>
#include <metal_math>
#include <metal_texture>
using namespace metal;

float4 pick(array<texture2d<float, access::sample>, int(2)> images_0, uint i_0, uint2 at_0)
{
    return images_0[i_0].read(at_0, uint(int(0)));
}

float4 page(array<texture2d<float, access::sample>, int(3)> atlas_pages_0, sampler atlas_smooth_0, float atlas_scale_0, uint i_1, float2 at_1)
{
    return atlas_pages_0[i_1].sample(atlas_smooth_0, at_1, level(0.0f)) * float4(atlas_scale_0);
}

float shadow(depth2d<float, access::sample> depth_0, array<sampler, int(2)> compared_0, uint i_2, float3 at_2)
{
    return depth_0.sample_compare(compared_0[i_2], at_2.xy, at_2.z, level(0.0f));
}
