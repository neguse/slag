#ifndef __HLSL_ENABLE_16_BIT
#error "compile this with the option -enable-16bit-types"
#endif
#include <dx/linalg.h>

ByteAddressBuffer network_0 : register(t0);

RWByteAddressBuffer gradients_0 : register(u0);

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

struct s_bwdCallableCtx_1
{
    vector<half, 4> value0_1;
    vector<half, 4> value1_0;
};

struct s_bwdCallableCtx_0
{
    s_bwdCallableCtx_1 value0_0;
    vector<half, 4> value2_0;
    vector<half, 4> value3_0;
    vector<half, 4> value4_0;
};

static const Layer_0 _S2 = { int(0), 64L };

static const Layer_0 _S4 = { 128L, 192L };

struct DiffPair_CoopVec_0
{
    vector<half, 4> primal_0;
    vector<half, 4> differential_0;
};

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

vector<half, 4> layer_0(Layer_0 l_0, vector<half, 4> input_0)
{
    vector<half, 4> _S1 = __slang_linalg_MulAdd<half, dx::linalg::ComponentType::F16, 4, 4, dx::linalg::MatrixLayout::RowMajor, dx::linalg::ComponentType::F16>(dx::linalg::MakeInterpretedVector<dx::linalg::ComponentType::F16>(input_0), network_0, l_0.weights_0, 8U, network_0, l_0.bias_0);
    return _S1;
}

half s_apply_loss_0(vector<half, 4> input_1, vector<half, 4> wanted_0, out s_bwdCallableCtx_0 context_0)
{
    context_0.value4_0 = input_1;
    vector<half, 4> _S3 = layer_0(_S2, input_1);
    context_0.value3_0 = _S3;
    vector<half, 4> hidden_0 = max(_S3, (vector<half, 4>)0.0h);
    context_0.value2_0 = hidden_0;
    vector<half, 4> error_0 = layer_0(_S4, hidden_0) - wanted_0;
    vector<half, 4> squares_0 = error_0 * error_0;
    s_bwdCallableCtx_1 _S5 = { error_0, error_0 };
    context_0.value0_0 = _S5;
    return squares_0[int(0)] + squares_0[1L] + squares_0[2L] + squares_0[3L];
}

void layer_back_0(Layer_0 l_1, inout DiffPair_CoopVec_0 input_2, vector<half, 4> d_0)
{
    __slang_linalg_OuterProductAccumulate<dx::linalg::ComponentType::F16, half, 4, 4>(d_0, input_2.primal_0, gradients_0, l_1.weights_0);
    __slang_linalg_VectorAccumulate<half, 4>(d_0, gradients_0, l_1.bias_0);
    DiffPair_CoopVec_0 _S6 = { input_2.primal_0, __slang_linalg_Mul<half, dx::linalg::ComponentType::F16, 4, 4, dx::linalg::MatrixLayout::ColMajor>(dx::linalg::MakeInterpretedVector<dx::linalg::ComponentType::F16>(d_0), network_0, l_1.weights_0, 8U) };
    input_2 = _S6;
}

void s_bwdProp_loss_0(inout s_bwdCallableCtx_0 context_1, inout vector<half, 4> input_3, half resultGradient_0)
{
    vector<half, 4> _S7 = vector<half, 4>(0.0h, 0.0h, 0.0h, resultGradient_0) + vector<half, 4>(0.0h, 0.0h, resultGradient_0, 0.0h) + vector<half, 4>(0.0h, resultGradient_0, 0.0h, 0.0h) + vector<half, 4>(resultGradient_0, 0.0h, 0.0h, 0.0h);
    vector<half, 4> _S8 = 0.0h + (0.0h + context_1.value0_0.value0_1 * _S7 + (0.0h + context_1.value0_0.value1_0 * _S7));
    DiffPair_CoopVec_0 _S9 = { context_1.value2_0, (vector<half, 4>)0.0h };
    layer_back_0(_S4, _S9, _S8);
    vector<half, 4> _S10 = context_1.value3_0;
    vector<half, 4> _S11 = select(_S10 > 0.0h, (vector<half, 4>)1.0h, select(_S10 < 0.0h, (vector<half, 4>)0.0h, (vector<half, 4>)0.5h)) * _S9.differential_0;
    DiffPair_CoopVec_0 _S12 = { context_1.value4_0, (vector<half, 4>)0.0h };
    layer_back_0(_S2, _S12, _S11);
    input_3 = input_3 + _S12.differential_0;
}

void s_bwd_loss_0(inout DiffPair_CoopVec_0 input_4, vector<half, 4> wanted_1, half resultGradient_1)
{
    s_bwdCallableCtx_0 _S13;
    DiffPair_CoopVec_0 _S14 = input_4;
    vector<half, 4> _S15 = (vector<half, 4>)0.0h;
    s_apply_loss_0(_S14.primal_0, wanted_1, _S13);
    s_bwdProp_loss_0(_S13, _S15, resultGradient_1);
    input_4.differential_0 = _S15;
}

[shader("compute")]
[numthreads(1, 1, 1)]
void run(uint3 id_0 : SV_DispatchThreadID)
{
    int _S16 = int(id_0.x) * 16L;
    vector<half, 4> wanted_2 = network_0.Load<vector<half, 4> >(uint(_S16 + 264L));
    DiffPair_CoopVec_0 pair_0 = { network_0.Load<vector<half, 4> >(uint(256L + _S16)), (vector<half, 4>)0.0h };
    s_bwd_loss_0(pair_0, wanted_2, 1.0h);
}
