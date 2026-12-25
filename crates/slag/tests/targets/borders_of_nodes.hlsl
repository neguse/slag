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

float sum_0(float2x3 m_0[2L], int i_0, int j_0)
{
    float2x3 _S1 = m_0[i_0];
    float2x3 _S2 = m_0[j_0];
    return _S1[j_0].x + 10.0f * _S2[i_0].y + 100.0f * _S1[i_0].z;
}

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
    float2x3 _S3[2L] = { input_0.Get().rows_0[0U], input_0.Get().rows_0[1U] };
    float2x3 _S4[2L] = { input_0.Get().columns_0[0U], input_0.Get().columns_0[1U] };
    results_0[4L] = sum_0(_S3, globalParams_0.k_0.x, globalParams_0.k_0.y) + sum_0(_S4, globalParams_0.k_0.x, globalParams_0.k_0.y);
    float2x3 part_1 = input_0.Get().part_0.turned_0;
    uint part_2 = input_0.Get().part_0.n_0;
    float2x3 part_3[2L] = { input_0.Get().part_0.pair_0[0U], input_0.Get().part_0.pair_0[1U] };
    part_3[globalParams_0.k_0.x][int(0)].y = 7.0f;
    results_0[5L] = sum_0(part_3, globalParams_0.k_0.x, globalParams_0.k_0.y);
    float2x3 list_0[2L] = { input_0.Get().columns_0[0U], input_0.Get().columns_0[1U] };
    list_0[globalParams_0.k_0.x][int(0)].y = 7.0f;
    float2x3 _S5[2L] = { input_0.Get().rows_0[0U], input_0.Get().rows_0[1U] };
    results_0[6L] = sum_0(list_0, globalParams_0.k_0.y, globalParams_0.k_0.x) + sum_0(_S5, globalParams_0.k_0.x, 1L);
    GroupNodeOutputRecords<Record_0> records_0 = next_0.GetGroupNodeOutputRecords(2U);
    float2x3 _S6 = input_0.Get().rows_0[0U];
    float2x3 _S7 = input_0.Get().rows_0[1U];
    float2x3 _S8 = input_0.Get().columns_0[0U];
    float2x3 _S9 = input_0.Get().columns_0[1U];
    float2x3 _S10 = input_0.Get().part_0.pair_0[0U];
    float2x3 _S11 = input_0.Get().part_0.pair_0[1U];
    float2x3 _S12 = input_0.Get().part_0.turned_0;
    uint _S13 = input_0.Get().part_0.n_0;
    records_0.Get(0U).one_0 = input_0.Get().one_0;
    records_0.Get(0U).rows_0[0U] = _S6;
    records_0.Get(0U).rows_0[1U] = _S7;
    records_0.Get(0U).columns_0[0U] = _S8;
    records_0.Get(0U).columns_0[1U] = _S9;
    records_0.Get(0U).part_0.pair_0[0U] = _S10;
    records_0.Get(0U).part_0.pair_0[1U] = _S11;
    records_0.Get(0U).part_0.turned_0 = _S12;
    records_0.Get(0U).part_0.n_0 = _S13;
    records_0.Get(0U).one_0[globalParams_0.k_0.x].y = 3.0f;
    float2x3 _S14[2L] = list_0;
    records_0.Get(0U).rows_0[0U] = _S14[0U];
    records_0.Get(0U).rows_0[1U] = _S14[1U];
    records_0.Get(0U).columns_0[globalParams_0.k_0.y][1L] = float3(1.0f, 2.0f, 3.0f);
    records_0.Get(1U).one_0 = list_0[globalParams_0.k_0.x];
    float2x3 _S15 = input_0.Get().columns_0[1U];
    records_0.Get(1U).rows_0[0U] = input_0.Get().columns_0[0U];
    records_0.Get(1U).rows_0[1U] = _S15;
    float2x3 _S16[2L] = list_0;
    float2x3 _S17 = _S16[1U];
    records_0.Get(1U).columns_0[0U] = _S16[0U];
    records_0.Get(1U).columns_0[1U] = _S17;
    float2x3 _S18[2L] = part_3;
    records_0.Get(1U).part_0.pair_0[0U] = _S18[0U];
    records_0.Get(1U).part_0.pair_0[1U] = _S18[1U];
    records_0.Get(1U).part_0.turned_0 = part_1;
    records_0.Get(1U).part_0.n_0 = part_2;
    records_0.OutputComplete();
}
