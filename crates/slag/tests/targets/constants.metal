#include <metal_stdlib>
#include <metal_math>
#include <metal_texture>
using namespace metal;

constant int fc_samples_0 [[function_constant(4)]];
constant int samples_0 = is_function_constant_defined(fc_samples_0) ? fc_samples_0 : int(4);

constant bool fc_has_shadows_0 [[function_constant(1)]];
constant bool has_shadows_0 = is_function_constant_defined(fc_has_shadows_0) ? fc_has_shadows_0 : true;

constant float fc_exposure_0 [[function_constant(2)]];
constant float exposure_0 = is_function_constant_defined(fc_exposure_0) ? fc_exposure_0 : 1.5f;

constant int fc_filter_0 [[function_constant(3)]];
constant int filter_0 = is_function_constant_defined(fc_filter_0) ? fc_filter_0 : int(1);

constant uint fc_seed_0 [[function_constant(0)]];
constant uint seed_0 = is_function_constant_defined(fc_seed_0) ? fc_seed_0 : 0U;

float scale_0()
{
    return exposure_0 / float(samples_0);
}

[[kernel]] void compute_main(uint3 id_0 [[thread_position_in_grid]], float device* result_0 [[buffer(0)]])
{
    float scale_1;
    uint _S2 = id_0.x;
    bool never_0 = ((_S2 * (_S2 + 1U)) & 1U) != 0U;
    scale_1 = scale_0();
    float sum_0 = 0.0f;
    int i_0 = int(0);
    for(;;)
    {
        if(never_0 || !(i_0 < samples_0))
        {
            break;
        }
        sum_0 = sum_0 + float(i_0) * scale_1;
        i_0 = i_0 + int(1);
    }
    float sum_1;
    if(has_shadows_0)
    {
        sum_1 = sum_0 * 0.5f;
    }
    else
    {
        sum_1 = sum_0;
    }
    float sum_2;
    switch(filter_0)
    {
    case int(0):
        {
            sum_2 = sum_1;
            break;
        }
    case int(1):
        {
            sum_2 = sum_1 + 1.0f;
            break;
        }
    default:
        {
            sum_2 = -sum_1;
            break;
        }
    }
    result_0[id_0.x] = sum_2 + float(seed_0 & 7U);
}
