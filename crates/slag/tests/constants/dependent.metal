#include <metal_stdlib>
#include <metal_math>
#include <metal_texture>
using namespace metal;

constant int fc_count_0 [[function_constant(0)]];
constant int count_0 = is_function_constant_defined(fc_count_0) ? fc_count_0 : int(4);

constant bool fc_has_many_0 [[function_constant(1)]];
constant bool has_many_0 = is_function_constant_defined(fc_has_many_0) ? fc_has_many_0 : (count_0 > int(16)) || (count_0 == int(7));

constant uint fc_size_0 [[function_constant(2)]];
constant uint size_0 = is_function_constant_defined(fc_size_0) ? fc_size_0 : has_many_0 ? 64U : uint(count_0) * 4U;

[[kernel]] void compute_main(uint device* result_0 [[buffer(0)]])
{
    result_0[int(0)] = size_0;
}
