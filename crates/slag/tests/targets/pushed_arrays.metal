#include <metal_stdlib>
#include <metal_math>
#include <metal_texture>
using namespace metal;

struct Light_0
{
    float3 color_0;
    array<float, int(2)> falloff_0;
};

struct Push_0
{
    array<float4, int(4)> view_0;
    array<float4, int(3)> rows_0;
    array<float3, int(4)> columns_0;
    array<float2, int(2)> turn_0;
    array<int2, int(2)> steps_0;
    array<float, int(3)> weights_0;
    array<float4, int(4)> planes_0;
    array<Light_0, int(2)> lights_0;
};

[[kernel]] void run(uint3 id_0 [[thread_position_in_grid]], Push_0 constant* push_0 [[buffer(0)]], packed_float4 device* result_0 [[buffer(1)]])
{
    result_0[int(0)] = float4(1.0f, 2.0f, 3.0f, 4.0f) * matrix<float,int(4),int(4)>(push_0->view_0[0U], push_0->view_0[1U], push_0->view_0[2U], push_0->view_0[3U]) + push_0->view_0[id_0.x];
    result_0[int(1)] = float4(float4(1.0f, 2.0f, 3.0f, 4.0f) * matrix<float,int(3),int(4)>(push_0->rows_0[0U], push_0->rows_0[1U], push_0->rows_0[2U]), push_0->rows_0[int(1)][id_0.y]);
    result_0[int(2)] = float4(float4(1.0f, 2.0f, 3.0f, 4.0f) * transpose(matrix<float,int(4),int(3)>(push_0->columns_0[0U], push_0->columns_0[1U], push_0->columns_0[2U], push_0->columns_0[3U])), push_0->columns_0[id_0.y].y);
    result_0[int(3)] = float4(float2(1.0f, 2.0f) * matrix<float,int(2),int(2)>(push_0->turn_0[0U], push_0->turn_0[1U]), float2(push_0->steps_0[int(1)]));
    result_0[int(4)] = float4(push_0->weights_0[int(1)] + push_0->weights_0[id_0.x]) + push_0->planes_0[id_0.y];
    result_0[int(5)] = float4(push_0->lights_0[int(1)].color_0, push_0->lights_0[id_0.x].falloff_0[id_0.y]);
}
