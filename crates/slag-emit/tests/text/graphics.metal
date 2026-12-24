#include <metal_stdlib>
#include <metal_math>
#include <metal_texture>
using namespace metal;

struct vertexInput_0
{
    float3 position_0 [[attribute(0)]];
    float3 normal_0 [[attribute(1)]];
    float2 uv_0 [[attribute(2)]];
};

struct Camera_natural_0
{
    array<float4, int(4)> matrix_0;
    packed_float3 eye_0;
    float time_0;
};

struct Varyings_0
{
    float4 clip_0 [[position]];
    float2 uv_1 [[user(TEXCOORD)]];
    float light_0 [[user(TEXCOORD_1)]];
    uint id_0 [[user(ID)]];
};

struct pixelInput_0
{
    float2 uv_2 [[user(TEXCOORD)]];
    [[centroid_no_perspective]] float light_1 [[user(TEXCOORD_1)]];
    [[flat]] uint id_1 [[user(ID)]];
};

struct Targets_0
{
    float4 color_0 [[color(0)]];
    float2 glow_0 [[color(1)]];
    float depth_0 [[depth(any)]];
};

[[vertex]] Varyings_0 vs_main(vertexInput_0 _S1 [[stage_in]], uint vid_0 [[vertex_id]], uint iid_0 [[instance_id]], Camera_natural_0 constant* camera_0 [[buffer(1)]])
{
    Varyings_0 _S2 = Varyings_0{ float4(_S1.position_0, 1.0f) * matrix<float,int(4),int(4)>(camera_0->matrix_0[int(0)], camera_0->matrix_0[int(1)], camera_0->matrix_0[int(2)], camera_0->matrix_0[int(3)]), _S1.uv_0, saturate(dot(_S1.normal_0, normalize(float3(camera_0->eye_0) - _S1.position_0))), vid_0 + uint(int(iid_0)) };
    return _S2;
}

[[fragment]] Targets_0 fs_main(pixelInput_0 _S3 [[stage_in]], float4 clip_1 [[position]], bool front_0 [[front_facing]], texture2d<float, access::sample> albedo_0 [[texture(0)]], sampler linear_0 [[sampler(0)]])
{
    float4 _S4 = albedo_0.sample(linear_0, _S3.uv_2);
    float4 _S5 = _S4 * float4(_S3.light_1);
    Targets_0 result_0;
    result_0.color_0 = front_0 ? _S5 : _S4;
    result_0.glow_0 = float2(float(_S3.id_1));
    result_0.depth_0 = clip_1.z;
    if(_S4.w < 0.5f)
    {
        discard_fragment();
    }
    return result_0;
}
