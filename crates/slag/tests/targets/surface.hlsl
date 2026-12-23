struct Light_0
{
    float3 direction_0;
    float strength_0;
    float3 color_0;
};

struct SLANG_ParameterGroup_Frame_0
{
    float4 view_projection_0[4L];
    Light_0 lights_0[2L];
    int light_count_0;
};

cbuffer Frame_0 : register(b0)
{
    SLANG_ParameterGroup_Frame_0 Frame_0;
}

Texture2D<float4> albedo_0 : register(t0);

SamplerState linear_sampler_0 : register(s0);

struct Light_1
{
    float3 direction_1;
    float strength_1;
    float3 color_1;
};

struct Varyings_0
{
    float4 position_1 : SV_Position;
    float3 normal_2 : NORMAL;
    float2 uv_1 : TEXCOORD;
    nointerpolation uint material_0 : MATERIAL;
};

struct Varyings_1
{
    float4 position_2 : SV_Position;
    float3 normal_3 : NORMAL;
    float2 uv_2 : TEXCOORD;
    nointerpolation uint material_1 : MATERIAL;
};

float3 shade_0(Light_1 light_0, float3 normal_0)
{
    return light_0.color_1 * (max(dot(normal_0, -light_0.direction_1), 0.0f) * light_0.strength_1);
}

Varyings_0 vertex_main(float3 position_0 : POSITION, float3 normal_1 : NORMAL, float2 uv_0 : TEXCOORD, uint id_0 : SV_InstanceID)
{
    Varyings_0 _S1 = { mul(float4x4(Frame_0.view_projection_0[0U], Frame_0.view_projection_0[1U], Frame_0.view_projection_0[2U], Frame_0.view_projection_0[3U]), float4(position_0, 1.0f)), normal_1, uv_0, id_0 % 4U };
    return _S1;
}

float4 fragment_main(Varyings_1 i_0, bool is_front_0 : SV_IsFrontFace) : SV_Target
{
    float3 _S2;
    if(is_front_0)
    {
        _S2 = i_0.normal_3;
    }
    else
    {
        _S2 = -i_0.normal_3;
    }
    float3 normal_4 = normalize(_S2);
    float4 base_0 = albedo_0.Sample(linear_sampler_0, i_0.uv_2);
    if(base_0.w < 0.5f)
    {
        discard;
    }
    float3 sum_0 = (float3)0.05000000074505806f;
    int n_0 = int(0);
    for(;;)
    {
        if(!(n_0 < Frame_0.light_count_0))
        {
            break;
        }
        Light_1 _S3 = { Frame_0.lights_0[n_0].direction_0, Frame_0.lights_0[n_0].strength_0, Frame_0.lights_0[n_0].color_0 };
        sum_0 = sum_0 + shade_0(_S3, normal_4);
        n_0 = n_0 + 1L;
    }
    return float4(base_0.xyz * sum_0, i_0.material_1 == 0U ? 1.0f : 0.5f);
}
