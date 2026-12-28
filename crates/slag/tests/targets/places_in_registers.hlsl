struct SLANG_ParameterGroup_Light_0
{
    float3 direction_0;
    float power_0;
    uint pad_0;
    float2 size_0;
    uint pad_1;
    uint4 pad_2[1];
    float3 color_0;
    uint pad_3;
    uint pad_4;
    float3 shade_0;
};

cbuffer Light_0 : register(b0)
{
    SLANG_ParameterGroup_Light_0 Light_0;
}

RWStructuredBuffer<float4> results_0 : register(u0);

[shader("compute")]
[numthreads(1, 1, 1)]
void light()
{
    results_0[int(0)] = float4(Light_0.direction_0, Light_0.power_0);
    results_0[1L] = float4(Light_0.color_0, Light_0.size_0.x);
    results_0[2L] = float4(Light_0.shade_0, Light_0.size_0.y);
}
