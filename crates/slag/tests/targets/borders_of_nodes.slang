// targets: hlsl-6.8 dxil-6.8
// Matrices in both orders in the records of a work graph.
import experimental.workgraph;

struct Part
{
    float2x3 pair[2];
    column_major float2x3 turned;
    uint n;
};
struct Record
{
    float2x3 one;
    row_major float2x3 rows[2];
    column_major float2x3 columns[2];
    Part part;
};

uniform int2 k;
RWStructuredBuffer<float> results;

float sum(float2x3 m[2], int i, int j)
{
    return m[i][j][0] + 10 * m[j][i][1] + 100 * m[i][i][2];
}

[shader("node")]
[NodeLaunch("broadcasting")]
[NodeIsProgramEntry]
[NodeDispatchGrid(1, 1, 1)]
[numthreads(1, 1, 1)]
void takes(DispatchNodeInputRecord<Record> input, [MaxRecords(2)] NodeOutput<Record> next)
{
    // Single numbers and rows.
    results[0] = input.Get().one[k.x][k.y];
    results[1] = input.Get().rows[k.y][k.x].y;
    results[2] = input.Get().columns[k.y][k.x].z;
    float3 row = input.Get().part.pair[1][k.x];
    results[3] = row[k.y] + input.Get().part.turned[1].x;
    // Copies of all, of a part and of an array.
    Record all = input.Get();
    results[4] = sum(all.rows, k.x, k.y) + sum(all.columns, k.x, k.y);
    Part part = input.Get().part;
    part.pair[k.x][0][1] = 7;
    results[5] = sum(part.pair, k.x, k.y);
    float2x3 list[2] = input.Get().columns;
    list[k.x][0][1] = 7;
    results[6] = sum(list, k.y, k.x) + sum(input.Get().rows, k.x, 1);

    let records = next.GetGroupNodeOutputRecords(2);
    records[0] = input.Get();
    records[0].one[k.x][1] = 3;
    records[0].rows = list;
    records[0].columns[k.y][1] = float3(1, 2, 3);
    records[1].one = list[k.x];
    records[1].rows = input.Get().columns;
    records[1].columns = list;
    records[1].part = part;
    records.OutputComplete();
}
