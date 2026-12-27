#include <metal_stdlib>
#include <metal_math>
#include <metal_texture>
using namespace metal;
#include <metal_simdgroup_matrix>

struct List_0
{
    array<simdgroup_matrix<float, 8, 8>, int(2)> data_0;
};

struct Step_0
{
    simdgroup_matrix<float, 8, 8> sum_0;
    int count_0;
};

struct _slang_Optional_linalg_CoopMat_0
{
    simdgroup_matrix<float, 8, 8> value_0;
    bool hasValue_0;
};

struct List_1
{
    array<Step_0, int(2)> data_1;
};

List_0 fixed_0()
{
    return List_0{ array<simdgroup_matrix<float, 8, 8>, int(2)>{ make_filled_simdgroup_matrix<float, 8, 8>(1.0f), make_filled_simdgroup_matrix<float, 8, 8>(2.0f) } };
}

Step_0 last_0()
{
    return Step_0{ make_filled_simdgroup_matrix<float, 8, 8>(0.0f), int(0) };
}

_slang_Optional_linalg_CoopMat_0 find_0(uint k_0, List_0 thread* fixed_1)
{
    if(k_0 > 3U)
    {
        return _slang_Optional_linalg_CoopMat_0{ make_filled_simdgroup_matrix<float, 8, 8>(0.0f), false };
    }
    return _slang_Optional_linalg_CoopMat_0{ fixed_1->data_0[k_0 & 1U], true };
}

[[kernel]] void run(uint3 group_0 [[threadgroup_position_in_grid]])
{
    Step_0 last_1;
    threadgroup array<float, int(64)> tile_0;
    List_0 fixed_1;
    fixed_1 = fixed_0();
    last_1 = last_0();
    _slang_Optional_linalg_CoopMat_0 _S2 = find_0(group_0.x, &fixed_1);
    if(_S2.hasValue_0)
    {
        last_1.sum_0 = _S2.value_0;
    }
    last_1.count_0 = int(uint(last_1.count_0) + 1U);
    List_1 steps_0 = List_1{ array<Step_0, int(2)>{ Step_0{ make_filled_simdgroup_matrix<float, 8, 8>(0.0f), int(0) }, Step_0{ make_filled_simdgroup_matrix<float, 8, 8>(0.0f), int(0) } } };
    steps_0.data_1[group_0.y & 1U] = last_1;
    simdgroup_store(steps_0.data_1[int(0)].sum_0, (threadgroup float*)(&tile_0[0U]), 8U, ulong2(0), false);
}
