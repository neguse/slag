groupshared int ids_0[64L];

struct Row_0
{
    float weight_0;
    float cells_0[64L];
};

groupshared Row_0 row_0;

struct Row_1
{
    float weight_1;
    float cells_1[64L];
};

RWStructuredBuffer<Row_1> rows_0 : register(u0);

RWStructuredBuffer<float3> points_0 : register(u1);

RWStructuredBuffer<float> result_0 : register(u2);

[shader("compute")]
[numthreads(64, 1, 1)]
void spread(uint i_0 : SV_GroupIndex)
{
    int i_1 = int(i_0);
    ids_0[i_1] = i_1;
    float _S1 = float(i_1) * 0.5f;
    row_0.cells_0[i_1] = _S1;
    GroupMemoryBarrierWithGroupSync();
    rows_0[int(0)].cells_1[i_1] = _S1;
    points_0[i_1] = points_0[i_1] * 2.0f;
    int _S2 = int(uint(i_1) + 1U);
    int _S3 = ids_0[i_1];
    rows_0[_S2].weight_1 = rows_0[_S2].weight_1 * 2.0f;
    result_0[_S3] = rows_0[_S2].weight_1;
    result_0[int(uint(i_1) + 64U)] = row_0.cells_0[int(63U - uint(i_1))];
}
