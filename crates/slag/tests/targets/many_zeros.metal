#include <metal_stdlib>
#include <metal_math>
#include <metal_texture>
using namespace metal;

struct Table_0
{
    array<float, int(5000)> data_0;
};

struct List_0
{
    array<uint, int(40000)> data_1;
};

struct Cell_0
{
    uint count_0;
    float3 sum_0;
};

struct List_1
{
    array<array<Cell_0, int(64)>, int(32)> data_2;
};

__attribute__((noinline))
Table_0 empty_0()
{
    return Table_0{};
}

[[kernel]] void main_0(uint3 id_0 [[thread_position_in_grid]], float device* result_0 [[buffer(0)]])
{
    List_0 seen_0 = List_0{ array<uint, int(40000)>{} };
    List_1 cells_0 = List_1{ array<array<Cell_0, int(64)>, int(32)>{} };
    uint _S2 = id_0.x;
    seen_0.data_1[_S2] = seen_0.data_1[_S2] + 1U;
    uint _S3 = id_0.x;
    uint _S4 = id_0.y;
    cells_0.data_2[_S3][_S4].count_0 = cells_0.data_2[_S3][_S4].count_0 + seen_0.data_1[id_0.z];
    Table_0 t_0 = empty_0();
    t_0.data_0[id_0.x] = 1.0f;
    result_0[int(0)] = float(cells_0.data_2[id_0.y][id_0.x].count_0) + cells_0.data_2[id_0.z][id_0.x].sum_0.y + t_0.data_0[id_0.y];
}
