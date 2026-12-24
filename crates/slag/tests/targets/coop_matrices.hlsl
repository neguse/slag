#include <dx/linalg.h>

groupshared float tile_0[256L];

ByteAddressBuffer given_0 : register(t0);

RWByteAddressBuffer found_0 : register(u0);

struct Pair_0
{
    dx::linalg::Matrix<dx::linalg::ComponentType::F32, 8, 8, dx::linalg::MatrixUse::Accumulator, dx::linalg::MatrixScope::Wave> sum_0;
    float scale_0;
    dx::linalg::Matrix<dx::linalg::ComponentType::F32, 8, 8, dx::linalg::MatrixUse::A, dx::linalg::MatrixScope::Wave> factors_0[2L];
};

template<typename A, typename B, typename C>
C __slang_linalg_MatrixMulAdd(A a, B b, C c)
{
    c.MultiplyAccumulate(a, b);
    return c;
}

Pair_0 make_0(float x_0, uint k_0)
{
    dx::linalg::Matrix<dx::linalg::ComponentType::F32, 8, 8, dx::linalg::MatrixUse::A, dx::linalg::MatrixScope::Wave> p_0[2L];
    dx::linalg::Matrix<dx::linalg::ComponentType::F32, 8, 8, dx::linalg::MatrixUse::Accumulator, dx::linalg::MatrixScope::Wave> this_0 = dx::linalg::Matrix<dx::linalg::ComponentType::F32, 8, 8, dx::linalg::MatrixUse::Accumulator, dx::linalg::MatrixScope::Wave>::Splat(0.0f);
    int i_0 = int(0);
    for(;;)
    {
        if(!(i_0 < 2L))
        {
            break;
        }
        p_0[i_0] = dx::linalg::Matrix<dx::linalg::ComponentType::F32, 8, 8, dx::linalg::MatrixUse::A, dx::linalg::MatrixScope::Wave>::Splat(x_0 + float(i_0));
        i_0 = i_0 + 1L;
    }
    p_0[k_0] = dx::linalg::Matrix<dx::linalg::ComponentType::F32, 8, 8, dx::linalg::MatrixUse::A, dx::linalg::MatrixScope::Wave>::Load<4>(given_0, 64U * k_0 * 4U, 32U, dx::linalg::MatrixLayout::RowMajor);
    Pair_0 _S1 = { this_0, x_0, p_0 };
    return _S1;
}

dx::linalg::Matrix<dx::linalg::ComponentType::F32, 8, 8, dx::linalg::MatrixUse::Accumulator, dx::linalg::MatrixScope::Wave> choose_0(bool first_0, dx::linalg::Matrix<dx::linalg::ComponentType::F32, 8, 8, dx::linalg::MatrixUse::Accumulator, dx::linalg::MatrixScope::Wave> a_0, dx::linalg::Matrix<dx::linalg::ComponentType::F32, 8, 8, dx::linalg::MatrixUse::Accumulator, dx::linalg::MatrixScope::Wave> b_0)
{
    dx::linalg::Matrix<dx::linalg::ComponentType::F32, 8, 8, dx::linalg::MatrixUse::Accumulator, dx::linalg::MatrixScope::Wave> _S2;
    if(first_0)
    {
        _S2 = a_0;
    }
    else
    {
        _S2 = b_0;
    }
    return _S2;
}

[shader("compute")]
[numthreads(32, 1, 1)]
void run(uint3 group_0 : SV_GroupID)
{
    Pair_0 p_1 = make_0(float(group_0.x), group_0.y & 1U);
    dx::linalg::Matrix<dx::linalg::ComponentType::F32, 8, 8, dx::linalg::MatrixUse::B, dx::linalg::MatrixScope::Wave> right_0 = dx::linalg::Matrix<dx::linalg::ComponentType::F32, 8, 8, dx::linalg::MatrixUse::B, dx::linalg::MatrixScope::Wave>::Load(given_0, 1024U, 32U, dx::linalg::MatrixLayout::ColMajor);
    dx::linalg::Matrix<dx::linalg::ComponentType::F32, 8, 8, dx::linalg::MatrixUse::Accumulator, dx::linalg::MatrixScope::Wave> sum_1 = __slang_linalg_MatrixMulAdd(p_1.factors_0[group_0.z & 1U], right_0, p_1.sum_0);
    dx::linalg::Matrix<dx::linalg::ComponentType::F32, 8, 8, dx::linalg::MatrixUse::Accumulator, dx::linalg::MatrixScope::Wave> sum_2 = sum_1;
    uint i_1 = 0U;
    for(;;)
    {
        if(!(i_1 < group_0.y))
        {
            break;
        }
        sum_2 = __slang_linalg_MatrixMulAdd(p_1.factors_0[1L], right_0, sum_2);
        i_1 = i_1 + 1U;
    }
    choose_0(p_1.scale_0 > 3.0f, sum_2, sum_1).Store(tile_0, group_0.x, 8U, dx::linalg::MatrixLayout::RowMajor);
    dx::linalg::Matrix<dx::linalg::ComponentType::F32, 8, 8, dx::linalg::MatrixUse::Accumulator, dx::linalg::MatrixScope::Wave> again_0 = dx::linalg::Matrix<dx::linalg::ComponentType::F32, 8, 8, dx::linalg::MatrixUse::Accumulator, dx::linalg::MatrixScope::Wave>::Load(tile_0, 64U, 8U, dx::linalg::MatrixLayout::RowMajor);
    again_0.Store(found_0, 256U, 32U, dx::linalg::MatrixLayout::ColMajor);
    again_0.Store<4>(found_0, group_0.x * 4U, 32U, dx::linalg::MatrixLayout::ColMajor);
}
