#include <metal_stdlib>
#include <metal_math>
#include <metal_texture>
using namespace metal;

struct GlobalParams_0
{
    int which_0;
};

[[kernel]] void main_0(uint3 id_0 [[thread_position_in_grid]], depth2d<float, access::sample> shadow_texture_0 [[texture(0)]], sampler shadow_sampler_0 [[sampler(0)]], depth2d<float, access::sample> heights_texture_0 [[texture(1)]], sampler heights_sampler_0 [[sampler(1)]], depthcube<float, access::sample> around_texture_0 [[texture(2)]], sampler around_sampler_0 [[sampler(2)]], array<depth2d<float, access::sample>, int(2)> several_texture_0 [[texture(3)]], array<sampler, int(2)> several_sampler_0 [[sampler(3)]], packed_float4 device* result_0 [[buffer(1)]], GlobalParams_0 constant* globalParams_0 [[buffer(0)]])
{
    float2 at_0 = float2(id_0.xy) / float2(64.0f);
    result_0[int(0)] = float4(shadow_texture_0.sample(shadow_sampler_0, at_0, level(0.0f)));
    result_0[int(1)] = float4(shadow_texture_0.sample_compare(shadow_sampler_0, at_0, 0.5f, level(0.0f)));
    result_0[int(2)] = shadow_texture_0.gather(shadow_sampler_0, at_0);
    result_0[int(3)] = float4(heights_texture_0.sample(heights_sampler_0, at_0, level(0.0f)));
    result_0[int(4)] = float4(heights_texture_0.sample_compare(heights_sampler_0, at_0, 0.5f, level(0.0f)));
    result_0[int(5)] = float4(around_texture_0.sample(around_sampler_0, float3(1.0f, at_0), level(0.0f)));
    uint _S2 = uint(globalParams_0->which_0);
    result_0[int(6)] = float4(several_texture_0[_S2].sample(several_sampler_0[_S2], at_0, level(0.0f)));
}
