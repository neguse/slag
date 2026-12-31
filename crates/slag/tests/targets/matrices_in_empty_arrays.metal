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

[[kernel]] void run(uint3 group_0 [[threadgroup_position_in_grid]], uint device* found_0 [[buffer(0)]])
{
    simdgroup_matrix<half, 8, 8> small_0 = __slang_simdgroup_load<simdgroup_matrix<half, 8, 8>>((const device half*)((const device half*)(found_0) + 0U), 16U, false);
    if(group_0.x > 1000U)
    {
        simdgroup_store(make_filled_simdgroup_matrix<half, 8, 8>(0.0h), (device half*)((const device half*)(found_0) + 256U), 16U, ulong2(0), false);
    }
    simdgroup_store(small_0, (device half*)((const device half*)(found_0) + 0U), 16U, ulong2(0), false);
}
