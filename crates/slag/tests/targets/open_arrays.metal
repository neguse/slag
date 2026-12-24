#include <metal_stdlib>
#include <metal_math>
#include <metal_texture>
using namespace metal;

float4 Set_at_0(uint i_0, float2 uv_0, array<texture2d<float, access::sample>, int(4)> textures_texture_0, array<sampler, int(4)> textures_sampler_0)
{
    uint _S1 = i_0;
    return textures_texture_0[_S1].sample(textures_sampler_0[_S1], uv_0, level(0.0f));
}

float4 blend_0(uint i_1, array<texture2d<float, access::sample>, int(4)> textures_texture_0, array<sampler, int(4)> textures_sampler_0)
{
    return Set_at_0(i_1, float2(0.5f), textures_texture_0, textures_sampler_0) + Set_at_0(i_1 + 1U, float2(0.25f), textures_texture_0, textures_sampler_0);
}

float4 both_0(uint i_2, array<texture2d<float, access::sample>, int(4)> textures_texture_0, array<sampler, int(4)> textures_sampler_0)
{
    return blend_0(i_2, textures_texture_0, textures_sampler_0);
}

[[kernel]] void run(uint3 id_0 [[thread_position_in_grid]], array<texture2d<float, access::sample>, int(4)> textures_texture_0 [[texture(0)]], array<sampler, int(4)> textures_sampler_0 [[sampler(0)]], array<texture2d<float, access::sample>, int(2)> depths_0 [[texture(4)]], packed_float4 device* result_0 [[buffer(0)]])
{
    int3 _S3 = int3(id_0);
    result_0[int(0)] = both_0(id_0.x, textures_texture_0, textures_sampler_0) * float4(depths_0[id_0.y].read(uint2(_S3.xy), uint(_S3.z)).x);
}
