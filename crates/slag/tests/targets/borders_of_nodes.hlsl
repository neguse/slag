RWStructuredBuffer<float> results_0 : register(u0);

struct GlobalParams_0
{
    int2 k_0;
};

cbuffer globalParams_0 : register(b0)
{
    GlobalParams_0 globalParams_0;
}

struct Part_0
{
    row_major float2x3 pair_0[2L];
    column_major float2x3 turned_0;
    uint n_0;
};

struct Record_0
{
    row_major float2x3 one_0;
    row_major float2x3 rows_0[2L];
    column_major float2x3 columns_0[2L];
    Part_0 part_0;
};

[shader("node")][NodeLaunch("broadcasting")]
[NodeDispatchGrid(1, 1, 1)]
[NodeIsProgramEntry]
[numthreads(1, 1, 1)]
void takes(DispatchNodeInputRecord<Record_0> input_0, [NodeID("next", 0)] [MaxRecords(2)] NodeOutput<Record_0> next_0)
{
    results_0[int(0)] = input_0.Get().one_0[globalParams_0.k_0.x][globalParams_0.k_0.y];
    results_0[1L] = input_0.Get().rows_0[globalParams_0.k_0.y][globalParams_0.k_0.x].y;
    results_0[2L] = input_0.Get().columns_0[globalParams_0.k_0.y][globalParams_0.k_0.x].z;
    results_0[3L] = input_0.Get().part_0.pair_0[1L][globalParams_0.k_0.x][globalParams_0.k_0.y] + input_0.Get().part_0.turned_0[1L].x;
    int i_0 = globalParams_0.k_0.x;
    int j_0 = globalParams_0.k_0.y;
    float2x3 m_0[2L] = { input_0.Get().columns_0[0U], input_0.Get().columns_0[1U] };
    int i_1 = globalParams_0.k_0.x;
    int j_1 = globalParams_0.k_0.y;
    float2x3 _S1 = m_0[i_1];
    float2x3 _S2 = m_0[j_1];
    results_0[4L] = input_0.Get().rows_0[i_0][j_0].x + 10.0f * input_0.Get().rows_0[j_0][i_0].y + 100.0f * input_0.Get().rows_0[i_0][i_0].z + (_S1[j_1].x + 10.0f * _S2[i_1].y + 100.0f * _S1[i_1].z);
    float2x3 part_1 = input_0.Get().part_0.turned_0;
    uint part_2 = input_0.Get().part_0.n_0;
    float2x3 part_3[2L] = { input_0.Get().part_0.pair_0[0U], input_0.Get().part_0.pair_0[1U] };
    part_3[globalParams_0.k_0.x][int(0)].y = 7.0f;
    int i_2 = globalParams_0.k_0.x;
    int j_2 = globalParams_0.k_0.y;
    results_0[5L] = part_3[i_2][j_2].x + 10.0f * part_3[j_2][i_2].y + 100.0f * part_3[i_2][i_2].z;
    float2x3 list_0[2L] = { input_0.Get().columns_0[0U], input_0.Get().columns_0[1U] };
    list_0[globalParams_0.k_0.x][int(0)].y = 7.0f;
    int i_3 = globalParams_0.k_0.y;
    int j_3 = globalParams_0.k_0.x;
    int i_4 = globalParams_0.k_0.x;
    results_0[6L] = list_0[i_3][j_3].x + 10.0f * list_0[j_3][i_3].y + 100.0f * list_0[i_3][i_3].z + (input_0.Get().rows_0[i_4][1L].x + 10.0f * input_0.Get().rows_0[1L][i_4].y + 100.0f * input_0.Get().rows_0[i_4][i_4].z);
    GroupNodeOutputRecords<Record_0> records_0 = next_0.GetGroupNodeOutputRecords(2U);
    float2x3 _S3 = input_0.Get().rows_0[0U];
    float2x3 _S4 = input_0.Get().rows_0[1U];
    float2x3 _S5 = input_0.Get().columns_0[0U];
    float2x3 _S6 = input_0.Get().columns_0[1U];
    float2x3 _S7 = input_0.Get().part_0.pair_0[0U];
    float2x3 _S8 = input_0.Get().part_0.pair_0[1U];
    float2x3 _S9 = input_0.Get().part_0.turned_0;
    uint _S10 = input_0.Get().part_0.n_0;
    records_0.Get(0U).one_0 = input_0.Get().one_0;
    records_0.Get(0U).rows_0[0U] = _S3;
    records_0.Get(0U).rows_0[1U] = _S4;
    records_0.Get(0U).columns_0[0U] = _S5;
    records_0.Get(0U).columns_0[1U] = _S6;
    records_0.Get(0U).part_0.pair_0[0U] = _S7;
    records_0.Get(0U).part_0.pair_0[1U] = _S8;
    records_0.Get(0U).part_0.turned_0 = _S9;
    records_0.Get(0U).part_0.n_0 = _S10;
    records_0.Get(0U).one_0[globalParams_0.k_0.x].y = 3.0f;
    float2x3 _S11[2L] = list_0;
    records_0.Get(0U).rows_0[0U] = _S11[0U];
    records_0.Get(0U).rows_0[1U] = _S11[1U];
    records_0.Get(0U).columns_0[globalParams_0.k_0.y][1L] = float3(1.0f, 2.0f, 3.0f);
    records_0.Get(1U).one_0 = list_0[globalParams_0.k_0.x];
    float2x3 _S12 = input_0.Get().columns_0[1U];
    records_0.Get(1U).rows_0[0U] = input_0.Get().columns_0[0U];
    records_0.Get(1U).rows_0[1U] = _S12;
    float2x3 _S13[2L] = list_0;
    float2x3 _S14 = _S13[1U];
    records_0.Get(1U).columns_0[0U] = _S13[0U];
    records_0.Get(1U).columns_0[1U] = _S14;
    float2x3 _S15[2L] = part_3;
    records_0.Get(1U).part_0.pair_0[0U] = _S15[0U];
    records_0.Get(1U).part_0.pair_0[1U] = _S15[1U];
    records_0.Get(1U).part_0.turned_0 = part_1;
    records_0.Get(1U).part_0.n_0 = part_2;
    records_0.OutputComplete();
}
