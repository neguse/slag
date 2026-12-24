#include <metal_stdlib>
#include <metal_math>
#include <metal_texture>
using namespace metal;
#include <metal_simdgroup_matrix>

template<typename M, typename P>
M __slang_simdgroup_load(P place, ulong stride, bool is_transposed)
{
    M r;
    simdgroup_load(r, place, stride, ulong2(0), is_transposed);
    return r;
}

struct Pair_0
{
    simdgroup_matrix<float, 8, 8> sum_0;
    float scale_0;
    array<simdgroup_matrix<float, 8, 8>, int(2)> factors_0;
};

template<typename M>
M __slang_simdgroup_mul_add(M a, M b, M c)
{
    M r;
    simdgroup_multiply_accumulate(r, a, b, c);
    return r;
}

simdgroup_matrix<float, 8, 8> x24init_0(int i_0)
{
    return make_filled_simdgroup_matrix<float, 8, 8>(float(i_0));
}

simdgroup_matrix<float, 8, 8> Load_0(uint element_0, uint stride_0, const uint device* given_0)
{
    return __slang_simdgroup_load<simdgroup_matrix<float, 8, 8>>((const device float*)((const device float*)(given_0) + element_0), stride_0, false);
}

Pair_0 make_0(float x_0, uint k_0, const uint device* given_0)
{
    array<simdgroup_matrix<float, 8, 8>, int(2)> p_0;
    simdgroup_matrix<float, 8, 8> p_1 = x24init_0(int(0));
    int i_1 = int(0);
    for(;;)
    {
        if(!(i_1 < int(2)))
        {
            break;
        }
        p_0[i_1] = make_filled_simdgroup_matrix<float, 8, 8>(x_0 + float(i_1));
        i_1 = i_1 + int(1);
    }
    p_0[k_0] = Load_0(64U * k_0, 8U, given_0);
    return Pair_0{ p_1, x_0, p_0 };
}

simdgroup_matrix<float, 8, 8> Load_1(uint element_1, uint stride_1, const uint device* given_0)
{
    return __slang_simdgroup_load<simdgroup_matrix<float, 8, 8>>((const device float*)((const device float*)(given_0) + element_1), stride_1, true);
}

simdgroup_matrix<float, 8, 8> coopMatMulAdd_0(simdgroup_matrix<float, 8, 8> matA_0, simdgroup_matrix<float, 8, 8> matB_0, simdgroup_matrix<float, 8, 8> matC_0)
{
    return __slang_simdgroup_mul_add(matA_0, matB_0, matC_0);
}

simdgroup_matrix<float, 8, 8> choose_0(bool first_0, simdgroup_matrix<float, 8, 8> a_0, simdgroup_matrix<float, 8, 8> b_0)
{
    simdgroup_matrix<float, 8, 8> _S1;
    if(first_0)
    {
        _S1 = a_0;
    }
    else
    {
        _S1 = b_0;
    }
    return _S1;
}

void Store_0(simdgroup_matrix<float, 8, 8> this_0, uint element_2, uint stride_2, uint device* found_0)
{
    simdgroup_store(this_0, (device float*)((const device float*)(found_0) + element_2), stride_2, ulong2(0), true);
}

[[kernel]] void run(uint3 group_0 [[threadgroup_position_in_grid]], const uint device* given_0 [[buffer(0)]], uint device* found_0 [[buffer(1)]])
{
    threadgroup array<float, int(256)> tile_0;
    Pair_0 p_2 = make_0(float(group_0.x), group_0.y & 1U, given_0);
    simdgroup_matrix<float, 8, 8> right_0 = Load_1(256U, 8U, given_0);
    simdgroup_matrix<float, 8, 8> sum_1 = coopMatMulAdd_0(p_2.factors_0[group_0.z & 1U], right_0, p_2.sum_0);
    simdgroup_matrix<float, 8, 8> sum_2 = sum_1;
    uint i_2 = 0U;
    for(;;)
    {
        if(!(i_2 < group_0.y))
        {
            break;
        }
        sum_2 = coopMatMulAdd_0(p_2.factors_0[int(1)], right_0, sum_2);
        i_2 = i_2 + 1U;
    }
    simdgroup_store(choose_0(p_2.scale_0 > 3.0f, sum_2, sum_1), (threadgroup float*)(&tile_0[group_0.x]), 8U, ulong2(0), false);
    simdgroup_matrix<float, 8, 8> again_0 = __slang_simdgroup_load<simdgroup_matrix<float, 8, 8>>((const threadgroup float*)(&tile_0[64U]), 8U, false);
    Store_0(again_0, 64U, 8U, found_0);
    Store_0(again_0, group_0.x, 8U, found_0);
}
