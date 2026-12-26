#include <metal_stdlib>
#include <metal_math>
#include <metal_texture>
using namespace metal;

struct Passed_0
{
    float4 place_0 [[position]];
    float4 color_0 [[user(COLOR_1)]];
};

struct pixelInput_0
{
    float4 color_1 [[user(COLOR_1)]];
};

struct pixelOutput_0
{
    float4 output_0 [[color(0)]];
};

[[vertex]] Passed_0 vertex_0(uint i_0 [[vertex_id]], uint SV_VulkanInstanceID_0 [[instance_id]], uint SV_StartInstanceLocation_0 [[base_instance]])
{
    float _S2 = float(SV_VulkanInstanceID_0 - SV_StartInstanceLocation_0);
    return Passed_0{ float4(float(i_0), _S2, 0.0f, 1.0f), float4(_S2) };
}

[[fragment]] pixelOutput_0 fragment_0(pixelInput_0 _S3 [[stage_in]], float4 v_place_0 [[position]], bool front_0 [[front_facing]])
{
    return pixelOutput_0{ front_0 ? _S3.color_1 : v_place_0 };
}
