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

vector<half, 8> load_0(int byteOffset16ByteAligned_0)
{
    return weights_0.Load<vector<half, 8> >(uint(byteOffset16ByteAligned_0));
}

vector<uint, 2> load_1(int byteOffset16ByteAligned_1)
{
    return weights_0.Load<vector<uint, 2> >(uint(byteOffset16ByteAligned_1));
}

vector<float, 6> x24init_0(int i_0)
{
    return (vector<float, 6>)float(i_0);
}

float _inputAt_0(vector<half, 6> input_0, int kind_0, int j_0)
{
    return float(input_0[j_0]);
}

int _strideOf_0(int order_0, uint stride_0, int numbers_0, int kind_1)
{
    return 24L;
}

int _bytesOf_0(int kind_2)
{
    return 4L;
}

float LoadByteOffset_0(int offset_0)
{
    return asfloat(gradients_0.Load(uint(offset_0)));
}

float _numberAt_0(int at_0, int kind_3)
{
    return LoadByteOffset_0(at_0);
}

vector<float, 6> _productByLoops_0(vector<half, 6> input_1, int inputKind_0, int matrixOffset_0, int matrixKind_0, int k_0, int order_1, bool transposed_0, uint stride_1)
{
    vector<float, 6> result_0 = x24init_0(int(0));
    int j_1 = int(0);
    for(;;)
    {
        if(!(j_1 < 6L))
        {
            break;
        }
        float x_0 = _inputAt_0(input_1, 2L, j_1);
        int i_1 = int(0);
        for(;;)
        {
            if(!(i_1 < 6L))
            {
                break;
            }
            result_0[i_1] = result_0[i_1] + _numberAt_0(matrixOffset_0 + (j_1 * _strideOf_0(1L, 24U, 6L, 3L) + i_1 * _bytesOf_0(3L)), 3L) * x_0;
            i_1 = i_1 + 1L;
        }
        j_1 = j_1 + 1L;
    }
    return result_0;
}

int _strideOf_1(int order_2, uint stride_2, int numbers_1, int kind_4)
{
    return 16L;
}

int _bytesOf_1(int kind_5)
{
    return 2L;
}

uint _bitsOfSum_0(uint bits_0, half more_0)
{
    return uint(asuint16(asfloat16(uint16_t(bits_0)) + more_0));
}

void InterlockedCompareExchange_0(uint dest_0, uint compare_value_0, uint value_0, out uint original_value_0)
{
    uint _S1;
    gradients_0.InterlockedCompareExchange(dest_0, compare_value_0, value_0, _S1);
    original_value_0 = _S1;
}

void _addAt_0(int at_1, half more_1, int bytes_0)
{
    int word_0 = at_1 & int(-4);
    int shift_0 = 8L * (at_1 & 3L);
    uint old_0 = gradients_0.Load(uint(word_0));
    for(;;)
    {
        uint found_0;
        InterlockedCompareExchange_0(uint(word_0), old_0, old_0 & ~(65535U << uint(shift_0)) | (_bitsOfSum_0(old_0 >> uint(shift_0) & 65535U, more_1) & 65535U) << uint(shift_0), found_0);
        if(found_0 == old_0)
        {
            break;
        }
        old_0 = found_0;
    }
}

void _addNumberAt_0(int at_2, int kind_6, half more_2)
{
    _addAt_0(at_2, more_2, 2L);
}

void _outerProductByLoops_0(int matrixOffset_1, vector<half, 6> a_0, vector<half, 8> b_0, int kind_7, int order_3, uint stride_3)
{
    int i_2 = int(0);
    for(;;)
    {
        if(!(i_2 < 6L))
        {
            break;
        }
        int j_2 = int(0);
        for(;;)
        {
            if(!(j_2 < 8L))
            {
                break;
            }
            _addNumberAt_0(matrixOffset_1 + (i_2 * _strideOf_1(int(0), 16U, 8L, 2L) + j_2 * _bytesOf_1(2L)), 2L, a_0[i_2] * b_0[j_2]);
            j_2 = j_2 + 1L;
        }
        i_2 = i_2 + 1L;
    }
}

vector<float, 6> x2B_0(vector<float, 6> v0_0, vector<float, 6> v1_0)
{
    return v0_0 + v1_0;
}

[shader("compute")]
[numthreads(4, 1, 1)]
void run(uint3 id_0 : SV_DispatchThreadID)
{
    vector<half, 8> input_2 = load_0(int(0));
    vector<half, 6> hidden_0 = __slang_linalg_MulAdd<half, dx::linalg::ComponentType::F16, 6, 8, dx::linalg::MatrixLayout::MulOptimal, dx::linalg::ComponentType::F32>(dx::linalg::MakeInterpretedVector<dx::linalg::ComponentType::F16>(input_2), weights_0, 128L, 0U, weights_0, 1024L);
    vector<float, 6> packed_0 = __slang_linalg_Mul<float, dx::linalg::ComponentType::I8, 6, 7, dx::linalg::MatrixLayout::ColMajor>(dx::linalg::MakeInterpretedVector<dx::linalg::ComponentType::I8>(load_1(16L)), weights_0, 256L, 8U);
    vector<float, 6> own_0 = _productByLoops_0(hidden_0, 2L, int(0), 3L, 6L, 1L, false, 24U);
    __slang_linalg_OuterProductAccumulate<dx::linalg::ComponentType::F16, half, 6, 8>(hidden_0, input_2, gradients_0, 256L);
    _outerProductByLoops_0(512L, hidden_0, input_2, 2L, int(0), 16U);
    __slang_linalg_VectorAccumulate<half, 6>(hidden_0, gradients_0, 1024L);
    vector<float, 6> sum_0 = x2B_0(packed_0, own_0);
    results_0[id_0.x] = sum_0[id_0.x] + sum_0[5L];
}
