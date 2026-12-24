#include <metal_stdlib>
#include <metal_math>
#include <metal_texture>
using namespace metal;
#include <metal_simdgroup_matrix>

struct Step_0
{
    simdgroup_matrix<float, 8, 8> sum_0;
    int count_0;
};

struct Optionalx3CCoopMatx3Cfloatx2Cx20MemoryScope_Subgroupx2Cx208x2Cx208x2Cx20CoopMatMatrixUse_MatrixAccumulatorx3Ex3E_0
{
    simdgroup_matrix<float, 8, 8> value_0;
    bool hasValue_0;
};

simdgroup_matrix<float, 8, 8> x24init_0()
{
    return make_filled_simdgroup_matrix<float, 8, 8>(0.0f);
}

Step_0 last_0()
{
    return Step_0{ x24init_0(), int(0) };
}

simdgroup_matrix<float, 8, 8> x24init_1(int i_0)
{
    return make_filled_simdgroup_matrix<float, 8, 8>(float(i_0));
}

array<simdgroup_matrix<float, 8, 8>, int(2)> fixed_0()
{
    return array<simdgroup_matrix<float, 8, 8>, int(2)>{ x24init_1(int(1)), x24init_1(int(2)) };
}

Optionalx3CCoopMatx3Cfloatx2Cx20MemoryScope_Subgroupx2Cx208x2Cx208x2Cx20CoopMatMatrixUse_MatrixAccumulatorx3Ex3E_0 find_0(uint k_0, array<simdgroup_matrix<float, 8, 8>, int(2)> thread* fixed_1)
{
    if(k_0 > 3U)
    {
        return Optionalx3CCoopMatx3Cfloatx2Cx20MemoryScope_Subgroupx2Cx208x2Cx208x2Cx20CoopMatMatrixUse_MatrixAccumulatorx3Ex3E_0{ make_filled_simdgroup_matrix<float, 8, 8>(0.0f), false };
    }
    return Optionalx3CCoopMatx3Cfloatx2Cx20MemoryScope_Subgroupx2Cx208x2Cx208x2Cx20CoopMatMatrixUse_MatrixAccumulatorx3Ex3E_0{ (*fixed_1)[k_0 & 1U], true };
}

[[kernel]] void run(uint3 group_0 [[threadgroup_position_in_grid]])
{
    Step_0 last_1;
    threadgroup array<float, int(64)> tile_0;
    array<simdgroup_matrix<float, 8, 8>, int(2)> fixed_1;
    last_1 = last_0();
    fixed_1 = fixed_0();
    Optionalx3CCoopMatx3Cfloatx2Cx20MemoryScope_Subgroupx2Cx208x2Cx208x2Cx20CoopMatMatrixUse_MatrixAccumulatorx3Ex3E_0 _S2 = find_0(group_0.x, &fixed_1);
    if(_S2.hasValue_0)
    {
        last_1.sum_0 = _S2.value_0;
    }
    last_1.count_0 = last_1.count_0 + int(1);
    array<Step_0, int(2)> steps_0 = array<Step_0, int(2)>{ Step_0{ x24init_0(), int(0) }, Step_0{ x24init_0(), int(0) } };
    steps_0[group_0.y & 1U] = last_1;
    simdgroup_store(steps_0[int(0)].sum_0, (threadgroup float*)(&tile_0[0U]), 8U, ulong2(0), false);
}
