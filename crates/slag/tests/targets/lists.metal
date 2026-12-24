#include <metal_stdlib>
#include <metal_math>
#include <metal_texture>
using namespace metal;

struct Lamp_0
{
    float3 color_0;
    float power_0;
    array<float, int(2)> reach_0;
};

struct Lamp_1
{
    float3 color_1;
    float power_1;
    array<float, int(2)> reach_1;
};

struct Tint_0
{
    float amount_0;
};

float3 shine_0(Lamp_0 lamp_0, float distance_0)
{
    float t_0;
    if(distance_0 < lamp_0.reach_0[int(0)])
    {
        t_0 = 1.0f;
    }
    else
    {
        t_0 = lamp_0.reach_0[int(1)];
    }
    return lamp_0.color_0 * float3(lamp_0.power_0 * t_0);
}

[[kernel]] void main_0(uint3 id_0 [[thread_position_in_grid]], Lamp_1 constant* lamps_1 [[buffer(0)]], Lamp_1 constant* lamps_2 [[buffer(1)]], Lamp_1 constant* lamps_3 [[buffer(2)]], Tint_0 constant* tints_1 [[buffer(3)]], Tint_0 constant* tints_2 [[buffer(4)]], float4 constant* plain_1 [[buffer(5)]], float4 constant* plain_2 [[buffer(6)]], packed_float4 device* result_0 [[buffer(7)]])
{
    array<Lamp_1 constant*, int(3)> lamps_0 = { lamps_1, lamps_2, lamps_3 };
    array<Tint_0 constant*, int(2)> tints_0 = { tints_1, tints_2 };
    array<float4 constant*, int(2)> plain_0 = { plain_1, plain_2 };
    uint _S2 = id_0.y;
    uint _S3 = id_0.z;
    float3 _S4 = shine_0(Lamp_0{ lamps_0[_S2]->color_1, lamps_0[_S2]->power_1, array<float, int(2)>{ lamps_0[_S2]->reach_1[0U], lamps_0[_S2]->reach_1[1U] } }, 1.0f) + shine_0(Lamp_0{ lamps_0[_S3]->color_1, lamps_0[_S3]->power_1, array<float, int(2)>{ lamps_0[_S3]->reach_1[0U], lamps_0[_S3]->reach_1[1U] } }, 2.0f);
    result_0[id_0.x] = float4(_S4, lamps_0[0U]->power_1);
    uint _S5 = id_0.x;
    result_0[_S5] = float4(result_0[_S5]) * (*plain_0[id_0.y] * float4(tints_0[id_0.y]->amount_0));
}
