struct Push_0
{
    float4 model_0[4L];
    uint first_0;
};

cbuffer push_0 : register(b0)
{
    Push_0 push_0;
}

struct SLANG_ParameterGroup_Scene_0
{
    float4 projection_0[4L];
    float scales_0[2L];
    float bias_0;
};

cbuffer Scene_0 : register(b1)
{
    SLANG_ParameterGroup_Scene_0 Scene_0;
}

struct Input_0
{
    float3 position_0 : POSITION;
    float2 uv_0 : TEXCOORD;
};

struct Output_0
{
    float4 position_1 : SV_Position;
    float2 uv_1 : TEXCOORD;
};

Output_0 main(Input_0 input_0, uint vertex_0 : SV_VertexID)
{
    float4 output_0 = mul(float4x4(Scene_0.projection_0[0U], Scene_0.projection_0[1U], Scene_0.projection_0[2U], Scene_0.projection_0[3U]), mul(float4x4(push_0.model_0[0U], push_0.model_0[1U], push_0.model_0[2U], push_0.model_0[3U]), float4(input_0.position_0, 1.0f)) * Scene_0.scales_0[(vertex_0 + push_0.first_0) & 1U]);
    Output_0 _S1 = { output_0, input_0.uv_0 + Scene_0.bias_0 };
    return _S1;
}
