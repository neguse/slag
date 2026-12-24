RWStructuredBuffer<uint> counts_0 : register(u0);

float split_0(float a_0, out float whole_0)
{
    whole_0 = trunc(a_0);
    return a_0 - whole_0;
}

bool in_all_0(bool a_1)
{
    return WaveActiveAllTrue(a_1);
}

float2 to_degrees_0(float2 a_2)
{
    return degrees(a_2);
}

float part_0(float2 a_3, int at_0)
{
    return a_3.y;
}

float down_0(float a_4)
{
    return floor(a_4);
}

void drop_0()
{
    discard;
}

float4 pixel(float2 uv_0 : TEXCOORD) : SV_Target
{
    float whole_1;
    float rest_0 = split_0(uv_0.x, whole_1);
    if(in_all_0(rest_0 > 0.5f))
    {
        drop_0();
    }
    uint before_0;
    InterlockedAdd(counts_0[1L], 2U, before_0);
    return float4(to_degrees_0(uv_0), rest_0 + whole_1 + part_0(uv_0, 1L), down_0(uv_0.y) + float(before_0));
}
