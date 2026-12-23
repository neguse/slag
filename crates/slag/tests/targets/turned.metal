#include <metal_stdlib>
#include <metal_math>
#include <metal_texture>
using namespace metal;

struct vertexInput_0
{
    float2 rows_0_0 [[attribute(0)]];
    float2 rows_1_0 [[attribute(1)]];
    float2 rows_2_0 [[attribute(2)]];
    float3 columns_0_0 [[attribute(3)]];
    float3 columns_1_0 [[attribute(4)]];
};

struct Shown_0
{
    float4 position_0 [[position]];
    float3 rows_0_1 [[user(ROWS)]];
    float3 rows_1_1 [[user(ROWS_1)]];
    float2 columns_0_1 [[user(COLUMNS)]];
    float2 columns_1_1 [[user(COLUMNS_1)]];
    float2 columns_2_0 [[user(COLUMNS_2)]];
    float3 several_0_0_0 [[user(SEVERAL)]];
    float3 several_0_1_0 [[user(SEVERAL_1)]];
    float3 several_1_0_0 [[user(SEVERAL_2)]];
    float3 several_1_1_0 [[user(SEVERAL_3)]];
    int2 counts_0_0 [[user(COUNTS)]];
    int2 counts_1_0 [[user(COUNTS_1)]];
    int2 counts_2_0 [[user(COUNTS_2)]];
};

struct pixelInput_0
{
    float3 rows_0_2 [[user(ROWS)]];
    float3 rows_1_2 [[user(ROWS_1)]];
    float2 columns_0_2 [[user(COLUMNS)]];
    float2 columns_1_2 [[user(COLUMNS_1)]];
    float2 columns_2_1 [[user(COLUMNS_2)]];
    float3 several_0_0_1 [[user(SEVERAL)]];
    float3 several_0_1_1 [[user(SEVERAL_1)]];
    float3 several_1_0_1 [[user(SEVERAL_2)]];
    float3 several_1_1_1 [[user(SEVERAL_3)]];
    int2 counts_0_1 [[user(COUNTS)]] [[flat]];
    int2 counts_1_1 [[user(COUNTS_1)]] [[flat]];
    int2 counts_2_1 [[user(COUNTS_2)]] [[flat]];
};

struct pixelOutput_0
{
    float4 output_0 [[color(0)]];
};

array<int2, int(3)> x24init_0(int m00_0, int m01_0, int m10_0, int m11_0, int m20_0, int m21_0)
{
    return array<int2, int(3)>{ int2(m00_0, m01_0), int2(m10_0, m11_0), int2(m20_0, m21_0) };
}

[[vertex]] Shown_0 turn(vertexInput_0 _S1 [[stage_in]], uint id_0 [[vertex_id]])
{
    matrix<float,int(3),int(2)> rows_0 = matrix<float,int(3),int(2)>(_S1.rows_0_0, _S1.rows_1_0, _S1.rows_2_0);
    matrix<float,int(2),int(3)> v_0 = matrix<float,int(2),int(3)>(_S1.columns_0_0, _S1.columns_1_0);
    matrix<float,int(3),int(2)> columns_0 = transpose(v_0);
    matrix<float,int(2),int(3)> v_1 = transpose(rows_0);
    array<int2, int(3)> v_2 = x24init_0(int(1), int(2), int(3), int(4), int(5), int(6));
    matrix<float,int(3),int(2)> _S2 = transpose(v_0);
    matrix<float,int(2),int(3)> _S3 = transpose(rows_0);
    return Shown_0{ float4(rows_0[id_0 % 3U], columns_0[int(1)]), v_1[0U], v_1[1U], _S2[0U], _S2[1U], _S2[2U], _S1.columns_0_0, _S1.columns_1_0, _S3[0U], _S3[1U], v_2[0U], v_2[1U], v_2[2U] };
}

[[fragment]] pixelOutput_0 show(pixelInput_0 _S4 [[stage_in]], float4 v_position_0 [[position]])
{
    matrix<float,int(2),int(3)> _S5 = transpose(matrix<float,int(3),int(2)>(_S4.columns_0_2, _S4.columns_1_2, _S4.columns_2_1));
    matrix<float,int(3),int(2)> _S6 = transpose(matrix<float,int(2),int(3)>(_S4.several_1_0_1, _S4.several_1_1_1));
    return pixelOutput_0{ float4(_S4.rows_1_2 * _S5 + _S6[int(2)], _S5[int(1)].z, float(_S4.counts_2_1.y)) };
}
