#include <metal_stdlib>
#include <metal_math>
#include <metal_texture>
using namespace metal;

struct pixelInput_0
{
    float4 color_0 [[user(COLOR)]];
};

struct pixelOutput_0
{
    float4 output_0 [[color(0)]];
};

uint last_0(uint count_0, uint wanted_0, bool never_0, const uint device* given_0)
{
    uint before_0 = 0U;
    uint x_0 = given_0[int(0)];
    uint i_0 = 0U;
    for(;;)
    {
        if(never_0 || !(i_0 < count_0))
        {
            break;
        }
        if(given_0[i_0] == wanted_0)
        {
            break;
        }
        before_0 = x_0 + 7U;
        x_0 = x_0 * 3U + 1U;
        i_0 = i_0 + 1U;
    }
    return before_0;
}

uint own_0(uint count_1, uint thread_0, const uint device* given_0)
{
    uint sum_0 = 0U;
    uint i_1 = 0U;
    for(;;)
    {
        if(!(i_1 < count_1))
        {
            break;
        }
        sum_0 = sum_0 * 3U + given_0[i_1 + thread_0];
        i_1 = i_1 + 1U;
    }
    return sum_0;
}

uint few_0(const uint device* given_0)
{
    uint x_1 = 1U;
    uint i_2 = 0U;
    for(;;)
    {
        if(!(i_2 < 4U))
        {
            break;
        }
        x_1 = x_1 * given_0[i_2] + 1U;
        i_2 = i_2 + 1U;
    }
    return x_1;
}

[[kernel]] void main_0(uint3 id_0 [[thread_position_in_grid]], const uint device* given_0 [[buffer(0)]], uint device* found_0 [[buffer(1)]])
{
    uint _S2 = id_0.x;
    found_0[id_0.x] = last_0(given_0[int(1)], given_0[int(2)], ((_S2 * (_S2 + 1U)) & 1U) != 0U, given_0) + own_0(given_0[int(3)], id_0.x, given_0) + few_0(given_0);
}

[[fragment]] pixelOutput_0 shade(pixelInput_0 _S3 [[stage_in]], float4 SV_Position_0 [[position]], const uint device* given_0 [[buffer(0)]])
{
    uint _S4 = uint(SV_Position_0.x);
    return pixelOutput_0{ _S3.color_0 * float4(float(last_0(given_0[int(4)], given_0[int(5)], ((_S4 * (_S4 + 1U)) & 1U) != 0U, given_0))) };
}
