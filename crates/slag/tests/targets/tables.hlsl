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

static const float steps_0[2L][4L] = { { 1.0f, 2.0f, 3.0f, 4.0f }, { 5.0f, 6.0f, 7.0f, 8.0f } };

static const float steep_0[2L][2L] = { { 1.0f, 2.0f }, { 3.0f, 4.0f } };

static const float falloff_0[2L][3L] = { { 1.0f, 2.0f, 4.0f }, { 1.0f, 3.0f, 4.0f } };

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
    uint steps_1 = i_0 == 0U ? 0U : 1U;
    uint n_0 = 0U;
    uint steep_1 = 0U;
    for(;;)
    {
        if(!(n_0 < k_0))
        {
            break;
        }
        n_0 = n_0 + 1U;
        steep_1 = 1U;
    }
    uint falloff_1 = k_0 == 1U ? 1U : 0U;
    uint row_0 = i_0 % 2U;
    uint _S2 = 8U * i_0;
    uint _S3 = k_0 % 3U;
    o_0[_S2] = float(bones_0[row_0].weights_0[_S3]);
    uint _S4 = _S2 + 1U;
    float _S5;
    if(bones_0[row_0].isFixed_0)
    {
        _S5 = bones_0[k_0 % 2U].at_0[i_0 % 3U];
    }
    else
    {
        _S5 = scales_0[_S3];
    }
    o_0[_S4] = _S5;
    o_0[_S2 + 2U] = kernel_0[(i_0 + k_0) % 3U].y;
    o_0[_S2 + 3U] = steps_0[steps_1][k_0 % 4U];
    uint _S6 = k_0 % 2U;
    o_0[_S2 + 4U] = steep_0[steep_1][_S6];
    o_0[_S2 + 5U] = sum_0(bones_0[_S6]);
    o_0[_S2 + 6U] = 1.0f;
    o_0[_S2 + 7U] = falloff_0[falloff_1][_S3] * float(bones_0[row_0].weights_0[_S3]);
}
