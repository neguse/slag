#include <metal_stdlib>
#include <metal_math>
#include <metal_texture>
using namespace metal;

struct List_0
{
    array<int, int(5000)> numbers_0;
    int count_0;
};

constant array<List_0, int(2)> lists_0 = array<List_0, int(2)>{ List_0{ array<int, int(5000)>{}, int(8) }, List_0{ array<int, int(5000)>{}, int(9) } };

struct List_1
{
    array<int, int(5000)> data_0;
};

template<typename T>
T copy_0(T from)
{
    return from;
}

[[kernel]] void main_0(uint3 id_0 [[thread_position_in_grid]], int device* result_0 [[buffer(0)]])
{
    List_0 changed_0 = List_0{ array<int, int(5000)>{}, int(7) };
    changed_0.numbers_0[id_0.x] = int(1);
    result_0[int(0)] = int(uint(changed_0.numbers_0[id_0.y]) + uint(changed_0.count_0));
    uint _S2 = id_0.x;
    List_1 list_0 = List_1{ copy_0(lists_0[_S2].numbers_0) };
    int list_1 = lists_0[_S2].count_0;
    list_0.data_0[id_0.x] = int(1);
    result_0[int(1)] = int(uint(list_0.data_0[id_0.y]) + uint(list_1));
    List_1 list_2 = List_1{ array<int, int(5000)>{} };
    list_2.data_0[id_0.x] = int(1);
    result_0[int(2)] = int(uint(list_2.data_0[id_0.y]) + 10U);
}
