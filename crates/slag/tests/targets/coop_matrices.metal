#include <metal_stdlib>
#include <metal_math>
#include <metal_texture>
using namespace metal;
#include <metal_simdgroup_matrix>

struct Pair_0
{
    simdgroup_matrix<float, 8, 8> sum_0;
    float scale_0;
    array<simdgroup_matrix<float, 8, 8>, int(2)> factors_0;
};

struct List_0
{
    array<simdgroup_matrix<float, 8, 8>, int(2)> data_0;
};

template<typename M, typename P>
M __slang_simdgroup_load(P place, ulong stride, bool is_transposed)
{
    M r;
    simdgroup_load(r, place, stride, ulong2(0), is_transposed);
    return r;
}

template<typename T>
T copy_0(T from)
{
    return from;
}

template<typename M>
M __slang_simdgroup_mul_add(M a, M b, M c)
{
    M r;
    simdgroup_multiply_accumulate(r, a, b, c);
    return r;
}

Pair_0 make_0(float x_0, uint k_0, const uint device* given_0)
{
    List_0 p_0;
    simdgroup_matrix<float, 8, 8> p_1 = make_filled_simdgroup_matrix<float, 8, 8>(0.0f);
    int i_0 = int(0);
    for(;;)
    {
        if(!(i_0 < int(2)))
        {
            break;
        }
        p_0.data_0[i_0] = make_filled_simdgroup_matrix<float, 8, 8>(x_0 + float(i_0));
        i_0 = i_0 + int(1);
    }
    p_0.data_0[k_0] = __slang_simdgroup_load<simdgroup_matrix<float, 8, 8>>((const device float*)((const device float*)(given_0) + 64U * k_0), 8U, false);
    return Pair_0{ p_1, x_0, copy_0(p_0.data_0) };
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

[[kernel]] void run(uint3 group_0 [[threadgroup_position_in_grid]], const uint device* given_0 [[buffer(0)]], uint device* found_0 [[buffer(1)]])
{
    threadgroup array<float, int(256)> tile_0;
    Pair_0 p_2 = make_0(float(group_0.x), group_0.y & 1U, given_0);
    simdgroup_matrix<float, 8, 8> right_0 = __slang_simdgroup_load<simdgroup_matrix<float, 8, 8>>((const device float*)((const device float*)(given_0) + 256U), 8U, true);
    simdgroup_matrix<float, 8, 8> sum_1 = __slang_simdgroup_mul_add(p_2.factors_0[group_0.z & 1U], right_0, p_2.sum_0);
    simdgroup_matrix<float, 8, 8> sum_2 = sum_1;
    uint i_1 = 0U;
    for(;;)
    {
        if(!(i_1 < group_0.y))
        {
            break;
        }
        sum_2 = __slang_simdgroup_mul_add(p_2.factors_0[int(1)], right_0, sum_2);
        i_1 = i_1 + 1U;
    }
    simdgroup_store(choose_0(p_2.scale_0 > 3.0f, sum_2, sum_1), (threadgroup float*)(&tile_0[group_0.x]), 8U, ulong2(0), false);
    simdgroup_matrix<float, 8, 8> again_0 = __slang_simdgroup_load<simdgroup_matrix<float, 8, 8>>((const threadgroup float*)(&tile_0[64U]), 8U, false);
    simdgroup_store(again_0, (device float*)((const device float*)(found_0) + 64U), 8U, ulong2(0), true);
    simdgroup_store(again_0, (device float*)((const device float*)(found_0) + group_0.x), 8U, ulong2(0), true);
}
