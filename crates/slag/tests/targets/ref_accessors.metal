#include <metal_stdlib>
#include <metal_math>
#include <metal_texture>
using namespace metal;

struct Grid_0
{
    array<int, int(4)> cells_0;
    float4 color_0;
};

struct Grid_natural_0
{
    array<int, int(4)> cells_1;
    packed_float4 color_1;
};

template<typename T>
T copy_0(T from)
{
    return from;
}

void add_0(int thread* n_0)
{
    *n_0 = int(uint(*n_0) + 10U);
}

[[kernel]] void main_0(uint3 id_0 [[thread_position_in_grid]], Grid_natural_0 device* grids_0 [[buffer(0)]])
{
    Grid_0 own_0;
    threadgroup Grid_0 shared_0;
    uint _S2 = id_0.x;
    float4 g_0 = float4(grids_0[_S2].color_1);
    int g_1 = grids_0[_S2].cells_1[2U];
    int g_2 = grids_0[_S2].cells_1[3U];
    int _S3 = grids_0[_S2].cells_1[0U];
    add_0(&_S3);
    int g_3 = _S3;
    float4 g_4 = g_0;
    g_4.y = g_0.y * 2.0f;
    own_0 = Grid_0{ array<int, int(4)>{ g_3, int(5), g_1, g_2 }, g_4 };
    own_0.cells_0[int(2)] = int(uint(own_0.cells_0[int(2)]) + uint(g_3));
    shared_0.cells_0[int(2) + int(id_0.x & 1U)] = own_0.cells_0[int(2U + id_0.y)];
    uint _S4 = id_0.x + 1U;
    grids_0[_S4].cells_1[int(0)] = int(uint(grids_0[_S4].cells_1[int(0)]) + uint(shared_0.cells_0[int(3)]));
    uint _S5 = id_0.x;
    Grid_0 _S6 = copy_0(own_0);
    grids_0[_S5].cells_1[0U] = _S6.cells_0[0U];
    grids_0[_S5].cells_1[1U] = _S6.cells_0[1U];
    grids_0[_S5].cells_1[2U] = _S6.cells_0[2U];
    grids_0[_S5].cells_1[3U] = _S6.cells_0[3U];
    grids_0[_S5].color_1 = _S6.color_0;
}
