RWStructuredBuffer<uint> keys_0 : register(u0);

RWStructuredBuffer<float> sums_0 : register(u1);

RWStructuredBuffer<uint> bits_0 : register(u2);

uint WavePrefixBitXor_0(uint expr_0)
{
    return WaveMultiPrefixBitXor(expr_0, WaveActiveBallot(true));
}

void GroupMemoryBarrierWithWaveMaskSync_0(uint mask_0)
{
    GroupMemoryBarrier();
}

float2x2 WaveActiveSum_0(float2x2 expr_1)
{
    float2x2 result_0;
    int i_0 = int(0);
    for(;;)
    {
        if(!(i_0 < 2L))
        {
            break;
        }
        result_0[i_0] = WaveActiveSum(expr_1[i_0]);
        i_0 = i_0 + 1L;
    }
    return result_0;
}

float2x2 WaveMaskSum_0(uint mask_1, float2x2 value_0)
{
    return WaveActiveSum_0(value_0);
}

[shader("compute")]
[numthreads(64, 1, 1)]
void sets(uint3 id_0 : SV_DispatchThreadID)
{
    uint i_1 = id_0.x;
    uint4 set_0 = WaveMatch(keys_0[i_1]);
    float x_0 = sums_0[i_1];
    float2 value_1 = float2(x_0, 2.0f);
    sums_0[i_1] = WaveMultiPrefixSum(x_0, set_0) + (WaveMultiPrefixProduct(value_1, set_0) * value_1).y;
    bits_0[i_1] = WaveMultiPrefixBitAnd(i_1, set_0) + (WaveMultiPrefixBitOr(i_1, set_0) | i_1);
    AllMemoryBarrier();
    bits_0[i_1] = bits_0[i_1] + (WavePrefixBitXor_0(i_1) + WaveMultiPrefixSum(i_1, uint4(WaveActiveBallot(true).x, 0U, 0U, 0U)));
    GroupMemoryBarrierWithWaveMaskSync_0(3U);
    float2x2 _S1 = WaveMaskSum_0(5U, (float2x2)x_0);
    sums_0[i_1] = sums_0[i_1] + _S1[1L].x;
}
