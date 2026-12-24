Texture2D<float4> colors_0 : register(t0);

Texture2D<float> depths_0 : register(t1);

Texture2DMS<float2> samples_0 : register(t2);

SamplerState s_0 : register(s0);

SamplerComparisonState c_0 : register(s1);

float4 shade(float2 uv_0 : UV, float4 p_0 : SV_Position) : SV_Target
{
    uint codes_0[5L];
    uint _S1;
    float4 sum_0 = colors_0.Sample(s_0, uv_0, int2(1L, int(0)), 0.5f, _S1);
    codes_0[int(0)] = _S1;
    uint _S2;
    float4 _S3 = colors_0.SampleLevel(s_0, uv_0, 2.0f, (int2)int(0), _S2);
    codes_0[1L] = _S2;
    float4 sum_1 = sum_0 + _S3;
    uint _S4;
    float _S5 = depths_0.SampleCmpLevelZero(c_0, uv_0, 0.5f, (int2)int(0), _S4);
    codes_0[2L] = _S4;
    float4 sum_2 = sum_1 + _S5;
    int2 _S6 = int2(p_0.xy);
    uint _S7;
    float4 _S8 = colors_0.Load(int3(_S6, int(0)), (int2)1L, _S7);
    codes_0[3L] = _S7;
    float4 sum_3 = sum_2 + _S8;
    float2 _S9 = sum_3.xy;
    uint _S10;
    float2 _S11 = samples_0.Load(_S6, 1L, (int2)1L, _S10);
    codes_0[4L] = _S10;
    float4 sum_4 = sum_3;
    sum_4.xy = _S9 + _S11;
    bool all_0 = true;
    int i_0 = int(0);
    for(;;)
    {
        if(!(i_0 < 5L))
        {
            break;
        }
        all_0 = all_0 && CheckAccessFullyMapped(codes_0[i_0]);
        i_0 = i_0 + 1L;
    }
    return select(all_0, sum_4, (float4)0.0f);
}
