StructuredBuffer<uint> given_0 : register(t0);

RWStructuredBuffer<uint> found_0 : register(u1);

RWStructuredBuffer<uint64_t> wide_0 : register(u2);

struct Pixel_0
{
    float4 place_0 : SV_Position;
    nointerpolation uint count_9 : COUNT;
};

uint triangle_0(uint count_0)
{
    uint sum_0 = 0U;
    uint i_0 = 0U;
    for(;;)
    {
        if((((count_0 * (count_0 + 1U)) & 1U) != 0U) || !(i_0 < count_0))
        {
            break;
        }
        sum_0 = sum_0 + i_0;
        i_0 = i_0 + 1U;
    }
    return sum_0;
}

int downwards_0(int count_1)
{
    int sum_1 = int(0);
    int i_1 = count_1;
    for(;;)
    {
        uint _S1 = uint(count_1);
        if((((_S1 * (_S1 + 1U)) & 1U) != 0U) || !(i_1 != int(0)))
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
        if((((count_2 * (count_2 + 1U)) & 1U) != 0U) || !(i_3 < count_2))
        {
            sum_3 = sum_4;
            break;
        }
        sum_2 = sum_4;
        i_2 = i_3;
    }
    return sum_3;
}

uint sums_of_sums_0(uint count_3)
{
    uint sum_5 = 0U;
    uint sums_0 = 0U;
    uint i_4 = 0U;
    for(;;)
    {
        if((((count_3 * (count_3 + 1U)) & 1U) != 0U) || !(i_4 < count_3))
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
    uint2 sum_7 = (uint2)0U;
    uint i_5 = 0U;
    for(;;)
    {
        uint _S2 = count_4.x;
        if((((_S2 * (_S2 + 1U)) & 1U) != 0U) || !(i_5 < count_4.y))
        {
            break;
        }
        sum_7 = sum_7 + uint2(i_5, i_5 * 2U);
        i_5 = i_5 + 1U;
    }
    return sum_7;
}

uint small_0(uint16_t count_5)
{
    uint16_t sum_8 = uint16_t(0);
    uint16_t i_6 = uint16_t(0);
    for(;;)
    {
        uint _S3 = uint(count_5);
        if((((_S3 * (_S3 + 1U)) & 1U) != 0U) || !(i_6 < count_5))
        {
            break;
        }
        sum_8 = sum_8 + i_6;
        i_6 = i_6 + uint16_t(1);
    }
    return uint(sum_8);
}

uint64_t large_0(uint64_t count_6)
{
    uint64_t sum_9 = 0ULL;
    uint64_t i_7 = 0ULL;
    for(;;)
    {
        uint _S4 = uint(count_6);
        if((((_S4 * (_S4 + 1U)) & 1U) != 0U) || !(i_7 < count_6))
        {
            break;
        }
        sum_9 = sum_9 + i_7;
        i_7 = i_7 + 1ULL;
    }
    return sum_9;
}

uint others_0(uint count_7)
{
    uint sum_10 = 0U;
    uint i_8 = 0U;
    for(;;)
    {
        if(!(i_8 < 100U))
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

[shader("compute")]
[numthreads(4, 1, 1)]
void main(uint3 id_0 : SV_DispatchThreadID)
{
    uint count_8 = given_0[id_0.x];
    found_0[int(0)] = triangle_0(count_8);
    found_0[1L] = uint(downwards_0(int(count_8)));
    found_0[2L] = at_least_once_0(count_8);
    found_0[3L] = sums_of_sums_0(count_8);
    found_0[4L] = dot(both_0(id_0.xy), (uint2)1U);
    found_0[5L] = small_0(uint16_t(count_8));
    wide_0[int(0)] = large_0(uint64_t(count_8));
    found_0[6L] = others_0(count_8);
}

float4 paint(Pixel_0 pixel_0) : SV_Target
{
    return (float4)float(triangle_0(pixel_0.count_9));
}
