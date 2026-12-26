// Arrays of data that a setting has made empty take no room in memory, and an element that is chosen when the shader runs is a variable of its own that nobody sees.

static const int COUNT = 0;

struct Row
{
    float4 head;
    float data[COUNT];
    row_major float4x4 all[COUNT];
    float last;
};

cbuffer Given
{
    row_major float4x4 turns[COUNT];
    float factor;
    Row row;
};
RWStructuredBuffer<Row> rows;
RWStructuredBuffer<float> result;
groupshared float kept[COUNT];

[shader("compute")]
[numthreads(1, 1, 1)]
void compute(uint3 id : SV_DispatchThreadID)
{
    float sum = factor + row.last;
    sum += turns[id.x][0][1] + row.data[id.y];
    rows[id.x].data[id.y] = sum;
    rows[id.x].last = row.data[id.z] + rows[1].all[id.x][1][1];
    kept[id.x] = sum;
    result[0] = sum + rows[id.y].last;
}
