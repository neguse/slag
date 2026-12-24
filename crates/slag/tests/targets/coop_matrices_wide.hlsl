#include <dx/linalg.h>

RWByteAddressBuffer numbers_0 : register(u0);

RWStructuredBuffer<uint> found_0 : register(u1);

dx::linalg::Matrix<dx::linalg::ComponentType::F32, 4, 16, dx::linalg::MatrixUse::Accumulator, dx::linalg::MatrixScope::ThreadGroup> x2A_0(dx::linalg::Matrix<dx::linalg::ComponentType::F32, 4, 16, dx::linalg::MatrixUse::Accumulator, dx::linalg::MatrixScope::ThreadGroup> lhs_0, float rhs_0)
{
    int i_0 = int(0);
    dx::linalg::Matrix<dx::linalg::ComponentType::F32, 4, 16, dx::linalg::MatrixUse::Accumulator, dx::linalg::MatrixScope::ThreadGroup> result_0;
    for(;;)
    {
        if(!(i_0 < int(lhs_0.Length())))
        {
            break;
        }
        dx::linalg::Matrix<dx::linalg::ComponentType::F32, 4, 16, dx::linalg::MatrixUse::Accumulator, dx::linalg::MatrixScope::ThreadGroup> result_1 = result_0;
        result_1.Set(i_0, lhs_0.Get(i_0) * rhs_0);
        i_0 = i_0 + 1L;
        result_0 = result_1;
    }
    return result_0;
}

dx::linalg::Matrix<dx::linalg::ComponentType::F32, 4, 16, dx::linalg::MatrixUse::Accumulator, dx::linalg::MatrixScope::ThreadGroup> linalg_CoopMat_div_0(dx::linalg::Matrix<dx::linalg::ComponentType::F32, 4, 16, dx::linalg::MatrixUse::Accumulator, dx::linalg::MatrixScope::ThreadGroup> this_0, dx::linalg::Matrix<dx::linalg::ComponentType::F32, 4, 16, dx::linalg::MatrixUse::Accumulator, dx::linalg::MatrixScope::ThreadGroup> other_0)
{
    int i_1 = int(0);
    dx::linalg::Matrix<dx::linalg::ComponentType::F32, 4, 16, dx::linalg::MatrixUse::Accumulator, dx::linalg::MatrixScope::ThreadGroup> result_2;
    for(;;)
    {
        if(!(i_1 < int(this_0.Length())))
        {
            break;
        }
        dx::linalg::Matrix<dx::linalg::ComponentType::F32, 4, 16, dx::linalg::MatrixUse::Accumulator, dx::linalg::MatrixScope::ThreadGroup> result_3 = result_2;
        result_3.Set(i_1, this_0.Get(i_1) / other_0.Get(i_1));
        i_1 = i_1 + 1L;
        result_2 = result_3;
    }
    return result_2;
}

dx::linalg::Matrix<dx::linalg::ComponentType::F32, 4, 16, dx::linalg::MatrixUse::Accumulator, dx::linalg::MatrixScope::ThreadGroup> linalg_CoopMat_add_0(dx::linalg::Matrix<dx::linalg::ComponentType::F32, 4, 16, dx::linalg::MatrixUse::Accumulator, dx::linalg::MatrixScope::ThreadGroup> this_1, dx::linalg::Matrix<dx::linalg::ComponentType::F32, 4, 16, dx::linalg::MatrixUse::Accumulator, dx::linalg::MatrixScope::ThreadGroup> other_1)
{
    int i_2 = int(0);
    dx::linalg::Matrix<dx::linalg::ComponentType::F32, 4, 16, dx::linalg::MatrixUse::Accumulator, dx::linalg::MatrixScope::ThreadGroup> result_4;
    for(;;)
    {
        if(!(i_2 < int(this_1.Length())))
        {
            break;
        }
        dx::linalg::Matrix<dx::linalg::ComponentType::F32, 4, 16, dx::linalg::MatrixUse::Accumulator, dx::linalg::MatrixScope::ThreadGroup> result_5 = result_4;
        result_5.Set(i_2, this_1.Get(i_2) + other_1.Get(i_2));
        i_2 = i_2 + 1L;
        result_4 = result_5;
    }
    return result_4;
}

dx::linalg::Matrix<dx::linalg::ComponentType::F32, 4, 16, dx::linalg::MatrixUse::Accumulator, dx::linalg::MatrixScope::ThreadGroup> linalg_CoopMat_neg_0(dx::linalg::Matrix<dx::linalg::ComponentType::F32, 4, 16, dx::linalg::MatrixUse::Accumulator, dx::linalg::MatrixScope::ThreadGroup> this_2)
{
    int i_3 = int(0);
    dx::linalg::Matrix<dx::linalg::ComponentType::F32, 4, 16, dx::linalg::MatrixUse::Accumulator, dx::linalg::MatrixScope::ThreadGroup> result_6;
    for(;;)
    {
        if(!(i_3 < int(this_2.Length())))
        {
            break;
        }
        dx::linalg::Matrix<dx::linalg::ComponentType::F32, 4, 16, dx::linalg::MatrixUse::Accumulator, dx::linalg::MatrixScope::ThreadGroup> result_7 = result_6;
        result_7.Set(i_3, -this_2.Get(i_3));
        i_3 = i_3 + 1L;
        result_6 = result_7;
    }
    return result_6;
}

bool linalg_CoopMat_lessThan_0(dx::linalg::Matrix<dx::linalg::ComponentType::F32, 4, 16, dx::linalg::MatrixUse::Accumulator, dx::linalg::MatrixScope::ThreadGroup> this_3, dx::linalg::Matrix<dx::linalg::ComponentType::F32, 4, 16, dx::linalg::MatrixUse::Accumulator, dx::linalg::MatrixScope::ThreadGroup> other_2)
{
    int i_4 = int(0);
    for(;;)
    {
        if(!(i_4 < int(this_3.Length())))
        {
            break;
        }
        float _S1 = this_3.Get(i_4);
        float _S2 = other_2.Get(i_4);
        if(_S1 < _S2)
        {
            return true;
        }
        if(_S1 > _S2)
        {
            return false;
        }
        i_4 = i_4 + 1L;
    }
    return false;
}

[shader("compute")]
[numthreads(32, 1, 1)]
void run(uint3 id_0 : SV_GroupThreadID)
{
    int i_5 = int(0);
    dx::linalg::Matrix<dx::linalg::ComponentType::F32, 4, 16, dx::linalg::MatrixUse::Accumulator, dx::linalg::MatrixScope::ThreadGroup> m_0 = dx::linalg::Matrix<dx::linalg::ComponentType::F32, 4, 16, dx::linalg::MatrixUse::Accumulator, dx::linalg::MatrixScope::ThreadGroup>::Load(numbers_0, 0U, 64U, dx::linalg::MatrixLayout::RowMajor);
    for(;;)
    {
        if(!(i_5 < int(m_0.Length())))
        {
            break;
        }
        dx::linalg::Matrix<dx::linalg::ComponentType::F32, 4, 16, dx::linalg::MatrixUse::Accumulator, dx::linalg::MatrixScope::ThreadGroup> m_1 = m_0;
        m_1.Set(i_5, m_0.Get(i_5) + float(id_0.x));
        i_5 = i_5 + 1L;
        m_0 = m_1;
    }
    dx::linalg::Matrix<dx::linalg::ComponentType::F32, 4, 16, dx::linalg::MatrixUse::Accumulator, dx::linalg::MatrixScope::ThreadGroup> m_2 = linalg_CoopMat_neg_0(linalg_CoopMat_add_0(x2A_0(m_0, 2.0f), linalg_CoopMat_div_0(m_0, dx::linalg::Matrix<dx::linalg::ComponentType::F32, 4, 16, dx::linalg::MatrixUse::Accumulator, dx::linalg::MatrixScope::ThreadGroup>::Splat(4.0f))));
    m_2.Cast<dx::linalg::ComponentType::F16, dx::linalg::MatrixUse::Accumulator>().Store(numbers_0, 512U, 32U, dx::linalg::MatrixLayout::RowMajor);
    uint _S3 = id_0.x;
    uint _S4;
    if(linalg_CoopMat_lessThan_0(m_2, dx::linalg::Matrix<dx::linalg::ComponentType::F32, 4, 16, dx::linalg::MatrixUse::Accumulator, dx::linalg::MatrixScope::ThreadGroup>::Splat(1.0f)))
    {
        _S4 = dx::linalg::Matrix<dx::linalg::ComponentType::F32, 4, 16, dx::linalg::MatrixUse::Accumulator, dx::linalg::MatrixScope::ThreadGroup>::Splat(0.0f).Length();
    }
    else
    {
        _S4 = 4U;
    }
    found_0[_S3] = _S4;
}
