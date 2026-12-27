#include <dx/linalg.h>

struct Step_0
{
    dx::linalg::Matrix<dx::linalg::ComponentType::F32, 8, 8, dx::linalg::MatrixUse::Accumulator, dx::linalg::MatrixScope::Wave> sum_0;
    int count_0;
};

static Step_0 last_0;

groupshared float tile_0[64L];

static dx::linalg::Matrix<dx::linalg::ComponentType::F32, 8, 8, dx::linalg::MatrixUse::Accumulator, dx::linalg::MatrixScope::Wave> fixed_0[2L];

typedef dx::linalg::Matrix<dx::linalg::ComponentType::F32, 8, 8, dx::linalg::MatrixUse::Accumulator, dx::linalg::MatrixScope::Wave> Array_0[2L];

struct _slang_Optional_linalg_CoopMat_0
{
    dx::linalg::Matrix<dx::linalg::ComponentType::F32, 8, 8, dx::linalg::MatrixUse::Accumulator, dx::linalg::MatrixScope::Wave> value_0;
    bool hasValue_0;
};

_slang_Optional_linalg_CoopMat_0 matrices_0()
{
    _slang_Optional_linalg_CoopMat_0 x = { dx::linalg::Matrix<dx::linalg::ComponentType::F32, 8, 8, dx::linalg::MatrixUse::Accumulator, dx::linalg::MatrixScope::Wave>::Splat(0.0f), false };
    return x;
}

Array_0 fixed_1()
{
    dx::linalg::Matrix<dx::linalg::ComponentType::F32, 8, 8, dx::linalg::MatrixUse::Accumulator, dx::linalg::MatrixScope::Wave> _S1[2L] = { dx::linalg::Matrix<dx::linalg::ComponentType::F32, 8, 8, dx::linalg::MatrixUse::Accumulator, dx::linalg::MatrixScope::Wave>::Splat(1.0f), dx::linalg::Matrix<dx::linalg::ComponentType::F32, 8, 8, dx::linalg::MatrixUse::Accumulator, dx::linalg::MatrixScope::Wave>::Splat(2.0f) };
    return _S1;
}

Step_0 last_1()
{
    Step_0 _S2 = { dx::linalg::Matrix<dx::linalg::ComponentType::F32, 8, 8, dx::linalg::MatrixUse::Accumulator, dx::linalg::MatrixScope::Wave>::Splat(0.0f), int(0) };
    return _S2;
}

_slang_Optional_linalg_CoopMat_0 find_0(uint k_0)
{
    if(k_0 > 3U)
    {
        return matrices_0();
    }
    _slang_Optional_linalg_CoopMat_0 _S3 = { fixed_0[k_0 & 1U], true };
    return _S3;
}

[shader("compute")]
[numthreads(32, 1, 1)]
void run(uint3 group_0 : SV_GroupID)
{
    fixed_0 = fixed_1();
    last_0 = last_1();
    _slang_Optional_linalg_CoopMat_0 _S4 = find_0(group_0.x);
    if(_S4.hasValue_0)
    {
        last_0.sum_0 = _S4.value_0;
    }
    last_0.count_0 = int(uint(last_0.count_0) + 1U);
    Step_0 _S5[2L] = { { dx::linalg::Matrix<dx::linalg::ComponentType::F32, 8, 8, dx::linalg::MatrixUse::Accumulator, dx::linalg::MatrixScope::Wave>::Splat(0.0f), int(0) }, { dx::linalg::Matrix<dx::linalg::ComponentType::F32, 8, 8, dx::linalg::MatrixUse::Accumulator, dx::linalg::MatrixScope::Wave>::Splat(0.0f), int(0) } };
    Step_0 steps_0[2L] = _S5;
    steps_0[group_0.y & 1U] = last_0;
    steps_0[int(0)].sum_0.Store(tile_0, 0U, 8U, dx::linalg::MatrixLayout::RowMajor);
}
