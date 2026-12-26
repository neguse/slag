#include <metal_stdlib>
#include <metal_math>
#include <metal_texture>
using namespace metal;

struct Row_0
{
    float4 head_0;
    float last_0;
};

struct SLANG_ParameterGroup_Given_0
{
    float factor_0;
    Row_0 row_0;
};

struct Row_natural_0
{
    packed_float4 head_1;
    float last_1;
};

[[kernel]] void compute(uint3 id_0 [[thread_position_in_grid]], SLANG_ParameterGroup_Given_0 constant* Given_0 [[buffer(0)]], Row_natural_0 device* rows_0 [[buffer(1)]], float device* result_0 [[buffer(2)]])
{
    float sum_0 = Given_0->factor_0 + Given_0->row_0.last_0 + (0.0f + 0.0f);
    rows_0[id_0.x].last_1 = 0.0f + 0.0f;
    result_0[int(0)] = sum_0 + rows_0[id_0.y].last_1;
}
