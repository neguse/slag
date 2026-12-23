// targets: spirv glsl dxil
// Vertices of a mesh that are written piece by piece.

struct Corner
{
    float4 place : SV_Position;
    float near : SV_ClipDistance0;
    float far[2] : SV_ClipDistance1;
    row_major float3x2 rows : ROWS;
    column_major float3x2 columns : COLUMNS;
};

[shader("mesh")]
[numthreads(3, 1, 1)]
[outputtopology("triangle")]
void build(uint i : SV_GroupIndex, out vertices Corner corners[3], out indices uint3 numbers[1])
{
    SetMeshOutputCounts(3, 1);
    corners[i].place = i;
    corners[i].near = 1;
    corners[i].far[i & 1] = 2;
    corners[i].far[1] = 3;
    corners[i].rows[0] = float2(3, 4);
    corners[i].rows[1].y = 5;
    corners[i].rows[2].yx = float2(6, 7);
    corners[i].columns[0] = float2(3, 4);
    corners[i].columns[1].y = 5;
    corners[i].columns[2].yx = float2(6, 7);
    numbers[0] = uint3(0, 1, 2);
}
