struct Camera_0
{
    float4 matrix_0[4L];
    float3 eye_0;
    float time_0;
};

cbuffer camera_0 : register(b0)
{
    Camera_0 camera_0;
}

Texture2D<float4> albedo_0 : register(t0);

SamplerState linear_0 : register(s0);

struct VertexIn_0
{
    float3 position_0 : POSITION;
    float3 normal_0 : NORMAL;
    float2 uv_0 : TEXCOORD;
};

struct Varyings_0
{
    float4 clip_0 : SV_Position;
    float2 uv_1 : TEXCOORD;
    centroid noperspective float light_0 : TEXCOORD1;
    nointerpolation uint id_0 : ID;
};

struct Targets_0
{
    float4 color_0 : SV_Target;
    float2 glow_0 : SV_Target1;
    float depth_0 : SV_Depth;
};

Varyings_0 vs_main(VertexIn_0 input_0, uint vid_0 : SV_VertexID, int iid_0 : SV_InstanceID)
{
    Varyings_0 _S1 = { mul(float4x4(camera_0.matrix_0[int(0)], camera_0.matrix_0[1L], camera_0.matrix_0[2L], camera_0.matrix_0[3L]), float4(input_0.position_0, 1.0f)), input_0.uv_0, saturate(dot(input_0.normal_0, normalize(camera_0.eye_0 - input_0.position_0))), vid_0 + uint(iid_0) };
    return _S1;
}

Targets_0 fs_main(Varyings_0 input_1, bool front_0 : SV_IsFrontFace)
{
    float4 _S2 = albedo_0.Sample(linear_0, input_1.uv_1);
    float4 _S3 = _S2 * input_1.light_0;
    Targets_0 result_0;
    result_0.color_0 = select(front_0, _S3, _S2);
    result_0.glow_0 = (float2)float(input_1.id_0);
    result_0.depth_0 = input_1.clip_0.z;
    if(_S2.w < 0.5f)
    {
        discard;
    }
    return result_0;
}
