#include <metal_stdlib>
#include <metal_math>
#include <metal_texture>
using namespace metal;

struct List_0
{
    array<array<int, int(3)>, int(2)> data_0;
};

struct List_1
{
    array<int, int(3)> data_1;
};

struct Pair_0
{
    int a_0;
    int b_0;
};

template<typename T>
T copy_0(T from)
{
    return from;
}

__attribute__((noinline))
void change_0(List_0 thread* rows_0, int x_0, int device* numbers_0)
{
    rows_0->data_0[x_0 & int(1)][x_0 % int(3)] = numbers_0[x_0 & int(7)];
}

__attribute__((noinline))
int one_0(int x_1, int device* numbers_0)
{
    return int(uint(x_1) * uint(numbers_0[x_1 & int(7)]));
}

__attribute__((noinline))
List_1 many_0(int x_2, int device* numbers_0)
{
    return List_1{ array<int, int(3)>{ x_2, numbers_0[int(0)], numbers_0[x_2 & int(7)] } };
}

__attribute__((noinline))
int table_0(const List_0 thread& rows_1, int x_3, int device* numbers_0)
{
    return int(uint(rows_1.data_0[x_3 & int(1)][x_3 % int(3)]) + uint(numbers_0[x_3 & int(7)]));
}

__attribute__((noinline))
int pair_0(const Pair_0 thread& p_0, int device* numbers_0)
{
    return int(uint(p_0.a_0) + uint(numbers_0[p_0.b_0 & int(7)]));
}

[[kernel]] void main_0(uint3 id_0 [[thread_position_in_grid]], int device* numbers_0 [[buffer(0)]])
{
    int x_4 = int(id_0.x);
    List_0 rows_2;
    int i_0 = int(0);
    for(;;)
    {
        if(!(i_0 < int(6)))
        {
            break;
        }
        rows_2.data_0[i_0 / int(3)][i_0 % int(3)] = numbers_0[i_0];
        i_0 = i_0 + int(1);
    }
    change_0(&rows_2, x_4, numbers_0);
    numbers_0[x_4] = int(uint(one_0(x_4, numbers_0)) + uint(many_0(x_4, numbers_0).data_1[id_0.y % 3U]) + uint(table_0(copy_0(rows_2), x_4, numbers_0)) + uint(pair_0(Pair_0{ x_4, int(id_0.y) }, numbers_0)));
}
