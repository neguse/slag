#include <metal_stdlib>
#include <metal_math>
#include <metal_texture>
using namespace metal;

struct SLANG_ParameterGroup_Choice_0
{
    uint chosen_0;
};

void lighten_0(float thread* x_0)
{
    *x_0 = *x_0 + 1.0f;
}

[[kernel]] void paint(uint3 id_0 [[thread_position_in_grid]], SLANG_ParameterGroup_Choice_0 constant* Choice_0 [[buffer(0)]], texture2d<float, access::read_write> colors_0 [[texture(0)]], texture2d<float, access::read_write> all_0 [[texture(1)]], texture2d<float, access::write> depths_0 [[texture(2)]])
{
    uint2 _S2 = id_0.xy;
    float4 _S3 = colors_0.read(_S2);
    colors_0.fence();
    colors_0.write(float4(float3(_S3.x, 0.5f, _S3.z), _S3.w), _S2);
    colors_0.fence();
    uint2 _S4 = id_0.xy;
    float4 _S5 = colors_0.read(_S4);
    colors_0.fence();
    colors_0.write(float4(select(_S5.xyz, float3(0.25f), uint3(Choice_0->chosen_0) == uint3(0U, 1U, 2U)), _S5.w), _S4);
    colors_0.fence();
    uint2 _S6 = id_0.xy;
    float4 _S7 = all_0.read(_S6);
    float4 _S8 = _S7;
    _S8.zx = select(_S7.zx, float2(0.75f), uint2(Choice_0->chosen_0) == uint2(0U, 1U));
    all_0.fence();
    all_0.write(_S8, _S6);
    all_0.fence();
    uint2 _S9 = id_0.xy;
    float _S10 = all_0.read(_S9).w;
    lighten_0(&_S10);
    float4 _S11 = all_0.read(_S9);
    _S11.w = _S10;
    all_0.fence();
    all_0.write(_S11, _S9);
    all_0.fence();
    colors_0.fence();
    colors_0.write(float4(float3(id_0), 0.0f), id_0.yx);
    colors_0.fence();
    depths_0.write(float4(1.0f, 0.0f, 0.0f, 0.0f), id_0.xy);
}
