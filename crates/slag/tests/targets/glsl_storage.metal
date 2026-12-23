#include <metal_stdlib>
#include <metal_math>
#include <metal_texture>
using namespace metal;

struct Item_0
{
    packed_float4 color_0;
    int next_0;
};

struct SLANG_ParameterGroup_Totals_0
{
    packed_float4 sum_0;
    array<int, int(4)> counts_0;
};

[[kernel]] void main_0(uint3 x_gl_GlobalInvocationID_0 [[thread_position_in_grid]], float device* Numbers_0 [[buffer(0)]], Item_0 device* items_0 [[buffer(1)]], float device* Others_0 [[buffer(2)]], SLANG_ParameterGroup_Totals_0 device* totals_0 [[buffer(3)]])
{
    uint3 x_gl_GlobalInvocationID_1;
    x_gl_GlobalInvocationID_1 = x_gl_GlobalInvocationID_0;
    uint i_0 = x_gl_GlobalInvocationID_1.x;
    Numbers_0[i_0] = float4(items_0[i_0].color_0).x * float(items_0[i_0 + 1U].next_0);
    totals_0[0U].sum_0 = float4(items_0[i_0].color_0);
    uint _S2 = i_0 % 4U;
    totals_0[0U].counts_0[_S2] = totals_0[0U].counts_0[_S2] + int(1);
    totals_0[0U].sum_0.w = Numbers_0[i_0 + 1U];
    Others_0[i_0] = Numbers_0[i_0 + 2U];
}
