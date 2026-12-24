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

dx::linalg::Matrix<dx::linalg::ComponentType::F32, 8, 8, dx::linalg::MatrixUse::Accumulator, dx::linalg::MatrixScope::Wave> x24init_0(int i_0)
{
    return dx::linalg::Matrix<dx::linalg::ComponentType::F32, 8, 8, dx::linalg::MatrixUse::Accumulator, dx::linalg::MatrixScope::Wave>::Splat(float(i_0));
}

dx::linalg::Matrix<dx::linalg::ComponentType::F32, 8, 8, dx::linalg::MatrixUse::A, dx::linalg::MatrixScope::Wave> Load_0(uint element_0, uint stride_0)
{
    return dx::linalg::Matrix<dx::linalg::ComponentType::F32, 8, 8, dx::linalg::MatrixUse::A, dx::linalg::MatrixScope::Wave>::Load<4>(given_0, element_0 * 4U, stride_0 * 4U, dx::linalg::MatrixLayout::RowMajor);
}

Pair_0 make_0(float x_0, uint k_0)
{
    dx::linalg::Matrix<dx::linalg::ComponentType::F32, 8, 8, dx::linalg::MatrixUse::A, dx::linalg::MatrixScope::Wave> p_0[2L];
    dx::linalg::Matrix<dx::linalg::ComponentType::F32, 8, 8, dx::linalg::MatrixUse::Accumulator, dx::linalg::MatrixScope::Wave> p_1 = x24init_0(int(0));
    int i_1 = int(0);
    for(;;)
    {
        if(!(i_1 < 2L))
        {
            break;
        }
        p_0[i_1] = dx::linalg::Matrix<dx::linalg::ComponentType::F32, 8, 8, dx::linalg::MatrixUse::A, dx::linalg::MatrixScope::Wave>::Splat(x_0 + float(i_1));
        i_1 = i_1 + 1L;
    }
    p_0[k_0] = Load_0(64U * k_0, 8U);
    Pair_0 _S1 = { p_1, x_0, p_0 };
    return _S1;
}

dx::linalg::Matrix<dx::linalg::ComponentType::F32, 8, 8, dx::linalg::MatrixUse::B, dx::linalg::MatrixScope::Wave> Load_1(uint element_1, uint stride_1)
{
    return dx::linalg::Matrix<dx::linalg::ComponentType::F32, 8, 8, dx::linalg::MatrixUse::B, dx::linalg::MatrixScope::Wave>::Load<4>(given_0, element_1 * 4U, stride_1 * 4U, dx::linalg::MatrixLayout::ColMajor);
}

dx::linalg::Matrix<dx::linalg::ComponentType::F32, 8, 8, dx::linalg::MatrixUse::Accumulator, dx::linalg::MatrixScope::Wave> coopMatMulAdd_0(dx::linalg::Matrix<dx::linalg::ComponentType::F32, 8, 8, dx::linalg::MatrixUse::A, dx::linalg::MatrixScope::Wave> matA_0, dx::linalg::Matrix<dx::linalg::ComponentType::F32, 8, 8, dx::linalg::MatrixUse::B, dx::linalg::MatrixScope::Wave> matB_0, dx::linalg::Matrix<dx::linalg::ComponentType::F32, 8, 8, dx::linalg::MatrixUse::Accumulator, dx::linalg::MatrixScope::Wave> matC_0)
{
    return __slang_linalg_MatrixMulAdd(matA_0, matB_0, matC_0);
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

void Store_0(dx::linalg::Matrix<dx::linalg::ComponentType::F32, 8, 8, dx::linalg::MatrixUse::Accumulator, dx::linalg::MatrixScope::Wave> this_0, uint element_2, uint stride_2)
{
    this_0.Store<4>(found_0, element_2 * 4U, stride_2 * 4U, dx::linalg::MatrixLayout::ColMajor);
}

[shader("compute")]
[numthreads(32, 1, 1)]
void run(uint3 group_0 : SV_GroupID)
{
    Pair_0 p_2 = make_0(float(group_0.x), group_0.y & 1U);
    dx::linalg::Matrix<dx::linalg::ComponentType::F32, 8, 8, dx::linalg::MatrixUse::B, dx::linalg::MatrixScope::Wave> right_0 = Load_1(256U, 8U);
    dx::linalg::Matrix<dx::linalg::ComponentType::F32, 8, 8, dx::linalg::MatrixUse::Accumulator, dx::linalg::MatrixScope::Wave> sum_1 = coopMatMulAdd_0(p_2.factors_0[group_0.z & 1U], right_0, p_2.sum_0);
    dx::linalg::Matrix<dx::linalg::ComponentType::F32, 8, 8, dx::linalg::MatrixUse::Accumulator, dx::linalg::MatrixScope::Wave> sum_2 = sum_1;
    uint i_2 = 0U;
    for(;;)
    {
        if(!(i_2 < group_0.y))
        {
            break;
        }
        sum_2 = coopMatMulAdd_0(p_2.factors_0[1L], right_0, sum_2);
        i_2 = i_2 + 1U;
    }
    choose_0(p_2.scale_0 > 3.0f, sum_2, sum_1).Store(tile_0, group_0.x, 8U, dx::linalg::MatrixLayout::RowMajor);
    dx::linalg::Matrix<dx::linalg::ComponentType::F32, 8, 8, dx::linalg::MatrixUse::Accumulator, dx::linalg::MatrixScope::Wave> again_0 = dx::linalg::Matrix<dx::linalg::ComponentType::F32, 8, 8, dx::linalg::MatrixUse::Accumulator, dx::linalg::MatrixScope::Wave>::Load(tile_0, 64U, 8U, dx::linalg::MatrixLayout::RowMajor);
    Store_0(again_0, 64U, 8U);
    Store_0(again_0, group_0.x, 8U);
}
