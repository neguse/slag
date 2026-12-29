struct SLANG_ParameterGroup_Choice_0
{
    uint chosen_0;
};

cbuffer Choice_0 : register(b0)
{
    SLANG_ParameterGroup_Choice_0 Choice_0;
}

RWTexture2D<float3> colors_0 : register(u0);

RWTexture2D<float4> all_0 : register(u1);

RWTexture2D<float> depths_0 : register(u2);

void lighten_0(inout float x_0)
{
    x_0 = x_0 + 1.0f;
}

[shader("compute")]
[numthreads(8, 8, 1)]
void paint(uint3 id_0 : SV_DispatchThreadID)
{
    uint2 _S1 = id_0.xy;
    float3 _S2 = colors_0[_S1];
    _S2.y = 0.5f;
    colors_0[_S1] = _S2;
    uint2 _S3 = id_0.xy;
    colors_0[_S3] = select(Choice_0.chosen_0 == uint3(0U, 1U, 2U), (float3)0.25f, colors_0[_S3]);
    uint2 _S4 = id_0.xy;
    float4 _S5 = all_0[_S4];
    float4 _S6 = _S5;
    _S6.zx = select(Choice_0.chosen_0 == uint2(0U, 1U), (float2)0.75f, _S5.zx);
    all_0[_S4] = _S6;
    uint2 _S7 = id_0.xy;
    float _S8 = all_0[_S7].w;
    lighten_0(_S8);
    float4 _S9 = all_0[_S7];
    _S9.w = _S8;
    all_0[_S7] = _S9;
    colors_0[id_0.yx] = float3(id_0);
    depths_0[id_0.xy] = 1.0f;
}
