struct Grid_0
{
    int cells_0[4L];
    float4 color_0;
};

static Grid_0 own_0;

groupshared Grid_0 shared_0;

struct Grid_1
{
    int cells_1[4L];
    float4 color_1;
};

RWStructuredBuffer<Grid_1> grids_0 : register(u0);

void add_0(inout int n_0)
{
    n_0 = int(uint(n_0) + 10U);
}

[shader("compute")]
[numthreads(4, 1, 1)]
void main(uint3 id_0 : SV_DispatchThreadID)
{
    uint _S1 = id_0.x;
    float4 g_0 = grids_0[_S1].color_1;
    int g_1 = grids_0[_S1].cells_1[2U];
    int g_2 = grids_0[_S1].cells_1[3U];
    int _S2 = grids_0[_S1].cells_1[0U];
    add_0(_S2);
    int g_3 = _S2;
    float4 g_4 = g_0;
    g_4.y = g_0.y * 2.0f;
    Grid_0 _S3 = { { g_3, 5L, g_1, g_2 }, g_4 };
    own_0 = _S3;
    own_0.cells_0[2L] = int(uint(own_0.cells_0[2L]) + uint(g_3));
    shared_0.cells_0[2L + int(id_0.x & 1U)] = own_0.cells_0[int(2U + id_0.y)];
    uint _S4 = id_0.x + 1U;
    grids_0[_S4].cells_1[int(0)] = int(uint(grids_0[_S4].cells_1[int(0)]) + uint(shared_0.cells_0[3L]));
    uint _S5 = id_0.x;
    Grid_0 _S6 = own_0;
    grids_0[_S5].cells_1[0U] = _S6.cells_0[0U];
    grids_0[_S5].cells_1[1U] = _S6.cells_0[1U];
    grids_0[_S5].cells_1[2U] = _S6.cells_0[2U];
    grids_0[_S5].cells_1[3U] = _S6.cells_0[3U];
    grids_0[_S5].color_1 = _S6.color_0;
}
