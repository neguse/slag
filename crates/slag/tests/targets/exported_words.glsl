#version 450

struct distance
{
    float far_0;
};

float saturate(float x_0)
{
    return x_0 * 2.0;
}

float fract_0(float x_1)
{
    return x_1 * 3.0;
}

float mix_0(float a_0, float b_0)
{
    return a_0 - b_0;
}

float lerp(float a_1, float b_1)
{
    return a_1 + b_1;
}

vec3 all_of_them(vec3 x_2)
{
    return clamp(x_2, 0.0, 1.0) + fract(x_2) + mix(x_2, x_2.zyx, vec3(0.5)) + mix_0(x_2.x, 2.0);
}

float far(distance d_0)
{
    return d_0.far_0;
}

float length_0(float x_3)
{
    return x_3 * 4.0;
}

float around(float x_4)
{
    return length_0(x_4) * 2.0;
}

uint _S1(uint a_2, uint b_2)
{
    uint _S2 = ((a_2 >> 1U) / b_2) << 1U;
    uint _S3 = a_2 - _S2 * b_2;
    uint _S4 = uint(_S3 >= b_2);
    uint c_0 = _S2 + _S4;
    return c_0 * c_0 + (_S3 - b_2 * _S4);
}
