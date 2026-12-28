static uint seen_0[40000L] = (uint[40000L])0;

struct Cell_0
{
    uint count_0;
    float3 sum_0;
};

static Cell_0 cells_0[32L][64L] = (Cell_0[32L][64L])0;

RWStructuredBuffer<float> result_0 : register(u0);

struct Table_0
{
    float data_0[5000L];
};

Table_0 empty_0()
{
    return (Table_0)0;
}

[shader("compute")]
[numthreads(1, 1, 1)]
void main(uint3 id_0 : SV_DispatchThreadID)
{
    uint _S1 = id_0.x;
    seen_0[_S1] = seen_0[_S1] + 1U;
    uint _S2 = id_0.x;
    uint _S3 = id_0.y;
    cells_0[_S2][_S3].count_0 = cells_0[_S2][_S3].count_0 + seen_0[id_0.z];
    Table_0 t_0 = empty_0();
    t_0.data_0[id_0.x] = 1.0f;
    result_0[int(0)] = float(cells_0[id_0.y][id_0.x].count_0) + cells_0[id_0.z][id_0.x].sum_0.y + t_0.data_0[id_0.y];
}
