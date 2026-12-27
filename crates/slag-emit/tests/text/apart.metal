#include <metal_stdlib>
#include <metal_math>
#include <metal_texture>
using namespace metal;

constant array<uint, int(3)> fixed_0 = array<uint, int(3)>{ 4U, 5U, 6U };

struct Inner_0
{
    half size_0;
    bool3 sides_0;
};

struct Outer_0
{
    array<Inner_0, int(1)> inner_0;
    uint tail_0;
};

struct Wide_0
{
    ulong3 places_0;
    float size_1;
};

template<typename T>
T copy_0(T from)
{
    return from;
}

__attribute__((noinline))
uint change_0(const Outer_0 thread& from_0, Outer_0 thread* to_0)
{
    to_0->tail_0 = 1U;
    return from_0.tail_0 + uint(from_0.inner_0[int(0)].size_0);
}

__attribute__((noinline))
uint find_0(const array<uint, int(3)> thread& list_0, uint k_0)
{
    return list_0[k_0];
}

Wide_0 widen_0(uint x_0)
{
    return Wide_0{ ulong3(ulong(x_0), 2ULL, 3ULL), 0.5f };
}

bool both_0(Inner_0 inner_1)
{
    return all(inner_1.sides_0);
}

[[kernel]] void main_0(uint id_0 [[thread_index_in_threadgroup]])
{
    threadgroup array<uint, int(5)> o_0;
    Outer_0 item_0 = Outer_0{};
    item_0.tail_0 = id_0;
    uint _S2 = change_0(copy_0(item_0), &item_0);
    o_0[0U] = _S2;
    uint _S3 = find_0(copy_0(fixed_0), id_0);
    o_0[1U] = _S3;
    o_0[2U] = find_0(array<uint, int(3)>{ id_0, _S2, _S3 }, id_0);
    o_0[3U] = uint(widen_0(id_0).size_1);
    o_0[4U] = uint(both_0(Inner_0{ 1.0h, bool3(true, true, false) }));
}
