#include <metal_stdlib>
#include <metal_math>
#include <metal_texture>
using namespace metal;

struct Light_0
{
    float3 direction_0;
    float strength_0;
    float3 color_0;
};

struct vertexInput_0
{
    float3 position_0 [[attribute(0)]];
    float3 normal_1 [[attribute(1)]];
    float2 uv_0 [[attribute(2)]];
};

struct Light_1
{
    float3 direction_1;
    float strength_1;
    float3 color_1;
};

struct SLANG_ParameterGroup_Frame_0
{
    array<float4, int(4)> view_projection_0;
    array<Light_1, int(2)> lights_0;
    int light_count_0;
};

struct Varyings_0
{
    float4 position_1 [[position]];
    float3 normal_2 [[user(NORMAL)]];
    float2 uv_1 [[user(TEXCOORD)]];
    uint material_0 [[user(MATERIAL)]];
};

struct pixelInput_0
{
    float3 normal_3 [[user(NORMAL)]];
    float2 uv_2 [[user(TEXCOORD)]];
    uint material_1 [[user(MATERIAL)]] [[flat]];
};

struct pixelOutput_0
{
    float4 output_0 [[color(0)]];
};

float3 shade_0(Light_0 light_0, float3 normal_0)
{
    return light_0.color_0 * float3(max(dot(normal_0, -light_0.direction_0), 0.0f) * light_0.strength_0);
}

[[vertex]] Varyings_0 vertex_main(vertexInput_0 _S1 [[stage_in]], uint SV_VulkanInstanceID_0 [[instance_id]], uint SV_StartInstanceLocation_0 [[base_instance]], SLANG_ParameterGroup_Frame_0 constant* Frame_0 [[buffer(0)]])
{
    Varyings_0 _S2 = Varyings_0{ float4(_S1.position_0, 1.0f) * matrix<float,int(4),int(4)>(Frame_0->view_projection_0[0U], Frame_0->view_projection_0[1U], Frame_0->view_projection_0[2U], Frame_0->view_projection_0[3U]), _S1.normal_1, _S1.uv_0, (SV_VulkanInstanceID_0 - SV_StartInstanceLocation_0) % 4U };
    return _S2;
}

[[fragment]] pixelOutput_0 fragment_main(pixelInput_0 _S3 [[stage_in]], float4 i_position_0 [[position]], bool is_front_0 [[front_facing]], SLANG_ParameterGroup_Frame_0 constant* Frame_0 [[buffer(0)]], texture2d<float, access::sample> albedo_0 [[texture(0)]], sampler linear_sampler_0 [[sampler(0)]])
{
    float3 _S4;
    if(is_front_0)
    {
        _S4 = _S3.normal_3;
    }
    else
    {
        _S4 = -_S3.normal_3;
    }
    float3 normal_4 = normalize(_S4);
    float4 base_0 = albedo_0.sample(linear_sampler_0, _S3.uv_2);
    if(base_0.w < 0.5f)
    {
        discard_fragment();
    }
    float3 sum_0 = float3(0.05000000074505806f);
    int n_0 = int(0);
    for(;;)
    {
        if(!(n_0 < Frame_0->light_count_0))
        {
            break;
        }
        sum_0 = sum_0 + shade_0(Light_0{ Frame_0->lights_0[n_0].direction_1, Frame_0->lights_0[n_0].strength_1, Frame_0->lights_0[n_0].color_1 }, normal_4);
        n_0 = n_0 + int(1);
    }
    return pixelOutput_0{ float4(base_0.xyz * sum_0, _S3.material_1 == 0U ? 1.0f : 0.5f) };
}
