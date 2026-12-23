// Every thread writes its own part of the same memory through parameters, so no function may copy the other parts.

struct Row
{
    float weight;
    float cells[64];
};

groupshared int ids[64];
groupshared Row row;
RWStructuredBuffer<Row> rows;
RWStructuredBuffer<float3> points;
RWStructuredBuffer<float> result;

[noinline]
void name(inout int all[64], int i)
{
    all[i] = i;
}

[noinline]
void fill(inout Row r, int i)
{
    r.cells[i] = i * 0.5;
}

[noinline]
void weigh(inout Row r, out float weight)
{
    r.weight *= 2;
    weight = r.weight;
}

[noinline]
void grow(inout float3 p)
{
    p *= 2;
}

[shader("compute")]
[numthreads(64, 1, 1)]
void spread(int i : SV_GroupIndex)
{
    name(ids, i);
    fill(row, i);
    GroupMemoryBarrierWithGroupSync();
    fill(rows[0], i);
    grow(points[i]);
    weigh(rows[i + 1], result[ids[i]]);
    result[i + 64] = row.cells[63 - i];
}
