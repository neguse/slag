struct Bone_0
{
    half weights_0[3L];
    bool isFixed_0;
    float3 at_0;
};

static const Bone_0 bones_0[2L] = { { { 0.5h, 0.25h, 0.25h }, true, float3(1.0f, 2.0f, 3.0f) }, { { 1.0h, 0.0h, 0.0h }, false, float3(4.0f, 5.0f, 6.0f) } };

static const float scales_0[3L] = { 1.0f, 2.0f, 4.0f };

RWStructuredBuffer<float> o_0 : register(u0);

static const float2 kernel_0[3L] = { float2(0.0f, 1.0f), float2(1.0f, 0.0f), (float2)1.0f };

static const float _S2[4L] = { 1.0f, 2.0f, 3.0f, 4.0f };

static const float _S3[4L] = { 5.0f, 6.0f, 7.0f, 8.0f };

static const float _S4[2L] = { 1.0f, 2.0f };

static const float _S5[2L] = { 3.0f, 4.0f };

float sum_0(Bone_0 b_0)
{
    float _S1;
    if(b_0.isFixed_0)
    {
        _S1 = b_0.at_0.x;
    }
    else
    {
        _S1 = float(b_0.weights_0[int(0)] + b_0.weights_0[1L] + b_0.weights_0[2L]);
    }
    return _S1;
}

[shader("compute")]
[numthreads(4, 1, 1)]
void search(uint3 id_0 : SV_DispatchThreadID)
{
    uint i_0 = id_0.x;
    uint k_0 = id_0.y;
    float steps_0[4L];
    if(i_0 == 0U)
    {
        steps_0 = _S2;
    }
    else
    {
        steps_0 = _S3;
    }
    float steep_0[2L] = _S4;
    uint n_0 = 0U;
    for(;;)
    {
        if(!(n_0 < k_0))
        {
            break;
        }
        steep_0 = _S5;
        n_0 = n_0 + 1U;
    }
    uint _S6 = 8U * i_0;
    uint _S7 = i_0 % 2U;
    uint _S8 = k_0 % 3U;
    o_0[_S6] = float(bones_0[_S7].weights_0[_S8]);
    uint _S9 = _S6 + 1U;
    float _S10;
    if(bones_0[_S7].isFixed_0)
    {
        _S10 = bones_0[k_0 % 2U].at_0[i_0 % 3U];
    }
    else
    {
        _S10 = scales_0[_S8];
    }
    o_0[_S9] = _S10;
    o_0[_S6 + 2U] = kernel_0[(i_0 + k_0) % 3U].y;
    o_0[_S6 + 3U] = steps_0[k_0 % 4U];
    uint _S11 = k_0 % 2U;
    o_0[_S6 + 4U] = steep_0[_S11];
    o_0[_S6 + 5U] = sum_0(bones_0[_S11]);
    o_0[_S6 + 6U] = 1.0f;
}
