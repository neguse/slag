#include <metal_stdlib>
#include <metal_math>
#include <metal_texture>
using namespace metal;

struct Ray_0
{
    float3 origin_0;
    float3 direction_0;
};

float4 read_0(uint at_0, const float4 device* src_0)
{
    return src_0[at_0];
}

__attribute__((noinline))
float half_0(float float_0)
{
    return float_0 * 0.5f;
}

__attribute__((noinline))
float advance_0(Ray_0 thread* ray_0, float t_0, bool thread* hit_0)
{
    float3 _S1 = ray_0->origin_0 + ray_0->direction_0 * float3(t_0);
    ray_0->origin_0 = _S1;
    float _S2 = length(_S1);
    *hit_0 = _S2 > 1.0f;
    return half_0(_S2);
}

float sum_0(array<float, int(3)> values_0)
{
    return values_0[int(0)] + values_0[int(1)] + values_0[int(2)];
}

[[kernel]] void main_0(float4 device* out_0 [[buffer(0)]], const float4 device* src_0 [[buffer(1)]], const uint device* ids_0 [[buffer(2)]])
{
    uint _S4 = *(const uint device*)((const uchar device*)ids_0 + 0U);
    float4 _S5 = read_0(_S4, src_0);
    Ray_0 ray_1 = Ray_0{ _S5.xyz, float3(0.0f, 0.0f, 1.0f) };
    bool vec_0;
    float _S6 = _S5.w;
    float _S7 = advance_0(&ray_1, _S6, &vec_0);
    out_0[_S4] = float4(ray_1.origin_0, sum_0(array<float, int(3)>{ vec_0 ? _S7 : -1.0f, _S6, _S7 }));
}
