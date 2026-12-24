struct Shown_0
{
    float4 position_0 : SV_Position;
    row_major float2x3 rows_1 : ROWS;
    column_major float2x3 columns_1 : COLUMNS;
    column_major float3x2 several_0[2L] : SEVERAL;
    nointerpolation row_major int3x2 counts_0 : COUNTS;
};

struct Shown_1
{
    float4 position_1 : SV_Position;
    row_major float2x3 rows_2 : ROWS;
    column_major float2x3 columns_2 : COLUMNS;
    column_major float3x2 several_1[2L] : SEVERAL;
    nointerpolation row_major int3x2 counts_1 : COUNTS;
};

Shown_0 turn(row_major float3x2 rows_0 : PLACE, column_major float3x2 columns_0 : COLOR, uint id_0 : SV_VertexID)
{
    Shown_0 _S1 = { float4(rows_0[id_0 % 3U], columns_0[1L]), transpose(rows_0), transpose(columns_0), { columns_0, rows_0 }, int3x2(int2(1L, 2L), int2(3L, 4L), int2(5L, 6L)) };
    return _S1;
}

float4 show(Shown_1 v_0) : SV_Target
{
    float3x2 _S2 = v_0.several_1[1L];
    return float4(mul(v_0.columns_2, v_0.rows_2[1L]) + _S2[2L], v_0.columns_2[1L].z, float(v_0.counts_1[2L].y));
}
