// targets: spirv metal glsl
// Arrays of pointers of which a function sets one. The others are constants that stand beside it.

struct Table
{
    int* rows[2][3];
    int count;
};

ConstantBuffer<Table> table;
RWStructuredBuffer<int> result;

[noinline]
Table one_row(int* row, int count)
{
    Table t;
    t.rows[0][1] = row;
    t.count = count;
    return t;
}

[noinline]
Table none()
{
    return { { { nullptr, nullptr, nullptr }, { nullptr, nullptr, nullptr } }, 0 };
}

[shader("compute")]
[numthreads(1, 1, 1)]
void compute_main(uint3 id : SV_DispatchThreadID)
{
    Table t = id.x == 0 ? one_row(table.rows[0][0], table.count) : none();
    int* p = t.rows[id.y][id.z];
    result[id.x] = (p == nullptr ? 0 : *p) + t.count;
}
