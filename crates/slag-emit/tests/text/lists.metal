#include <metal_stdlib>
#include <metal_math>
#include <metal_texture>
using namespace metal;

constant array<int, int(4)> table_0 = array<int, int(4)>{ int(9), int(8), int(7), int(6) };

template<typename T>
T copy_0(T from)
{
    return from;
}

constant array<int, int(4)> _S1 = array<int, int(4)>{ int(1), int(2), int(3), int(4) };

constant array<int, int(4)> _S2 = array<int, int(4)>{ int(4), int(3), int(2), int(1) };

constant array<int, int(4)> _S3 = array<int, int(4)>{ int(5), int(6), int(7), int(8) };

struct Pair_0
{
    half small_0;
    array<int, int(3)> all_0;
};

constant array<int, int(3)> _S4 = array<int, int(3)>{ int(5), int(6), int(7) };

constant array<int, int(3)> _S7 = array<int, int(3)>{ int(1), int(2), int(3) };

__attribute__((noinline))
int chosen_0(bool first_0, uint k_0)
{
    array<int, int(4)> list_0;
    if(first_0)
    {
        list_0 = copy_0(table_0);
    }
    else
    {
        list_0 = copy_0(_S1);
    }
    return list_0[k_0];
}

__attribute__((noinline))
int changed_0(bool first_1, uint k_1)
{
    array<int, int(4)> list_1 = copy_0(_S2);
    if(first_1)
    {
        list_1 = copy_0(_S3);
    }
    return list_1[k_1];
}

__attribute__((noinline))
int field_0(bool first_2, uint k_2)
{
    Pair_0 pair_0 = Pair_0{};
    if(first_2)
    {
        pair_0.all_0 = copy_0(_S4);
    }
    return pair_0.all_0[k_2];
}

__attribute__((noinline))
Pair_0 copied_0(const array<int, int(3)> thread& from_0, uint k_3)
{
    array<int, int(3)> list_2 = copy_0(from_0);
    list_2[k_3] = int(1);
    array<int, int(3)> other_0 = copy_0(list_2);
    other_0[0U] = list_2[k_3];
    return Pair_0{ 1.0h, copy_0(other_0) };
}

[[kernel]] void main_0(uint id_0 [[thread_index_in_threadgroup]])
{
    threadgroup array<int, int(4)> o_0;
    bool _S6 = id_0 < 2U;
    o_0[0U] = chosen_0(_S6, id_0);
    o_0[1U] = changed_0(_S6, id_0);
    o_0[2U] = field_0(_S6, id_0);
    o_0[3U] = copied_0(copy_0(_S7), id_0).all_0[id_0];
}
