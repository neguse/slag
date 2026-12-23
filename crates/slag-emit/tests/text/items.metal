#include <metal_stdlib>
#include <metal_math>
#include <metal_texture>
using namespace metal;

struct pixelInput_0
{
    float2 uv_0 [[user(TEXCOORD)]];
    uint i_0 [[user(IDX)]] [[flat]];
};

struct ms_item_0
{
    array<uint, int(2)> pad_0;
    sampler s_0;
};

struct inner_item_0
{
    array<uint, int(4)> pad_1;
    texture2d<float, access::sample> u_0;
};

struct deep_item_0
{
    texture2d<float, access::sample> x_0;
    array<inner_item_0, int(3)> inner_0;
    array<uint, int(2)> pad_2;
};

struct Data_0
{
    float4 c_0;
    array<ms_item_0, int(4)> ms_0;
    texture2d<float, access::sample> last_0;
    array<deep_item_0, int(2)> deep_0;
    array<uint, int(2)> pad_3;
    sampler s_1;
    texture2d<float, access::sample> end_0;
};

struct pixelOutput_0
{
    float4 output_0 [[color(0)]];
};

[[fragment]] pixelOutput_0 main_fs(pixelInput_0 _S1 [[stage_in]], Data_0 constant* b_0 [[buffer(0)]])
{
    return pixelOutput_0{ b_0->last_0.sample(b_0->ms_0[_S1.i_0].s_0, _S1.uv_0) + b_0->deep_0[_S1.i_0].inner_0[2U].u_0.sample(b_0->s_1, _S1.uv_0) + b_0->deep_0[1U].x_0.sample(b_0->s_1, _S1.uv_0) + b_0->end_0.sample(b_0->s_1, _S1.uv_0) + b_0->c_0 };
}
