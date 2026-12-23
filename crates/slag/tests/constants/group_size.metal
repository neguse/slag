#include <metal_stdlib>
#include <metal_math>
#include <metal_texture>
using namespace metal;

constant int fc_columns_0 [[function_constant(0)]];
constant int columns_0 = is_function_constant_defined(fc_columns_0) ? fc_columns_0 : int(4);

[[kernel]] void compute_main(uint3 id_0 [[thread_position_in_grid]], uint index_0 [[thread_index_in_threadgroup]], uint device* result_0 [[buffer(0)]])
{
    result_0[id_0.x] = index_0 * uint(columns_0);
}
