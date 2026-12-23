#include <metal_stdlib>
#include <metal_math>
#include <metal_texture>
using namespace metal;

struct Light_0
{
    float3 color_0;
    float power_1;
};

float power_0(Light_0 constant* sun_0)
{
    return sun_0->power_1;
}

float power_2(Light_0 constant* moon_0)
{
    return moon_0->power_1;
}

[[kernel]] void compute_main(Light_0 constant* sun_0 [[buffer(0)]], Light_0 constant* moon_0 [[buffer(1)]], float device* result_0 [[buffer(2)]])
{
    result_0[int(0)] = power_0(sun_0) + power_2(moon_0);
}
