// Matrices on their way between stages.
// Each row takes one place, or each column when these are what lies together in memory.

struct Shown
{
    float4 position : SV_Position;
    row_major float2x3 rows : ROWS;
    column_major float2x3 columns : COLUMNS;
    column_major float3x2 several[2] : SEVERAL;
    nointerpolation row_major int3x2 counts : COUNTS;
}

[shader("vertex")]
Shown turn(row_major float3x2 rows : PLACE, column_major float3x2 columns : COLOR, uint id : SV_VertexID)
{
    Shown v;
    v.position = float4(rows[id % 3], columns[1]);
    v.rows = transpose(rows);
    v.columns = transpose(columns);
    v.several[0] = columns;
    v.several[1] = rows;
    v.counts = int3x2(1, 2, 3, 4, 5, 6);
    return v;
}

[shader("fragment")]
float4 show(Shown v) : SV_Target
{
    float2 sum = mul(v.columns, v.rows[1]) + v.several[1][2];
    return float4(sum, v.columns[1].z, v.counts[2].y);
}
