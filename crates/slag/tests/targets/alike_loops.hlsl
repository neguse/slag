StructuredBuffer<uint> given_0 : register(t0);

RWStructuredBuffer<uint> found_0 : register(u1);

uint last_0(uint count_0, uint wanted_0)
{
    uint before_0 = 0U;
    uint x_0 = given_0[int(0)];
    uint i_0 = 0U;
    for(;;)
    {
        if(!(i_0 < count_0))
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

uint own_0(uint count_1, uint thread_0)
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

uint few_0()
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

[shader("compute")]
[numthreads(8, 1, 1)]
void main(uint3 id_0 : SV_DispatchThreadID)
{
    found_0[id_0.x] = last_0(given_0[1L], given_0[2L]) + own_0(given_0[3L], id_0.x) + few_0();
}

float4 shade(float4 color_0 : COLOR) : SV_Target
{
    return color_0 * float(last_0(given_0[4L], given_0[5L]));
}
