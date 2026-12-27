#version 450

struct Grid_0
{
    int cells_0[4];
    vec4 color_0;
};

Grid_0 own_0;

shared Grid_0 shared_0;

struct Grid_1
{
    int cells_1[4];
    vec4 color_1;
};

layout(std430, binding = 0) buffer StructuredBuffer_Grid_t_0
{
    Grid_1 _data[];
} grids_0;

void add_0(inout int n_0)
{
    n_0 = int(uint(n_0) + 10U);
}

layout(local_size_x = 4, local_size_y = 1, local_size_z = 1) in;
void main()
{
    uint _S1 = gl_GlobalInvocationID.x;
    vec4 g_0 = grids_0._data[_S1].color_1;
    int g_1 = grids_0._data[_S1].cells_1[2U];
    int g_2 = grids_0._data[_S1].cells_1[3U];
    int _S2 = grids_0._data[_S1].cells_1[0U];
    add_0(_S2);
    int g_3 = _S2;
    vec4 g_4 = g_0;
    g_4.y = g_0.y * 2.0;
    own_0 = Grid_0(int[4](g_3, 5, g_1, g_2), g_4);
    own_0.cells_0[2] = int(uint(own_0.cells_0[2]) + uint(g_3));
    shared_0.cells_0[2 + int(gl_GlobalInvocationID.x & 1U)] = own_0.cells_0[int(2U + gl_GlobalInvocationID.y)];
    uint _S3 = gl_GlobalInvocationID.x + 1U;
    grids_0._data[_S3].cells_1[0] = int(uint(grids_0._data[_S3].cells_1[0]) + uint(shared_0.cells_0[3]));
    uint _S4 = gl_GlobalInvocationID.x;
    Grid_0 _S5 = own_0;
    grids_0._data[_S4].cells_1[0U] = _S5.cells_0[0U];
    grids_0._data[_S4].cells_1[1U] = _S5.cells_0[1U];
    grids_0._data[_S4].cells_1[2U] = _S5.cells_0[2U];
    grids_0._data[_S4].cells_1[3U] = _S5.cells_0[3U];
    grids_0._data[_S4].color_1 = _S5.color_0;
}
