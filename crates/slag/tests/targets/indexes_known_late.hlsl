groupshared float shared_0[4L];

RWStructuredBuffer<float> result_0 : register(u0);

struct Pack_0
{
    float list_0[3L];
    float2 pair_0;
    float3 grid_0[3L];
};

RWStructuredBuffer<Pack_0> packs_0 : register(u1);

[shader("compute")]
[numthreads(1, 1, 1)]
void compute(uint3 id_0 : SV_DispatchThreadID)
{
    uint _S1 = id_0.x;
    float p_0 = packs_0[_S1].list_0[2U];
    float3 _S2 = packs_0[_S1].grid_0[0U];
    float3 _S3 = packs_0[_S1].grid_0[2U];
    float2 p_1 = packs_0[_S1].pair_0;
    p_1.y = 2.0f;
    uint _S4 = id_0.x;
    packs_0[_S4].list_0[0U] = packs_0[_S1].list_0[0U];
    packs_0[_S4].list_0[1U] = 2.0f;
    packs_0[_S4].list_0[2U] = p_0;
    packs_0[_S4].pair_0 = p_1;
    packs_0[_S4].grid_0[0U] = _S2;
    packs_0[_S4].grid_0[1U] = float3(3.0f, 4.0f, 3.0f);
    packs_0[_S4].grid_0[2U] = _S3;
    result_0[int(0)] = 0.0f + 0.0f + 0.0f + 8.0f;
    shared_0[2L] = 1.0f;
    result_0[1L] = 0.0f + shared_0[2L];
    float _S5 = 0.0f + 0.0f;
    result_0[3L] = 5.0f;
    result_0[2L] = _S5 + (result_0[3L] + packs_0[3L].list_0[1L]);
}
