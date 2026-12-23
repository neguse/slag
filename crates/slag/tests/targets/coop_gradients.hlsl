#include <dx/linalg.h>

ByteAddressBuffer network_0 : register(t0);

RWByteAddressBuffer gradients_0 : register(u0);

struct DifferentialPairx3CCoopVecx3Chalfx2Cx204x3Ex3E_0
{
    vector<half, 4> primal_1;
    vector<half, 4> differential_0;
};

struct Layer_0
{
    int weights_0;
    int bias_0;
};

template<typename R, dx::linalg::ComponentEnum MatDT, uint M, uint K, dx::linalg::MatrixLayoutEnum Layout, dx::linalg::ComponentEnum BiasDT, typename Input>
vector<R, M> __slang_linalg_MulAdd(Input input, ByteAddressBuffer matBuf, uint matOff, uint stride, ByteAddressBuffer biasBuf, uint biasOff)
{
    using MatTy = dx::linalg::Matrix<MatDT, M, K, dx::linalg::MatrixUse::A, dx::linalg::MatrixScope::Thread>;
    dx::linalg::VectorRef<BiasDT, M> bias = { biasBuf, biasOff };
    return dx::linalg::MultiplyAdd<R>(MatTy::template Load<Layout>(matBuf, matOff, stride), input, bias);
}

struct _Contextx3CCoopVecx3Chalfx2Cx204x3Ex2Cx20CoopVecx3Chalfx2Cx204x3Ex3E_0
{
    vector<half, 4> value0_0;
    vector<half, 4> value1_0;
};

struct _Contextx3C_Contextx3CCoopVecx3Chalfx2Cx204x3Ex2Cx20CoopVecx3Chalfx2Cx204x3Ex3Ex2Cx20_Contextx3Cx3Ex2Cx20CoopVecx3Chalfx2Cx204x3Ex2Cx20CoopVecx3Chalfx2Cx204x3Ex2Cx20CoopVecx3Chalfx2Cx204x3Ex3E_0
{
    _Contextx3CCoopVecx3Chalfx2Cx204x3Ex2Cx20CoopVecx3Chalfx2Cx204x3Ex3E_0 value0_1;
    vector<half, 4> value2_0;
    vector<half, 4> value3_0;
    vector<half, 4> value4_0;
};

static const Layer_0 _S3 = { int(0), 64L };

static const Layer_0 _S5 = { 128L, 192L };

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

template<typename R, dx::linalg::ComponentEnum MatDT, uint M, uint K, dx::linalg::MatrixLayoutEnum Layout, typename Input>
vector<R, M> __slang_linalg_Mul(Input input, ByteAddressBuffer matBuf, uint matOff, uint stride)
{
    using MatTy = dx::linalg::Matrix<MatDT, M, K, dx::linalg::MatrixUse::A, dx::linalg::MatrixScope::Thread>;
    return dx::linalg::MultiplyAdd<R>(MatTy::template Load<Layout>(matBuf, matOff, stride), input, (vector<R, M>)0);
}

vector<half, 4> load_0(int byteOffset16ByteAligned_0)
{
    return network_0.Load<vector<half, 4> >(uint(byteOffset16ByteAligned_0));
}

vector<half, 4> dzero_0()
{
    return (vector<half, 4>)0.0h;
}

DifferentialPairx3CCoopVecx3Chalfx2Cx204x3Ex3E_0 diffPair_0(vector<half, 4> primal_0)
{
    DifferentialPairx3CCoopVecx3Chalfx2Cx204x3Ex3E_0 _S1 = { primal_0, dzero_0() };
    return _S1;
}

vector<half, 4> layer_0(Layer_0 l_0, vector<half, 4> input_0)
{
    vector<half, 4> _S2 = __slang_linalg_MulAdd<half, dx::linalg::ComponentType::F16, 4, 4, dx::linalg::MatrixLayout::RowMajor, dx::linalg::ComponentType::F16>(dx::linalg::MakeInterpretedVector<dx::linalg::ComponentType::F16>(input_0), network_0, l_0.weights_0, 8U, network_0, l_0.bias_0);
    return _S2;
}

vector<half, 4> x2D_0(vector<half, 4> v0_0, vector<half, 4> v1_0)
{
    return v0_0 - v1_0;
}

vector<half, 4> x2A_0(vector<half, 4> v0_1, vector<half, 4> v1_1, out _Contextx3CCoopVecx3Chalfx2Cx204x3Ex2Cx20CoopVecx3Chalfx2Cx204x3Ex3E_0 context_0)
{
    context_0.value1_0 = v0_1;
    context_0.value0_0 = v1_1;
    return v0_1 * v1_1;
}

half loss_0(vector<half, 4> input_1, vector<half, 4> wanted_0, out _Contextx3C_Contextx3CCoopVecx3Chalfx2Cx204x3Ex2Cx20CoopVecx3Chalfx2Cx204x3Ex3Ex2Cx20_Contextx3Cx3Ex2Cx20CoopVecx3Chalfx2Cx204x3Ex2Cx20CoopVecx3Chalfx2Cx204x3Ex2Cx20CoopVecx3Chalfx2Cx204x3Ex3E_0 context_1)
{
    context_1.value4_0 = input_1;
    vector<half, 4> _S4 = layer_0(_S3, input_1);
    context_1.value3_0 = _S4;
    vector<half, 4> hidden_0 = max(_S4, (vector<half, 4>)0.0h);
    context_1.value2_0 = hidden_0;
    vector<half, 4> error_0 = x2D_0(layer_0(_S5, hidden_0), wanted_0);
    _Contextx3CCoopVecx3Chalfx2Cx204x3Ex2Cx20CoopVecx3Chalfx2Cx204x3Ex3E_0 _S6;
    vector<half, 4> squares_0 = x2A_0(error_0, error_0, _S6);
    context_1.value0_1 = _S6;
    return squares_0[int(0)] + squares_0[1L] + squares_0[2L] + squares_0[3L];
}

void layer_back_0(Layer_0 l_1, inout DifferentialPairx3CCoopVecx3Chalfx2Cx204x3Ex3E_0 input_2, vector<half, 4> d_0)
{
    __slang_linalg_OuterProductAccumulate<dx::linalg::ComponentType::F16, half, 4, 4>(d_0, input_2.primal_1, gradients_0, l_1.weights_0);
    __slang_linalg_VectorAccumulate<half, 4>(d_0, gradients_0, l_1.bias_0);
    DifferentialPairx3CCoopVecx3Chalfx2Cx204x3Ex3E_0 _S7 = { input_2.primal_1, __slang_linalg_Mul<half, dx::linalg::ComponentType::F16, 4, 4, dx::linalg::MatrixLayout::ColMajor>(dx::linalg::MakeInterpretedVector<dx::linalg::ComponentType::F16>(d_0), network_0, l_1.weights_0, 8U) };
    input_2 = _S7;
}

void loss_1(inout _Contextx3C_Contextx3CCoopVecx3Chalfx2Cx204x3Ex2Cx20CoopVecx3Chalfx2Cx204x3Ex3Ex2Cx20_Contextx3Cx3Ex2Cx20CoopVecx3Chalfx2Cx204x3Ex2Cx20CoopVecx3Chalfx2Cx204x3Ex2Cx20CoopVecx3Chalfx2Cx204x3Ex3E_0 context_2, inout vector<half, 4> input_3, half resultGradient_0)
{
    vector<half, 4> _S8 = vector<half, 4>(0.0h, 0.0h, 0.0h, resultGradient_0) + vector<half, 4>(0.0h, 0.0h, resultGradient_0, 0.0h) + vector<half, 4>(0.0h, resultGradient_0, 0.0h, 0.0h) + vector<half, 4>(resultGradient_0, 0.0h, 0.0h, 0.0h);
    vector<half, 4> _S9 = 0.0h + (0.0h + context_2.value0_1.value0_0 * _S8 + (0.0h + context_2.value0_1.value1_0 * _S8));
    DifferentialPairx3CCoopVecx3Chalfx2Cx204x3Ex3E_0 _S10 = { context_2.value2_0, (vector<half, 4>)0.0h };
    layer_back_0(_S5, _S10, _S9);
    vector<half, 4> _S11 = context_2.value3_0;
    vector<half, 4> _S12 = select(_S11 > 0.0h, (vector<half, 4>)1.0h, select(_S11 < 0.0h, (vector<half, 4>)0.0h, (vector<half, 4>)0.5h)) * _S10.differential_0;
    DifferentialPairx3CCoopVecx3Chalfx2Cx204x3Ex3E_0 _S13 = { context_2.value4_0, (vector<half, 4>)0.0h };
    layer_back_0(_S3, _S13, _S12);
    input_3 = input_3 + _S13.differential_0;
}

void loss_2(inout DifferentialPairx3CCoopVecx3Chalfx2Cx204x3Ex3E_0 input_4, vector<half, 4> wanted_1, half resultGradient_1)
{
    _Contextx3C_Contextx3CCoopVecx3Chalfx2Cx204x3Ex2Cx20CoopVecx3Chalfx2Cx204x3Ex3Ex2Cx20_Contextx3Cx3Ex2Cx20CoopVecx3Chalfx2Cx204x3Ex2Cx20CoopVecx3Chalfx2Cx204x3Ex2Cx20CoopVecx3Chalfx2Cx204x3Ex3E_0 _S14;
    DifferentialPairx3CCoopVecx3Chalfx2Cx204x3Ex3E_0 _S15 = input_4;
    vector<half, 4> _S16 = (vector<half, 4>)0.0h;
    loss_0(_S15.primal_1, wanted_1, _S14);
    loss_1(_S14, _S16, resultGradient_1);
    input_4.differential_0 = _S16;
}

[shader("compute")]
[numthreads(1, 1, 1)]
void run(uint3 id_0 : SV_DispatchThreadID)
{
    vector<half, 4> wanted_2 = load_0(256L + int(id_0.x) * 16L + 8L);
    DifferentialPairx3CCoopVecx3Chalfx2Cx204x3Ex3E_0 pair_0 = diffPair_0(load_0(256L + int(id_0.x) * 16L));
    loss_2(pair_0, wanted_2, 1.0h);
}
