#include <metal_stdlib>
#include <metal_math>
#include <metal_texture>
using namespace metal;

struct vertexInput_0
{
    float3 position_0 [[attribute(0)]];
    float2 uv_0 [[attribute(2)]];
};

struct Push_0
{
    array<float4, int(4)> model_0;
    uint first_0;
};

struct SLANG_ParameterGroup_Scene_0
{
    array<float4, int(4)> projection_0;
    array<float, int(2)> scales_0;
    float bias_0;
};

struct Output_0
{
    float4 position_1 [[position]];
    float2 uv_1 [[user(TEXCOORD)]];
};

[[vertex]] Output_0 main_0(vertexInput_0 _S1 [[stage_in]], uint vertex_0 [[vertex_id]], Push_0 constant* push_0 [[buffer(0)]], SLANG_ParameterGroup_Scene_0 constant* Scene_0 [[buffer(1)]])
{
    float4 output_0 = (float4(_S1.position_0, 1.0f) * matrix<float,int(4),int(4)>(push_0->model_0[0U], push_0->model_0[1U], push_0->model_0[2U], push_0->model_0[3U]) * float4(Scene_0->scales_0[(vertex_0 + push_0->first_0) & 1U])) * matrix<float,int(4),int(4)>(Scene_0->projection_0[0U], Scene_0->projection_0[1U], Scene_0->projection_0[2U], Scene_0->projection_0[3U]);
    return Output_0{ output_0, _S1.uv_0 + float2(Scene_0->bias_0) };
}
