struct Held_0
{
    float3 rows_0[2L];
    float2 columns_0[3L];
    int3 counts_0[2L];
    int2 more_0[3L];
};

RWStructuredBuffer<Held_0> held_0 : register(u0);

void add_to_0(inout float2x3 sum_0, float2x3 more_1)
{
    sum_0 = sum_0 + more_1;
}

[shader("compute")]
[numthreads(1, 1, 1)]
void calculate(uint3 id_0 : SV_DispatchThreadID)
{
    uint _S1 = id_0.x;
    float2x3 h_0 = float2x3(held_0[_S1].rows_0[0U], held_0[_S1].rows_0[1U]);
    float2x3 h_1 = transpose(float3x2(held_0[_S1].columns_0[0U], held_0[_S1].columns_0[1U], held_0[_S1].columns_0[2U]));
    int2x3 h_2 = int2x3(held_0[_S1].counts_0[0U], held_0[_S1].counts_0[1U]);
    int2x3 h_3 = transpose(int3x2(held_0[_S1].more_0[0U], held_0[_S1].more_0[1U], held_0[_S1].more_0[2U]));
    float2x3 sum_1 = h_0 + h_1;
    float2x3 _S2 = h_0;
    sum_1 = sum_1 - h_1 * _S2;
    add_to_0(sum_1, h_1);
    float2x3 h_4;
    if(id_0.y == 0U)
    {
        h_4 = h_1;
    }
    else
    {
        h_4 = sum_1;
    }
    int2x3 h_5 = h_2 + h_3;
    bool2x3 _S3 = h_3 < h_5;
    int3 _S4 = h_5[0U];
    int3 _S5 = h_5[1U];
    int2x3 h_6 = int2x3(select(_S3[0U], h_3[0U], _S4), select(_S3[1U], h_3[1U], _S5));
    float2x3 list_0[2L] = { h_4, _S2 };
    uint _S6 = id_0.z % 2U;
    list_0[_S6] = list_0[_S6] - sum_1;
    float2x3 _S7 = list_0[int(0)] + float2x3(h_5);
    uint _S8 = id_0.x;
    held_0[_S8].rows_0[0U] = _S7[0U];
    held_0[_S8].rows_0[1U] = _S7[1U];
    float3x2 _S9 = transpose(h_4);
    held_0[_S8].columns_0[0U] = _S9[0U];
    held_0[_S8].columns_0[1U] = _S9[1U];
    held_0[_S8].columns_0[2U] = _S9[2U];
    held_0[_S8].counts_0[0U] = _S4;
    held_0[_S8].counts_0[1U] = _S5;
    int3x2 _S10 = transpose(h_6);
    held_0[_S8].more_0[0U] = _S10[0U];
    held_0[_S8].more_0[1U] = _S10[1U];
    held_0[_S8].more_0[2U] = _S10[2U];
}
