#include <metal_stdlib>
#include <metal_math>
#include <metal_texture>
using namespace metal;

constant int fc_count_0 [[function_constant(1)]];
constant int count_0 = is_function_constant_defined(fc_count_0) ? fc_count_0 : int(2);

constant uint fc_size_0 [[function_constant(3)]];
constant uint size_0 = is_function_constant_defined(fc_size_0) ? fc_size_0 : uint(count_0) * 4U;

constant bool fc_is_large_0 [[function_constant(2)]];
constant bool is_large_0 = is_function_constant_defined(fc_is_large_0) ? fc_is_large_0 : count_0 > int(16);

constant float fc_step_0 [[function_constant(4)]];
constant float step_0 = is_function_constant_defined(fc_step_0) ? fc_step_0 : is_large_0 ? 0.5f : 1.0f;

[[kernel]] void main_cs(float device* out_0 [[buffer(0)]])
{
    out_0[size_0] = step_0;
}
