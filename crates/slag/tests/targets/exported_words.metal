#include <metal_stdlib>
#include <metal_math>
#include <metal_texture>
using namespace metal;

struct distance
{
    float far_0;
};

float saturate_0(float x_0)
{
    return x_0 * 2.0f;
}

float fract_0(float x_1)
{
    return x_1 * 3.0f;
}

float mix_0(float a_0, float b_0)
{
    return a_0 - b_0;
}

float lerp(float a_1, float b_1)
{
    return a_1 + b_1;
}

float3 all_of_them(float3 x_2)
{
    return saturate(x_2) + fract(x_2) + mix(x_2, x_2.zyx, float3(0.5f)) + float3(mix_0(x_2.x, 2.0f));
}

float far(::distance d_0)
{
    return d_0.far_0;
}

float length(float x_3)
{
    return x_3 * 4.0f;
}

float around(float x_4)
{
    return ::length(x_4) * 2.0f;
}

uint _S1(uint a_2, uint b_2)
{
    uint _S2 = ((a_2 >> 1U) / b_2) << 1U;
    uint _S3 = a_2 - _S2 * b_2;
    uint _S4 = uint(_S3 >= b_2);
    uint c_0 = _S2 + _S4;
    return c_0 * c_0 + (_S3 - b_2 * _S4);
}
