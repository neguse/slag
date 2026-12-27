#ifndef __HLSL_ENABLE_16_BIT
#error "compile this with the option -enable-16bit-types"
#endif
#include <dx/linalg.h>

ByteAddressBuffer weights_0 : register(t0);

RWByteAddressBuffer gradients_0 : register(u0);

RWStructuredBuffer<float> results_0 : register(u1);

template<typename R, dx::linalg::ComponentEnum MatDT, uint M, uint K, dx::linalg::MatrixLayoutEnum Layout, dx::linalg::ComponentEnum BiasDT, typename Input>
vector<R, M> __slang_linalg_MulAdd(Input input, ByteAddressBuffer matBuf, uint matOff, uint stride, ByteAddressBuffer biasBuf, uint biasOff)
{
    using MatTy = dx::linalg::Matrix<MatDT, M, K, dx::linalg::MatrixUse::A, dx::linalg::MatrixScope::Thread>;
    dx::linalg::VectorRef<BiasDT, M> bias = { biasBuf, biasOff };
    return dx::linalg::MultiplyAdd<R>(MatTy::template Load<Layout>(matBuf, matOff, stride), input, bias);
}

template<typename R, dx::linalg::ComponentEnum MatDT, uint M, uint K, dx::linalg::MatrixLayoutEnum Layout, typename Input>
vector<R, M> __slang_linalg_Mul(Input input, ByteAddressBuffer matBuf, uint matOff, uint stride)
{
    using MatTy = dx::linalg::Matrix<MatDT, M, K, dx::linalg::MatrixUse::A, dx::linalg::MatrixScope::Thread>;
    return dx::linalg::MultiplyAdd<R>(MatTy::template Load<Layout>(matBuf, matOff, stride), input, (vector<R, M>)0);
}

template<dx::linalg::ComponentEnum MatDT, typename T, uint M, uint N>
void __slang_linalg_OuterProductAccumulate(vector<T, M> a, vector<T, N> b, RWByteAddressBuffer matBuf, uint matOff)
{
    dx::linalg::Matrix<MatDT, M, N, dx::linalg::MatrixUse::Accumulator, dx::linalg::MatrixScope::Thread> acc = dx::linalg::OuterProduct<MatDT>(a, b);
    acc.InterlockedAccumulate(matBuf, matOff);
}

template<typename T, uint N>
void __slang_linalg_VectorAccumulate(vector<T, N> inputVec, RWByteAddressBuffer buffer, uint offset)
{
    dx::linalg::InterlockedAccumulate(buffer, offset, inputVec);
}

vector<float, 6> _productByLoops_0(vector<half, 6> input_0, int inputKind_0, int matrixOffset_0, int matrixKind_0, int k_0, int order_0, bool transposed_0, uint stride_0)
{
    vector<float, 6> result_0 = (vector<float, 6>)0.0f;
    int j_0 = int(0);
    for(;;)
    {
        if(!(j_0 < 6L))
        {
            break;
        }
        float x_0 = float(input_0[j_0]);
        int i_0 = int(0);
        for(;;)
        {
            if(!(i_0 < 6L))
            {
                break;
            }
            result_0[i_0] = result_0[i_0] + asfloat(gradients_0.Load(uint(matrixOffset_0) + uint(j_0 * 24L + i_0 * 4L))) * x_0;
            i_0 = i_0 + 1L;
        }
        j_0 = j_0 + 1L;
    }
    return result_0;
}

void _addAt_0(int at_0, half more_0, int bytes_0)
{
    int word_0 = at_0 & int(-4);
    int shift_0 = 8L * (at_0 & 3L);
    uint old_0 = gradients_0.Load(uint(word_0));
    for(;;)
    {
        uint found_0;
        gradients_0.InterlockedCompareExchange(uint(word_0), old_0, (old_0 & ~(65535U << uint(shift_0))) | ((uint(asuint16(asfloat16(uint16_t((old_0 >> uint(shift_0)) & 65535U)) + more_0)) & 65535U) << uint(shift_0)), found_0);
        if(found_0 == old_0)
        {
            break;
        }
        old_0 = found_0;
    }
}

void _outerProductByLoops_0(int matrixOffset_1, vector<half, 6> a_0, vector<half, 8> b_0, int kind_0, int order_1, uint stride_1)
{
    int i_1 = int(0);
    for(;;)
    {
        if(!(i_1 < 6L))
        {
            break;
        }
        int j_1 = int(0);
        for(;;)
        {
            if(!(j_1 < 8L))
            {
                break;
            }
            _addAt_0(int(uint(matrixOffset_1) + uint(i_1 * 16L + j_1 * 2L)), a_0[i_1] * b_0[j_1], 2L);
            j_1 = j_1 + 1L;
        }
        i_1 = i_1 + 1L;
    }
}

[shader("compute")]
[numthreads(4, 1, 1)]
void run(uint3 id_0 : SV_DispatchThreadID)
{
    vector<half, 8> input_1 = weights_0.Load<vector<half, 8> >(0U);
    vector<half, 6> hidden_0 = __slang_linalg_MulAdd<half, dx::linalg::ComponentType::F16, 6, 8, dx::linalg::MatrixLayout::MulOptimal, dx::linalg::ComponentType::F32>(dx::linalg::MakeInterpretedVector<dx::linalg::ComponentType::F16>(input_1), weights_0, 128L, 0U, weights_0, 1024L);
    vector<float, 6> packed_0 = __slang_linalg_Mul<float, dx::linalg::ComponentType::I8, 6, 7, dx::linalg::MatrixLayout::ColMajor>(dx::linalg::MakeInterpretedVector<dx::linalg::ComponentType::I8>(weights_0.Load<vector<uint, 2> >(16U)), weights_0, 256L, 8U);
    vector<float, 6> own_0 = _productByLoops_0(hidden_0, 2L, int(0), 3L, 6L, 1L, false, 24U);
    __slang_linalg_OuterProductAccumulate<dx::linalg::ComponentType::F16, half, 6, 8>(hidden_0, input_1, gradients_0, 256L);
    _outerProductByLoops_0(512L, hidden_0, input_1, 2L, int(0), 16U);
    __slang_linalg_VectorAccumulate<half, 6>(hidden_0, gradients_0, 1024L);
    vector<float, 6> sum_0 = packed_0 + own_0;
    results_0[id_0.x] = sum_0[id_0.x] + sum_0[5L];
}
