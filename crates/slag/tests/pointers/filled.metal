#include <metal_stdlib>
#include <metal_math>
#include <metal_texture>
using namespace metal;

struct Table_0
{
    array<array<int device*, int(3)>, int(2)> rows_0;
    int count_0;
};

struct Table_1
{
    array<array<int device*, int(3)>, int(2)> rows_1;
    int count_2;
};

template<typename T>
T copy_0(T from)
{
    return from;
}

__attribute__((noinline))
Table_0 none_0()
{
    return Table_0{ array<array<int device*, int(3)>, int(2)>{ array<int device*, int(3)>{ ((int device*)0), ((int device*)0), ((int device*)0) }, array<int device*, int(3)>{ ((int device*)0), ((int device*)0), ((int device*)0) } }, int(0) };
}

__attribute__((noinline))
Table_0 one_row_0(int device* row_0, int count_1)
{
    return Table_0{ array<array<int device*, int(3)>, int(2)>{ array<int device*, int(3)>{ ((int device*)0), row_0, ((int device*)0) }, array<int device*, int(3)>{} }, count_1 };
}

[[kernel]] void compute_main(uint3 id_0 [[thread_position_in_grid]], Table_1 constant* table_0 [[buffer(0)]], int device* result_0 [[buffer(1)]])
{
    Table_0 t_0;
    if(id_0.x == 0U)
    {
        t_0 = one_row_0(table_0->rows_1[int(0)][int(0)], table_0->count_2);
    }
    else
    {
        t_0 = none_0();
    }
    array<int device*, int(3)> _S2 = copy_0(t_0.rows_0[id_0.y]);
    int device* p_0 = _S2[id_0.z];
    uint _S3 = id_0.x;
    int _S4;
    if(ulong(p_0) == 0ULL)
    {
        _S4 = int(0);
    }
    else
    {
        _S4 = *p_0;
    }
    result_0[_S3] = _S4 + t_0.count_0;
}
