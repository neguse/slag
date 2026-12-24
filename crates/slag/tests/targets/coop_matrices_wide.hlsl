#include <dx/linalg.h>

RWByteAddressBuffer numbers_0 : register(u0);

RWStructuredBuffer<uint> found_0 : register(u1);

dx::linalg::Matrix<dx::linalg::ComponentType::F32, 4, 16, dx::linalg::MatrixUse::Accumulator, dx::linalg::MatrixScope::ThreadGroup> Load_0(uint element_0, uint stride_0)
{
    return dx::linalg::Matrix<dx::linalg::ComponentType::F32, 4, 16, dx::linalg::MatrixUse::Accumulator, dx::linalg::MatrixScope::ThreadGroup>::Load<4>(numbers_0, element_0 * 4U, stride_0 * 4U, dx::linalg::MatrixLayout::RowMajor);
}

dx::linalg::Matrix<dx::linalg::ComponentType::F32, 4, 16, dx::linalg::MatrixUse::Accumulator, dx::linalg::MatrixScope::ThreadGroup> x24init_0()
{
    return dx::linalg::Matrix<dx::linalg::ComponentType::F32, 4, 16, dx::linalg::MatrixUse::Accumulator, dx::linalg::MatrixScope::ThreadGroup>::Splat(0.0f);
}

int getCount_0(dx::linalg::Matrix<dx::linalg::ComponentType::F32, 4, 16, dx::linalg::MatrixUse::Accumulator, dx::linalg::MatrixScope::ThreadGroup> this_0)
{
    return int(this_0.Length());
}

float get_0(dx::linalg::Matrix<dx::linalg::ComponentType::F32, 4, 16, dx::linalg::MatrixUse::Accumulator, dx::linalg::MatrixScope::ThreadGroup> this_1, int index_0)
{
    return this_1.Get(index_0);
}

void set_0(inout dx::linalg::Matrix<dx::linalg::ComponentType::F32, 4, 16, dx::linalg::MatrixUse::Accumulator, dx::linalg::MatrixScope::ThreadGroup> this_2, int index_1, float newValue_0)
{
    dx::linalg::Matrix<dx::linalg::ComponentType::F32, 4, 16, dx::linalg::MatrixUse::Accumulator, dx::linalg::MatrixScope::ThreadGroup> _S1 = this_2;
    _S1.Set(index_1, newValue_0);
    this_2 = _S1;
}

dx::linalg::Matrix<dx::linalg::ComponentType::F32, 4, 16, dx::linalg::MatrixUse::Accumulator, dx::linalg::MatrixScope::ThreadGroup> x2A_0(dx::linalg::Matrix<dx::linalg::ComponentType::F32, 4, 16, dx::linalg::MatrixUse::Accumulator, dx::linalg::MatrixScope::ThreadGroup> lhs_0, float rhs_0)
{
    dx::linalg::Matrix<dx::linalg::ComponentType::F32, 4, 16, dx::linalg::MatrixUse::Accumulator, dx::linalg::MatrixScope::ThreadGroup> result_0 = x24init_0();
    int i_0 = int(0);
    for(;;)
    {
        if(!(i_0 < getCount_0(lhs_0)))
        {
            break;
        }
        set_0(result_0, i_0, get_0(lhs_0, i_0) * rhs_0);
        i_0 = i_0 + 1L;
    }
    return result_0;
}

dx::linalg::Matrix<dx::linalg::ComponentType::F32, 4, 16, dx::linalg::MatrixUse::Accumulator, dx::linalg::MatrixScope::ThreadGroup> x24init_1(int i_1)
{
    return dx::linalg::Matrix<dx::linalg::ComponentType::F32, 4, 16, dx::linalg::MatrixUse::Accumulator, dx::linalg::MatrixScope::ThreadGroup>::Splat(float(i_1));
}

dx::linalg::Matrix<dx::linalg::ComponentType::F32, 4, 16, dx::linalg::MatrixUse::Accumulator, dx::linalg::MatrixScope::ThreadGroup> div_0(dx::linalg::Matrix<dx::linalg::ComponentType::F32, 4, 16, dx::linalg::MatrixUse::Accumulator, dx::linalg::MatrixScope::ThreadGroup> this_3, dx::linalg::Matrix<dx::linalg::ComponentType::F32, 4, 16, dx::linalg::MatrixUse::Accumulator, dx::linalg::MatrixScope::ThreadGroup> other_0)
{
    dx::linalg::Matrix<dx::linalg::ComponentType::F32, 4, 16, dx::linalg::MatrixUse::Accumulator, dx::linalg::MatrixScope::ThreadGroup> result_1 = x24init_0();
    int i_2 = int(0);
    for(;;)
    {
        if(!(i_2 < getCount_0(this_3)))
        {
            break;
        }
        set_0(result_1, i_2, get_0(this_3, i_2) / get_0(other_0, i_2));
        i_2 = i_2 + 1L;
    }
    return result_1;
}

dx::linalg::Matrix<dx::linalg::ComponentType::F32, 4, 16, dx::linalg::MatrixUse::Accumulator, dx::linalg::MatrixScope::ThreadGroup> x2F_0(dx::linalg::Matrix<dx::linalg::ComponentType::F32, 4, 16, dx::linalg::MatrixUse::Accumulator, dx::linalg::MatrixScope::ThreadGroup> v0_0, dx::linalg::Matrix<dx::linalg::ComponentType::F32, 4, 16, dx::linalg::MatrixUse::Accumulator, dx::linalg::MatrixScope::ThreadGroup> v1_0)
{
    dx::linalg::Matrix<dx::linalg::ComponentType::F32, 4, 16, dx::linalg::MatrixUse::Accumulator, dx::linalg::MatrixScope::ThreadGroup> _S2 = div_0(v0_0, v1_0);
    return _S2;
}

dx::linalg::Matrix<dx::linalg::ComponentType::F32, 4, 16, dx::linalg::MatrixUse::Accumulator, dx::linalg::MatrixScope::ThreadGroup> add_0(dx::linalg::Matrix<dx::linalg::ComponentType::F32, 4, 16, dx::linalg::MatrixUse::Accumulator, dx::linalg::MatrixScope::ThreadGroup> this_4, dx::linalg::Matrix<dx::linalg::ComponentType::F32, 4, 16, dx::linalg::MatrixUse::Accumulator, dx::linalg::MatrixScope::ThreadGroup> other_1)
{
    dx::linalg::Matrix<dx::linalg::ComponentType::F32, 4, 16, dx::linalg::MatrixUse::Accumulator, dx::linalg::MatrixScope::ThreadGroup> result_2 = x24init_0();
    int i_3 = int(0);
    for(;;)
    {
        if(!(i_3 < getCount_0(this_4)))
        {
            break;
        }
        set_0(result_2, i_3, get_0(this_4, i_3) + get_0(other_1, i_3));
        i_3 = i_3 + 1L;
    }
    return result_2;
}

dx::linalg::Matrix<dx::linalg::ComponentType::F32, 4, 16, dx::linalg::MatrixUse::Accumulator, dx::linalg::MatrixScope::ThreadGroup> x2B_0(dx::linalg::Matrix<dx::linalg::ComponentType::F32, 4, 16, dx::linalg::MatrixUse::Accumulator, dx::linalg::MatrixScope::ThreadGroup> v0_1, dx::linalg::Matrix<dx::linalg::ComponentType::F32, 4, 16, dx::linalg::MatrixUse::Accumulator, dx::linalg::MatrixScope::ThreadGroup> v1_1)
{
    dx::linalg::Matrix<dx::linalg::ComponentType::F32, 4, 16, dx::linalg::MatrixUse::Accumulator, dx::linalg::MatrixScope::ThreadGroup> _S3 = add_0(v0_1, v1_1);
    return _S3;
}

dx::linalg::Matrix<dx::linalg::ComponentType::F32, 4, 16, dx::linalg::MatrixUse::Accumulator, dx::linalg::MatrixScope::ThreadGroup> neg_0(dx::linalg::Matrix<dx::linalg::ComponentType::F32, 4, 16, dx::linalg::MatrixUse::Accumulator, dx::linalg::MatrixScope::ThreadGroup> this_5)
{
    dx::linalg::Matrix<dx::linalg::ComponentType::F32, 4, 16, dx::linalg::MatrixUse::Accumulator, dx::linalg::MatrixScope::ThreadGroup> result_3 = x24init_0();
    int i_4 = int(0);
    for(;;)
    {
        if(!(i_4 < getCount_0(this_5)))
        {
            break;
        }
        set_0(result_3, i_4, -get_0(this_5, i_4));
        i_4 = i_4 + 1L;
    }
    return result_3;
}

dx::linalg::Matrix<dx::linalg::ComponentType::F32, 4, 16, dx::linalg::MatrixUse::Accumulator, dx::linalg::MatrixScope::ThreadGroup> x2D_0(dx::linalg::Matrix<dx::linalg::ComponentType::F32, 4, 16, dx::linalg::MatrixUse::Accumulator, dx::linalg::MatrixScope::ThreadGroup> v0_2)
{
    dx::linalg::Matrix<dx::linalg::ComponentType::F32, 4, 16, dx::linalg::MatrixUse::Accumulator, dx::linalg::MatrixScope::ThreadGroup> _S4 = neg_0(v0_2);
    return _S4;
}

void Store_0(dx::linalg::Matrix<dx::linalg::ComponentType::F16, 4, 16, dx::linalg::MatrixUse::Accumulator, dx::linalg::MatrixScope::ThreadGroup> this_6, uint element_1, uint stride_1)
{
    this_6.Store<4>(numbers_0, element_1 * 2U, stride_1 * 2U, dx::linalg::MatrixLayout::RowMajor);
}

bool lessThan_0(dx::linalg::Matrix<dx::linalg::ComponentType::F32, 4, 16, dx::linalg::MatrixUse::Accumulator, dx::linalg::MatrixScope::ThreadGroup> this_7, dx::linalg::Matrix<dx::linalg::ComponentType::F32, 4, 16, dx::linalg::MatrixUse::Accumulator, dx::linalg::MatrixScope::ThreadGroup> other_2)
{
    int i_5 = int(0);
    for(;;)
    {
        if(!(i_5 < getCount_0(this_7)))
        {
            break;
        }
        if(get_0(this_7, i_5) < get_0(other_2, i_5))
        {
            return true;
        }
        if(get_0(this_7, i_5) > get_0(other_2, i_5))
        {
            return false;
        }
        i_5 = i_5 + 1L;
    }
    return false;
}

bool x3C_0(dx::linalg::Matrix<dx::linalg::ComponentType::F32, 4, 16, dx::linalg::MatrixUse::Accumulator, dx::linalg::MatrixScope::ThreadGroup> v0_3, dx::linalg::Matrix<dx::linalg::ComponentType::F32, 4, 16, dx::linalg::MatrixUse::Accumulator, dx::linalg::MatrixScope::ThreadGroup> v1_2)
{
    return lessThan_0(v0_3, v1_2);
}

int GetRowCount_0()
{
    return 4L;
}

uint GetLength_0()
{
    return dx::linalg::Matrix<dx::linalg::ComponentType::F32, 4, 16, dx::linalg::MatrixUse::Accumulator, dx::linalg::MatrixScope::ThreadGroup>::Splat(0.0f).Length();
}

[shader("compute")]
[numthreads(32, 1, 1)]
void run(uint3 id_0 : SV_GroupThreadID)
{
    dx::linalg::Matrix<dx::linalg::ComponentType::F32, 4, 16, dx::linalg::MatrixUse::Accumulator, dx::linalg::MatrixScope::ThreadGroup> m_0 = Load_0(0U, 16U);
    int i_6 = int(0);
    for(;;)
    {
        if(!(i_6 < getCount_0(m_0)))
        {
            break;
        }
        set_0(m_0, i_6, get_0(m_0, i_6) + float(id_0.x));
        i_6 = i_6 + 1L;
    }
    dx::linalg::Matrix<dx::linalg::ComponentType::F32, 4, 16, dx::linalg::MatrixUse::Accumulator, dx::linalg::MatrixScope::ThreadGroup> _S5 = x2A_0(m_0, 2.0f);
    dx::linalg::Matrix<dx::linalg::ComponentType::F32, 4, 16, dx::linalg::MatrixUse::Accumulator, dx::linalg::MatrixScope::ThreadGroup> _S6 = x2F_0(m_0, x24init_1(4L));
    dx::linalg::Matrix<dx::linalg::ComponentType::F32, 4, 16, dx::linalg::MatrixUse::Accumulator, dx::linalg::MatrixScope::ThreadGroup> _S7 = x2B_0(_S5, _S6);
    dx::linalg::Matrix<dx::linalg::ComponentType::F32, 4, 16, dx::linalg::MatrixUse::Accumulator, dx::linalg::MatrixScope::ThreadGroup> _S8 = x2D_0(_S7);
    m_0 = _S8;
    Store_0(m_0.Cast<dx::linalg::ComponentType::F16, dx::linalg::MatrixUse::Accumulator>(), 256U, 16U);
    uint _S9 = id_0.x;
    uint _S10;
    if(x3C_0(m_0, x24init_1(1L)))
    {
        _S10 = GetLength_0();
    }
    else
    {
        _S10 = uint(GetRowCount_0());
    }
    found_0[_S9] = _S10;
}
