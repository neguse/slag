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
    float2x3 pair_0[2L];
    float2x3 turned_0;
    float n_0;
};

struct Vertex_0
{
    float4 at_0;
    float2x3 one_0;
    float2x3 rows_0[2L];
    float2x3 columns_0[2L];
    Part_0 part_0;
};

struct Vertex_1
{
    float4 at_1 : SV_Position;
    row_major float2x3 one_1 : ONE;
    row_major float2x3 rows_1[2L] : ROWS;
    column_major float2x3 columns_1[2L] : COLUMNS;
    row_major float2x3 part_pair_0[2L] : PART;
    column_major float2x3 part_turned_0 : PART4;
    float part_n_0 : PART7;
};

struct Vertex_2
{
    float4 at_2 : SV_Position;
    row_major float2x3 one_2 : ONE;
    row_major float2x3 rows_2[2L] : ROWS;
    column_major float2x3 columns_2[2L] : COLUMNS;
    row_major float2x3 part_pair_1[2L] : PART;
    column_major float2x3 part_turned_1 : PART4;
    float part_n_1 : PART7;
};

struct Vertex_3
{
    float4 at_3 : SV_Position;
    row_major float2x3 one_3 : ONE;
    row_major float2x3 rows_3[2L] : ROWS;
    column_major float2x3 columns_3[2L] : COLUMNS;
    row_major float2x3 part_pair_2[2L] : PART;
    column_major float2x3 part_turned_2 : PART4;
    float part_n_2 : PART7;
};

struct Vertex_4
{
    float4 at_4 : SV_Position;
    row_major float2x3 one_4 : ONE;
    row_major float2x3 rows_4[2L] : ROWS;
    column_major float2x3 columns_4[2L] : COLUMNS;
    row_major float2x3 part_pair_3[2L] : PART;
    column_major float2x3 part_turned_3 : PART4;
    float part_n_3 : PART7;
};

struct Patch_0
{
    float edges_0[3L] : SV_TessFactor;
    float inside_0 : SV_InsideTessFactor;
    row_major float2x3 turns_0[2L] : TURNS;
};

static const float _S21[3L] = { 1.0f, 2.0f, 3.0f };

struct Patch_1
{
    float edges_1[3L] : SV_TessFactor;
    float inside_1 : SV_InsideTessFactor;
    row_major float2x3 turns_1[2L] : TURNS;
};

struct Vertex_5
{
    float4 at_6 : SV_Position;
    row_major float2x3 one_5 : ONE;
    row_major float2x3 rows_5[2L] : ROWS;
    column_major float2x3 columns_5[2L] : COLUMNS;
    row_major float2x3 part_pair_4[2L] : PART;
    column_major float2x3 part_turned_4 : PART4;
    float part_n_4 : PART7;
};

void change_0(inout Vertex_0 v_0)
{
    v_0.one_0[globalParams_0.k_0.x].y = 3.0f;
    v_0.rows_0[globalParams_0.k_0.y][int(0)] = float3(1.0f, 2.0f, 3.0f);
    int _S1 = globalParams_0.k_0.y;
    int _S2 = globalParams_0.k_0.x;
    v_0.columns_0[_S1][_S2].z = v_0.columns_0[_S1][_S2].z + 1.0f;
    int _S3 = globalParams_0.k_0.x;
    v_0.part_0.pair_0[1L][_S3].z = v_0.part_0.pair_0[1L][_S3].z * 2.0f;
    v_0.part_0.turned_0 = v_0.columns_0[globalParams_0.k_0.x];
}

Vertex_1 vertices(row_major float2x3 a_0[2L] : A, float n_1 : N)
{
    float2x3 a_1[2L] = { a_0[0U], a_0[1U] };
    Vertex_0 v_1 = (Vertex_0)0;
    v_1.at_0 = (float4)n_1;
    v_1.one_0 = a_0[1L];
    v_1.rows_0 = a_1;
    float2x3 _S4[2L] = { a_0[0U], a_0[1U] };
    v_1.columns_0 = _S4;
    v_1.part_0.pair_0 = a_1;
    v_1.part_0.n_0 = n_1;
    change_0(v_1);
    Vertex_0 _S5 = v_1;
    Vertex_1 _S6 = { _S5.at_0, _S5.one_0, { _S5.rows_0[0U], _S5.rows_0[1U] }, { _S5.columns_0[0U], _S5.columns_0[1U] }, { _S5.part_0.pair_0[0U], _S5.part_0.pair_0[1U] }, _S5.part_0.turned_0, _S5.part_0.n_0 };
    return _S6;
}

[shader("geometry")]
[maxvertexcount(4)]
void copies(line Vertex_2 v_2[2L], inout LineStream<Vertex_2> to_0)
{
    Vertex_2 _S7 = v_2[globalParams_0.k_0.y];
    Vertex_0 own_0 = { _S7.at_2, _S7.one_2, { _S7.rows_2[0U], _S7.rows_2[1U] }, { _S7.columns_2[0U], _S7.columns_2[1U] }, { { _S7.part_pair_1[0U], _S7.part_pair_1[1U] }, _S7.part_turned_1, _S7.part_n_1 } };
    change_0(own_0);
    Vertex_0 _S8 = own_0;
    Vertex_2 _S9 = { _S8.at_0, _S8.one_0, { _S8.rows_0[0U], _S8.rows_0[1U] }, { _S8.columns_0[0U], _S8.columns_0[1U] }, { _S8.part_0.pair_0[0U], _S8.part_0.pair_0[1U] }, _S8.part_0.turned_0, _S8.part_0.n_0 };
    to_0.Append(_S9);
    Vertex_2 _S10 = v_2[int(0)];
    float2x3 other_0[2L] = { _S10.rows_2[0U], _S10.rows_2[1U] };
    other_0[globalParams_0.k_0.x] = v_2[1L].columns_2[globalParams_0.k_0.y];
    float2x3 _S11[2L] = other_0;
    float2x3 _S12[2L] = other_0;
    Vertex_2 _S13 = { _S10.at_2, _S10.one_2, { _S12[0U], _S12[1U] }, { _S11[0U], _S11[1U] }, _S10.part_pair_1, _S10.part_turned_1, _S10.part_n_1 };
    to_0.Append(_S13);
    to_0.RestartStrip();
    to_0.Append(v_2[globalParams_0.k_0.x]);
}

float4 colors(Vertex_3 v_3) : SV_Target
{
    float2x3 list_0[2L] = { v_3.columns_3[0U], v_3.columns_3[1U] };
    list_0[globalParams_0.k_0.x][int(0)].y = 7.0f;
    float2x3 _S14 = v_3.rows_3[globalParams_0.k_0.x];
    float2x3 _S15 = v_3.columns_3[globalParams_0.k_0.y];
    float2x3 _S16 = v_3.part_pair_2[globalParams_0.k_0.y];
    float2x3 _S17 = v_3.part_pair_2[globalParams_0.k_0.x];
    float2x3 _S18 = v_3.rows_3[1L];
    return float4(v_3.one_3[int(0)].y + 10.0f * _S14[globalParams_0.k_0.y].z + 100.0f * _S15[globalParams_0.k_0.x].y + 1000.0f * (_S16[1L].x + v_3.part_turned_2[globalParams_0.k_0.x].z) + v_3.part_n_2, list_0[globalParams_0.k_0.y][1L][globalParams_0.k_0.x], _S17[globalParams_0.k_0.y].y, _S18[globalParams_0.k_0.x].z);
}

Patch_0 factors_0(InputPatch<Vertex_4, 3> p_0)
{
    Vertex_4 _S19 = p_0[globalParams_0.k_0.x];
    float2x3 r_0[2L] = { _S19.columns_4[0U], _S19.columns_4[1U] };
    r_0[globalParams_0.k_0.y][1L].x = 5.0f;
    float2x3 _S20[2L] = r_0;
    Patch_0 _S22 = { _S21, 1.0f, { _S20[0U], _S20[1U] } };
    return _S22;
}

[shader("hull")]
[domain("tri")]
[partitioning("integer")]
[outputcontrolpoints(3)]
[patchconstantfunc("factors_0")]
[outputtopology("triangle_cw")]
Vertex_4 points(InputPatch<Vertex_4, 3> p_1, uint i_0 : SV_OutputControlPointID)
{
    Vertex_4 _S23 = p_1[i_0];
    Vertex_0 v_4 = { _S23.at_4, _S23.one_4, { _S23.rows_4[0U], _S23.rows_4[1U] }, { _S23.columns_4[0U], _S23.columns_4[1U] }, { { _S23.part_pair_3[0U], _S23.part_pair_3[1U] }, _S23.part_turned_3, _S23.part_n_3 } };
    change_0(v_4);
    Vertex_0 _S24 = v_4;
    Vertex_4 _S25 = { _S24.at_0, _S24.one_0, { _S24.rows_0[0U], _S24.rows_0[1U] }, { _S24.columns_0[0U], _S24.columns_0[1U] }, { _S24.part_0.pair_0[0U], _S24.part_0.pair_0[1U] }, _S24.part_0.turned_0, _S24.part_0.n_0 };
    return _S25;
}

[shader("domain")]
[domain("tri")]
Vertex_5 surface(Patch_1 c_0, float3 at_5 : SV_DomainLocation, OutputPatch<Vertex_5, 3> p_2)
{
    float2x3 _S26[2L] = { c_0.turns_1[0U], c_0.turns_1[1U] };
    Vertex_5 _S27 = p_2[globalParams_0.k_0.x];
    Vertex_0 v_5 = { _S27.at_6, _S27.one_5, { _S27.rows_5[0U], _S27.rows_5[1U] }, { _S27.columns_5[0U], _S27.columns_5[1U] }, { { _S27.part_pair_4[0U], _S27.part_pair_4[1U] }, _S27.part_turned_4, _S27.part_n_4 } };
    v_5.rows_0 = _S26;
    v_5.columns_0[globalParams_0.k_0.y] = p_2[1L].rows_5[globalParams_0.k_0.x];
    change_0(v_5);
    Vertex_0 _S28 = v_5;
    Vertex_5 _S29 = { _S28.at_0, _S28.one_0, { _S28.rows_0[0U], _S28.rows_0[1U] }, { _S28.columns_0[0U], _S28.columns_0[1U] }, { _S28.part_0.pair_0[0U], _S28.part_0.pair_0[1U] }, _S28.part_0.turned_0, _S28.part_0.n_0 };
    return _S29;
}
