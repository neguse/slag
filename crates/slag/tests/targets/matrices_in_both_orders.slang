// Matrices that lie in memory row by row and column by column meet in one calculation.

struct Held
{
    row_major float2x3 rows;
    column_major float2x3 columns;
    row_major int2x3 counts;
    column_major int2x3 more;
}

RWStructuredBuffer<Held> held;

void add_to(inout row_major float2x3 sum, column_major float2x3 more) { sum += more; }

[shader("compute")]
[numthreads(1, 1, 1)]
void calculate(uint3 id : SV_DispatchThreadID)
{
    Held h = held[id.x];
    row_major float2x3 sum = h.rows + h.columns;
    sum -= h.columns * h.rows;
    add_to(sum, h.columns);
    h.columns = id.y == 0 ? h.columns : sum;
    h.counts += h.more;
    h.more = select(h.more < h.counts, h.more, h.counts);
    column_major float2x3 list[2] = { h.columns, h.rows };
    list[id.z % 2] -= sum;
    h.rows = list[0] + h.counts;
    held[id.x] = h;
}
