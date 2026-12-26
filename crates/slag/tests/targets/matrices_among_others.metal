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

[[kernel]] void run(uint3 group_0 [[threadgroup_position_in_grid]], const uint device* given_0 [[buffer(0)]], uint device* found_0 [[buffer(1)]])
{
    threadgroup array<uint, int(256)> words_0;
    threadgroup array<half, int(256)> halves_0;
    simdgroup_matrix<half, 8, 8> small_0 = __slang_simdgroup_load<simdgroup_matrix<half, 8, 8>>((const device half*)((const device half*)(given_0) + 0U), 16U, false);
    simdgroup_store(small_0, (threadgroup half*)(&words_0[32U]), 8U, ulong2(0), false);
    simdgroup_store(small_0, (threadgroup half*)(&words_0[group_0.x * 32U]), group_0.y * 2U, ulong2(0), false);
    simdgroup_store(small_0, (threadgroup half*)(&halves_0[64U]), 8U, ulong2(0), false);
    simdgroup_store(__slang_simdgroup_load<simdgroup_matrix<float, 8, 8>>((const device float*)((const device float*)(given_0) + 256U), 32U, true), (threadgroup float*)(&words_0[128U]), 8U, ulong2(0), true);
    threadgroup_barrier(mem_flags::mem_threadgroup);
    simdgroup_store(__slang_simdgroup_load<simdgroup_matrix<half, 8, 8>>((const threadgroup half*)(&words_0[32U]), 8U, false), (device half*)((const device half*)(found_0) + 0U), 16U, ulong2(0), false);
    simdgroup_store(__slang_simdgroup_load<simdgroup_matrix<half, 8, 8>>((const threadgroup half*)(&halves_0[64U]), 8U, false), (device half*)((const device half*)(found_0) + 256U), 16U, ulong2(0), false);
    simdgroup_store(__slang_simdgroup_load<simdgroup_matrix<float, 8, 8>>((const threadgroup float*)(&words_0[128U]), 8U, true), (device float*)((const device float*)(found_0) + 512U), 32U, ulong2(0), true);
}
