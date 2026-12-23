#include <metal_stdlib>
#include <metal_math>
#include <metal_texture>
using namespace metal;

struct Clock_0
{
    float time_0;
    float speed_0;
};

struct SLANG_ParameterGroup_Frame_0
{
    matrix<float,int(4),int(4)> view_0;
    Clock_0 clock_0;
};

struct SLANG_ParameterGroup_Light_0
{
    float3 direction_0;
    float power_0;
};

struct Clock_1
{
    float time_1;
    float speed_1;
};

struct SLANG_ParameterGroup_Frame_1
{
    array<float4, int(4)> view_1;
    Clock_1 clock_1;
};

struct SLANG_ParameterGroup_Light_1
{
    float3 direction_1;
    float power_1;
};

struct SLANG_ParameterGroup_Table_0
{
    array<float4, int(4)> rows_0;
    int count_0;
};

struct Entry_0
{
    float3 color_0;
    float weight_0;
};

struct SLANG_ParameterGroup_Shadow_0
{
    float bias_0;
};

float now_0(SLANG_ParameterGroup_Frame_0 this_0)
{
    return this_0.clock_0.time_0 * this_0.clock_0.speed_0;
}

float3 towards_0(SLANG_ParameterGroup_Light_0 this_1, float amount_0)
{
    return this_1.direction_0 * float3(this_1.power_0 * amount_0);
}

float get_0(uint2 location_0, texture2d<float, access::sample> Shadow_depths_0)
{
    return Shadow_depths_0.read(location_0, uint(int(0))).x;
}

[[kernel]] void main_0(uint3 id_0 [[thread_position_in_grid]], SLANG_ParameterGroup_Frame_1 constant* Frame_0 [[buffer(0)]], SLANG_ParameterGroup_Light_1 constant* light_0 [[buffer(3)]], SLANG_ParameterGroup_Table_0 constant* Table_0 [[buffer(1)]], Entry_0 constant* entry_0 [[buffer(2)]], float4 device* result_0 [[buffer(4)]], SLANG_ParameterGroup_Shadow_0 constant* Shadow_0 [[buffer(5)]], texture2d<float, access::sample> Shadow_depths_0 [[texture(0)]])
{
    float4 v_0 = Table_0->rows_0[id_0.x % 4U] * matrix<float,int(4),int(4)>(Frame_0->view_1[0U], Frame_0->view_1[1U], Frame_0->view_1[2U], Frame_0->view_1[3U]) * float4(now_0(SLANG_ParameterGroup_Frame_0{ matrix<float,int(4),int(4)>(Frame_0->view_1[0U], Frame_0->view_1[1U], Frame_0->view_1[2U], Frame_0->view_1[3U]), Clock_0{ Frame_0->clock_1.time_1, Frame_0->clock_1.speed_1 } }));
    result_0[id_0.x] = float4(v_0.xyz + (towards_0(SLANG_ParameterGroup_Light_0{ light_0->direction_1, light_0->power_1 }, 2.0f) + entry_0->color_0 * float3(entry_0->weight_0)), Shadow_0->bias_0 + get_0(id_0.xy, Shadow_depths_0) + float(Table_0->count_0));
}
