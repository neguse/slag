struct distance
{
    float far_0;
};

export
float saturate_0(float x_0)
{
    return x_0 * 2.0f;
}

export
float fract(float x_1)
{
    return x_1 * 3.0f;
}

export
float mix(float a_0, float b_0)
{
    return a_0 - b_0;
}

export
float lerp_0(float a_1, float b_1)
{
    return a_1 + b_1;
}

export
float3 all_of_them(float3 x_2)
{
    return saturate(x_2) + frac(x_2) + lerp(x_2, x_2.zyx, (float3)0.5f) + mix(x_2.x, 2.0f);
}

export
float far(distance d_0)
{
    return d_0.far_0;
}

export
float length_0(float x_3)
{
    return x_3 * 4.0f;
}

export
float around(float x_4)
{
    return length_0(x_4) * 2.0f;
}

export
uint _S1(uint a_2, uint b_2)
{
    uint c_0 = a_2 / b_2;
    return c_0 * c_0 + a_2 % b_2;
}
