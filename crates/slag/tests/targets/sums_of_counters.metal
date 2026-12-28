#include <metal_stdlib>
#include <metal_math>
#include <metal_texture>
using namespace metal;

struct pixelInput_0
{
    [[flat]] uint count_9 [[user(COUNT)]];
};

struct pixelOutput_0
{
    float4 output_0 [[color(0)]];
};

uint triangle_0(uint count_0, bool never_0)
{
    uint sum_0 = 0U;
    uint i_0 = 0U;
    for(;;)
    {
        if(never_0 || !(i_0 < count_0))
        {
            break;
        }
        sum_0 = sum_0 + i_0;
        i_0 = i_0 + 1U;
    }
    return sum_0;
}

int downwards_0(int count_1, bool never_1)
{
    int sum_1 = int(0);
    int i_1 = count_1;
    for(;;)
    {
        if(never_1 || !(i_1 != int(0)))
        {
            break;
        }
        sum_1 = int(uint(sum_1) - uint(i_1) * 3U);
        i_1 = int(uint(i_1) - 1U);
    }
    return sum_1;
}

uint at_least_once_0(uint count_2)
{
    uint sum_2 = 0U;
    uint i_2 = 1U;
    uint sum_3;
    for(;;)
    {
        uint sum_4 = sum_2 + (i_2 << 2U);
        uint i_3 = i_2 + 1U;
        if(!(i_3 < count_2))
        {
            sum_3 = sum_4;
            break;
        }
        sum_2 = sum_4;
        i_2 = i_3;
    }
    return sum_3;
}

uint sums_of_sums_0(uint count_3, bool never_2)
{
    uint sum_5 = 0U;
    uint sums_0 = 0U;
    uint i_4 = 0U;
    for(;;)
    {
        if(never_2 || !(i_4 < count_3))
        {
            break;
        }
        uint sum_6 = sum_5 + i_4;
        sum_5 = sum_6;
        sums_0 = sums_0 + sum_6;
        i_4 = i_4 + 1U;
    }
    return sums_0;
}

uint2 both_0(uint2 count_4)
{
    uint2 sum_7 = uint2(0U);
    uint i_5 = 0U;
    for(;;)
    {
        if(!(i_5 < count_4.y))
        {
            break;
        }
        sum_7 = sum_7 + uint2(i_5, i_5 * 2U);
        i_5 = i_5 + 1U;
    }
    return sum_7;
}

uint small_0(ushort count_5)
{
    ushort sum_8 = ushort(0);
    ushort i_6 = ushort(0);
    for(;;)
    {
        if(!(i_6 < count_5))
        {
            break;
        }
        sum_8 = ushort(sum_8 + i_6);
        i_6 = ushort(i_6 + ushort(1));
    }
    return uint(sum_8);
}

ulong large_0(ulong count_6, bool never_3)
{
    ulong sum_9 = 0ULL;
    ulong i_7 = 0ULL;
    for(;;)
    {
        if(never_3 || !(i_7 < count_6))
        {
            break;
        }
        sum_9 = sum_9 + i_7;
        i_7 = i_7 + 1ULL;
    }
    return sum_9;
}

uint others_0(uint count_7, bool never_4, const uint device* given_0)
{
    uint sum_10 = 0U;
    uint i_8 = 0U;
    for(;;)
    {
        if(never_4 || !(i_8 < 100U))
        {
            break;
        }
        sum_10 = sum_10 + i_8;
        i_8 = i_8 + 1U;
    }
    uint more_0 = 0U;
    uint i_9 = 0U;
    for(;;)
    {
        if(!(i_9 < count_7))
        {
            break;
        }
        more_0 = max(more_0, given_0[i_9]);
        i_9 = i_9 + 1U;
    }
    return sum_10 + more_0;
}

[[kernel]] void main_0(uint3 id_0 [[thread_position_in_grid]], const uint device* given_0 [[buffer(0)]], uint device* found_0 [[buffer(1)]], ulong device* wide_0 [[buffer(2)]])
{
    uint _S2 = id_0.x;
    bool never_5 = ((_S2 * (_S2 + 1U)) & 1U) != 0U;
    uint count_8 = given_0[id_0.x];
    found_0[int(0)] = triangle_0(count_8, never_5);
    found_0[int(1)] = uint(downwards_0(int(count_8), never_5));
    found_0[int(2)] = at_least_once_0(count_8);
    found_0[int(3)] = sums_of_sums_0(count_8, never_5);
    uint2 _S3 = both_0(id_0.xy);
    found_0[int(4)] = _S3.x * uint2(1U).x + _S3.y * uint2(1U).y;
    found_0[int(5)] = small_0(ushort(count_8));
    wide_0[int(0)] = large_0(ulong(count_8), never_5);
    found_0[int(6)] = others_0(count_8, never_5, given_0);
}

[[fragment]] pixelOutput_0 paint(pixelInput_0 _S4 [[stage_in]], float4 pixel_place_0 [[position]])
{
    uint _S5 = uint(pixel_place_0.x);
    return pixelOutput_0{ float4(float(triangle_0(_S4.count_9, ((_S5 * (_S5 + 1U)) & 1U) != 0U))) };
}
